# Research: tray icons

## tint2 (measured in the rig, XEmbed icons from GTK, 42 px panel)

| | |
|---|---|
| no icon | an empty box, 11 px high (`2 * (border 1 + padding 5) - spacing 1`) |
| one, two icons | 36 and 61 px; icons 24 px at x = 9, 1 px apart |
| order | ascending by title (`alpha` above `zed`) |
| pointer | no hover or pressed effect of its own |

## Coexistence with another watcher

The name is requested without `DO_NOT_QUEUE` and without allowing replacement: the bus hands it
over when the owner goes, with no race and no polling. Meanwhile specbar registers as a host with
the owner and follows its signals. After taking over, the known items are kept; applications
register again by themselves when the name changes hands, and a second registration is ignored.

Registry entries are `name` or `name/path`, as KDE's and waybar's watchers list them.

## Where to connect

`DBUS_SESSION_BUS_ADDRESS`, else `$XDG_RUNTIME_DIR/bus` if it exists. Not zbus's own default,
which guesses `/run/user/UID/bus`: a test with an empty environment would reach the live bus.

## Properties

One `GetAll` per change, deserialized straight into typed fields. A generic value would box every
byte of a pixmap. If `GetAll` or one odd type fails it, each property is read by itself.
zbus accepts messages up to D-Bus's limit of 128 MiB and the bar cannot set a lower one: a
hostile item can make it allocate that much for a moment. Everything kept is bounded.

Signals (`New*`, `PropertiesChanged`) only mark an item stale. One read per item runs at a time,
with at least 50 ms between two, so a spinning icon or a flood costs no more than that.

## Coordinates

A Wayland client does not know global positions. The bar passes the pointer's position on its
output, which equals the global one for a left bar on an output at the origin. Most applications
ignore it.

## Scroll direction

Implementations disagree (KDE: positive is up; libayatana-appindicator: positive is down).
specbar does what waybar does: one notch is 1, positive downwards.

## Activation token

`ProvideXdgActivationToken(token)` (KDE, and Qt and Ayatana items that support it) is called
before `Activate` and `SecondaryActivate`, with a token made for the click. Items without the
method answer with an error, which is ignored.
