# Data model: App menu

- **Listed entry** (`desktop`): what `load` gives (name, exec, icon, path, terminal), plus generic
  name, keywords, category.
- **Apps list** (`appmenu`): listed entries sorted by name, each with its search text. Built on
  demand, dropped when a directory changes.
- **Tree** (`appmenu`): a root `Entry` with categories and session entries. Entry id → what it
  does: start application n, or run a session command.
- **Search**: query → root `Entry` with the matches, best first, at most 200.
- **Menu source** (`wayland/app/menu`): a tray item's key, or the application menu (query, list,
  commands).
