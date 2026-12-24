#!/bin/sh
# The processor's temperature for a [script.NAME] of specbar with an `interval`. Takes the sensor
# of the processor package if there is one, else the first that the kernel lists. Set SENSOR to a
# file in millidegrees to choose.
sys=${SYS:-/sys}

if [ -z "${SENSOR:-}" ]; then
    for zone in "$sys"/class/thermal/thermal_zone*; do
        [ -r "$zone/temp" ] || continue
        [ -n "${SENSOR:-}" ] || SENSOR=$zone/temp
        read -r type <"$zone/type" || continue
        case $type in
        x86_pkg_temp | cpu* | CPU*)
            SENSOR=$zone/temp
            break
            ;;
        esac
    done
fi
# Nothing to show on a machine without a sensor.
[ -n "${SENSOR:-}" ] || exit 0
read -r milli <"$SENSOR" || exit 1
degrees=$((milli / 1000))
class=
[ "$degrees" -lt 75 ] || class=warning
[ "$degrees" -lt 90 ] || class=critical
printf '{"text":"%s\302\260C","class":"%s","tooltip":"Temperature %s \302\260C"}\n' \
    "$degrees" "$class" "$degrees"
