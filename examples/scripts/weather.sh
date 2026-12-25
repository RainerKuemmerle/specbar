#!/bin/sh
# The weather for a [script.NAME] of specbar with an `interval` of 60:
#
#     weather.sh LATITUDE LONGITUDE      for instance: weather.sh 51.48 0.00
#
# A left click on the item opens a panel with the weather of now, the next hours and the coming
# days. A `command` in the script's table takes the place of that, so set none for the panel.
#
# Weather data by Open-Meteo.com (https://open-meteo.com/), under CC BY 4.0. Their free service is
# for non-commercial use only and needs no account or key.
#
# Only the coordinates, rounded to two decimals (about 1 km), and the units are sent. Without
# coordinates nothing is sent. The service is asked at most once in 15 minutes; a run in between
# shows what is kept in $XDG_CACHE_HOME/specbar (~/.cache/specbar). An attempt that never reached
# the service, for want of a network, is repeated after 2 minutes.
#
#   TEMPERATURE=F        Fahrenheit in place of Celsius
#   WIND=ms or WIND=mph  in place of km/h
#   SYMBOLS=unicode      Unicode's symbols in place of those of a Nerd Font
#
# Needs curl and jq.
export LC_ALL=C
set -u

# The bar hands over these words in its user's language, from the folder `translations` beside
# this script: copy it along. On its own the script speaks English.
word() { # NAME ENGLISH: sets `w`
    eval "w=\${SPECBAR_TR_$1:-}"
    [ -n "$w" ] || w=$2
}
# For inside a JSON string.
json() {
    case $1 in
    *[\\\"]*) printf '%s' "$1" | sed 's/[\\"]/\\&/g' ;;
    *) printf '%s' "$1" ;;
    esac
}

# Says why there is nothing to show: a word of the above. Nothing from outside goes into it.
problem() {
    word "$1" "$2"
    printf '{"text":"?","class":"warning","tooltip":"weather.sh: %s"}\n' "$(json "$w")"
    exit 0
}
missing() {
    word not_installed '{program} is not installed'
    printf '{"text":"?","class":"warning","tooltip":"weather.sh: %s"}\n' \
        "$(json "${w%%"{program}"*}$1${w#*"{program}"}")"
    exit 0
}

# `$1` with two decimals, if it is a number from -`$2` to `$2`.
coordinate() {
    awk -v v="$1" -v max="$2" 'BEGIN {
        if (v !~ /^-?[0-9]+([.][0-9]+)?$/ || v + 0 < -max || v + 0 > max) exit 1
        s = sprintf("%.2f", v)
        print (s == "-0.00" ? "0.00" : s)
    }'
}

usage() {
    problem weather_usage \
        'give latitude and longitude, as in: weather.sh 51.48 0.00. Nothing has been sent'
}
[ $# -eq 2 ] || usage
lat=$(coordinate "$1" 90) || usage
lon=$(coordinate "$2" 180) || usage
case ${TEMPERATURE:-C} in
C | c | celsius) temperature=celsius degrees='°C' ;;
F | f | fahrenheit) temperature=fahrenheit degrees='°F' ;;
*) problem weather_bad_temperature 'TEMPERATURE is C or F' ;;
esac
case ${WIND:-kmh} in
kmh) wind=kmh speed='km/h' ;;
ms) wind=ms speed='m/s' ;;
mph) wind=mph speed='mph' ;;
*) problem weather_bad_wind 'WIND is kmh, ms or mph' ;;
esac
symbols=${SYMBOLS:-nerd}
case $symbols in
nerd | unicode) ;;
*) problem weather_bad_symbols 'SYMBOLS is nerd or unicode' ;;
esac
command -v curl >/dev/null || missing curl
command -v jq >/dev/null || missing jq

