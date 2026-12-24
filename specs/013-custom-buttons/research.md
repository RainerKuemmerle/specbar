# Research

## Shape of the configuration

A button is a table of its own, referenced by name, because it can stand in two places:

| Choice | Verdict |
|---|---|
| `[button.NAME]`, `"button:NAME[,NAME]"` in `panel.items` and `launcher.apps` | **Chosen.** One new table, one syntax; several names share a box, several entries are several boxes |
| `[box.NAME] buttons = [...]` | A second new table only to group |
| Adjacent button items merge into one box | Two separate boxes could not be side by side |
| Buttons written inline in `launcher.apps` | No box of their own without a second syntax |

The prefix cannot be a desktop file: those are paths ending in `.desktop`.

## Buttons as in waybar

waybar: start menu U+EB94 `fuzzel`, screenshot U+F027C, at 20 pt of
UbuntuMono Nerd Font Mono in a 32 px bar. In a 24 px cell 18 pt fits.

## tint2

`P` items (`button = new`) have icon or text, tooltip and commands for five mouse actions: the
same, under these names. Executors (`E`, `execp`) show a command's output; specbar has none.
