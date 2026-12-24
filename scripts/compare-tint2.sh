#!/bin/sh
# Make docs/images/tint2.png: tint2 and specbar with the same windows, launcher and icons, in the
# headless rig. Nothing from the home directory of whoever runs it is shown.
#
# Usage: LABWC_BIN=/path/to/labwc scripts/compare-tint2.sh   (screenshots.sh calls it)
#
# Needs tint2, xprop, python3 with python-xlib, and what screenshots.sh needs. tint2 takes 20 to
# 40 s to appear in the rig, so a run takes about a minute. The boxes are one per workspace.
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd)
NERD="UbuntuMono Nerd Font Mono"

# X11 windows as tint2 wants them. Commands on stdin: open NAME DESKTOP TITLE, desktop N, quit
windows_py() {
    cat <<'PY'
# X11 windows as tint2 wants them: xwin.py ICONDIR. Commands on stdin: open NAME DESKTOP TITLE, desktop N, quit
import sys, struct, subprocess, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = d.intern_atom
root.change_property(A('_NET_NUMBER_OF_DESKTOPS'), Xatom.CARDINAL, 32, [4])
root.change_property(A('_NET_CURRENT_DESKTOP'), Xatom.CARDINAL, 32, [0])
d.sync()
icons = sys.argv[1]; x = 0; wins = []
for line in sys.stdin:
    p = line.split(None, 3)
    if not p: continue
    if p[0] == 'open':
        name, desk, title = p[1], int(p[2]), p[3].strip()
        raw = subprocess.run(['magick', f'{icons}/{name}.png', '-depth', '8', 'RGBA:-'], capture_output=True).stdout
        data = [48, 48] + [(a << 24) | (r << 16) | (g << 8) | b for r, g, b, a in struct.iter_unpack('4B', raw)]
        w = root.create_window(200 + x, 120 + x, 430, 270, 0, d.screen().root_depth, background_pixel=0x555577 + x * 997)
        x += 40
        w.set_wm_name(title); w.set_wm_class(name, name)
        w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, title.encode())
        w.change_property(A('_NET_WM_ICON'), Xatom.CARDINAL, 32, data)
        w.change_property(A('_NET_WM_DESKTOP'), Xatom.CARDINAL, 32, [desk])
        w.map(); wins.append(w)
    elif p[0] == 'desktop':
        root.change_property(A('_NET_CURRENT_DESKTOP'), Xatom.CARDINAL, 32, [int(p[1])])
    elif p[0] == 'quit':
        break
    d.sync()
PY
}

inside() {
    xprop -root >/dev/null
    sleep 2 # Xwayland and its window manager
    mkfifo "$HOME/cmd"
    python3 "$HOME/windows.py" "$HOME/icons" <"$HOME/cmd" &
    windows=$!
    exec 3>"$HOME/cmd"
    # shellcheck disable=SC2064
    trap 'kill $windows ${tint2:-} ${bar:-} 2>/dev/null || true' EXIT
    sleep 1

    window() {
        echo "open $1 $2 $3" >&3
        sleep 0.6
    }
    desktop() {
        wlrctl keyboard type "$1" modifiers SUPER
        echo "desktop $(($1 - 1))" >&3
        sleep 0.4
    }
    window Terminal 0 Terminal
    window Files 0 "Files - Downloads"
    window Notes 0 Notes
    desktop 2
    window Editor 1 Editor
    window Terminal 1 "server log"
    desktop 3
    window Web 2 Weather
    desktop 1
    wlrctl toplevel minimize app_id:Files
    sleep 0.4
    wlrctl toplevel focus app_id:Notes
    sleep 0.6

    # The pointer on the active task, reached in two moves: tint2 needs a motion. Not on a
    # launcher icon: under Xwayland tint2 then lists its own tooltip as a window.
    shot() {
        "$repo/target/debug/examples/vpointer" move 21 200 sleep 300 move 22 150 sleep 200 \
            move 21 140 sleep 2500 &
        pointer=$!
        sleep 2
        grim "$HOME/$1.png"
        wait "$pointer"
        "$repo/target/debug/examples/vpointer" move 700 650
        sleep 1
    }
    tint2 -c "$HOME/tint2rc" >"$HOME/tint2.log" 2>&1 &
    tint2=$!
    sleep 45
    shot tint2
    kill "$tint2"
    wait "$tint2" 2>/dev/null || true
    "$repo/target/debug/specbar" 2>"$HOME/specbar.log" &
    bar=$!
    sleep 2
    shot specbar
    cat "$HOME/specbar.log" >&2
    echo quit >&3
}

