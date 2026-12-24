# Feature Specification: Palette and themes

**Feature Directory**: `specs/019-themes` | **Created**: 2026-12-24 | **Status**: Draft
**Input**: Roadmap M11, "Palette and themes".

## User Scenarios & Testing

### 1. One line changes the look (P1)
`theme = "catppuccin-frappe"` gives bar, tooltips, menus and calendar the Frappé colours with a mauve
accent. `accent = "blue"` picks another accent. Saving the file is enough; no restart.
**Test**: rig screenshot per theme; reload test.

### 2. A colour named once (P1)
`[palette]` names colours; every colour key accepts a name, with an opacity as today. Setting
`text` changes all text. A single key or background still wins over theme and palette.
**Test**: configuration tests.

### 3. Own themes (P2)
`themes/NAME.toml` beside the configuration file is a theme. Editing it takes effect at once.
**Test**: configuration and reload tests.

### Edge cases
- Unknown theme, accent or colour name: an error that names the key; a running bar keeps its look.
- Names that refer to each other in a circle: an error.
- A theme file that is missing, too large (64 KiB), has unknown keys or more than 256 colours: an
  error naming the file; creating or fixing it is noticed.
- A theme name with `/` or `.`: refused, so no file outside `themes/` is read.

## Requirements

- **FR-001** `[palette]` maps names (`a-z`, digits, `-`, `_`) to colours: `"#rrggbb [opacity]"` or
  another name with an optional opacity, which replaces that of the name's colour.
- **FR-002** Every colour key of the configuration, also in `[background.NAME]` and
  `[button.NAME]`, accepts either form.
- **FR-003** Every default colour is a palette name ("role"), listed in `docs/configuration.md`.
- **FR-004** Built-in themes: `default` (today's look), `catppuccin-latte`, `-frappe`,
  `-macchiato`, `-mocha`. The Catppuccin ones also define Catppuccin's 26 colour names.
- **FR-005** `accent` (default `mauve` for Catppuccin) is any colour reference.
- **FR-006** Precedence, lowest first: theme (with `accent`), `[palette]`, single keys and
  backgrounds. A configuration without the new keys looks exactly as before.
- **FR-007** A theme file has `base` (a built-in theme), `accent` and `[palette]`, nothing else:
  no commands, no sizes, no icon theme.
- **FR-008** Themes set colours. The one exception: in a light theme the default brightness effect
  of hovered and pressed icons darkens instead of brightening, as brightening would fade dark
  marks. `hover_icon_asb` and `pressed_icon_asb` still win. The icon theme stays
  `panel.icon_theme`'s.
- **FR-009** The configuration reload watches the theme file in use.
- **FR-010** Catppuccin's MIT notice is in the repository and in the Debian package.
- **FR-011** `examples/tint2.toml` has a commented line that switches to Frappé mauve.

## Success Criteria

- **SC-001** `default` is pixel-identical to the previous build for the neutral defaults and
  `examples/tint2.toml`, at scales 1 and 1.5.
- **SC-002** In every Catppuccin flavour, by calculation over a black and a white desktop: text on
  bar, popup and selected backgrounds at least 4.5:1; secondary text and status colours at least
  3:1; text on the today and active-task fill at least 3:1 with every accent.

## Assumptions

- Palette values are those of Catppuccin's published `palette.json`, version 1.8.0, from
  <https://github.com/catppuccin/palette> at commit `07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd`
  (MIT).
- Where a published colour is too faint for its use in Latte, the theme uses a darker mix, named in
  `research.md`.
- `default` is not held to SC-002: it must look as before.
