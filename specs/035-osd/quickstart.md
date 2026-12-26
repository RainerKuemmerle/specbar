# Quickstart: On-screen display

In the headless rig (`scripts/headless-labwc.sh`), with `target/debug/examples/fake_pulse`, a
made-up directory as `SPECBAR_BACKLIGHT_DIR` and `[osd] show` naming all three. Change levels
by writing to the fake server and the directory.

## Checked on 2026-12-26

- Volume, mute, 130 %, 0 %, microphone mute and brightness in `default`, Frappé and Latte, with
  the bar on the left and at the bottom, at scales 1 and 1.5: readable, edges sharp, centred in
  what the bar leaves, 60 px above a bottom bar.
- A right click in the middle of the display opens the compositor's menu: the pointer goes
  through.
- A drag on the volume panel's slider shows nothing; a change from outside right after does.
- `monitor` naming the second of two outputs: shown there only; unplugged while shown, the bar
  keeps running and the next change shows on the first.
- Wakeups without a clock on the bar, six spans of 7 s: none, with the display off and with it
  on and hidden.
- Memory (release build, VmRSS / RssAnon): off 16.2 MB / 1704 kB; on, never shown 16.5 MB /
  1708 to 1724 kB; on, shown and gone 16.65 MB / 1828 to 1844 kB.
- Release binary: 9 375 368 bytes before, 9 445 288 after.

Not tried: real keys, sound card, backlight, two real monitors, a lock screen.
