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
word disk_unreadable '{path}: cannot be read'
unreadable_line=$(json "$w")
word disk_line '{path}: {used} % used, {free} GiB free'
used_line=$(json "$w")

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
        w=$unreadable_line
        fill path "$name"
        lines="$lines${lines:+\\n}$w"
        continue
    fi
    used=${found% *}
    free=$(awk -v k="${found#* }" 'BEGIN { printf "%.1f", k / 1048576 }')
    w=$used_line
    fill used "$used"
    fill free "${free%.*}$point${free#*.}"
    # Last, as a path may hold anything.
    fill path "$name"
    lines="$lines${lines:+\\n}$w"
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
