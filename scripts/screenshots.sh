#!/bin/sh
# Make the images in docs/images/ in the headless rig: the same windows, icons, background and
# configuration every time, and nothing from the home directory of whoever runs it.
#
# Usage: LABWC_BIN=/path/to/labwc scripts/screenshots.sh
#
# LABWC_BIN must be a labwc with the IPC that the workspace boxes need (the fork, see README.md),
# with keyboard layouts in it for the picture of those.
# Also needed: cargo, wlr-randr, wlrctl, grim, swaybg, ImageMagick (magick), python3, and the fonts
# Ubuntu Mono and Liberation Sans installed system-wide, "UbuntuMono Nerd Font Mono" for the
# battery, the volume and the buttons (also if installed for this user only), jq, and dbus-daemon:
# the battery is a made-up one on a system bus of the script's own, and the volume that of a
# made-up sound server. The clock shows the current time in UTC, so images with the clock in them
# differ from run to run.
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd)

NERD="UbuntuMono Nerd Font Mono"

# The output, in pixels; at scale 2 the layout is half of it.
WIDTH=1600
HEIGHT=1600

press() {
    wlrctl keyboard type "$1" modifiers SUPER
    sleep 0.4
}

window() {
    echo "open org.example.$1 $2" >&3
    sleep 0.6
}