prepare() {
    apps="$HOME/.local/share/applications"
    mkdir -p "$apps" "$HOME/icons" "$HOME/labwc" "$HOME/.config/specbar" "$HOME/.local/share/fonts"
    cp "$(env HOME="$1" fc-match -f '%{file}' "$NERD")" "$HOME/.local/share/fonts/"
    windows_py >"$HOME/windows.py"
    icon() {
        printf '<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">%s</svg>\n' "$2" \
            >"$HOME/icons/$1.svg"
        magick -background none "$HOME/icons/$1.svg" -depth 8 "PNG32:$HOME/icons/$1.png"
    }
    icon Terminal '<rect x="3" y="6" width="42" height="36" rx="5" fill="#23272e" stroke="#c8ccd4" stroke-width="2"/><path d="M11 16l9 8-9 8" fill="none" stroke="#7ee787" stroke-width="4"/>'
    icon Web '<circle cx="24" cy="24" r="21" fill="#2f81f7"/><path d="M4 24h40M8 13h32M8 35h32" stroke="#fff" stroke-width="3"/>'
    icon Files '<path d="M4 10h15l5 5h20v25H4z" fill="#c98a1b"/><path d="M4 19h40v21H4z" fill="#f2b43c"/>'
    icon Editor '<path d="M9 3h22l9 9v33H9z" fill="#f4f4f2"/><path d="M15 16h13M15 23h19M15 30h19" stroke="#59636e" stroke-width="3"/>'
    icon Notes '<path d="M6 6h36v27l-9 9H6z" fill="#ffe066"/><path d="M13 16h22M13 23h22" stroke="#7a6a1d" stroke-width="3"/>'
    for name in Terminal Web Files Editor Notes; do
        printf '[Desktop Entry]\nType=Application\nName=%s\nGenericName=%s program\nIcon=%s\nExec=true\n' \
            "$name" "$name" "$HOME/icons/$name.png" >"$apps/$name.desktop"
    done

    # The settings of the tint2 setup that specbar imitates, as far as they concern LTSC.
    {
        # rounded border_width fill border hover-fill hover-border pressed-fill pressed-border
        background() {
            printf 'rounded = 0\nborder_width = 1\nborder_sides = TBLR\n'
            printf 'background_color = %s %s\nborder_color = %s %s\n' "$1" "$2" "$3" "$2"
            printf 'background_color_hover = %s %s\nborder_color_hover = %s %s\n' "$4" "$5" "$6" "$5"
            printf 'background_color_pressed = %s %s\nborder_color_pressed = %s %s\n' "$7" "$8" "$9" "$8"
        }
        background '#181818' 85 '#303030' '#181818' 85 '#303030' '#303030' 85 '#606060'
        background '#404040' 85 '#808080' '#404040' 85 '#808080' '#404040' 85 '#808080'
        background '#cfcfcf' 50 '#e7e7e7' '#cfcfcf' 50 '#e7e7e7' '#cfcfcf' 50 '#e7e7e7'
        background '#cfcfcf' 80 '#e7e7e7' '#cfcfcf' 90 '#e7e7e7' '#cfcfcf' 50 '#e7e7e7'
        background '#cfcfcf' 0 '#e7e7e7' '#cfcfcf' 30 '#e7e7e7' '#cfcfcf' 70 '#e7e7e7'
        background '#181818' 85 '#303030' '#181818' 85 '#303030' '#181818' 85 '#303030'
        cat <<TINT2
panel_items = LTSC
panel_size = 100% 42
panel_padding = 0 0 2
panel_background_id = 0
panel_position = center left vertical
panel_layer = top
strut_policy = follow_size
mouse_effects = 1
mouse_hover_icon_asb = 100 0 10
mouse_pressed_icon_asb = 100 0 25
taskbar_mode = multi_desktop
panel_margin = 0 0
panel_dock = 0
panel_monitor = primary
panel_shrink = 0
autohide = 0
wm_menu = 1
panel_window_name = tint2
taskbar_hide_if_empty = 0
taskbar_name = 0
taskbar_hide_inactive_tasks = 0
taskbar_hide_different_monitor = 0
taskbar_hide_different_desktop = 0
taskbar_distribute_size = 0
taskbar_sort_order = application
task_centered = 0
task_thumbnail = 0
taskbar_padding = 0 0 1
taskbar_background_id = 1
taskbar_active_background_id = 2
taskbar_always_show_all_desktop_tasks = 1
task_align = left
task_text = 0
task_icon = 1
task_maximum_size = 34 34
task_padding = 4 0 2
task_tooltip = 1
task_icon_asb = 90 0 0
task_active_icon_asb = 100 0 0
task_iconified_icon_asb = 35 0 0
task_background_id = 5
task_active_background_id = 3
task_iconified_background_id = 5
systray_padding = 5 5 1
systray_background_id = 1
launcher_padding = 5 5 1
launcher_background_id = 1
launcher_icon_background_id = 5
launcher_icon_size = 24
launcher_tooltip = 1
launcher_item_app = $apps/Web.desktop
launcher_item_app = $apps/Files.desktop
launcher_item_app = $apps/Terminal.desktop
time1_format = %d %b
time2_format = %H:%M
time1_font = $NERD 8
time2_font = $NERD 10
clock_font_color = #e7e7e7 80
clock_padding = 1 1
clock_background_id = 1
tooltip_padding = 3 3
tooltip_background_id = 6
tooltip_font_color = #e7e7e7 80
tooltip_font = Liberation Sans 10
TINT2
    } >"$HOME/tint2rc"

    cat >"$HOME/.config/specbar/config.toml" <<CONFIG
[panel]
items = ["launcher", "taskbar", "tray", "clock"]
[launcher]
apps = ["$apps/Web.desktop", "$apps/Files.desktop", "$apps/Terminal.desktop"]
[clock]
lines = [
    { format = "%d %b", font = "$NERD 8" },
    { format = "%H:%M", font = "$NERD 10" },
]
[tooltip]
font = "Liberation Sans 10"
CONFIG

    {
        echo '<?xml version="1.0"?><labwc_config>'
        echo '<theme><font><name>Liberation Sans</name><size>10</size></font></theme>'
        echo '<desktops><names><name>1</name><name>2</name><name>3</name><name>4</name></names>'
        echo '<popupTime>0</popupTime></desktops><keyboard>'
        for n in 1 2 3 4; do
            printf '<keybind key="W-%s"><action name="GoToDesktop" to="%s"/></keybind>\n' "$n" "$n"
        done
        echo '</keyboard></labwc_config>'
    } >"$HOME/labwc/rc.xml"
}

