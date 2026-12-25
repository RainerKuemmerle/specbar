# Checks

`cargo test` covers the protocol of sources and streams (every version, cuts, flipped bytes,
bounds), the devices and pending changes, the panel's layout and hit areas, and against the
made-up server of `tests/common/pulse.rs` both the client (`volume.rs`) and a running bar's
panel and microphone item (`volume_panel.rs`).

## Private servers in the rig (2026-12-25)

No hardware modules, no system bus, `PULSE_SERVER` naming only the private socket.

- PulseAudio 17: `pulseaudio -n` with two `module-null-sink`, two `module-null-source` and the
  native protocol. A `pacat` playing `/dev/zero` to a null sink stood for a program.
- PipeWire 1.6.2 and `pipewire-pulse`, with a configuration of only `support.null-audio-sink`
  nodes, **no WirePlumber**.

| Step | PulseAudio |
|---|---|
| Drag the slider, out of the panel, over the bar and back | followed, 0 to 100 %, ended on release |
| Wheel on the microphone's row | 100 to 90 % |
| Choose the other output | default changed, the stream moved |
| Choose the other microphone; both mute buttons | as clicked (`pactl`) |
| Arrows, held arrow, Home, End, `m`, Up, Down, Space | as documented |
| `pactl` volume; a sink loaded and unloaded while open | the panel followed |
| Escape, click outside, click on the icon | closed |
| Open mixer (stub) | ran once, panel closed |
| `module-loopback` from a null source | item appeared, tooltip, click muted and unmuted, gone after |
| `module-loopback` from a monitor | nothing |
| Server killed with the panel open, started again | panel and item gone, bar alive, then back |

PipeWire: lists, volumes, mutes read and set; the configured default sink and source were set
(`pw-metadata`), and the stream's target was written. Without a session manager nothing makes
that default effective or links a stream, so what WirePlumber then does is **not tried**.

Not tried: a sound card or real device, plugging in real hardware, a program that records
(nothing was recorded; so moving a program's recording stream only ran against the made-up
server), `pavucontrol`.

## Looks

Four edges at scales 1 and 1.5, default, Frappé and Latte; a list of eleven outputs with long
names, scrolled by the wheel. The Latte track was too faint with `selected`: now `grid`.

## Idle and memory, release build

Against the private PulseAudio, each over 65 s with a minute tick:

| State | Wakeups | RSS |
|---|---|---|
| clock only | 2 | 14100 kB |
| volume and microphone item, before any panel | 2 | 14112 kB |
| panel open, idle | 2 | 14388 kB |
| panel closed again | 2 | 14388 kB |

One thread. After 30 times opening and closing: the same 18 descriptors, 14512 kB.
