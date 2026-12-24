# Switching from another bar

For labwc, whatever bar you have now: waybar, tint2, sfwbar or another. The steps keep it until
you are satisfied, and are easy to undo. specbar has not yet been used as a daily bar (see
"Status" in the [README](../README.md#status)). From tint2, also read
[Coming from tint2](from-tint2.md).

## 1. Install and configure

Install it one of two ways; both start in a clone of specbar.

| Way | Commands | The program is then |
|---|---|---|
| cargo | `cargo install --locked --path .` | `$HOME/.cargo/bin/specbar` |
| [Debian package](../README.md#debian-package) | `dpkg-buildpackage -b -us -uc`, then `sudo apt install ../specbar_*.deb` | `/usr/bin/specbar` |

Then, still in the clone, make a configuration file from the defaults:

```sh
mkdir -p ~/.config/specbar
test -e ~/.config/specbar/config.toml || cp examples/config.toml ~/.config/specbar/config.toml
```

The `test` leaves a file that you already have. Without a clone, the package has the same file in
`/usr/share/doc/specbar/examples/`. Edit the copy: at least `launcher.apps`, which is empty.
Every key is in the [configuration guide](configuration.md).

The workspace boxes need the [labwc fork](../README.md#requirements); without it everything else
works, with one list of windows.

## 2. Try it beside the running bar

In a terminal of your session, with the program's path from the table:

```sh
~/.cargo/bin/specbar        # or /usr/bin/specbar
```

Your bar stays. specbar appears beside it (next to a bar on the same edge) and both reserve their
room. Keep the configuration file open in an editor: each save shows at once. Messages go to the
terminal; [troubleshooting](troubleshooting.md) explains them. Stop it with Ctrl-C.

While both run, both show the tray icons, and the battery commands (`[battery]`) of specbar run
in addition to whatever your bar does at a low battery.

## 3. Find what starts your bar

Set `BAR` to the name of your bar's program, then look in the usual places:

```sh
BAR=waybar
grep -n "$BAR" ~/.config/labwc/autostart /etc/xdg/labwc/autostart 2>/dev/null
systemctl --user list-units --all "*$BAR*"
cat /proc/$(pidof -s $BAR)/cgroup; ps -o args= -p $(ps -o ppid= -p $(pidof -s $BAR))
```

- **A line in labwc's `autostart`:** the usual case. labwc reads `~/.config/labwc/autostart`, or
  `/etc/xdg/labwc/autostart` if you have none.
- **A systemd user service:** `list-units` shows it, and the `cgroup` line ends in its name.
- **A script** of your session: the last command names what started the bar. Edit the line there.

## 4. Make specbar start with the session

### Keep a copy of autostart

```sh
ls -l ~/.config/labwc/autostart
```

- **An ordinary file:** copy it, and edit it.
- **A symbolic link (`->`), or not writable:** it is managed somewhere else. Copy it all the same,
  but make the change at its source, the way you usually change it. Writing to the link's target
  by hand fails or is overwritten.
- **No such file:** if `/etc/xdg/labwc/autostart` exists, copy that to
  `~/.config/labwc/autostart` first, as your own file replaces it. Then edit yours.

The copy goes to your home directory, where it can always be written:

```sh
test -e ~/labwc-autostart.before-specbar || cp -L ~/.config/labwc/autostart ~/labwc-autostart.before-specbar
```

### Stop starting the old bar

Remove or comment out its line. For a systemd service instead:

```sh
systemctl --user disable NAME.service    # if it stays enabled for all users: mask NAME.service
```

### Start specbar

Add these lines to `autostart`, with the program's path from the table in step 1:

```sh
mkdir -p "$HOME/.cache"
"$HOME/.cargo/bin/specbar" >"$HOME/.cache/specbar.log" 2>&1 &
```

Give the full path: `~/.cargo/bin` is often not in labwc's `PATH`. The same holds for commands in
specbar's configuration, such as scripts in `~/.local/bin`: write `"$HOME/.local/bin/NAME"`.

**NetworkManager's applet** needs the newer tray protocol, so start it with `--indicator`:

```sh
nm-applet --indicator &
```

Then log out and in.

While it runs, specbar [reads its configuration again](configuration.md#changing-it-while-specbar-runs)
whenever it changes, and [starts again after a crash](troubleshooting.md#it-vanishes-or-comes-back-by-itself).

## 5. Check after login

- The bar is on every monitor, and a maximized window does not cover it.
- `cat ~/.cache/specbar.log` is empty, or you understand each line.
- With the fork: one box per workspace, and `echo $LABWC_IPC_SOCK` in a terminal is not empty.
- The launcher and your buttons start their programs.
- The tray shows the icons of the applications you expect, and their menus open.
- The battery and the volume show the right state; unplug the charger once.
- The clock is right, also after a suspend.

## Going back

Undo the change to `autostart`:

- **Your own file:** `cp ~/labwc-autostart.before-specbar ~/.config/labwc/autostart`
- **Managed elsewhere:** take your change back at its source. Do not copy over the link.
- **You had none before:** `rm ~/.config/labwc/autostart`

For a systemd service, `systemctl --user enable --now NAME.service` (after `unmask` if you masked
it). Then stop specbar, and start your old bar if it is not running:

```sh
pkill -x specbar
waybar >/dev/null 2>&1 &      # your bar's own command
```

The next login is as before. specbar leaves nothing else behind but `~/.config/specbar/`,
`~/.cache/specbar.log`, your copy of `autostart` and the program (`cargo uninstall specbar`, or
`sudo apt remove specbar`).