if [ "${1:-}" = --inside ]; then
    inside
    exit
fi

: "${LABWC_BIN:?set it to a labwc with the IPC, see the header of this script}"
for tool in "$LABWC_BIN" tint2 xprop python3 wlrctl grim magick; do
    command -v "$tool" >/dev/null || {
        echo "compare-tint2: $tool not found" >&2
        exit 1
    }
done
python3 -c 'import Xlib' || exit 1
LABWC_BIN=$(command -v "$LABWC_BIN")
case $LABWC_BIN in
/*) ;;
*) LABWC_BIN=$PWD/$LABWC_BIN ;;
esac
(cd "$repo" && cargo build --bins --examples)

work=$(mktemp -d "${TMPDIR:-/tmp}/specbar-tint2.XXXXXX")
trap 'rm -rf "$work"' EXIT
user_home=$HOME
HOME=$work
prepare "$user_home"

env -i PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" LANG=C.UTF-8 LC_ALL=C.UTF-8 TZ=UTC \
    HOME="$work" XDG_CONFIG_HOME="$work/.config" XDG_CACHE_HOME="$work/.cache" \
    XDG_DATA_HOME="$work/.local/share" XDG_DATA_DIRS="$work/.local/share:/usr/share" \
    LABWC_BIN="$LABWC_BIN" LABWC_CONFIG="$work/labwc" TIMEOUT=110 RIG_CONFIG_HOME="$work/.config" \
    "$repo/scripts/headless-labwc.sh" "$repo/scripts/compare-tint2.sh" --inside

# tint2 on the left, specbar on the right, enlarged without smoothing.
magick \( "$work/tint2.png" -crop 120x420+0+0 +repage \) \( -size 8x420 xc:'#c04040' \) \
    \( "$work/specbar.png" -crop 120x420+0+0 +repage \) +append -filter point -resize 200% -strip \
    -define png:exclude-chunks=date,time -define png:compression-level=9 \
    "$repo/docs/images/tint2.png"
ls -l "$repo/docs/images/tint2.png"
