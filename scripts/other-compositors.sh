#!/bin/bash
# Run a script inside sway, niri, Wayfire or labwc without a screen, isolated as
# scripts/headless-labwc.sh is: the compositor runs inside that rig's throwaway labwc, with its
# private session bus and no system bus, sound server or backlight, and with a HOME, a runtime
# directory and a seat of its own, so that nothing touches the machine's.
#
# Usage: scripts/other-compositors.sh sway|niri|wayfire|labwc SCRIPT [ARG...]
#
#   SWAY_BIN, SWAYMSG_BIN, NIRI_BIN, WAYFIRE_BIN, LABWC_BIN
#                     the programs (default: found in PATH; swaymsg also beside sway)
#   RIG_CONFIG=FILE   a configuration of the compositor instead of the built-in one
#   RIG_LOG=FILE      keep what the compositor writes
#   TIMEOUT=S         end everything after S seconds (default 60)
#
# SCRIPT finds the compositor in WAYLAND_DISPLAY, and COMPOSITOR (its name), COMPOSITOR_PID,
# COMPOSITOR_LOG, RIG_OUTPUT (its first output), SPECBAR_LAYOUT (that output's size, for
# target/debug/examples/vpointer; 1280x800 but for niri, whose window labwc places), SWAYSOCK
# and SWAYMSG_BIN, or NIRI_SOCKET and NIRI_BIN.
#
# If the examples are built (cargo build --examples), one virtual keyboard and one virtual
# pointer stay for the whole run: without them the seat loses the capability between two runs of
# `vkeyboard` or `vpointer`, and the bar its keyboard or pointer.
#
# niri has no backend without a screen: it runs as a window of the outer labwc.
# Every process of the run is ended when this returns, however it does.
set -u

usage() { sed -n '2,25p' "$0"; exit 2; }

if [ "${1-}" != --inside ]; then
    [ $# -ge 2 ] || usage
    case $1 in sway | niri | wayfire | labwc) ;; *) usage ;; esac
    here=$(cd "$(dirname "$0")" && pwd)
    # Every process of this run inherits it, which is how they are found at the end.
    export SPECBAR_RIG_ID="$$.$RANDOM.$RANDOM"
    sweep() {
        local signal pid left
        for signal in TERM TERM KILL KILL; do
            left=
            for pid in $(cd /proc && echo [0-9]*); do
                [ "$pid" = $$ ] && continue
                grep -qzx "SPECBAR_RIG_ID=$SPECBAR_RIG_ID" "/proc/$pid/environ" 2>/dev/null || continue
                # The subshells and tools of this very loop inherit it too, and are gone already.
                [ "$(awk '{print $4}' "/proc/$pid/stat" 2>/dev/null)" = $$ ] && continue
                kill -"$signal" "$pid" 2>/dev/null && left="$left $pid"
            done
            [ -z "$left" ] && return
            sleep 0.3
        done
        echo "other-compositors: still running:$left" >&2
    }
    trap sweep EXIT
    trap 'exit 130' INT TERM HUP
    "$here/headless-labwc.sh" "$here/$(basename "$0")" --inside "$@"
    exit
fi

# From here on inside the outer labwc.
shift
name=$1
shift
examples=$(cd "$(dirname "$0")/.." && pwd)/target/debug/examples

export HOME="$HEADLESS_WORK/home"
mkdir -p "$HOME"
unset XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME LABWC_IPC_SOCK
# Never the machine's seat.
export LIBSEAT_BACKEND=seatd SEATD_SOCK="$HEADLESS_WORK/no-seatd"
export COMPOSITOR="$name" XDG_CURRENT_DESKTOP="$name"
export COMPOSITOR_LOG="${RIG_LOG:-$HEADLESS_WORK/compositor.log}"
config=${RIG_CONFIG:-$HEADLESS_WORK/compositor.conf}