umask 077
cache=${XDG_CACHE_HOME:-}
case $cache in
/*) ;;
*) cache=${HOME:-}/.cache ;;
esac
cache=$cache/specbar
# Without a place to note when it asked, it must not ask.
mkdir -p "$cache" 2>/dev/null
[ -d "$cache" ] && [ -w "$cache" ] ||
    problem weather_no_cache 'cannot write to its cache directory, so asks for nothing'
key=$cache/weather-${lat}_$lon-$temperature-$wind
now=${WEATHER_NOW:-$(date +%s)}

# Turns the service's answer into the record that is kept: every value checked, anything else
# left out. An answer without the temperature or the weather is no answer.
read_answer='
def number($min; $max): if type == "number" and . >= $min and . <= $max then . else null end;
def object: if type == "object" then . else {} end;
def list: if type == "array" then . else [] end;
def text($form): if type == "string" and test("\\A" + $form + "\\z") then . else null end;
def date: text("[0-9]{4}-[0-9]{2}-[0-9]{2}");
def time: text("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}");
def degrees: number(-150; 200);
def code: number(0; 99) | if . == null then . else floor end;
(if length == 1 then .[0] | object else error("not one answer") end)
| (.current | object) as $c | (.hourly | object) as $h | (.daily | object) as $d
| ($h.time | list) as $ht | ($h.precipitation_probability | list) as $hp
| ($h.temperature_2m | list) as $hd | ($h.weather_code | list) as $hw
| ($h.is_day | list) as $hl
| ($d.time | list) as $dt
| {
    at: $now,
    offset: (.utc_offset_seconds | number(-86400; 86400)),
    temp: ($c.temperature_2m | degrees),
    feels: ($c.apparent_temperature | degrees),
    humidity: ($c.relative_humidity_2m | number(0; 100)),
    wind: ($c.wind_speed_10m | number(0; 1000)),
    code: ($c.weather_code | code),
    day: ($c.is_day != 0),
    hours: [range(0; [$ht | length, 24] | min) as $i
        | {t: ($ht[$i] | time), p: ($hp[$i] | number(0; 100)),
           temp: ($hd[$i] | degrees), code: ($hw[$i] | code), day: ($hl[$i] != 0)}],
    days: [range(0; [$dt | length, 7] | min) as $i | {
        d: ($dt[$i] | date),
        code: ($d.weather_code | list | .[$i] | code),
        max: ($d.temperature_2m_max | list | .[$i] | degrees),
        min: ($d.temperature_2m_min | list | .[$i] | degrees),
        p: ($d.precipitation_probability_max | list | .[$i] | number(0; 100)),
        rise: ($d.sunrise | list | .[$i] | time),
        set: ($d.sunset | list | .[$i] | time)
    }]
}
| if .offset == null or .temp == null or .code == null then error("values are missing") else . end
'

# Turns the record, or null, into the line for the bar.
show='
# The words of the bar, or else the English ones.
def said($name; $english): $ENV["SPECBAR_TR_\($name)"] as $w
    | if $w == null or $w == "" then $english else $w end;
def fill($values): reduce ($values | to_entries[]) as $v (.;
    split("{\($v.key)}") | join($v.value | tostring));
def t($name; $english; $values): said("weather_" + $name; $english) | fill($values);
def t($name; $english): t($name; $english; {});
# The plural form of a number, from the table of the bar.
def form($n): ($ENV.SPECBAR_PLURAL // "") as $table
    | if $table == "" then (if $n == 1 then "one" else "other" end)
      else {o: "one", f: "few", m: "many", x: "other"}[
          $table[(if $n < 200 then $n else 100 + $n % 100 end):][:1]]
      end;
# The names of the WMO weather codes, as Open-Meteo lists them.
def english: {
    "0": "Clear sky", "1": "Mostly clear", "2": "Partly cloudy", "3": "Overcast",
    "45": "Fog", "48": "Freezing fog",
    "51": "Light drizzle", "53": "Drizzle", "55": "Heavy drizzle",
    "56": "Light freezing drizzle", "57": "Freezing drizzle",
    "61": "Light rain", "63": "Rain", "65": "Heavy rain",
    "66": "Light freezing rain", "67": "Freezing rain",
    "71": "Light snow", "73": "Snow", "75": "Heavy snow", "77": "Snow grains",
    "80": "Light rain showers", "81": "Rain showers", "82": "Violent rain showers",
    "85": "Light snow showers", "86": "Heavy snow showers",
    "95": "Thunderstorm", "96": "Thunderstorm with hail", "97": "Heavy thunderstorm",
    "99": "Thunderstorm with heavy hail"
};
def words: . as $code
    | t("code_\($code)"; english[$code | tostring]
        // ("Weather code {code}" | said("weather_code"; .) | fill({code: $code})));
def look($day):
    if . <= 1 then (if $day then "sun" else "night" end)
    elif . == 2 then (if $day then "partly" else "partly_night" end)
    elif . == 45 or . == 48 then "fog"
    elif . >= 51 and . <= 57 then "drizzle"
    elif (. >= 61 and . <= 67) or (. >= 80 and . <= 82) then "rain"
    elif (. >= 71 and . <= 77) or . == 85 or . == 86 then "snow"
    elif . >= 95 then "thunder"
    else "cloud"
    end;
def symbol: {
    nerd: {
        sun: "\udb81\udd99", night: "\udb81\udd94", partly: "\udb81\udd95",
        partly_night: "\udb83\udf31", cloud: "\udb81\udd90", fog: "\udb81\udd91",
        drizzle: "\udb81\udd97", rain: "\udb81\udd96", snow: "\udb81\udd98",
        thunder: "\udb81\udd93", none: "\udb83\udf2f", drop: "\udb81\udd8c"
    },
    unicode: {
        sun: "\u2600", night: "\u263e", partly: "\u26c5", partly_night: "\u263e\u2601",
        cloud: "\u2601", fog: "\ud83c\udf2b", drizzle: "\ud83c\udf26", rain: "\ud83c\udf27",
        snow: "\u2744", thunder: "\u26c8", none: "\u2601", drop: "\u2602"
    }
}[$symbols][.];
def whole: round + 0;
def deg: "\(whole) \($degrees)";
# `. as a line`, or no line if the value is not there.
def line(f): if . == null then empty else f end;
# The name of the weekday of a date, or the date.
def weekday: . as $date
    | (($ENV.SPECBAR_DAYS // "") | split(" ")) as $names
    | try ($date + "T12:00:00Z" | fromdateiso8601
        | if ($names | length) == 7 then $names[gmtime[6]] else strftime("%a") end) catch $date;

# A cell of the panel: nothing where there is no value.
def cell(f): if . == null then "" else f end;
def middle($text): {text: $text, align: "center"};
def faint($text): middle($text) + {class: "dimmed"};
def picture($day): if . == null then ""
    else {glyph: (look($day) | symbol), align: "center"} end;
def rain($align): cell({glyph: ("drop" | symbol),
    text: t("percent"; "{percent} %"; {percent: whole}), align: $align});
def old($age): ($age / 60 | floor) as $n
    | t("not_updated_\(form($n))"; "Not updated for {count} minutes"; {count: $n});
def feels: deg as $temperature | t("feels"; "Feels like {temperature}"; {temperature: $temperature});
def wind($unit): whole as $value | t("wind"; "Wind {speed} {unit}"; {speed: $value, unit: $unit});
def humidity: whole as $value | t("humidity"; "Humidity {percent} %"; {percent: $value});
def footer: t("footer"; "Weather data by Open-Meteo.com (CC BY 4.0)");

# What a click opens: now, the next hours and the coming days.
def panel($age; $local):
    . as $w
    | $local[:10] as $today
    | ([.hours[] | select(.t != null and .t[:13] > $local[:13]
            and .temp != null and .code != null)] | .[:5]) as $hours
    | ([.days[] | select(.d != null and .d >= $today)] | .[:5]) as $days
    | {
        rows: ([
            (if $age > 1800
             then [middle(old($age)) + {class: "warning"}]
             else empty end),
            [{glyph: (.day as $light | .code | look($light) | symbol), text: (.temp | deg),
              large: true, align: "center"}],
            [middle(.code | words)],
            (.feels | line([middle(feels)])),
            ([(.wind | line(wind($speed))),
              (.humidity | line(humidity))]
             | if . == [] then empty else [middle(join(" \u00b7 "))] end),
            (if $hours == [] then empty else
                [],
                [$hours[] | faint(.t[11:])],
                [$hours[] | .day as $light | .code | picture($light)],
                [$hours[] | middle("\(.temp | whole)\u00b0")],
                [$hours[] | .p | rain("center")]
             end),
            (if $days == [] then empty else
                [],
                ($days[] | [
                    (if .d == $today then t("today"; "Today") else .d | weekday end),
                    (.code | picture(true)),
                    (.min | cell({text: "\(whole)\u00b0", class: "dimmed", align: "right"})),
                    (.max | cell({text: "\(whole)\u00b0", align: "right"})),
                    (.p | rain("right"))
                ])
             end)
        ]),
        footer: footer
    };

if . == null or $now - .at > 10800 or .at - $now > 300 then {
    text: "–",
    glyph: ("none" | symbol),
    class: "stale",
    tooltip: t("none"; "No weather: {reason}."; {reason: ({
        offline: t("offline"; "the weather service cannot be reached"),
        refused: t("refused"; "the weather service refused the request"),
        failed: t("failed"; "the request failed")
    }[$kind] // t("nothing"; "nothing has been fetched yet"))})
}
else
    . as $w
    | ($now - .at) as $age
    # The date and time at the place.
    | ($now + .offset | strftime("%Y-%m-%dT%H:%M")) as $local
    | $local[:10] as $today
    | ([.days[] | select(.d == $today)] | first) as $day
    | ([.hours[] | select(.t != null and .t[:13] == $local[:13])] | first) as $hour
    | [
        ($hour.p | line(whole as $p | t("rain_now"; "{percent} % now"; {percent: $p}))),
        ($day.p | line(whole as $p | t("rain_today"; "up to {percent} % today"; {percent: $p})))
    ] as $rain
    | [
        ($day.rise | line(.[11:] as $time | t("sunrise"; "sunrise {time}"; {time: $time}))),
        ($day.set | line(.[11:] as $time | t("sunset"; "sunset {time}"; {time: $time})))
    ] as $sun
    | {
        text: "\(.temp | whole)°",
        glyph: (.code as $code | .day as $light | $code | look($light) | symbol),
        class: (if $age > 1800 then "stale" else "" end),
        tooltip: ([
            "\(.code | words), \(.temp | deg)",
            (.feels | line(feels)),
            (.wind | line(wind($speed))),
            (.humidity | line(humidity)),
            (if $rain == [] then empty
             else t("rain_chance"; "Chance of rain: {chances}"; {chances: ($rain | join(", "))})
             end),
            (if $sun == [] then empty
             else $sun | join(", ") | (.[:1] | ascii_upcase) + .[1:] end),
            ([$w.days[] | select(.d != null and .d > $today)][:3][]
                | [
                    (.code | line(words)),
                    (if .min == null or .max == null then empty
                     else (.min | whole) as $min | (.max | deg) as $max
                        | t("range"; "{min} to {max}"; {min: $min, max: $max}) end),
                    (.p | line(whole as $p | t("rain"; "rain {percent} %"; {percent: $p})))
                ] as $parts
                | select($parts != [])
                | (.d | weekday) as $name
                | t("day"; "{day}: {weather}"; {day: $name, weather: ($parts | join(", "))})),
            (if $age > 1800 then old($age) else empty end),
            footer
        ] | join("\n")),
        panel: ($w | panel($age; $local))
    }
end
'

# One run at a time asks; another waits for it, and then shows what it has brought.
ask=yes
if command -v flock >/dev/null && (: >>"$key.lock") 2>/dev/null; then
    exec 9>>"$key.lock"
    flock -w 8 9 || ask=
fi

# `asked` is when the service was last asked, and `kind` how that went.
asked= kind=
[ ! -r "$key.tried" ] || read -r asked kind <"$key.tried"
case $asked in
'' | 0* | *[!0-9]* | ?????????????*) asked= ;;
esac
case $kind in
ok | offline | refused | failed) ;;
*) kind=failed ;;
esac
[ -n "$asked" ] || kind=

# A time in the future means that the clock has been set back.
if [ -n "$asked" ] && [ "$asked" -le "$now" ]; then
    pause=900
    [ "$kind" != offline ] || pause=120
    [ $((now - asked)) -ge "$pause" ] || ask=
fi

# Noted before asking, so that a run which is killed counts too.
if [ -n "$ask" ] && printf '%s failed\n' "$now" >"$key.tried"; then
    url="https://api.open-meteo.com/v1/forecast?latitude=$lat&longitude=$lon"
    url="$url&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day"
    # Nine hours, so that five are still ahead once the answer is three hours old.
    url="$url&hourly=precipitation_probability,temperature_2m,weather_code,is_day&forecast_hours=9"
    url="$url&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset&forecast_days=5"
    url="$url&temperature_unit=$temperature&wind_speed_unit=$wind&timezone=auto"
    # One byte more than is accepted, to tell a long answer from one that just fits.
    {
        curl -q -s --proto =https --connect-timeout 4 --max-time 6 \
            -w '%{stderr}%{http_code}' "$url" 2>"$key.status"
        echo $? >"$key.exit"
    } | head -c 65537 >"$key.answer"
    code=1 status=
    read -r code <"$key.exit"
    read -r status <"$key.status"
    kind=failed
    case $code in
    5 | 6 | 7) kind=offline ;;
    0)
        case $status in
        200)
            if [ "$(wc -c <"$key.answer")" -le 65536 ] &&
                jq -c -s --argjson now "$now" "$read_answer" "$key.answer" >"$key.record" 2>/dev/null &&
                mv "$key.record" "$key.json"; then
                kind=ok
            fi
            ;;
        429) ;;
        4??) kind=refused ;;
        esac
        ;;
    esac
    printf '%s %s\n' "$now" "$kind" >"$key.tried"
    rm -f "$key.answer" "$key.status" "$key.exit" "$key.record"
fi

render() {
    jq -c --argjson now "$now" --arg kind "$kind" --arg degrees "$degrees" --arg speed "$speed" \
        --arg symbols "$symbols" "$show" 2>/dev/null
}
# What is kept may be unreadable: then as if there were nothing.
{ [ -r "$key.json" ] && render <"$key.json" | grep .; } || echo null | render
