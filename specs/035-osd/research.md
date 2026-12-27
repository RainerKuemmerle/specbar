# Research: On-screen display

- **Change, not key.** specbar does not see keys, so a key that changes nothing (louder at the
  limit) shows nothing. Grabbing keys is not for a bar.
- **A settle time after a device appears**: at first not done, later added (`osd::Sound`). A session
  manager restores a volume just after the device is there, which made the display appear. For two
  seconds after a device is the default for the first time since the server came, changes are only
  remembered. A key pressed then shows nothing; going back to a known device has no such time.
- **Output.** A layer surface without an output is placed by the compositor; labwc takes the
  output under the pointer.
- **The part above 100 %.** A bar scaled to `volume.max` would show 100 % two thirds full; the
  bar is 100 % wide until the level passes it.
