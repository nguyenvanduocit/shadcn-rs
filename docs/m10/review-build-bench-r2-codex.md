# BUILD-BENCH round 2 verification

- **F1 — FIXED.** Lines 179–184 defer signal handling until the loop PID is recorded. Lines 193–200 signal the groups before the best-effort stop-file write and wait for cleanup. With the stop-file parent absent, `--selftest-bg` terminated itself. Afterwards, `pgrep -g` returned 1 for both reported groups (3736 and 3737).
- **F2 — FIXED.** While the self-test held the lock, a second invocation refused to start and identified the running holder, PID 3708. The lock was gone after the first invocation exited. The atomic acquisition at `tools/buildbench.sh:225` precedes target cleanup and timing-file access.
- **F3 — FIXED.** Lines 99–101 unset all four Cargo routing overrides before invoking Cargo. With an inherited `CARGO_BUILD_BUILD_DIR=other`, the cold dry run reported dropping the override and selected distinct keys for the measured build and both background builds.
- **F4 — CHANGED.** The accepted disposition assigns age-based pruning to the Cargo wrapper. Its sweep can still delete a sibling with a stale `.used` marker. The current threshold at `tools/bin/cargo:46` is one day. This remains a wrapper side effect and is outside the accepted BUILD-BENCH fixes.
- **F5 — FIXED.** Dry runs with the root set to `/tmp` and to the checkout both stopped at root validation, before lock creation. Lines 105–113 validate the physical root, and lines 116–122 require the resolved parent and exact basename to match before deletion.

PASS
