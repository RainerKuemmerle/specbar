# Research: libraries and event loop

Versions, licences and dates checked against crates.io on 2026-12-23. All are MIT-compatible.

## Event loop and D-Bus

**Decision**: `zruntime` (MIT) as the only loop, with `zbus` 6.8 (MIT) on it.

**Rationale**: zbus 6 replaced async-io with zruntime, which is driven by whichever thread is in
`block_on`. Running everything in that call gives one thread and one wait, with D-Bus needing no
glue. zruntime also has signals and timers and can watch any descriptor (Wayland, IPC socket,
timerfd, inotify). Async code also suits the framed IPC reads and reconnect backoff of M4.

**Risk**: zruntime (first release 2026-10) and zbus 6 are young and move quickly. `Cargo.lock` pins
them. If zruntime disappoints, zbus accepts another runtime through `connection::Builder::runtime`,
so a calloop adapter is possible; only the loop and startup code would change.

**Rejected**:

- `calloop` + zbus: zbus's I/O would run on a second thread (zruntime's helper), or need a
  `zbus::runtime::traits::Runtime` adapter that bridges a `Send + Sync` trait to calloop's
  single-threaded handle.
- `zbus` 5 (async-io): always a reactor thread of its own.
- `tokio`: larger, and nothing here needs it.
- `dbus` (libdbus): C library and `-dev` package, lower-level API for serving the tray watcher.

## Wayland (M1 onwards)

**Decision**: `wayland-client` 0.31 now. From M1 `smithay-client-toolkit` 0.21 with
`default-features = false` (no calloop, no xkbcommon) for layer-shell, outputs, SHM, pointer,
popups and xdg-activation; `wayland-protocols` (viewporter, fractional-scale, ext-workspace-v1,
cursor-shape) and `wayland-protocols-wlr` (foreign-toplevel). All MIT.

**Rejected**: GTK with gtk-layer-shell (heavy, C); `wayland-client` alone (much boilerplate for
outputs, buffers and popups).

## Rendering and icons (M1, M2)

**Decision**: `tiny-skia` 0.12 (BSD-3-Clause) into SHM buffers; it also loads PNG. `resvg` 0.51
(Apache-2.0 OR MIT) for SVG; it renders onto the same tiny-skia version.

**Rejected**: cairo (C); GPU rendering (no need at 42 px, costs memory).

Icon theme lookup is decided in M2: `freedesktop-icons` 0.4 (last released 2025-04) against a small
own implementation.

## Text (M1)

**Decision**: `cosmic-text` 0.19 (MIT OR Apache-2.0): finds installed fonts by family name, shapes,
falls back and rasterizes, all in Rust.

**Rejected**: `fontdue` (no font lookup or shaping); `fontdb` + `swash` (cosmic-text already
combines them with shaping and fallback); pango (C). Measure its memory use in M1.

## Time (M1)

**Decision**: `jiff` 1.x (Unlicense OR MIT): strftime formats and the system time zone database.
Wake-ups come from a `CLOCK_REALTIME` timerfd with cancel-on-set (via `rustix`).

**For M1**: jiff caches the system zone for 5 minutes and its reset is private. To be correct at
once after a zone change, watch `/etc/localtime` and load the zone from that file.

**Rejected**: `chrono` (heavier local zone handling), libc `strftime` (`unsafe`).

## Tray, battery, config

- SNI and dbusmenu (M6), UPower (M7): own proxies and interfaces on `zbus`. The `system-tray` crate
  was rejected because it requires tokio.
- Config (M1): `toml` 1.x with `serde` (MIT OR Apache-2.0).

## CI

GitHub-hosted `ubuntu-latest` with the preinstalled rustup. No system packages: every dependency
is pure Rust (plus libc).
