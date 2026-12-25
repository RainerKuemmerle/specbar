# Manual checks

Headless rig; results are recorded below.

1. Old and new binary draw the same pixels at 42, in several configurations, edges and scales.
2. Sizes 24, 32, 42, 56, 72; all edges' directions; scales 1, 1.25, 1.5; all items.
3. `[[monitor]]` with another size on a second output; change the file while running.
4. Many tasks at 24 and 72: shrink, then `+N`.

## Results

2026-12-25, headless labwc, debug builds; the old binary is that of 36360ad.

1. 15 pairs of old and new screenshots (30 pictures) of seven configurations, some at the scales
   1, 1.25 and 1.5: 0 differing pixels in each. One of them has `size = 56` with every size set,
   as the example had them. The open volume panel: 0 differing pixels too. The review repeated
   it with one more configuration, a real user's, with a made-up battery: 0 differing pixels.
2. All five sizes, vertical and horizontal, at the three scales, looked at in pictures: nothing
   overflows across the bar. At 24 and 32 the clock's date takes two lines. In a thick vertical bar
   with every module the last ones are cut off at the end of the screen.
3. Two outputs with bars of different size, changed while running: each follows its own.
4. At 24 and 72 the tasks shrink, and then `+N` appears.

fmt and clippy pass. Six test rounds passed, four of them with three test binaries in parallel.
Two earlier rounds failed because `docs/images/sizes.png` was missing while it was made anew.
The review ran two more rounds: 498 tests passed in each.

Not checked: sizes below 24 beyond the unit tests, a real screen, and fonts other than DejaVu and
Ubuntu Mono.
