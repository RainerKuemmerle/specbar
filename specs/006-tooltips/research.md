# Research: Tooltips

**R1 tint2** (17.0.1 in the rig, 1280x800 and 1920x1080): box = text + 2 x (border 1 + padding 3);
one line is 24 high. x = panel width (no gap); y = centred on the item, clamped to the screen.
Words wrap with a box of at most 553 px at both sizes; `\n` breaks; markup is literal. A button
press or the wheel hides it; the next motion shows it again. Empty taskbar space: none.

**R2 Reposition**: `xdg_popup.reposition` (version 3) keeps the old contents until the new
position is configured, so replacing has no gap and no stale frame at the new place. labwc
unconstrains layer popups again on reposition (`layers.c`). Below version 3: destroy and create.
A popup on another bar is always created anew, as its parent differs.

**R3 Placement**: anchor rectangle = the item across the whole bar; anchor and gravity `right`;
constraint adjustment `slide_x | slide_y`. labwc constrains layer popups to their own output.

**R4 Text**: `cosmic-text` wraps (`WordOrGlyph`) and finds fallback fonts. Each wrapped line is
then drawn like any other text of the bar. Two gaps in `text.rs` matter now: glyphs of
right-to-left runs come in logical order (sort by x), and colour glyphs were reduced to coverage
(keep their pixels). The glyph cache is emptied when it grows large, as titles are unbounded in
variety.

**R5 Input**: an empty input region, so the popup never takes the pointer; no grab. A menu (M6)
adds a grab and keeps the region.

**R6 Memory** (measured, release): the first tooltip adds about 0.2 MB of `LiberationSans`; CJK,
Arabic, Hebrew and emoji titles about 4 MB of mapped fonts. A character that needs a search
through all fonts (Thai, runes, hieroglyphs here) makes `cosmic-text` map many of them, once:
+20 MB file-backed, clean pages the kernel can drop, and +3 MB private. Keeping it is cheaper
than reading the font list again after every such tooltip.
