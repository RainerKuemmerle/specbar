# Data model

**Item** (published by the tray to the bar): `id` (never reused), `title`, `tooltip` (title,
description), `status` (passive, active, needs attention), icon and attention icon and overlay,
each a theme name and/or one image, `theme_path`, `menu` (object path), `item_is_menu`.

| From the bus | Bound |
|---|---|
| items | 64; further registrations are refused |
| bus name, object path | 255 bytes, valid as such |
| title, id, tooltip title | 256 characters |
| tooltip description | 1024 characters |
| icon name, theme path | 4096 bytes |
| pixmap | sides 1..=512, length = 4 * width * height, the 8 largest usable, 4 MiB together |
| directory search | 4 levels, 4000 entries |
| file | as all icons (PNG, SVG; 4 MiB, 1 MiB) |

**Life of an item**: registered → owner known → properties read (shown, unless passive) →
re-read on signals → removed when its name loses its owner, another watcher unregisters it, or
the connection is lost.

**Role**: watcher (name ours), host of another watcher (name theirs), or in between while the name
has no owner.
