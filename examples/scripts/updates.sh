#!/bin/sh
# Pending package updates for a [script.NAME] of specbar with an `interval` of 3600 and a
# `timeout` of 60; nothing is shown without any. With `command = "true"` a click counts again.
#
# It reads the package lists that are on the disk: it simulates an upgrade, without root, and
# never refreshes the lists or goes online. Something else must run `apt update`.
#
#   SYMBOLS=unicode      Unicode's symbols in place of those of a Nerd Font
#
# Needs apt.
export LC_ALL=C
set -u

case ${SYMBOLS:-nerd} in
unicode) glyph='\ud83d\udce6' ;;
*) glyph='\udb80\udfd5' ;;
esac

problem() {
    printf '{"text":"?","class":"warning","tooltip":"updates.sh: %s"}\n' "$1"
    exit 0
}
command -v apt-get >/dev/null || problem 'apt-get is not installed'
pending=$(apt-get -s -qq -o Debug::NoLocking=true dist-upgrade 2>/dev/null) ||
    problem 'apt-get cannot tell what is pending'

# An upgrade is `Inst NAME [OLD] (NEW ORIGIN ...)`; a new package has no `[OLD]`.
printf '%s\n' "$pending" | GLYPH=$glyph awk '
function escape(text) {
    gsub(/[[:cntrl:]"\\]/, "", text)
    return text
}
$1 == "Inst" && $3 ~ /^\[/ {
    count++
    origin = index($0, "(") ? substr($0, index($0, "(")) : ""
    if (origin ~ /-[Ss]ecurity/) security++
    if (count <= 10) {
        old = $3; new = $4
        gsub(/[][]/, "", old); sub(/^\(/, "", new)
        names = names "\\n" escape($2) " " escape(old) " to " escape(new)
    }
}
END {
    if (!count) { print "{}"; exit }
    tip = count (count == 1 ? " update" : " updates")
    if (security) tip = tip ", " security " for security"
    if (count > 10) names = names "\\nand " count - 10 " more"
    printf "{\"text\":\"%d\",\"glyph\":\"%s\",\"class\":\"%s\",\"tooltip\":\"%s%s\"}\n", \
        count, ENVIRON["GLYPH"], security ? "warning" : "", tip, names
}'
