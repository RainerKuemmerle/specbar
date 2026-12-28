# Plan: Several items in one box

## Constitution check

Event-driven: no new timer, socket or watch; what a member needs is what its item needs.
No new dependency. No new IPC. Tests ship with it.

## Design

- `Item::Group(index)` in `panel.items`; `Config::groups` holds each `[group.NAME]` once, in the
  order of the names, with its `items`. Group items are read once, before `[panel]`, so that the
  indices of `button:` and `script:` are the same however many panels name the group.
- `Config::placed(panel)` lists the items that a panel shows, members in their group's place, each
  with its group. `ItemId::module` is the place in that list. `Config::leaves` and `shows` use it,
  so that no other code needs to know of groups.
- `layout.rs` measures and draws each item as before, with a `Frame` that says whether it has its
  own box. A group is a box, with its members one after the other inside.
- `app.rs`: the room for a vertical bar's clock and script text is less the group's frame.
- Reader, warnings, schema, guide.

## Risks

Behaviour without a group: compared with the binary before, pixel by pixel, on all edges and
scales.
