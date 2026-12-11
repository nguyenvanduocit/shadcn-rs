# L2-COUNTS-B r1, Codex review (copied by the orchestrator)

FAIL — one IMPORTANT finding. Issue 96's change weakens the schedule referee. The live-versus-cold margin repro passed.

[IMPORTANT] crates/gui/src/layout/engine/cache.rs:516 — two schedules can run different layout questions and still
compare equal. `Passes::record` replaces `AtMost(10)` with `Exact(10)` before storing the key, so if each schedule runs
one of those questions and both answer 10, their `Passes` values are identical. The four-schedule referee
(typed_layout.rs:4243) compares those values directly, so with equal boxes and misses it accepts the substitution.
ADR-0039 rule 3 (:52) requires the questions that ran on each node to match across schedules. Within one trace,
recording both questions gives a run count of two and faults as intended; the failure is between traces, where each
holds only one run. Codex did not see a shipped scheduler make that substitution.

Fix: keep the original height kind in the recorded questions and in the probe traces used for schedule equality and
diagnostics. Apply `height_of` only when evaluating the per-height budget and the repeat rule. Add the two-trace repro
next to the existing one-trace test. The min-content probe path has the same lossy conversion (cache.rs:501).

Other scope, no finding:
- 95: full `Layout` of every node equals a fresh rebuild after 64 sequential edits. The edits combined a percent top
  margin and a negative bottom margin with changes to parent width, padding, block vs flow-root, the preceding
  sibling's height and float, and `clear` on the following block.
- 99: `place()` has one `None` exit; `accept()` rejects positioned cells before batching (grid.rs:640, 1493, 1652).
- The generator: pinned replays run with the extensions off, `blocks()` uses its own RNG, and the drop switch is
  testing-only and per thread.
- Cost: x1.0045 is a fair isolated comparison on a margin-free workload, but says nothing about end-to-end cost on
  margin-heavy trees.

## Repro (crates/gui/tests/poc_l2b_codex.rs, deleted)

```rust
use gui::layout::engine::{Bound, Passes};
use taffy::prelude::*;
use taffy::{LayoutInput, RequestedAxis, RunMode, SizingMode};

#[test]
fn schedules_that_ran_different_questions_are_distinguishable() {
    let count = |known| {
        let input = LayoutInput {
            run_mode: RunMode::ComputeSize,
            sizing_mode: SizingMode::InherentSize,
            axis: RequestedAxis::Both,
            known_dimensions: Size { width: Some(40.0), height: known },
            known_dimensions_are_definite: Size { width: true, height: true },
            available_space: Size {
                width: AvailableSpace::Definite(40.0),
                height: AvailableSpace::Definite(10.0),
            },
            parent_size: Size::NONE,
            vertical_margins_are_collapsible: Line::FALSE,
        };
        let mut p = Passes::default();
        p.record(&input);
        p.answered(&input, 10.0);
        assert_eq!(p.fault(Bound::Strict, false), None);
        p
    };
    let capped = count(None);
    let exact = count(Some(10.0));
    println!("AtMost trace {}  Exact trace {}", capped.questions(), exact.questions());
    assert!(capped != exact, "different schedule questions compare equal");
}
```

Output: `AtMost trace [B(=40 x =10) -> 10]  Exact trace [B(=40 x =10) -> 10]`, then
`different schedule questions compare equal` (FAILED, exit 101).
