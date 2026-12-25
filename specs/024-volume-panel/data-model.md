# Data model

- **Device** (output or input): index (identity, not reused by the server), name, description,
  volume per channel, muted, bluetooth, monitor (inputs only).
- **Recorder**: the input it records from, the program's name, corked, level meter.
- **Snapshot**: the server's word after a whole cycle: default names, outputs, inputs, recorders.
  Only as much of it is filled as is wanted.
- **Change**: per device, a wanted volume and mute, shown instead of the server's until no write
  is in flight and a query sent after the last one is answered; dropped with the device or when
  refused. **Choice**: per kind, the default asked for, the same way.
- **Drag**: the device and kind whose slider is held. Ends with the release, the panel, the
  device or the default moving on.
