#!/bin/sh
# Memory in use for a [script.NAME] of specbar with an `interval`.
total=0 available=0
while read -r key value _; do
    case $key in
    MemTotal:) total=$value ;;
    MemAvailable:) available=$value ;;
    esac
done <"${PROC:-/proc}/meminfo"
[ "$total" -gt 0 ] || exit 1

used=$((total - available))
percent=$((100 * used / total))
class=
[ "$percent" -lt 80 ] || class=warning
[ "$percent" -lt 92 ] || class=critical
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
word decimal .
point=$w
gib() { echo "$(($1 / 1048576))$point$(($1 % 1048576 * 10 / 1048576))"; }
word memory_tooltip 'Memory {used} of {total} GiB'
fill used "$(gib "$used")"
fill total "$(gib "$total")"
printf '{"text":"%s%%","percentage":%s,"class":"%s","tooltip":"%s"}\n' \
    "$percent" "$percent" "$class" "$(json "$w")"