case $name in
    sway)
        export SWAYMSG_BIN="${SWAYMSG_BIN:-}"
        sway=${SWAY_BIN:-sway}
        if [ -z "$SWAYMSG_BIN" ]; then
            SWAYMSG_BIN=$(dirname "$(command -v "$sway")")/swaymsg
            [ -x "$SWAYMSG_BIN" ] || SWAYMSG_BIN=swaymsg
        fi
        [ -n "${RIG_CONFIG-}" ] || cat >"$config" <<'EOF'
output * bg #204060 solid_color
xwayland disable
workspace 1
default_border none
EOF
        command=("$sway" -c "$config")
        ;;
    niri)
        export NIRI_BIN="${NIRI_BIN:-niri}"
        [ -n "${RIG_CONFIG-}" ] || cat >"$config" <<'EOF'
hotkey-overlay { skip-at-startup; }
layout { background-color "#204060"; }
workspace "one"
workspace "two"
EOF
        command=("$NIRI_BIN" -c "$config")
        ;;
    wayfire)
        [ -n "${RIG_CONFIG-}" ] || cat >"$config" <<'EOF'
[core]
plugins = foreign-toplevel wm-actions place move resize command vswitch
vwidth = 2
vheight = 2
xwayland = false
EOF
        command=("${WAYFIRE_BIN:-wayfire}" -c "$config")
        ;;
esac

if [ "$name" = labwc ]; then
    export COMPOSITOR_PID=$LABWC_PID
    : >"$COMPOSITOR_LOG"
else
    outer=$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY
    mkdir -m 700 "$XDG_RUNTIME_DIR/inner"
    export XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR/inner"
    # niri is a client of the outer compositor; the others make outputs of their own.
    if [ "$name" = niri ]; then
        export WAYLAND_DISPLAY="$outer"
    else
        unset WAYLAND_DISPLAY
    fi
    unset LABWC_PID DISPLAY
    "${command[@]}" >"$COMPOSITOR_LOG" 2>&1 </dev/null &
    export COMPOSITOR_PID=$!
    socket=
    for _ in $(seq 60); do
        for found in "$XDG_RUNTIME_DIR"/wayland-*; do
            # niri has a second one since 26.12, without layer shell.
            [[ $found == *-restricted ]] && continue
            [ -S "$found" ] && socket=${found##*/}
        done
        [ -n "$socket" ] && break
        kill -0 "$COMPOSITOR_PID" 2>/dev/null || break
        sleep 0.25
    done
    if [ -z "$socket" ]; then
        echo "other-compositors: $name made no socket; it said:" >&2
        tail -20 "$COMPOSITOR_LOG" >&2
        exit 1
    fi
    export WAYLAND_DISPLAY="$socket"
    sleep 1
    if [ "$name" = sway ]; then
        SWAYSOCK=$(echo "$XDG_RUNTIME_DIR"/sway-ipc.*)
        export SWAYSOCK
    elif [ "$name" = niri ]; then
        NIRI_SOCKET=$(echo "$XDG_RUNTIME_DIR"/niri.*.sock)
        export NIRI_SOCKET
    fi
fi

RIG_OUTPUT=$(wlr-randr | awk 'NR == 1 { print $1 }')
export RIG_OUTPUT
# labwc's are set already, by the outer rig; niri's is a window.
case $name in sway | wayfire) wlr-randr --output "$RIG_OUTPUT" --on --custom-mode 1280x800 ;; esac
sleep 0.3
SPECBAR_LAYOUT=$(wlr-randr | awk '/current/ { print $1; exit }')
export SPECBAR_LAYOUT=${SPECBAR_LAYOUT:-1280x800}

if [ -x "$examples/vkeyboard" ] && [ -x "$examples/vpointer" ]; then
    "$examples/vkeyboard" sleep 600000 &
    "$examples/vpointer" move 640 400 sleep 600000 &
    sleep 0.5
fi

"$@"
