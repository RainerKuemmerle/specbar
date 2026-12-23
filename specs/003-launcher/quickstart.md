# Manual verification: Launcher

All in `scripts/headless-labwc.sh` with stub desktop files; never the real applications.

1. **Geometry**: run specbar and tint2 with the same three entries (copies whose `Exec` is a stub),
   compare screenshots pixel by pixel.
2. **Pointer**: hover and hold on an icon with `vpointer`; screenshot.
3. **Start**: click; the stub records arguments, environment, parent and process group; `ps` shows
   no zombie.
4. **Focus**: the stub runs `examples/activate`, which loses focus and takes it back with its token;
   without a token it stays unfocused.
5. **Scales**: 1.25 and 2; screenshots.
6. **Memory**: `VmRSS` of the bar before and after this feature.

## Results

(recorded after implementation)
