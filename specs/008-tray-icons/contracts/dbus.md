# What specbar offers on the session bus

`org.kde.StatusNotifierWatcher` at `/StatusNotifierWatcher`, version 0 of the KDE interface:
`RegisterStatusNotifierItem(s)`, `RegisterStatusNotifierHost(s)`, properties
`RegisteredStatusNotifierItems`, `IsStatusNotifierHostRegistered`, `ProtocolVersion`, signals
`StatusNotifierItemRegistered`, `StatusNotifierItemUnregistered`,
`StatusNotifierHostRegistered`. Registry entries are the bus name followed by the object path.

As a host it owns `org.kde.StatusNotifierHost-PID`.

The interfaces are others'; specbar defines no protocol of its own.
