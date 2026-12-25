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

problem() {
    printf '{"text":"?","class":"warning","tooltip":"updates.sh: %s"}\n' "$(json "$1")"
    exit 0
}
if ! command -v apt-get >/dev/null; then
    word not_installed '{program} is not installed'
    fill program apt-get
    problem "$w"
fi
if ! pending=$(apt-get -s -qq -o Debug::NoLocking=true dist-upgrade 2>/dev/null); then
    word updates_unknown 'apt-get cannot tell what is pending'
    problem "$w"
fi

# An upgrade is `Inst NAME [OLD] (NEW ORIGIN ...)`; a new package has no `[OLD]`.
printf '%s\n' "$pending" | GLYPH=$glyph awk '
function escape(text) {
    gsub(/[[:cntrl:]"\\]/, "", text)
    return text
}
# The words of the bar, or else the English ones.
function word(name, english,    said) {
    said = ENVIRON["SPECBAR_TR_" name]
    return said == "" ? english : said
}
# For inside a JSON string.
function json(text,    out, i, c) {
    for (i = 1; i <= length(text); i++) {
        c = substr(text, i, 1)
        if (c == "\\" || c == "\"") out = out "\\"
        out = out c
    }
    return out
}
function fill(text, name, value,    at) {
    at = index(text, "{" name "}")
    return at ? substr(text, 1, at - 1) value substr(text, at + length(name) + 2) : text
}
# The plural form of a number, from the table of the bar.
function form(n,    table, letter) {
    table = ENVIRON["SPECBAR_PLURAL"]
    if (table == "") return n == 1 ? "one" : "other"
    letter = substr(table, (n < 200 ? n : 100 + n % 100) + 1, 1)
    return letter == "o" ? "one" : letter == "f" ? "few" : letter == "m" ? "many" : "other"
}
function said(name, english, count) {
    return fill(json(word(name, english)), "count", count)
}
$1 == "Inst" && $3 ~ /^\[/ {
    count++
    origin = index($0, "(") ? substr($0, index($0, "(")) : ""
    if (origin ~ /-[Ss]ecurity/) security++
    if (count <= 10) {
        old = $3; new = $4
        gsub(/[][]/, "", old); sub(/^\(/, "", new)
        change = fill(json(word("updates_change", "{old} to {new}")), "old", escape(old))
        names = names "\\n" escape($2) " " fill(change, "new", escape(new))
    }
}
END {
    if (!count) { print "{}"; exit }
    english = count == 1 ? "{count} update" : "{count} updates"
    tip = said("updates_count_" form(count), english, count)
    if (security) tip = tip ", " said("updates_security", "{count} for security", security)
    if (count > 10) names = names "\\n" said("updates_more", "and {count} more", count - 10)
    printf "{\"text\":\"%d\",\"glyph\":\"%s\",\"class\":\"%s\",\"tooltip\":\"%s%s\"}\n", \
        count, ENVIRON["GLYPH"], security ? "warning" : "", tip, names
}'
