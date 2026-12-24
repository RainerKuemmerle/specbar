# Research: Calendar

## Names of months and days, and the first weekday
- **Decision**: the `pure-rust-locales` crate (MIT or Apache-2.0, no dependencies, no `unsafe`):
  glibc's `LC_TIME` data for all its locales as Rust constants.
- **Rationale**: the same names and `first_weekday` as `date` and Qt on glibc; works whether or
  not the locale is generated or installed; the same in CI. Cost: the data of all locales is in
  the binary (measured in quickstart.md); pages of it that are never read are not resident.
- **Rejected**: `nl_langinfo_l` (`unsafe`, needs `setlocale`-style state and a generated locale); parsing `/usr/share/i18n/locales` (not installed
  everywhere); ICU4X (far larger).
- `alt_mon` is preferred to `mon`: where they differ it is the name that stands alone.

## Time zones
jiff reads `/usr/share/zoneinfo` (or `$TZDIR`) on Linux; its bundled copy is Windows only.
Without the database only `UTC` can be named, so another name is a configuration error. The
system's zone is read from `/etc/localtime` as before and needs no database.

## Clipboard
`wl_data_device_manager`: a `wl_data_source` set as selection with the serial of the click, while
the bar has the keyboard through the popup's grab. The bar serves it until `cancelled`. Writes to
the receiver's descriptor are non-blocking; what does not fit waits on the loop, with a deadline
and a bound on how many wait. The device also announces other clients' offers while the bar has
the keyboard; they are destroyed at once.

## Midnight
The clock already wakes on every minute boundary while a bar shows it, on a `CLOCK_REALTIME`
timer that also fires after a suspend and when the clock is set, and a calendar is only open on a
bar with a clock. So the open calendar compares the day on each tick; no second timer.

## The reference program
It is GPL-3 and specbar MIT: it is read for what it does, and no code is copied.
