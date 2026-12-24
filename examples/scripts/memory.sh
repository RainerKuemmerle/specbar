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
gib() { echo "$(($1 / 1048576)).$(($1 % 1048576 * 10 / 1048576))"; }
printf '{"text":"%s%%","percentage":%s,"class":"%s","tooltip":"Memory %s of %s GiB"}\n' \
    "$percent" "$percent" "$class" "$(gib "$used")" "$(gib "$total")"
