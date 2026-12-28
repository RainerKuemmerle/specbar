# Research: Several items in one box

## Which item is which

`ItemId::module` was the index into `panel.items`. With groups it is the index into the flat list
of what the panel shows (`Config::placed`). Every member counts, also an empty one, so that an
item keeps its number while others come and go. A flat index is unambiguous, as the same item may
be on a bar twice, and needs no allocation.

## The frame of a member

A member keeps its own `padding` and loses its `background`: its border takes no room and is not
drawn, whatever the file says. The padding stays because it is what a member's room is made of
(the tray's and launcher's 5 px around their icons, 1 px around a glyph), it follows the bar, and
a user who has set it keeps what they set. A group thus needs little room of its own: by default
`padding = [1, 1]` and `spacing = 2`, following the bar as other lengths do. On a bar 42 wide this
leaves 38 px across for a member, so that launcher and tray icons of 24 keep their size.

## The mark of a member

A member that is one clickable box (clock, battery, volume, microphone, brightness, keep-awake,
keyboard layout, media, script) is drawn with a box only under the pointer or pressed, in the
`hover` and `pressed` colours of the background `item`, which every theme has (the launcher's
icons use it). Its border lies in the member's padding. In the normal state nothing is drawn.
The colours of `box` could not serve: its `hover` equals its normal state by default.

Keep-awake that is on has no box then; its glyph changes and takes `active_color`.

The corners of the mark are those of `item` (square by default), but at least as round as the
group's own at that distance inside, so that in a rounded group the mark is rounded too. Where
the mark would be the very rectangle of the group (no border, no padding, one member), this also
keeps it within the curve; elsewhere `corners.rs` cuts it as content of the group.

The launcher, button boxes, tray and workspaces have their cells, which mark themselves as
outside a group. Tray icons have `icon_background = "none"` by default and are not marked, as
outside a group.

## Targets

Targets reach as far across the bar as outside a group (to the screen's edge where they do
today) and only as far along it as the member; padding and spacing of the group belong to no
item.

## Sizes

On a vertical bar a member has 2 px less across than the item outside (the group's padding and
border, and its own padding, in place of its border and padding). A script's text is wrapped for
that, and the lines of a clock in a group that follow the bar are made to fit, also on a bar of 42.

The indicator gives way by what is too much, as before, also from inside a group: the group
shrinks by what its member does.

## Verified

Pictures of the release binary before and after, without a group, on the four edges at scales 1,
1.25, 1.5 and 2, with a tooltip and with a hovered launcher icon, also with round corners and other
sizes: equal to the pixel. With a group, in the headless labwc: themes dark and light, radius 0
and 8, both directions at the four scales; tooltip, calendar, volume panel, script panel, tray
menu and application menu beside their member on every edge; two monitors; reloads with a popup
open. Not on a real screen, nor in sway, niri or Wayfire.

## Cost

Release builds in turn, medians of 7 runs on a machine busy with other work:

| | before | now, no group | with a group |
|---|---|---|---|
| Time to the first frame | 121 ms | 127 ms | 114 ms |
| CPU time of the start | 60 ms | 70 ms | 60 ms |
| RSS / PSS | 16.6 / 12.7 MB | 16.8 / 12.8 MB | 16.7 / 12.8 MB |
| 500 redraws by the pointer | 0.33 s | 0.33 s | 0.33 s |

The differences are within the runs' spread. The release binary grew by 100 KB (9.82 to 9.92 MB).
