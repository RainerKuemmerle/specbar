# Performance

Measured on 2026-12-24 on one machine (a small four-core x86-64 processor, Linux 7.0), in the headless labwc rig with
software rendering. Read them as sizes, not as benchmarks.

## Idle

One 1280x800 output, three windows, 200 seconds with no input and no event but the clock's
minute, after 30 seconds to settle. specbar ran a release build with the whole of
[examples/tint2.toml](../examples/tint2.toml) (commands replaced by `true`), two tray items, a
made-up battery and a private PulseAudio with a null sink. waybar 0.16.0 ran with its owner's
configuration against the same services, tint2 17.0.1 with the reference settings under
Xwayland.

| | wakeups | CPU time | RSS | PSS | private memory | threads |
|---|---|---|---|---|---|---|
| specbar | 8 | 10 to 14 ms | 11.7 MB | 8.8 MB | 8.5 MB | 1 |
| waybar | 63 | 17 ms | 57 MB | 34 MB | 11 MB | 14 |
| tint2 | 306 | 57 ms | 21 MB | 9.9 MB | 4.2 MB | 2 |

- **Wakeups** are voluntary context switches of all threads. specbar's are two a minute: the
  tick, and the compositor handing back the drawing buffer.
- **CPU time** is the scheduler's, over the 200 seconds. Starting up takes about 0.3 s of it in
  all for specbar.
- **RSS, PSS, private memory** are `VmRSS`, and `Pss` and `Private_Dirty` of `smaps_rollup`.
  PSS divides shared pages among their users, and another waybar and GTK programs were
  running, which lowers waybar's and tint2's share.
- The three are not equal in what they do: waybar read a real battery and showed no
  tray icons here; tint2 had no tray items or volume, and needs Xwayland, which is not counted.

## Release profile

`Cargo.toml` builds releases with full link-time optimisation, one codegen unit and stripped
symbols. `panic` stays `unwind`: a panic while decoding an icon is caught and costs that icon
only.

| | binary | RSS | PSS | build |
|---|---|---|---|---|
| Cargo's defaults | 12.8 MB | 13.0 MB | 10.1 MB | about 2 min |
| as set | 8.0 MB | 11.7 MB | 8.8 MB | about 3 min |

## Over time

One instance with the same configuration:

| | RSS | open descriptors | child processes |
|---|---|---|---|
| at the start | 11.5 MB | 20 | 0 |
| after 600 windows opened and closed, up to 124 at once | 12.0 MB | 21 | 0 |
| after a further 7 minutes, about 2000 random clicks, scrolls, windows, titles and battery, volume and tray changes | 14.1 MB | 21 | 0 |

Memory rose during the first half of the random input, while icons, characters of long and
foreign titles and popups were seen for the first time, and then stayed within 0.1 MB for the
last 1100 steps. A run of some minutes does not show what a week does.

In the same rig it also went through `labwc --reconfigure` with other workspace names and
numbers, two outputs going and coming with each kind of popup open, no output at all, scales from
1 to 3 and outputs from 1280x120 to 3840x2160, and the labwc IPC, the session bus, UPower and
the sound server leaving and returning in varying orders. It did not crash.

Method and scripts are recorded in
[specs/015-daily-driver](../specs/015-daily-driver/quickstart.md).
