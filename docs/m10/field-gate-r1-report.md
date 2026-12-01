# FIELD-GATE round 1

[ADR-0028](../adr/0028-a-frame-can-fork-in-release.md) requires cold and forked frames to leave live state intact.
[D147](../decisions.tsv) places the world check in `published()`, where every replay-progress writer obtains the live publisher.
The regression reads the watchdog's actual progress after a live `phase(Setup)` and again after a cold `phase(Line)`.

Before the gate, `cargo test --locked -p gui --lib cold_phase_preserves_live_replay_progress` failed with observed phase `Line`, expected `Setup`.
With the gate, both observations returned `Setup` and replay finished cleanly.
`cargo test --locked -p gui --lib field` passed all 63 tests both plain and with `GUI_COLD_CHECK=1`. The changed file passed rustfmt.
`cargo clippy --locked -p gui --all-targets -- -D warnings` passed on retry after concurrent edits to `interact.rs` compiled.
