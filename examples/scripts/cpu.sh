#!/bin/sh
# Processor load for a [script.NAME] of specbar that keeps running (no `interval`): one line of
# JSON every few seconds. The first argument is the pause in seconds.
proc=${PROC:-/proc}
pause=${1:-3}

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
    printf '{"text":"%s%%","percentage":%s,"class":"%s","tooltip":"Processor load %s %%"}\n' \
        "$load" "$load" "$class" "$load"
done
