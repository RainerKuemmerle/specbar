#!/bin/sh
# Disks that are almost full, for a [script.NAME] of specbar with an `interval` of 300: nothing is
# shown until one is.
#
#     disk.sh [PATH[:WARNING[:CRITICAL]]...]      for instance: disk.sh / /home:80:90
#
# The thresholds are percentages in use, 90 and 95 unless given. Without a path, `/`.
#
#   SYMBOLS=unicode      Unicode's symbols in place of those of a Nerd Font
export LC_ALL=C
set -u

case ${SYMBOLS:-nerd} in
unicode) glyph='\ud83d\udcbe' ;;
*) glyph='\udb80\udeca' ;;
esac

# For inside a JSON string: nothing of a path may end it.
escape() { printf '%s' "$1" | tr -d '\000-\037' | sed 's/[\\"]/\\&/g'; }
number() {
    case $1 in
    '' | *[!0-9]* | ????*) return 1 ;;
    esac
}

[ $# -gt 0 ] || set -- /
worst=-1 level=0 unreadable= lines=
for spec; do
    path=$spec warning=90 critical=95
    last=${spec##*:} rest=${spec%:*}
    if [ "$rest" != "$spec" ] && number "$last"; then
        before=${rest##*:} first=${rest%:*}
        if [ "$first" != "$rest" ] && number "$before"; then
            path=$first warning=$before critical=$last
        else
            path=$rest warning=$last
            [ "$critical" -ge "$warning" ] || critical=$warning
        fi
    fi
    # The percentage and, before it, the KiB available. The name of a filesystem may have spaces.
    found=$(df -P -k -- "$path" 2>/dev/null | awk 'NR == 2 {
        for (i = 5; i <= NF; i++) if ($i ~ /^[0-9]+%$/) { print $i + 0, $(i - 1); exit }
    }')
    name=$(escape "$path")
    if [ -z "$found" ]; then
        unreadable=yes
        lines="$lines${lines:+\\n}$name: cannot be read"
        continue
    fi
    used=${found% *}
    free=$(awk -v k="${found#* }" 'BEGIN { printf "%.1f", k / 1048576 }')
    lines="$lines${lines:+\\n}$name: $used % used, $free GiB free"
    [ "$used" -ge "$warning" ] || continue
    [ "$used" -le "$worst" ] || worst=$used
    [ "$level" -ge 1 ] || level=1
    [ "$used" -lt "$critical" ] || level=2
done

if [ "$level" -gt 0 ]; then
    text="$worst%"
elif [ -n "$unreadable" ]; then
    text='?'
else
    echo '{}'
    exit 0
fi
class=warning
[ "$level" -lt 2 ] || class=critical
printf '{"text":"%s","glyph":"%s","class":"%s","tooltip":"%s"}\n' "$text" "$glyph" "$class" "$lines"
