# Checks

`cargo test` covers the protocol (cuts, flipped bytes, absurd lengths), the arithmetic, and,
against the made-up server of `tests/common/pulse.rs`, the connection (garbage, huge and cut
frames, unknown messages, silence, disconnects, a restart, a removed device), one write at a time,
and a running bar's wheel and buttons.

## Real servers, private, in the rig (2026-12-24)

Started inside `scripts/headless-labwc.sh`, with their own `HOME` and runtime directory and no
system or session bus. Neither can reach hardware:

- PulseAudio 17: `pulseaudio -n` (no default script) with two `module-null-sink` and
  `module-native-protocol-unix socket=DIR/native`.
- PipeWire 1.6.2 and `pipewire-pulse`, each with a configuration of its own that creates two
  `support.null-audio-sink` nodes; **no WirePlumber**, which is what has the ALSA and bluetooth
  monitors. `pw-metadata 0 default.audio.sink` names the default.

Both behaved the same (`pactl` on the private socket read back):

| Step | Result |
|---|---|
| Sink at 40 % / 20 %, three notches up | 55 / 28 |
| One notch down | 50 / 25 |
| 30 notches up at once | 100 / 50, no jump back |
| 40 notches down, then four up | 0 / 0, then 20 / 10: the balance returns |
| Middle click twice | muted, unmuted |
| Left click (stub command) | ran once |
| 130 % set by `pactl`, notch up, notch down | 130 unchanged, 125 |
| Other default sink, then `pactl` volume on it | icon and tooltip followed; the old sink untouched |
| Server killed and started again | volume hidden, then back; bar alive, one message |

Not tried: a sound card, real speakers or headphones, a bluetooth device (only the fake
server's), `pavucontrol`, WirePlumber.

## Looks, with the made-up server

`target/debug/examples/fake_pulse SOCKET`, two outputs, scales 1 and 1.5: low, medium, high,
muted (dim) and bluetooth glyphs; tooltip "Built-in Audio Analogue Stereo / 45%, muted"; the
tooltip stays and updates while the wheel turns; `percentage = true` puts the number below.
At 15 and 18 pt the glyphs looked small in the bar (the Mono font squeezes them): default 20 pt.

## Idle and memory, release build (2026-12-24)

In the rig, against each private real server, over 65 s with a minute tick in it:

| Bar | Wakeups | RSS (PulseAudio / PipeWire run) |
|---|---|---|
| clock only | 2 / 2 | 9908 / 9968 kB |
| button, volume, clock | 2 / 2 | 10440 / 10348 kB |

One thread both times. Without any server the bar tries to connect again after 100 ms, doubling
to 30 s; that is the only repeated wakeup the volume adds.
