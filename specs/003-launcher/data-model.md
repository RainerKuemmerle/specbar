# Data model: Launcher

- **Entry** (desktop.rs): name (localized), exec (argument list after field codes), icon (name or
  path, optional), working directory (optional), terminal flag. Read once at startup.
- **Icon request**: name or absolute path, size in device pixels, colour adjustment. The cache maps a
  request to premultiplied pixels; at most 64 entries, the least recently used goes first. Names
  resolve to files through the theme chain.
- **Pending launch** (activation.rs): command, token object, deadline. Ends on `done` or timeout,
  whichever comes first; at most 8 at once, further clicks start without a token.
