# Checks by hand: Battery details

In the headless rig with `fake_upower` on a bus of its own, stub commands.

1. `icons = []`: levels 0, 5, 10, 25, 50, 75, 100, discharging, charging and plugged, on bars 24
   thick (and 42, 72), at scales 1, 1.25, 1.5, themes default, Frappé, Latte.
2. Two batteries: one item, the tooltip with total and lines.

## Results

2026-12-25, headless rig, `fake_upower`, stub notifications.

- 317 pictures: 315 of the battery (7 levels x 3 states, for 3 themes at bar 24 and scales 1,
  1.25, 1.5, and at bars 42 and 72 at scale 1), one horizontal bar of 24, one tooltip with two
  batteries. Looked at: contact sheets of all nine 24 combinations in part (all three themes at
  scale 1, Frappé at 1.25, default at 1.5), Latte at 42, default at 72, the two single pictures.
- At bar 24, scale 1: bolt, plug and no sign are told apart at real size; the bolt and the plug
  are small and told by their shape. 25, 50, 75 and 100 % differ; 0 and 5 % hardly do (colour
  and tooltip tell).
- On mains at 100 % neither charging nor full counts as full (as before): no plug.
- Contrast (calculated) of the sign (theme `text`) on the surface / on the fill: default
  9.8 / 3.2, Frappé 8.4 / 1.1, Latte 7.1 / 1.6. Hence the gap.
- Two batteries: one item, tooltip "Battery 55%", "Discharging" and the two lines.
