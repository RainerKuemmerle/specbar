# Switching from another bar

For labwc. The steps keep your old bar until you are satisfied, and are easy to undo. specbar
has not yet been used as a daily bar (see "Status" in the [README](../README.md#status)).

## 1. Install and configure

```sh
cargo install --locked --path .      # in the clone; installs ~/.cargo/bin/specbar
mkdir -p ~/.config/specbar
test -e ~/.config/specbar/config.toml || cp examples/config.toml ~/.config/specbar/config.toml
```

Edit the copy: at least `launcher.apps`, which is empty. The `test` leaves a file that you already
have. [examples/tint2.toml](../examples/tint2.toml) is a fuller setup to copy instead. Every key
is in the [configuration guide](configuration.md).

The workspace boxes need the [labwc fork](../README.md#requirements); without it everything else
works, with one list of windows.

## 2. Try it beside the running bar

In a terminal of your session:

```sh
~/.cargo/bin/specbar
```

Keep the file open in an editor: each save shows at once.

Your bar stays. specbar appears beside it (next to a bar on the left edge) and both reserve their
room. Messages go to the terminal; [troubleshooting](troubleshooting.md) explains them. Stop it
with Ctrl-C.

Beside waybar, both show the tray icons. Battery commands (`[battery]`) run from specbar while it
runs, in addition to whatever your bar does at a low battery.

## 3. Make it start with the session

Keep a copy, then edit `~/.config/labwc/autostart`:

```sh
cp ~/.config/labwc/autostart ~/.config/labwc/autostart.before-specbar
```

Remove or comment out the line that starts your bar (such as `waybar &`) and add:

```sh
"$HOME/.cargo/bin/specbar" >"$HOME/.cache/specbar.log" 2>&1 &
```

Give the full path: the directory is often not in labwc's `PATH`. The same holds for commands in
specbar's configuration, such as scripts in `~/.local/bin`: write `"$HOME/.local/bin/NAME"`.

**NetworkManager's applet** needs the newer tray protocol, so start it with `--indicator`:

```sh
nm-applet --indicator &
```

Then log out and in. Installed [from the Debian package](../README.md#debian-package), the line
is `/usr/bin/specbar >"$HOME/.cache/specbar.log" 2>&1 &`.

## 4. Check after login

- The bar is on every monitor, and a maximized window does not cover it.
- `cat ~/.cache/specbar.log` is empty, or you understand each line.
- With the fork: one box per workspace, and `echo $LABWC_IPC_SOCK` in a terminal is not empty.
- The launcher and your buttons start their programs.
- The tray shows the icons of the applications you expect, and their menus open.
- The battery and the volume show the right state; unplug the charger once.
- The clock is right, also after a suspend.

## Going back

```sh
cp ~/.config/labwc/autostart.before-specbar ~/.config/labwc/autostart
pkill -x specbar
waybar &              # or what started your bar
```

The next login uses the old file again. specbar leaves nothing else behind but
`~/.config/specbar/`, `~/.cache/specbar.log` and the program (`cargo uninstall specbar`).
