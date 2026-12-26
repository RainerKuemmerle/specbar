# Research: On-screen display

- **Change, not key.** specbar does not see keys, so a key that changes nothing (louder at the
  limit) shows nothing. Grabbing keys is not for a bar.
- **A settle time after a device appears: not done.** A session manager that restores a volume
  just after the device became the default makes the display appear. A grace time would hide a
  key pressed then, and was left until it is seen to happen.
- **Output.** A layer surface without an output is placed by the compositor; labwc takes the
  output under the pointer.
- **The part above 100 %.** A bar scaled to `volume.max` would show 100 % two thirds full; the
  bar is 100 % wide until the level passes it.
