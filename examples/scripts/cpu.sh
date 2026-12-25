#!/bin/sh
# Processor load for a [script.NAME] of specbar that keeps running (no `interval`): one line of
# JSON every few seconds. The first argument is the pause in seconds.
proc=${PROC:-/proc}
pause=${1:-3}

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
word cpu_tooltip 'Processor load {load} %'
template=$(json "$w")

# Sets `total` and `idle` to the time the processors have spent, in ticks.
read_times() {
    read -r _ user nice system idle_ iowait irq softirq steal _ <"$proc/stat"
    idle=$((idle_ + iowait))
    total=$((user + nice + system + idle + irq + softirq + steal))
}

read_times
while :; do
    before_total=$total before_idle=$idle
    sleep "$pause"
    read_times
    spent=$((total - before_total))
    [ "$spent" -gt 0 ] || continue
    load=$((100 * (spent - (idle - before_idle)) / spent))
    class=
    [ "$load" -lt 70 ] || class=warning
    [ "$load" -lt 90 ] || class=critical
    w=$template
    fill load "$load"
    printf '{"text":"%s%%","percentage":%s,"class":"%s","tooltip":"%s"}\n' \
        "$load" "$load" "$class" "$w"
done
