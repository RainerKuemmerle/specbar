# Performance

Measured on 2026-12-24 on one machine (a small four-core x86-64 processor, Linux 7.0), in the headless labwc rig with
software rendering. Read them as sizes, not as benchmarks.

## Idle

One 1280x800 output, three windows, 200 seconds with no input and no event but the clock's
minute, after 30 seconds to settle. specbar ran a release build with the whole of
[examples/tint2.toml](../examples/tint2.toml) (commands replaced by `true`), two tray items, a
made-up battery and a private PulseAudio with a null sink. waybar 0.16.0 ran with a configuration
of its own, against the same services, tint2 17.0.1 with the reference settings under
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

## Since the restart after a crash

The bar now runs as the child of a second process of its own, which only waits for it. The
tables here are from before that. Measured again on the same machine, the old build against the
new one in turn (every module but the workspaces, two tray items, made-up battery and sound
server):

| | wakeups in 180 s | CPU in 180 s | RSS | PSS | private dirty |
|---|---|---|---|---|---|
| before: one process | 6 | 10 ms | 15.5 MB | 12.8 MB | 1.8 MB |
| now: the bar | | | 15.3 MB | 11.8 MB | 1.8 MB |
| now: the waiting process | | | 4.6 MB | 1.5 MB | 0.5 MB |
| now: both | 6 | 10 ms | | 13.3 MB | 2.3 MB |

The waiting process has one thread and did not wake once while the bar ran. It costs about
0.5 MB of memory. RSS of the two cannot be added, since they share the program's code.

## Since themes, scripts, brightness and keep-awake

Without any of the new items the bar does nothing more than before: the build from before them
and the one with them, side by side with launcher, taskbar, tray and clock, each woke 8 times in
200 seconds and used about 3.5 ms of CPU; RSS was 15.9 and 16.2 MB, and the binary grew from 8.3
to 8.7 MB. Brightness and keep-awake are event driven. A script costs what its command costs,
and one with an `interval` wakes the bar each time it has run.

## The media item

Measured on 2026-12-25 in the same rig: a release build twice side by side, one with only the
clock, one with the media item and the clock, 180 seconds each time.

| | wakeups in 180 s | CPU in 180 s | RSS | PSS | private dirty |
|---|---|---|---|---|---|
| clock only | 6 | 1.5 ms | 14.4 MB | 6.3 MB | 1.6 MB |
| media item, no player | 6 | 1.7 ms | 15.0 MB | 6.8 MB | 1.6 MB |
| media item, one paused player | 6 | 1.6 ms | 15.0 MB | 6.8 MB | 1.6 MB |

The item wakes nothing while no player says anything. A player that reports changes wakes the bar
for each of them. PSS is lower than in the tables above since the two bars share the program.

## Under load

Measured on 2026-12-25 during the in-depth review, processor time of the bar in 5 seconds, before
and after its changes. 40 windows, a tray item, a player and a made-up sound server; the machine
was in other use too, so small differences mean nothing.

| | before | after |
|---|---|---|
| the pointer moves within one task, 125 times a second | 24 ms | 12 ms |
| a window changes its title 10 times a second | 4 ms | 4 ms |
| a tray item changes its title 10 times a second | 25 ms | 26 ms |
| the same, with an icon name that is in no theme and a large icon directory of its own | 1918 ms | 32 ms |
| the volume changes 200 times a second | 123 ms | 89 ms |
| about 100,000 D-Bus signals a second for the tray or the player | 0.9 to 1.4 s | 1.2 to 1.4 s |

Clicks were answered as fast as when idle in all of these but the first, where the rig cannot
click. Idle, old and new build side by side for 180 seconds: 5 and 6 wakeups, 3.6 and 3.7 ms.

Opening the application menu took 736 ms of processor time the first time and about 500 ms each
time after that, during which the bar stood still. It now takes about 130 ms the first time and
4 to 5 ms when opened again within a minute.

An SVG icon that a program names by its path is drawn by a process of its own, which takes about
7 ms instead of 3, once for each icon and size.

636 random steps in four and a half minutes (windows, reloads with another language, popups,
colours, scales, an output going and coming, the sound server and the player leaving): RSS from
16.7 to 17.3 MB in the first 40 seconds and level from then on, 20 to 23 descriptors, no child
process left. An hour of the same, 9002 steps: 16.4 MB at the start, 17.1 MB after half a minute and
17.1 MB at the end, with the same counts of descriptors and processes.

Another hour with the version before the first release, 8629 steps, also with 718 openings of the
application menu, a script whose translations kept changing and 115 losses of the sound server:
16.3 MB at the start, 16.8 MB after half a minute, 16.9 MB at the most. Memory of its own
(private and dirty) went from 8.2 MB after half a minute to 8.3 MB at the end. 21 to 25
descriptors, no child process left, one thread.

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
