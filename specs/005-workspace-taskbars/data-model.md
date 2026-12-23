# Data model: M4

- **Workspace**: `id` (never reused), `name` (≤ 256 bytes), `coordinates`, `active`, `hidden`.
  At most 64. Changes apply at the manager's `done`; a structural change (which, names, order)
  advances the **epoch**.
- **Window** (M3) gains `place`: `Pending` (not covered by a reply) → `Unlisted` (current box) or
  `On(workspace)` or `Sticky`; back to `Pending` when the IPC is lost. And `used`, a stamp of its
  last activation.
- **Tree**: for each handle id of this process: workspace (name, position among equal names),
  sticky; and whether any window was listed at all.
- **Stamp** of a request: highest window number known, workspace epoch.
- **IPC state**: `Off` (no address) | `Starting` (first connection, no tree yet) | `Up` | `Down`.
- **Boxes shown** iff workspaces are listed and (`Starting`, or `Up` without mismatch).
- **Box**: workspace id, current, tasks (placed there or sticky), page anchor.
