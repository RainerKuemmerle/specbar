# Research

## Which devices

`upower -d` on a laptop may list `battery_BAT0` (Type battery, power supply), `line_power_ADP1`,
`battery_hidpp_battery_0` (Type mouse, not power supply, `percentage: 50% (should be ignored)`) and
`DisplayDevice`. A laptop battery is Type 2 with PowerSupply and IsPresent. `DisplayDevice` would
combine several batteries, but also stands for a UPS, so the bar combines the individual ones:
level by `Energy/EnergyFull` when all have it, else the mean; discharging if any discharges, else
charging if any charges, else full if all are; time from the one battery, or by energy and rate.

## Mains

`OnBattery` of the daemon, rather than one `line_power` device: there may be several (USB-C).

## The look

waybar (`~/.config/waybar/config`): ten glyphs, index `percentage * 10 / 100`; `format-charging`
󰂄 (U+F0084), `format-plugged` U+F1E6; `green`, `orange`, `red` are Pango's (green is #008000 there, as a render of waybar
in the rig showed; orange #ffa500, red #ff0000); size 15000 (14.65 pt); warning at 10, critical at 5. waybar's `format-charging` and
`format-plugged` win over the warning colours, and a full battery uses the level icon.
Alternative, theme icons (`battery-level-*-symbolic`): finer colours are lost and it differs from
what waybar shows.

## Events

- Low: fires when discharging at or below `low`; armed again by charging, mains, or `low + 5`.
  The state is the bar's, not the connection's, so a UPower restart does not warn twice.
- Mains: compares with the last `OnBattery` of the same connection; a new connection starts anew.
