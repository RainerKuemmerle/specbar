# Research

## How to talk to the sound server

The desktop runs PipeWire 1.6.2 with `pipewire-pulse`; PulseAudio 17 is installed too.

| Choice | Verdict |
|---|---|
| Own client of the native protocol | **Chosen.** Both servers. No dependency. Six requests; same pattern as `src/ipc/` |
| `pulseaudio` 0.3.2 (MIT, pure Rust) | Depends on mio, futures and thiserror. Its reader allocates what a length field says (up to 4 GiB), can overflow on a timestamp and `panic!`s on a full channel map: not fit for constitution II. Used as a reference for the field order only; no code copied |
| `libpulse-binding` | C library and `-dev` package in CI; its main loop has to be implemented on zruntime, with `unsafe` callbacks |
| `pipewire` crate | PipeWire only; bindgen; its own loop and object model |
| `pactl subscribe` child | A second process, text to parse that varies with version and locale, a process per change |

## What was seen on private servers (null sinks, no hardware)

- Both take `set-sink-volume` with unequal channels and report them back.
- PulseAudio accepts a client of the same user without the cookie (it checks the socket's
  credentials); `pipewire-pulse` does not ask. The cookie is sent if there is one.
- `pipewire-pulse` without WirePlumber knows a default sink once
  `pw-metadata 0 default.audio.sink` sets one.

## Protocol

Frames: five big-endian words (length, channel `0xffffffff` for commands, offset, offset, flags),
then a tagstruct. Commands: ERROR 0, REPLY 2, AUTH 8, SET_CLIENT_NAME 9, GET_SERVER_INFO 20,
GET_SINK_INFO 21, SUBSCRIBE 35, SET_SINK_VOLUME 36, SET_SINK_MUTE 39, SUBSCRIBE_EVENT 66.
Version 32 is announced, without shared memory; 13 is the least accepted (property lists).
Subscribed: sinks (0x1) and server (0x80).

## Which sink is "bluetooth"

Property `device.bus` = `bluetooth`, or a sink name starting `bluez`.

## The look

waybar: `{volume}% {icon}`, muted U+F026, icons U+F04C4 (a crossed-out speaker) and U+F04C3.
specbar: U+F057F, U+F0580, U+F057E (speaker with one to three waves), muted U+F0581, bluetooth
U+F0970; the number is optional, the tooltip has it.
