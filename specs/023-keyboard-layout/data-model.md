# Data model

- **Layouts** (from `GET_INPUTS` or an event): the names (at most 32, each at most 256 bytes; null
  is empty) and the active index. Taken from the first keyboard that has a layout. Shown only with
  two or more names and an index among them.
- **Client state per connection**: which subscriptions are wanted (windows, layouts), which replies
  are awaited, whether `input` is supported; one command in flight and at most one step waiting,
  which a newer one replaces.
  are awaited, whether `input` is supported; one command in flight and at most one step waiting.
- **Registry**: description to layout name, from files of at most 4 MiB, read once when the first
  name is needed, again after a
  reload of the configuration.