# shot NAME [WxH+X+Y in logical pixels]
shot() {
    grim "$SHOTS/full.png"
    if [ $# -gt 1 ]; then
        size=${2%%+*}
        at=${2#*+}
        crop="$((${size%x*} * 2))x$((${size#*x} * 2))+$((${at%+*} * 2))+$((${at#*+} * 2))"
    else
        crop="${WIDTH}x${HEIGHT}+0+0"
    fi
    magick "$SHOTS/full.png" -crop "$crop" +repage -strip \
        -define png:exclude-chunks=date,time -define png:compression-level=9 "$SHOTS/$1.png"
    rm "$SHOTS/full.png"
}

# hover_shot NAME X Y CROP: with the pointer resting at X Y
hover_shot() {
    "$repo/target/debug/examples/vpointer" move "$2" "$3" sleep 2500 &
    pointer=$!
    sleep 1.5
    shot "$1" "$4"
    wait "$pointer"
}

# menu_shot NAME X Y ROW_X ROW_Y CROP: the menu of the icon at X Y, resting on an entry
menu_shot() {
    "$repo/target/debug/examples/vpointer" move "$2" "$3" sleep 100 right-down sleep 100 right-up \
        sleep 800 move "$4" "$5" sleep 2500 &
    pointer=$!
    sleep 2.5
    shot "$1" "$6"
    wait "$pointer"
    # A click beside it closes the menu.
    "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
    sleep 0.3
}

# Selects the next keyboard layout as another program would, over the IPC.
next_layout() {
    python3 -I -c '
import os, socket, struct
to = socket.socket(socket.AF_UNIX)
to.connect(os.environ["LABWC_IPC_SOCK"])
command = b"input type:keyboard xkb_switch_layout next"
to.sendall(b"labwc-ipc" + struct.pack("=II", len(command), 0) + command)
to.recv(4096)
'
}

# The keyboard layout, in a labwc of its own that runs as a window of the rig's: a headless
# compositor has no keyboard, and a nested one gets that of the outer seat.
nested_shot() {
    "$repo/target/debug/examples/vkeyboard" sleep 600000 &
    keyboard=$!
    started="$started $keyboard"
    sleep 0.5
    mkdir "$HOME/nested"
    echo 'XKB_DEFAULT_LAYOUT=de,us' >"$HOME/nested/environment"
    cat >"$HOME/.config/specbar/config.toml" <<CONFIG
[panel]
items = ["keyboard-layout", "clock"]

[keyboard_layout]
font = "Ubuntu Mono 11"

[osd]
show = ["keyboard-layout"]
timeout = 20000

[tooltip]
font = "Liberation Sans 10"

[clock]
lines = [{ format = "%H:%M", font = "Ubuntu Mono 10" }]
CONFIG
    WLR_BACKENDS=wayland LABWC_UPDATE_ACTIVATION_ENV=0 \
        "$LABWC_BIN" -C "$HOME/nested" -S "'$repo/scripts/screenshots.sh' --nested" \
        2>"$SHOTS/nested.log" &
    nested=$!
    started="$started $nested"
    # It ends when its command has.
    wait "$nested" || true
    kill "$keyboard"
    [ -f "$SHOTS/keyboard-layout.png" ] || {
        cat "$SHOTS/nested.log" >&2
        echo "screenshots: no picture of the keyboard layout" >&2
        exit 1
    }
}

# What the nested compositor runs.
nested() {
    wlr-randr --output WL-1 --on --custom-mode "1280x720" --scale 2
    export SPECBAR_LAYOUT=640x360
    swaybg -m fill -i "$SHOTS/background.png" &
    background=$!
    "$repo/target/debug/specbar" 2>>"$SHOTS/specbar.log" &
    bar=$!
    # shellcheck disable=SC2064
    trap "kill $bar $background 2>/dev/null || true" EXIT
    sleep 1.5
    hover_shot keyboard-layout 21 12 150x56+0+0
    # There and back, for the first layout's names.
    next_layout
    sleep 0.3
    next_layout
    sleep 0.6
    shot osd-layout 320x84+181+236
}

# The weather of a made-up day, by a made-up curl: nothing is asked of the service.
weather_shot() {
    mkdir "$SHOTS/bin"
    cat >"$SHOTS/weather.json" <<'ANSWER'
{"utc_offset_seconds":3600,
 "current":{"temperature_2m":21.4,"apparent_temperature":20.6,"relative_humidity_2m":58,
  "wind_speed_10m":13.7,"weather_code":2,"is_day":1},
 "hourly":{"time":["2027-06-18T15:00","2027-06-18T16:00","2027-06-18T17:00","2027-06-18T18:00",
   "2027-06-18T19:00","2027-06-18T20:00"],"precipitation_probability":[10,15,40,80,85,60],
  "temperature_2m":[21.4,22.1,21.0,18.6,17.2,16.8],"weather_code":[2,2,3,61,63,80],
  "is_day":[1,1,1,1,1,1]},
 "daily":{"time":["2027-06-18","2027-06-19","2027-06-20","2027-06-21","2027-06-22"],
  "weather_code":[2,61,3,0,95],"temperature_2m_max":[23.1,18.4,19.9,24.6,27.0],
  "temperature_2m_min":[13.2,12.8,11.5,12.9,15.2],
  "precipitation_probability_max":[20,85,30,5,70],
  "sunrise":["2027-06-18T04:43","2027-06-19T04:43","2027-06-20T04:43","2027-06-21T04:43","2027-06-22T04:43"],
  "sunset":["2027-06-18T21:20","2027-06-19T21:20","2027-06-20T21:21","2027-06-21T21:21","2027-06-22T21:21"]}}
ANSWER
    printf '#!/bin/sh\ncat "%s"\nprintf 200 >&2\n' "$SHOTS/weather.json" >"$SHOTS/bin/curl"
    chmod +x "$SHOTS/bin/curl"
    {
        sed 's/"volume", "clock"/"script:weather", "clock"/' "$SHOTS/plain.toml"
        cat <<WEATHER

[script.weather]
exec = "PATH='$SHOTS/bin':\$PATH WEATHER_NOW=1813327200 '$repo/examples/scripts/weather.sh' 51.48 0.00"
interval = 60
glyph_font = "$NERD 20"
WEATHER
    } >"$config"
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 21 749 sleep 2500 &
    pointer=$!
    sleep 1.5
    shot weather 330x240+0+560
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 600 600
    # The panel of a click on it.
    "$repo/target/debug/examples/vpointer" move 21 749 sleep 100 down sleep 100 up sleep 2500 &
    pointer=$!
    sleep 1.5
    shot forecast 360x360+0+440
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
    sleep 0.3
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# The media item and the example scripts on a bar along the top: a made-up player on the rig's own
# session bus, and made-up gdbus, dunstctl, df and apt-get, so that nothing of this machine is read.
media_shot() {
    stubs="$SHOTS/stubs"
    mkdir "$stubs"
    stub() {
        printf '#!/bin/sh\n%s\n' "$2" >"$stubs/$1"
        chmod +x "$stubs/$1"
    }
    stub gdbus '[ "$1" = monitor ] || exit 0
echo "The name org.freedesktop.Notifications is owned by :1.0"
exec sleep 600'
    stub dunstctl 'case $1 in is-paused) echo false ;; count) echo 2 ;; esac'
    stub df 'echo "Filesystem 1024-blocks Used Available Capacity Mounted on"
echo "/dev/made-up 102400000 94208000 8192000 92% /"'
    stub apt-get 'echo "Inst editor [1.0] (1.1 Example:stable [all])"
echo "Inst viewer [2.3] (2.4 Example:stable-security [all])"
echo "Inst shell [5.1] (5.2 Example:stable [all])"'
    mkfifo "$SHOTS/player"
    "$repo/target/debug/examples/fake_player" demo "identity Demo Player" "status Playing" \
        "title Paper Lanterns" "artist The Quiet Harbours" "album Low Tide" \
        <"$SHOTS/player" >/dev/null &
    player=$!
    started="$started $player"
    exec 6>"$SHOTS/player"
    {
        sed -e 's/"launcher", "taskbar", "button:screenshot", "tray", "battery", "volume", /"media", "script:notifications", "script:disk", "script:updates", /' \
            -e 's/^\[panel\]$/[panel]\nposition = "top"/' "$SHOTS/plain.toml"
        for name in notifications disk updates; do
            printf '\n[script.%s]\nexec = "PATH=%s:$PATH %s/examples/scripts/%s.sh"\n' \
                "$name" "'$stubs'" "'$repo'" "$name"
            printf 'glyph_font = "%s 15"\n' "$NERD"
            [ "$name" = notifications ] || printf 'interval = 3600\n'
        done
    } >"$config"
    sleep 2
    "$repo/target/debug/examples/vpointer" move 100 15 sleep 2500 &
    pointer=$!
    sleep 1.5
    shot media 520x122+0+0
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 600 600
    echo quit >&6
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# The window of the mistakes. The bar is started beside its file and told of it by its name, so
# that the picture has no directory of whoever makes it.
mistakes_shot() {
    mkdir "$SHOTS/mistakes"
    cp "$SHOTS/plain.toml" "$SHOTS/mistakes/config.toml"
    (cd "$SHOTS/mistakes" && exec "$repo/target/debug/specbar" -c config.toml 2>/dev/null) &
    mistaken=$!
    started="$started $mistaken"
    sleep 1.5
    cat >"$SHOTS/mistakes/config.toml" <<'WRONG'
[panel]
positon = "top"
items = ["launcher", "taskbar", "trey", "clock"]

[clock]
command = 5
WRONG
    sleep 1
    "$repo/target/debug/examples/vpointer" move 7 7 sleep 100 down sleep 100 up sleep 300 \
        move 700 500 &
    pointer=$!
    # Fonts are slow to read in a debug build.
    sleep 4
    shot mistakes 690x240+0+0
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 400 down sleep 100 up
    kill "$mistaken"
    wait "$mistaken" || true
}

# Several items in one box: the end of the bar, with the volume under the pointer.
group_shot() {
    {
        sed 's/"button:screenshot", "tray", "battery", "volume", "clock"/"group:status"/' \
            "$SHOTS/plain.toml"
        printf '\n[group.status]\nitems = ["button:screenshot", "tray", "battery", "volume", "clock"]\n'
    } >"$config"
    # The tray items registered with the last bar, which stays.
    sleep 1.5
    hover_shot group 21 746 250x230+0+570
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# The round corners of the guide: its backgrounds, on a bar along the top with the calendar open.
rounded_shot() {
    {
        sed 's/^\[panel\]$/[panel]\nposition = "top"\nbackground = "bar"/' "$SHOTS/plain.toml"
        cat <<'ROUND'

[background.bar] # behind the whole bar, under a name of our own
fill = "surface"
border = "border"
radius = 12

[background.box]
fill = "surface"
border = "border"
radius = 8
pressed = { fill = "pressed", border = "pressed-border" }

[background.active] # the current workspace, and the calendar's headings
fill = "selected"
border = "selected-border"
radius = 6

[background.task-active] # the focused window, and today
fill = "active"
border = "active-border"
radius = 6

[background.item]
fill = "highlight 0"
border = "highlight-border 0"
radius = 6
hover = { fill = "highlight 30", border = "highlight-border 30" }
pressed = { fill = "highlight 70", border = "highlight-border 70" }

[background.tooltip] # tooltips, menus, the calendar, panels and the on-screen display
fill = "surface"
border = "border"
radius = 10
ROUND
    } >"$config"
    # On a workspace without windows, and the one that is on all of them out of the way, so that
    # nothing shows through the calendar.
    press 4
    wlrctl toplevel minimize app_id:org.example.Notes
    sleep 2
    "$repo/target/debug/examples/vpointer" move 765 20 sleep 100 down sleep 100 up sleep 300 \
        move 640 130 sleep 700 move 641 130 sleep 1300 &
    pointer=$!
    sleep 1.8
    shot rounded 800x320+0+0
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 300 600 down sleep 100 up
    sleep 0.3
    wlrctl toplevel focus app_id:org.example.Notes
    press 1
    wlrctl toplevel focus app_id:org.example.Web title:"Wayland protocols explorer - layer shell, version 4 - Web Browser"
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# The same bar 30, 42 and 52 thick, side by side: fonts given without a size, so that everything
# follows.
sizes_shot() {
    for size in 30 42 52; do
        sed -e 's/\(font = "[^"]*\) [0-9]*"/\1"/g' -e "s/^\[panel\]$/[panel]\nsize = $size/" \
            "$SHOTS/plain.toml" >"$config"
        sleep 1.5
        shot "bar$size" "${size}x800+0+0"
    done
    magick "$SHOTS/bar30.png" \( "$SHOTS/bar42.png" -splice 24x0 \) \
        \( "$SHOTS/bar52.png" -splice 24x0 \) -background none +append -strip \
        -define png:exclude-chunks=date,time -define png:compression-level=9 "$SHOTS/sizes.png"
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# The battery that specbar draws, for two made-up batteries: discharging with the tooltip, then
# charging and plugged in.
drawn_battery_shot() {
    sed 's/^\[battery\]$/[battery]\nicons = []/' "$SHOTS/plain.toml" >"$config"
    printf 'set BAT1 percentage=34 state=5\n' >&4
    sleep 1.5
    hover_shot drawn-discharging 21 718 220x76+0+680
    for state in 1:charging 5:plugged; do
        printf 'ac on\nset BAT0 percentage=72 state=%s\n' "${state%:*}" >&4
        sleep 1
        shot "drawn-${state#*:}" 42x76+0+680
    done
    magick "$SHOTS/drawn-discharging.png" \( "$SHOTS/drawn-charging.png" -splice 24x0 \) \
        \( "$SHOTS/drawn-plugged.png" -splice 24x0 \) -background none +append -strip \
        -define png:exclude-chunks=date,time -define png:compression-level=9 \
        "$SHOTS/battery-drawn.png"
    # The same on its side, without the second battery.
    sed -i 's/^icons = \[\]$/icons = []\norientation = "horizontal"/' "$config"
    printf 'remove BAT1\nset BAT0 percentage=34 state=2\nac off\n' >&4
    sleep 1.5
    shot lying-discharging 42x20+0+711
    for state in 1:charging 5:plugged; do
        printf 'ac on\nset BAT0 percentage=72 state=%s\n' "${state%:*}" >&4
        sleep 1
        shot "lying-${state#*:}" 42x20+0+711
    done
    magick "$SHOTS/lying-discharging.png" \( "$SHOTS/lying-charging.png" -splice 24x0 \) \
        \( "$SHOTS/lying-plugged.png" -splice 24x0 \) -background none +append -strip \
        -define png:exclude-chunks=date,time -define png:compression-level=9 \
        "$SHOTS/battery-horizontal.png"
    printf 'set BAT0 percentage=72 state=2\nac off\n' >&4
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5
}

# A bar with three tray items, which register once: a new bar needs new ones.
start_bar() {
    # A made-up backlight, never the machine's.
    SPECBAR_BACKLIGHT_DIR="$SHOTS/backlight" "$repo/target/debug/specbar" 2>>"$SHOTS/specbar.log" &
    bar=$!
    started="$started $bar"
    sleep 0.5
    tray_items=""
    for spec in "Network:network:Home network\\nSignal 86 %" "Sync:cloud:Up to date" "Vault:lock:Locked"; do
        name=${spec%%:*}
        rest=${spec#*:}
        menu=""
        [ "$name" != Sync ] || menu="menu=demo"
        "$repo/target/debug/examples/tray_item" "$name" theme_path="$HOME/icons" $menu \
            icon="tray-${rest%%:*}" tooltip="${rest#*:}" </dev/null >/dev/null &
        tray_items="$tray_items $!"
        started="$started $!"
    done
}

inside() {
    [ -n "${LABWC_IPC_SOCK:-}" ] || {
        echo "screenshots: this labwc has no IPC; set LABWC_BIN to the fork's build" >&2
        exit 1
    }
    wlr-randr --output HEADLESS-1 --on --custom-mode "${WIDTH}x${HEIGHT}" --scale 2
    export SPECBAR_LAYOUT="$((WIDTH / 2))x$((HEIGHT / 2))"

    magick -size "${WIDTH}x${HEIGHT}" gradient:'#35577d-#141e30' -depth 8 -strip "$SHOTS/background.png"
    swaybg -m fill -i "$SHOTS/background.png" &
    background=$!

    # A system bus of our own with a made-up UPower, for the battery.
    cat >"$SHOTS/bus.conf" <<BUS
<busconfig><type>system</type><listen>unix:path=$SHOTS/bus.sock</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*"/><allow eavesdrop="true"/><allow own="*"/>
</policy></busconfig>
BUS
    dbus-daemon --config-file="$SHOTS/bus.conf" --nofork &
    bus=$!
    # They would outlive the session if the script failed.
    started="$bus"
    # shellcheck disable=SC2064
    trap 'kill $started 2>/dev/null || true' EXIT
    sleep 0.3
    export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$SHOTS/bus.sock"
    mkfifo "$SHOTS/upower"
    "$repo/target/debug/examples/fake_upower" <"$SHOTS/upower" &
    upower=$!
    started="$started $upower"
    exec 4>"$SHOTS/upower"
    printf 'set BAT0 percentage=72 state=2 empty=11400\nac off\n' >&4
    # A made-up sound server, for the volume.
    export PULSE_SERVER="unix:$SHOTS/pulse.sock"
    mkfifo "$SHOTS/pulse"
    "$repo/target/debug/examples/fake_pulse" "$SHOTS/pulse.sock" <"$SHOTS/pulse" &
    pulse=$!
    started="$started $pulse"
    exec 5>"$SHOTS/pulse"
    printf 'sink speakers vol=45 desc=Built-in Audio Analogue Stereo\ndefault speakers\n' >&5
    printf 'sink headset vol=60 desc=USB Headset\n' >&5
    printf 'source mic vol=80 desc=Built-in Audio Analogue Stereo\n' >&5
    printf 'source webcam vol=60 desc=Webcam Microphone\ninput mic\n' >&5
    sleep 0.3
    start_bar
    started="$started $background"
    mkfifo "$SHOTS/commands"
    TOPLEVELS_SIZE=430x270 TOPLEVELS_LOOK=page TOPLEVELS_SECONDS=300 \
        "$repo/target/debug/examples/toplevels" <"$SHOTS/commands" >"$SHOTS/windows.log" &
    windows=$!
    started="$started $windows"
    exec 3>"$SHOTS/commands"
    sleep 1

    # Workspace 1. The keys W-F1 to W-F3 put the focused window in its place.
    window Terminal "Terminal - cargo test"
    press a
    window Files "Files - Downloads"
    window Notes "Shopping list"
    press b
    press s # on all workspaces
    window Web "Wayland protocols explorer - layer shell, version 4 - Web Browser"
    press c

    press 2
    window Editor "main.rs - Text Editor"
    window Terminal "Terminal - server log"
    press 3
    window Web "Weather - Web Browser"
    press 1

    wlrctl toplevel minimize app_id:org.example.Files
    sleep 0.4
    wlrctl toplevel focus app_id:org.example.Web title:"Wayland protocols explorer - layer shell, version 4 - Web Browser"
    sleep 1

    "$repo/target/debug/examples/vpointer" move 600 600
    sleep 0.5
    shot desktop
    # The boxes of the first two workspaces, below the launcher.
    shot workspaces 42x238+0+111
    # The second launcher icon.
    hover_shot launcher 21 68 190x111+0+0
    # The fourth task of the first box: the focused window.
    hover_shot tooltip 21 213 480x70+0+178
    # The battery, with its tooltip.
    hover_shot battery 21 718 230x56+0+696
    # The volume, with the device and the percentage.
    hover_shot volume 21 749 270x60+0+720
    # Its panel, after a click. A click elsewhere closes it.
    "$repo/target/debug/examples/vpointer" move 21 749 sleep 100 down sleep 100 up sleep 2500 &
    pointer=$!
    sleep 1.5
    shot volume-panel 360x320+0+480
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
    sleep 0.3
    # A button in a box of its own.
    hover_shot buttons 21 598 160x52+0+573
    # The first tray icon, with its tooltip.
    hover_shot tray 21 636 200x96+0+610
    # The calendar beside the clock, the pointer on a day. A click elsewhere closes it.
    "$repo/target/debug/examples/vpointer" move 21 780 sleep 100 down sleep 100 up sleep 300 \
        move 160 700 sleep 700 move 161 700 sleep 1300 &
    pointer=$!
    sleep 1.5
    shot calendar 340x260+0+540
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
    sleep 0.3
    # Three months by a middle click and the year by a right one, on an output wide enough for
    # four months side by side.
    wlr-randr --output HEADLESS-1 --on --custom-mode 2400x1600 --scale 2
    export SPECBAR_LAYOUT=1200x800
    sleep 1.5
    for view in "three middle 860x232+0+568" "year right 1130x578+0+222"; do
        # shellcheck disable=SC2086
        set -- $view
        "$repo/target/debug/examples/vpointer" move 21 780 sleep 100 "$2-down" sleep 100 "$2-up" \
            sleep 2500 &
        pointer=$!
        sleep 1.8
        shot "calendar-$1" "$3"
        wait "$pointer"
        "$repo/target/debug/examples/vpointer" move 1100 100 down sleep 100 up
        sleep 0.3
    done
    wlr-randr --output HEADLESS-1 --on --custom-mode "${WIDTH}x${HEIGHT}" --scale 2
    export SPECBAR_LAYOUT="$((WIDTH / 2))x$((HEIGHT / 2))"
    sleep 1.5
    # The menu of the second, with its submenu.
    menu_shot menu 21 660 100 730 360x240+0+560

    # One picture for each built-in theme, changed by saving the file, with the calendar open.
    config="$HOME/.config/specbar/config.toml"
    cp "$config" "$SHOTS/plain.toml"
    for theme in default latte frappe macchiato mocha; do
        name=$theme
        [ "$theme" = default ] || name="catppuccin-$theme"
        { printf 'theme = "%s"\n' "$name" && cat "$SHOTS/plain.toml"; } >"$config"
        sleep 1.5
        "$repo/target/debug/examples/vpointer" move 21 780 sleep 100 down sleep 100 up sleep 300 \
            move 160 700 sleep 700 move 161 700 sleep 1300 &
        pointer=$!
        sleep 1.5
        shot "theme-$theme" 340x530+0+270
        wait "$pointer"
        "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
        sleep 0.3
    done
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5

    # Three scripts above the clock. They print fixed numbers, as the examples would.
    {
        sed 's/"volume", "clock"/"script:cpu", "script:memory", "script:temp", "clock"/' \
            "$SHOTS/plain.toml"
        cat <<'SCRIPTS'

[script.cpu]
exec = """echo '{"text":"12%","tooltip":"Processor load 12 %"}'; sleep 600"""
glyph = "\uF0E4"
glyph_font = "UbuntuMono Nerd Font Mono 20"

[script.memory]
exec = """echo '{"text":"83%","class":"warning"}'"""
interval = 600
glyph = "\U000F035B"
glyph_font = "UbuntuMono Nerd Font Mono 20"

[script.temp]
exec = """echo '{"text":"51\u00b0C"}'"""
interval = 600
glyph = "\uF2C9"
glyph_font = "UbuntuMono Nerd Font Mono 18"
SCRIPTS
    } >"$config"
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 21 650 sleep 2500 &
    pointer=$!
    sleep 1.5
    shot scripts 220x149+0+621
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 600 600
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5

    # Before the media picture, whose bar has no tray: its items would not come back.
    sizes_shot
    rounded_shot
    group_shot
    drawn_battery_shot
    weather_shot
    media_shot

    # The brightness and keep-awake, switched on, above the clock.
    mkdir -p "$SHOTS/backlight/made_up"
    echo 1000 >"$SHOTS/backlight/made_up/max_brightness"
    echo 450 >"$SHOTS/backlight/made_up/actual_brightness"
    sed 's/"volume", "clock"/"brightness", "keep-awake", "clock"/' "$SHOTS/plain.toml" >"$config"
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 21 749 sleep 100 down sleep 100 up sleep 2500 &
    pointer=$!
    sleep 1.8
    shot power 220x118+0+682
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 600 600

    # The on-screen display, for a volume that something else changes.
    { cat "$SHOTS/plain.toml" && printf '\n[osd]\nshow = ["volume"]\ntimeout = 20000\n'; } >"$config"
    # The display shows nothing of a device's first two seconds.
    sleep 2.5
    printf 'sink speakers vol=60\n' >&5
    sleep 0.8
    shot osd 320x84+261+676
    # And for mains power, of the made-up battery.
    sed -i 's/^show = \["volume"\]$/show = ["power"]/' "$config"
    sleep 1.5
    printf 'set BAT0 state=1\nac on\n' >&4
    sleep 1
    shot osd-power 320x84+261+676
    printf 'set BAT0 state=2\nac off\n' >&4
    sleep 0.5
    cp "$SHOTS/plain.toml" "$config"
    sleep 1.5

    # The same bar at the bottom, with the calendar opening upwards from the clock.
    # shellcheck disable=SC2086
    kill "$bar" $tray_items
    wait "$bar" || true
    sed -i 's/^\[panel\]$/[panel]\nposition = "bottom"/' "$HOME/.config/specbar/config.toml"
    start_bar
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 765 779 sleep 100 down sleep 100 up sleep 300 \
        move 640 690 sleep 700 move 641 690 sleep 1300 &
    pointer=$!
    sleep 1.5
    shot horizontal 800x300+0+500
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 100 down sleep 100 up
    sleep 0.3

    # The workspace indicator on a bar of its own, the pointer on the second workspace.
    # shellcheck disable=SC2086
    kill "$bar" $tray_items
    wait "$bar" || true
    cat >"$HOME/.config/specbar/config.toml" <<CONFIG
[panel]
items = ["workspaces"]

[workspaces]
columns = 2
mark_occupied = true
font = "Ubuntu Mono 10"

[tooltip]
font = "Liberation Sans 10"
CONFIG
    start_bar
    sleep 1.5
    hover_shot indicator 29 14 160x56+0+0

    # The application menu, resting on a category. Its bar sees only made-up applications, and
    # the test windows go, as they would show through it.
    echo quit >&3
    # shellcheck disable=SC2086
    kill "$bar" $tray_items
    wait "$bar" "$windows" || true
    cat >"$HOME/.config/specbar/config.toml" <<CONFIG
[panel]
items = ["launcher", "clock"]

[launcher]
apps = ["button:start"]

[button.start]
glyph = "\\uEB94"
font = "$NERD 20"
menu = "apps"

# Commands that do nothing: the picture shows the entries.
[app_menu]
lock_command = "true"
logout_command = "true"
suspend_command = "true"
restart_command = "true"
shutdown_command = "true"

[menu]
font = "Liberation Sans 10"

[tooltip]
font = "Liberation Sans 10"

[clock]
lines = [{ format = "%H:%M", font = "Ubuntu Mono 10" }]
CONFIG
    XDG_DATA_HOME="$HOME/menu-data" XDG_DATA_DIRS="$HOME/menu-data" \
        "$repo/target/debug/specbar" 2>>"$SHOTS/specbar.log" &
    bar=$!
    started="$started $bar"
    tray_items=""
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 21 20 sleep 100 down sleep 100 up sleep 600 \
        move 100 47 sleep 6000 &
    pointer=$!
    # Icons are loaded a few at a time, slowly in a debug build.
    sleep 5.5
    shot app-menu 470x330+0+0
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 400 down sleep 100 up
    sleep 0.3

    # The same menu in another language, taken up by the running bar.
    sed -i '1s/^/language = "de"\n/' "$config"
    sleep 1.5
    "$repo/target/debug/examples/vpointer" move 21 20 sleep 100 down sleep 100 up sleep 600 \
        move 100 47 sleep 6000 &
    pointer=$!
    sleep 5.5
    shot translated 540x312+0+0
    wait "$pointer"
    "$repo/target/debug/examples/vpointer" move 500 400 down sleep 100 up
    sleep 0.3

    # The test windows and the bar go; the nested compositor covers the rest.
    kill "$bar"
    wait "$bar" || true
    mistakes_shot
    nested_shot

    if grep -q 'IPC' "$SHOTS/specbar.log"; then
        cat "$SHOTS/specbar.log" >&2
        echo "screenshots: the bar could not use the IPC" >&2
        exit 1
    fi
    cat "$SHOTS/specbar.log" >&2
    # shellcheck disable=SC2086
    kill "$background" $tray_items
    echo quit >&4
    echo quit >&5
    wait "$bar" "$background" "$upower" "$pulse" || true
}

# Everything the bar, the compositor and the test windows may read, in a directory of our own.
prepare() {
    home=$1
    mkdir -p "$home/.config/specbar" "$home/.local/share/applications" "$home/icons" \
        "$home/labwc" "$home/shots" "$home/.local/share/fonts"
    # The Nerd Font may be installed for one user only, so it is the one file taken along.
    cp "$(fc-match -f '%{file}' "$NERD")" "$home/.local/share/fonts/"

    # Simple icons of our own.
    icon() {
        printf '<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">%s</svg>\n' "$2" \
            >"$home/icons/$1.svg"
    }
    icon Terminal '<rect x="3" y="6" width="42" height="36" rx="5" fill="#23272e" stroke="#c8ccd4" stroke-width="2"/><path d="M11 16l9 8-9 8" fill="none" stroke="#7ee787" stroke-width="4"/><path d="M24 33h13" stroke="#e6e6e6" stroke-width="4"/>'
    icon Web '<circle cx="24" cy="24" r="21" fill="#2f81f7"/><g fill="none" stroke="#ffffff" stroke-width="2.5"><ellipse cx="24" cy="24" rx="9" ry="20"/><path d="M4 24h40M8 13h32M8 35h32"/></g>'
    icon Files '<path d="M4 10h15l5 5h20v25H4z" fill="#c98a1b"/><path d="M4 19h40v21H4z" fill="#f2b43c"/>'
    icon Editor '<path d="M9 3h22l9 9v33H9z" fill="#f4f4f2"/><path d="M15 16h13M15 23h19M15 30h19M15 37h11" stroke="#59636e" stroke-width="3"/><path d="M28 41l13-19 6 4-13 19-7 2z" fill="#d9534f"/>'
    icon Notes '<path d="M6 6h36v27l-9 9H6z" fill="#ffe066"/><path d="M42 33h-9v9z" fill="#d9b92e"/><path d="M13 16h22M13 23h22M13 30h14" stroke="#7a6a1d" stroke-width="3"/>'

    icon tray-network '<path d="M4 18a30 30 0 0 1 40 0l-20 24z" fill="#8fa7c8"/>'
    icon tray-cloud '<path d="M13 38a10 10 0 0 1 0-20a13 13 0 0 1 25-1a10.5 10.5 0 0 1-2 21z" fill="#58a6ff"/>'
    icon tray-lock '<rect x="10" y="21" width="28" height="21" rx="3" fill="#f2b43c"/><path d="M16 21v-5a8 8 0 0 1 16 0v5" fill="none" stroke="#f2b43c" stroke-width="5"/>'

    for entry in "Terminal:Terminal" "Web:Web Browser" "Files:Files" "Editor:Text Editor" \
        "Notes:Notes"; do
        id=${entry%%:*}
        printf '[Desktop Entry]\nType=Application\nName=%s\nIcon=%s\nExec=true\n' \
            "${entry#*:}" "$home/icons/$id.svg" \
            >"$home/.local/share/applications/org.example.$id.desktop"
    done

    # Applications of its own for the application menu, and the icons of its categories.
    mkdir -p "$home/menu-data/applications" "$home/menu-data/icons"
    ln -s /usr/share/icons/Adwaita "$home/menu-data/icons/Adwaita"
    for entry in "Editor:Text Editor:Utility:Texteditor" "Notes:Notes:Utility:Notizen" \
        "Terminal:Terminal:System:Terminal" "Web:Web Browser:Network:Webbrowser" \
        "Files:Files:System:Dateien" "Editor:Code Editor:Development:Quelltexteditor" \
        "Files:Document Viewer:Office:Dokumentenbetrachter" \
        "Notes:Spreadsheet:Office:Tabellenkalkulation"; do
        icon=${entry%%:*}
        rest=${entry#*:}
        name=${rest%%:*}
        rest=${rest#*:}
        printf '[Desktop Entry]\nType=Application\nName=%s\nName[de]=%s\nIcon=%s\nCategories=%s;\nExec=true\n' \
            "$name" "${rest#*:}" "$home/icons/$icon.svg" "${rest%:*}" \
            >"$home/menu-data/applications/$(echo "$name" | tr ' ' '-').desktop"
    done

    cat >"$home/.config/specbar/config.toml" <<CONFIG
[panel]
items = ["launcher", "taskbar", "button:screenshot", "tray", "battery", "volume", "clock"]

# Commands that do nothing: the pictures show the buttons.
[button.start]
glyph = "\\uEB94"
font = "$NERD 20"
command = "true"
tooltip = "Start menu"

[button.screenshot]
glyph = "\\U000F027C"
font = "$NERD 20"
command = "true"
tooltip = "Screenshot"

# The fonts of the tint2 look, rather than the generic defaults.
[volume]
command = ""
font = "$NERD 20"
percentage_font = "$NERD 8"

[tooltip]
font = "Liberation Sans 10"

[menu]
font = "Liberation Sans 10"

[calendar]
font = "$NERD 10"
header_font = "$NERD 10"
weekday_font = "$NERD 10"

[launcher]
apps = [
    "button:start",
    "~/.local/share/applications/org.example.Web.desktop",
    "~/.local/share/applications/org.example.Files.desktop",
    "~/.local/share/applications/org.example.Terminal.desktop",
]

[[calendar.clocks]]
label = "New York"
timezone = "America/New_York"
format = "%a %H:%M"

[clock]
lines = [
    { format = "%d %b", font = "Ubuntu Mono 8" },
    { format = "%H:%M", font = "Ubuntu Mono 10" },
]
horizontal_lines = [{ format = "%d %b  %H:%M", font = "Ubuntu Mono 10" }]

[battery]
font = "$NERD 15"
low_command = ""
ac_connected_command = ""
ac_disconnected_command = ""
CONFIG

    move() {
        printf '<keybind key="W-%s"><action name="MoveTo" x="%s" y="%s"/></keybind>\n' "$@"
    }
    {
        echo '<?xml version="1.0"?><labwc_config>'
        echo '<theme><font><name>Liberation Sans</name><size>10</size></font></theme>'
        echo '<windowRules><windowRule identifier="org.example.*" serverDecoration="yes"/></windowRules>'
        echo '<desktops><names><name>1</name><name>2</name><name>3</name><name>4</name></names>'
        echo '<popupTime>0</popupTime></desktops><keyboard>'
        for n in 1 2 3 4; do
            printf '<keybind key="W-%s"><action name="GoToDesktop" to="%s"/></keybind>\n' "$n" "$n"
        done
        echo '<keybind key="W-s"><action name="ToggleOmnipresent"/></keybind>'
        move a 80 30
        move b 340 70
        move c 190 250
        echo '</keyboard></labwc_config>'
    } >"$home/labwc/rc.xml"
}

if [ "${1:-}" = --nested ]; then
    nested
    exit
fi
if [ "${1:-}" = --inside ]; then
    inside
    exit
fi

: "${LABWC_BIN:?set it to a labwc with the IPC, see the header of this script}"
for tool in "$LABWC_BIN" wlr-randr wlrctl grim swaybg magick dbus-daemon jq python3; do
    command -v "$tool" >/dev/null || {
        echo "screenshots: $tool not found" >&2
        exit 1
    }
done
LABWC_BIN=$(command -v "$LABWC_BIN")
case $LABWC_BIN in
/*) ;;
*) LABWC_BIN=$PWD/$LABWC_BIN ;;
esac
fc-list : family | grep -qF "$NERD" || {
    echo "screenshots: the font $NERD is not installed" >&2
    exit 1
}
(cd "$repo" && cargo build --bins --examples)

home=$(mktemp -d "${TMPDIR:-/tmp}/specbar-shots.XXXXXX")
trap 'rm -rf "$home"' EXIT
prepare "$home"

# A clean environment: only what is named here reaches the pictures.
env -i PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" LANG=C.UTF-8 LC_ALL=C.UTF-8 TZ=UTC \
    HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" \
    XDG_DATA_HOME="$home/.local/share" XDG_DATA_DIRS="$home/.local/share:/usr/share" \
    SHOTS="$home/shots" LABWC_BIN="$LABWC_BIN" LABWC_CONFIG="$home/labwc" TIMEOUT=300 \
    RIG_CONFIG_HOME="$home/.config" \
    "$repo/scripts/headless-labwc.sh" "$repo/scripts/screenshots.sh" --inside

mkdir -p "$repo/docs/images"
for name in desktop workspaces launcher tooltip battery volume volume-panel buttons tray menu calendar \
    calendar-three calendar-year \
    horizontal indicator theme-default theme-latte theme-frappe theme-macchiato \
    theme-mocha scripts weather media power app-menu keyboard-layout forecast sizes \
    battery-drawn battery-horizontal translated osd osd-power osd-layout rounded group mistakes; do
    cp "$home/shots/$name.png" "$repo/docs/images/$name.png"
done
# The picture beside tint2, where that is installed.
if command -v tint2 >/dev/null && python3 -c 'import Xlib' 2>/dev/null; then
    LABWC_BIN="$LABWC_BIN" "$repo/scripts/compare-tint2.sh"
else
    echo "screenshots: no tint2 or python-xlib, docs/images/tint2.png is left as it is" >&2
fi
ls -l "$repo/docs/images"
