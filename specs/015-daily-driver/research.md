# Research

- **Drawn symbols rather than theme icons** for missing glyphs: theme icons
  (`battery-level-70-symbolic`) depend on the theme being installed and on its names; a drawn
  symbol always works and takes the module's colour. Glyphs stay the default, so a system with a
  Nerd Font anywhere looks as before.
- **Coverage, not family name**: cosmic-text falls back to any face with the character, so a glyph
  is only missing if no installed font has it (shaping returns glyph 0).
- **Generic families**: `fontdb` binds them to fixed names that need not be installed; the bar
  binds them itself.
