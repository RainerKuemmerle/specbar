# Research

## Sources

The protocol was read from PulseAudio 17.0 (the version installed):
`src/pulsecore/native-common.h` (command numbers), `protocol-native.c` (`sink_fill_tagstruct`,
`source_fill_tagstruct`, `sink_input_fill_tagstruct`, `source_output_fill_tagstruct`,
`command_get_server_info`, `command_set_volume`, `command_set_mute`,
`command_set_default_sink_or_source`, `command_move_stream`, `command_subscribe`),
`tagstruct.h` and `tagstruct.c` (value tags), at
<https://github.com/pulseaudio/pulseaudio/tree/v17.0/src/pulsecore>. No code is copied.

## Messages

| Command | No. | Arguments |
|---|---|---|
| GET_SERVER_INFO | 20 | none; reply has default sink and then default source |
| GET_SINK_INFO_LIST, GET_SOURCE_INFO_LIST | 22, 24 | none; entries until the reply ends |
| GET_SINK_INPUT_INFO_LIST, GET_SOURCE_OUTPUT_INFO_LIST | 30, 32 | none |
| SUBSCRIBE | 35 | mask: sink 1, source 2, source output 8, server 0x80; it replaces the last one |
| SET_SINK_VOLUME, SET_SOURCE_VOLUME | 36, 38 | index, name (null), cvolume |
| SET_SINK_MUTE, SET_SOURCE_MUTE | 39, 40 | index, name (null), boolean |
| SET_DEFAULT_SINK, SET_DEFAULT_SOURCE | 44, 45 | name |
| MOVE_SINK_INPUT, MOVE_SOURCE_OUTPUT | 67, 68 | stream, device index (none), device name |

Events: facility in the low 4 bits (sink 0, source 1, sink input 2, source output 3, server 7),
type in the next two (new 0, change 0x10, remove 0x20).

A list has no lengths, so every entry is read to its end. What an entry holds depends on the
version negotiated, which is the smaller of ours (32) and the server's: property lists (13),
base volume, state, steps and card (15), ports (16), formats of sinks (21), of sources and the
volume of source outputs (22), port availability (24). The extra port fields of 34 are never
sent to us.

A source is a monitor if its `monitor_of` index is not "none".

## Which recording counts

Not those of a monitor source (that is what is played, not a microphone), not corked ones, and not
level meters: pavucontrol, GNOME Settings and KDE's mixer record from every source while open.
They are known by `application.id` (`org.PulseAudio.pavucontrol`, `org.gnome.VolumeControl`,
`org.kde.kmixd`) or, on PulseAudio, by the resample method `peaks`. A program is named by its
`application.name`, else its media name.

## Which streams move

Those with a client. A server's own streams (loopback, combine) have none and have their own
idea of where they play.

## The panel

A popup with a grab, as the calendar. A held button keeps the pointer on the surface it went
down on (the implicit grab), so a drag that leaves the panel goes on: checked in the rig.
Widgets are drawn with the scene's boxes and text; no toolkit.
