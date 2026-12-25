#!/bin/sh
# Run a script inside a throwaway headless labwc with its own runtime directory
# and session bus, isolated from the live desktop session, from the system bus and
# from the sound server. XDG_CONFIG_HOME is an empty directory of its own, or RIG_CONFIG_HOME.
# The language is C.UTF-8 whatever the caller's.
#
# Usage: scripts/headless-labwc.sh SCRIPT [ARG...]
#
#   OUTPUTS=N       number of outputs, HEADLESS-1..N (default 1)
#   LABWC_CONFIG=D  labwc config directory (default: empty)
#   TIMEOUT=S       kill everything after S seconds (default 60)
#   LABWC_BIN=PATH  labwc binary (default: labwc)
#
# Every output is enabled at 1280x800, scale 1. Inside SCRIPT, use wlr-randr to
# change modes and scales, `wlrctl pointer` for input and grim for screenshots.
#
# labwc reports outputs without a mode list as "Enabled: no", and wlr-randr sends
# that state back. So every wlr-randr call must name ALL outputs that should stay
# on, each with --on and --custom-mode. Leaving one out unplugs it, which is also
# the way to test monitor hotplug.
#
# The compositor stops when SCRIPT returns, and its status is passed on.
set -eu
[ $# -ge 1 ] || { sed -n '2,23p' "$0"; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/specbar-headless.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -m 700 "$work/run"
mkdir "$work/config" "$work/config-home"

cat > "$work/session.sh" <<'EOF'
#!/bin/sh
# One call for all outputs: see the note on wlr-randr in the header.
args=""
i=1
while [ "$i" -le "$HEADLESS_OUTPUTS" ]; do
    args="$args --output HEADLESS-$i --on --custom-mode 1280x800"
    i=$((i + 1))
done
# shellcheck disable=SC2086
wlr-randr $args
"$@"
echo $? > "$HEADLESS_WORK/status"
EOF
chmod +x "$work/session.sh"

# labwc takes the session command as one string, so quote each argument.
command="'$work/session.sh'"
for arg in "$@"; do
    command="$command '$(printf %s "$arg" | sed "s/'/'\\\\''/g")'"
done

unset WAYLAND_DISPLAY DISPLAY LABWC_PID LABWC_IPC_SOCK
# No system bus: a script that needs one starts its own.
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$work/run/no-system-bus"
export XDG_RUNTIME_DIR="$work/run" HEADLESS_WORK="$work"
# Not the configuration of whoever runs this: specbar would read it. A script writes its own.
export XDG_CONFIG_HOME="${RIG_CONFIG_HOME:-$work/config-home}"
# No sound server either: a script that needs one starts its own, with null sinks only. These
# also keep the clients of one away from the desktop's.
unset PULSE_SINK PULSE_SOURCE
export PULSE_SERVER="unix:$work/run/no-sound-server" PULSE_COOKIE="$work/run/no-cookie"
export PULSE_RUNTIME_PATH="$work/run/pulse"
# Nor the machine's backlight.
export SPECBAR_BACKLIGHT_DIR="$work/run/no-backlight"
export PIPEWIRE_RUNTIME_DIR="$work/run" PIPEWIRE_REMOTE="$work/run/no-pipewire"
# No gvfs: a GIO client would have it mounted in the runtime directory, which then cannot be
# removed.
export GIO_USE_VFS=local GVFS_DISABLE_FUSE=1
# Not the language of whoever runs this; a script sets LANG for another.
unset LANGUAGE LC_ALL LC_MESSAGES LC_TIME
export LANG=C.UTF-8
export HEADLESS_OUTPUTS="${OUTPUTS:-1}" WLR_HEADLESS_OUTPUTS="${OUTPUTS:-1}"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1

timeout "${TIMEOUT:-60}" dbus-run-session -- \
    "${LABWC_BIN:-labwc}" -C "${LABWC_CONFIG:-$work/config}" -S "$command" || true
if [ -f "$work/status" ]; then
    exit "$(cat "$work/status")"
fi
echo "headless-labwc: the session ended before the script finished" >&2
exit 124
