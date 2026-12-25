# In-depth review

**Asked for:** "Do an in depth review. Including security, CPU and RAM usage. Fix found issues."

The whole program after M18. What comes from outside is taken for hostile: any program of the
session can reach the bar over D-Bus, some of them sandboxed. Findings are reproduced, fixed and
tested; nothing changes for a user except where a finding needs it. This is a review with fixes,
so plan and tasks are this one file.

## Findings, fixed

1. **A small SVG stops or crashes the bar** (security). Masks, clip paths, patterns or markers
   that each use the one before twice take 2^n steps; a pattern of 40000 pixels a side asks for
   6 GB. A tray item only has to name the file. Reproduced in the rig: the bar answered no click any
   more, or ended with a failed allocation. usvg hangs while parsing some of them, so looking at the
   parsed tree is not enough, and a thread can be neither stopped nor limited.
   *Fix:* `src/icons/helper.rs`, the same program as a process with limits of 1 s and 512 MB. The
   bar waits for it, 2 s at most, and gives it no more than a tenth of its time after a burst of
   5 s. Test: `tests/svg_helper.rs`.
2. **Every change of a tray item searched for its icon again** (CPU). A name that is in no theme,
   which is common for applications that send pixels too, cost about 18,000 looks at files, and an
   icon directory of the item's own up to 4000. Ten titles a second took 37 % of a processor.
   *Fix:* what was found is kept (`themed::Found`). The first attempt, commit b5401eb, kept only the
   second kind and its message gives that the whole blame; measuring again showed no gain.
   Finding 6 then moved the answer about the theme to `Icons::has`.
3. **A player shown twice** (race). One that takes a second name while the bar starts left a copy
   that no longer followed it. Found by a failed test run. Fixed in 2d52987, with a test.
4. **A file could become a FIFO between the look and the opening** (security), which waits for a
   writer. By reading the code; the gap is too short to hit on purpose, so there is no test of it.
   *Fix:* opened without waiting and looked at again.
5. **A full layout for every motion of the pointer** (CPU), also within one item. Now only when the
   item under it changes.

6. **The application menu took half a second to open, every time** (CPU). Found when the maintainer
   asked whether icons are cached. The pictures were, but not whether the theme has an icon: some
   115,000 looks at files per opening, most in directories that do not exist.
   *Fix:* `Themes` knows for a minute which directories there are, and `Icons::has` remembers its
   answers as long. A newly installed icon in a new directory may therefore show a minute late.

## Looked at and left

- About 100,000 D-Bus signals a second cost a quarter of a processor. The bar stays usable, and
  the sender and the bus pay more.
- While a hostile SVG is given up the bar stands still for about a second.
- SVG files of installed themes are drawn in the bar itself: who can write there has won already.
- Menu labels keep characters that change the direction of text; tooltips drop them.
- Three panels (calendar, volume, script) open their popup with much the same 60 lines.
- `cargo deny`: no known problem in the crates; some are there in two versions.
- No `unsafe` in `src/`. One `expect` outside tests, on data compiled in.

## Not checked

A session of days, real suspend, real sound and battery hardware, other compositors, and the
example scripts beyond reading them. No fuzzer was run.
