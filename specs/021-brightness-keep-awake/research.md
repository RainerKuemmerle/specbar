# Research: Brightness and keep-awake

## Change events
Decision: inotify on `actual_brightness`. In Linux 7.0, `backlight_generate_event` (both for
writes and for hotkeys reported by `backlight_force_update`) calls `sysfs_notify` on that file,
and `kernfs_notify` raises `FS_MODIFY`. Alternative: the udev netlink socket, emitted by the same
function; rejected because a test cannot send such events. Not checked on real hardware.

## Setting
logind's `Session.SetBrightness` on `/org/freedesktop/login1/session/auto`. Writing sysfs needs
root or a udev rule.

## Inhibitors (labwc `src/idle.c`, wlroots `types/wlr_idle_inhibit_v1.c`)
labwc inhibits while any inhibitor object exists, whether or not its surface is visible. wlroots
destroys an inhibitor with its surface. So: one inhibitor per bar, which also follows the
protocol for compositors that look at visibility. With no enabled output there is no bar.
Alternative: one on a never-mapped surface, which would survive that, but the protocol lets a
compositor ignore it.
