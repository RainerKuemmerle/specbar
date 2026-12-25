# Data model

- **Device** (output or input): index (identity, not reused by the server), name, description,
  volume per channel (1 to 32), muted, bluetooth, monitor (inputs only). At most 64 of each kind are
  kept; name at most 512 bytes (longer: left out), description at most 256.
- **Recorder**: the input it records from, the program's name, corked, level meter. At most 128; the name at most 256 bytes.
- **Snapshot**: the server's word after a whole cycle: default names, outputs, inputs, recorders.
  Only as much of it is filled as is wanted.
- **Change**: per device, a wanted volume and mute, shown instead of the server's until no write
  is in flight and a query sent after the last one is answered; dropped with the device or when
  refused. **Choice**: per kind, the default asked for, the same way.
- **Drag**: the device and kind whose slider is held. Ends with the release, the panel, the
  device or the default moving on.
