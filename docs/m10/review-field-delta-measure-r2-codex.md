# FIELD-DELTA-MEASURE r2, Codex verify (copied by the orchestrator)

FAIL. F1–F4 are FIXED. The F1 fix introduced one new IMPORTANT finding, which Codex reproduced.

| Finding | Result | Evidence |
|---|---|---|
| F1 | FIXED | `a_window_first_numbered_by_its_session_allocates_nothing` ok. The first and later warm windows are numbered with 0 allocations. |
| F2 | FIXED | `frame ends 11.0 us, commit ends 11.0 us`, `render starts 11.0 us`. |
| F3 | FIXED | The r1 check passes on all 505 frames of fixture A. Frame 14: build 24,795,180 ≥ Build ops 24,783,346 ns. |
| F4 | FIXED | `the_run_twice_judgement_catches_one_changed_character_of_a_blob` ok. |

**F1 allocation detail.** The test is D300: telemetry on minus telemetry off, for the same interaction. It was run
twice:

```
on =[13, 12, 12, 14, 13, 12, 12, 12]
off=[13, 12, 12, 14, 13, 12, 12, 12]
```

The difference is 0 on every interaction. The 13 and 14 totals are the same with telemetry off, so they are outside
F1's claim.

## NEW [IMPORTANT]: one live window gets two numbers in one feed

The fix stores the window number in the window's profile state. Turning the profile off and on calls `Field::clear`,
which forgets the number, while the attached pool keeps its counter. On the next frame the same window gets a new
number. The wire contract (tools/fixtures/field/README.md:59) promises that a number is kept while the window lives.
The number is assigned at crates/gui/src/profile/wire.rs:698.

```rust
#[test]
fn a_pause_keeps_the_same_window_in_the_same_feed() {
    let mut s = gui::Scenario::measuring(|| gui::text("warm"), 160, 80, 1.0).unwrap();
    s.settle().unwrap();
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    let mut windows = Vec::new();
    for step in 0..2 {
        if step == 1 {
            gui::profile::enable(false);
            gui::profile::enable(true);
        }
        s.frame("same").unwrap();
        feed.drain(|block, _| windows.push(u16::from_le_bytes([block[2], block[3]])));
    }
    assert_eq!(windows, vec![1, 1], "same live window, same attached feed");
}
```

Output: `left: [1, 2] right: [1, 1]` FAILED.

Fix: keep each live window's session number while the profile is paused, including across a window switch made
while the profile is off. A newly attached pool may start numbering again from the beginning.
