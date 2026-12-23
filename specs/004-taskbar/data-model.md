# Data model

**Window** (`windows.rs`): `id` (never reused), `app_id` (≤ 256 bytes), `title` (≤ 1024 bytes),
`maximized`, `minimized`, `activated`, `parent`. At most 256; further ones are dropped.
Changes are collected and applied at the protocol's `done`; a window is listed from its first `done`.

**Task** (what a box draws): window id, icon name, `Normal | Active | Minimized`. Order: lower-case
app id, then id. Listed windows with a listed ancestor are folded into it; the ancestor is `Active`
when it or a descendant is activated. Parent chains are followed at most 256 steps.

**Last active**: the listed task that was active most recently; it chooses the page.

**Application index** (`apps.rs`): per `.desktop` file its name, `Icon` and `StartupWMClass`;
at most 4096 files of 1 MiB, subdirectories two deep; the directories' modification times.
