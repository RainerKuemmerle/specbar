# Research: Launcher

## R1 Icon lookup: own code

`freedesktop-icons` 0.4 was considered. It keeps process-wide caches that cannot be bounded or
pointed at a test directory, reads index files without a size limit, and does not look in the Nix
profile unless it is in `XDG_DATA_DIRS`. The spec's algorithm is about 200 lines.

Choice among the files of one theme: an exact match in device pixels (directory `Size` times
`Scale`, or a scalable range that contains it) wins; otherwise the smallest larger one, then the
largest smaller one. Downscaling looks better than upscaling, a small deviation from the spec's
closest-size rule. Then the parents (`Inherits`, depth first, cycles ignored), `hicolor`, loose
files in the icon base directories and `pixmaps`.

## R2 Desktop entries: own code

`freedesktop-desktop-entry` pulls in gettext and more for the few keys we need. tint2 runs `Exec`
through a shell after deleting `%f`; we tokenise as the specification says and execute directly.
`NoDisplay` entries are shown, as in tint2 for explicitly listed files.

## R3 tint2 geometry (17.0.1, launcher.c)

For a vertical panel, `launcher_padding = 5 5 1` is 5 at the ends, 5 at the sides, 1 between icons.
`inner = width - 2*border - 2*padding_x`; `size = min(width - 2*border - 2*padding_x, icon_size)`;
`columns = max(1, (inner + spacing) / (size + spacing))`; the leftover `inner - used` is halved to
the left (rounded down). Rows fill left to right. Height: `2*border + 2*padding_y + rows*size +
(rows-1)*spacing`. Here: 30 wide, one column, icons at x 9, y 6/31/56, box 42x86.

The icon background is the size of the icon, under it. With one column the pointer hits an icon
across the whole panel width (`full_width_area_is_under_mouse`).

## R4 tint2 colour adjustment (common.c, adjust_asb)

On straight alpha, skipping transparent pixels: RGB to HSV, add saturation (clamped), back to RGB
rounding half up; then add `brightness * 255` to each channel, truncated and clamped. Alpha is
multiplied and truncated. Percentages are divided by 100.

## R5 SVG safety

resvg without default features. usvg would follow `<image href>` to files: both href resolvers
return nothing. Compressed data is rejected (no unbounded inflate), files are at most 1 MiB,
element nesting is limited before parsing (usvg recurses), and a panic becomes the fallback icon.

## R6 Activation

`get_activation_token`, `set_serial` with the release serial and its seat, `set_surface` with the
bar, `commit`; on `done` start the process with the token. labwc refuses activation without a seat.
Without the global, or after 1 s, start without a token. The timeout is a `zruntime` sleep.

## R7 Terminal=true

`launcher.terminal` (default `["x-terminal-emulator", "-e"]`) is put before the arguments. tint2
uses `$TERMINAL` or `x-terminal-emulator`; a config key is explicit.
