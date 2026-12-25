# Research: Forecast panel

- **Decision**: a generic table of cells. **Rationale**: it holds the weather and also a list of
  disks, updates or timetables, without the bar knowing any. **Rejected**: fields named for weather
  (violates the generic aim); Pango markup or preformatted text (no alignment in proportional
  fonts, and markup would need a parser); HTML or a drawing language (far too much).
- **Decision**: blocks parted by an empty row. **Rejected**: a list of named sections (deeper JSON
  for the same), one grid for all (hours and days have different columns).
- **Decision**: the panel travels in the same line as the text. **Rejected**: a second command run
  on the click (slower, another process, and the weather script would have to read its record
  again). A line is at most 16 KiB as before; the weather's is about 3 KiB.
