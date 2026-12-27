#!/bin/bash
# The full check of CLAUDE.md, faster and at low priority: format, clippy, then the test binaries
# JOBS at a time (2). Status 1 if anything failed; the logs are kept then.
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 1
logs=$(mktemp -d) failed=0
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}
if cargo fmt --check >"$logs/fmt" 2>&1; then echo "fmt ok"; else echo "FAILED: fmt"; failed=1; fi
if nice -n 10 cargo clippy --all-targets -- -D warnings >"$logs/clippy" 2>&1; then
    echo "clippy ok"
else
    echo "FAILED: clippy"; tail -20 "$logs/clippy"; failed=1
fi
if ! nice -n 10 cargo test --no-run --message-format=json 2>"$logs/build" >"$logs/json"; then
    echo "FAILED: the tests do not build"; tail -20 "$logs/build"; exit 1
fi
jq -r 'select(.profile.test == true and .executable != null).executable' "$logs/json" |
    sort -u >"$logs/binaries"
rm "$logs/json"
[ -s "$logs/binaries" ] || { echo "FAILED: no test binaries found"; exit 1; }
one() { nice -n 10 "$1" >"$2/$(basename "$1").log" 2>&1 || { echo "FAILED: $(basename "$1")"; exit 1; }; }
export -f one
xargs -P "${JOBS:-2}" -I{} bash -c 'one "$1" "$2"' _ {} "$logs" <"$logs/binaries" || failed=1
nice -n 10 cargo test --doc >"$logs/doc.log" 2>&1 || { echo "FAILED: doc tests"; failed=1; }
cat "$logs"/*.log | awk '/^test result/ { p += $4; f += $6; i += $8 }
    END { print p + 0 " passed, " f + 0 " failed, " i + 0 " ignored" }'
grep -hE '^test .* FAILED|panicked' "$logs"/*.log | head -20
if [ $failed = 0 ]; then rm -r "$logs"; else echo "logs: $logs"; fi
exit $failed
