#!/bin/sh
# dunst's notifications for a [script.NAME] of specbar without an `interval`: whether do not
# disturb is on, and how many notifications are waiting.
#
#     [script.notifications]
#     exec = "/path/to/notifications.sh"
#     command = "dunstctl set-paused toggle"
#     right_command = "dunstctl history-pop"
#     middle_command = "dunstctl close-all"
#
# It waits for dunst to say that something has changed, and asks only then.
#
#   SYMBOLS=unicode      Unicode's symbols in place of those of a Nerd Font
#
# Needs dunst 1.12 or newer (dunstctl) and gdbus.
export LC_ALL=C
set -u

case ${SYMBOLS:-nerd} in
unicode) bell='\ud83d\udd14' quiet='\ud83d\udd15' ;;
*) bell='\udb80\udc9c' quiet='\udb80\udc9b' ;;
esac

# The bar hands over these words in its user's language, from the folder `translations` beside
# this script: copy it along. On its own the script speaks English.
word() { # NAME ENGLISH: sets `w`
    eval "w=\${SPECBAR_TR_$1:-}"
    [ -n "$w" ] || w=$2
}
fill() { # NAME VALUE: puts VALUE in place of {NAME} in `w`
    case $w in
    *"{$1}"*) w=${w%%"{$1}"*}$2${w#*"{$1}"} ;;
    esac
}
# For inside a JSON string.
json() {
    case $1 in
    *[\\\"]*) printf '%s' "$1" | sed 's/[\\"]/\\&/g' ;;
    *) printf '%s' "$1" ;;
    esac
}

# The bar would start an ended script again and again: say why, and stay.
problem() {
    printf '{"text":"?","class":"warning","tooltip":"notifications.sh: %s"}\n' "$(json "$1")"
    exec sleep 86400
}
for program in dunstctl gdbus; do
    command -v $program >/dev/null && continue
    word not_installed '{program} is not installed'
    fill program $program
    problem "$w"
done

show() {
    paused=$(dunstctl is-paused 2>/dev/null) || paused=
    case $paused in
    true | false) ;;
    # Another notification daemon, or one too old.
    *) echo '{}' && return ;;
    esac
    waiting=$(dunstctl count waiting 2>/dev/null) || waiting=
    case $waiting in
    '' | *[!0-9]*) waiting=0 ;;
    esac
    text=
    [ "$waiting" -eq 0 ] || text=$waiting
    if [ "$paused" = true ]; then
        word notifications_paused 'Do not disturb: {count} waiting'
        fill count "$waiting"
        printf '{"text":"%s","glyph":"%s","class":"warning","tooltip":"%s"}\n' \
            "$text" "$quiet" "$(json "$w")"
    else
        word notifications_shown 'Notifications are shown, {count} waiting'
        fill count "$waiting"
        printf '{"text":"%s","glyph":"%s","tooltip":"%s"}\n' "$text" "$bell" "$(json "$w")"
    fi
}

# A question to a name that nobody owns starts a daemon by D-Bus activation, and so does
# `gdbus monitor`. So: wait until there is an owner, which starts nothing. From then on gdbus
# says who owns the name whenever that changes, and prints each signal.
name=org.freedesktop.Notifications
if ! gdbus wait --session $name; then
    word notifications_no_bus 'cannot reach the session bus'
    problem "$w"
fi
gdbus monitor --session --dest $name --object-path /org/freedesktop/Notifications |
    while IFS= read -r line; do
        case $line in
        "The name $name does not have an owner") echo '{}' ;;
        "The name $name is owned by "*) show ;;
        *".PropertiesChanged ('org.dunstproject.cmd0',"*) show ;;
        esac
    done
