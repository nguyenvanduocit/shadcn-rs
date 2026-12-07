# Scroll — fix round 9. Reviews r9: Codex FAIL 3 (/tmp/m10/wavec-a-codex-r9.md; PoC code below), Opus FAIL 1 + plausibles/nits.
Rules: /tmp/m10/rules.md, AGENTS.md. Edit/Write only. Cite evidence.
FIRST STEP for every item: add the reviewer's PoC as a regression test and show it fails on current code. A PoC that passes now is reported back, not "fixed".

## Decisions
1. Replay pairs by identity, not by count (Codex I3 + Opus I1, both reviewers; architectural). Root cause: Follow assumes one take per platform input; live input is coalesced (held drag moves), dropped (Shown::Gone), or handled before the pipeline (F10/F12, resize-edge press). Rule: every platform input carries its platform sequence number (extend Numbering from wheels to all platform input; one counter); the UI records `obs take input <seq>` naming the LAST platform input the take covers, and `obs handled <seq>`/`obs dropped <seq>` for input handled without a take; Follow advances through the raw events up to that seq (coalescing exactly as the live window does), never one-per-take. At end of log Follow flushes what remains as live would. Logs with obs lines in tests/input_logs replay through Follow in every_input_log_replays_without_losing_scroll_at_60_120_and_144_hz (and replay_probe); logs without obs lines keep the display-clock path. Evidence: deterministic replay records nondeterministic choices by identity (rr / R2 record event ids, not counts).
   Tests: Codex top_release_after_two_coalesced_moves_is_replayed, Opus poc_follow_loses_the_click_after_coalesced_drag_moves (both logs are in the reports; adapt the log syntax to the new seq form, keep the scenario).
2. Motion belongs to a mount (Codex I1, PoC run: B ends at 40 instead of 0). The outbox take keeps the instance id; ScrollDelta carries it; the UI applies a delta only to the scroller whose current instance id matches; a delta for an instance no longer mounted is dropped (Chromium drops deltas for a scroll node whose ElementId is gone: property_tree.cc synced offsets are keyed by ElementId and cleared when the node leaves). The instance id identifies a mount: a fresh mount at the same (key, owner) gets a new id (mint through engine::unique_id, not derived from key). Fix ADR-0032 I4 text (Opus nit: the id is UI-painter state).
   Test: Codex remounted_list_does_not_take_previous_lists_wheel (code below).
3. Commit is linear in entries (Codex I2, measured 201 µs → 12,812 µs for 256 entries in 256 runs). One pass over the runs builds per-id aggregates (hash map reused across commits); no per-id scan of runs. Test: sparse-runs commit cost (Codex commit_cost_for_sparse_runs, below) as a count of run visits ≤ c·entries, not a timing.
4. Through(w) wait (Opus P1, Codex nit, Opus P2): measure the added latency of a click right after a wheel on the Headless/real path (frames or µs); state the bound in ADR-0032 and remove the stale "residual race / future remedy" text; the raced replay fixture must use a schedule that can happen live, or say why it is kept.
5. Nits: Scrolls::reach allocates a Vec per main frame while a container moves — reuse a buffer, add to the steady-frame allocation test; ScrollHandle::add accumulates `added` before clamping — clamp first (test); poke absorbing only y: debug_assert x is 0 for the vertical list, or absorb both.

## Codex PoCs
```rust
use gui::app::Scenario;
use gui::prelude::*;
use gui::{ScrollHandle, div, reactive::Signal, window::Input};
#[test]
fn remounted_list_does_not_take_previous_lists_wheel() {
    let stage = Signal::new(0u8);
    let a = ScrollHandle::new();
    let b = ScrollHandle::new();
    let mut s = Scenario::measuring(move || {
        let root = div().width(200.0);
        if stage.get() == 1 { return root.into_element(); }
        root.child(div().height(100.0).overflow_y(Overflow::Scroll)
            .track_scroll(if stage.get() == 0 { &a } else { &b })
            .child(div().height(1000.0))).into_element()
    }, 200, 100, 1.0).unwrap();
    s.check_cold(true);
    s.settle().unwrap();
    s.hover(50.0, 50.0);
    let old = || Input::Modifiers(Default::default());
    let hide = s.queue(old());
    let show = s.queue(old());
    assert!(s.wheel(40.0));
    s.act("remove A", || stage.set(1));
    s.handle(hide);
    assert!(s.last().nodes.iter().all(|n| n.scroll.is_none()));
    s.act("mount B", || stage.set(2));
    s.handle(show);
    assert!(s.last().nodes.iter().any(|n| n.scroll.is_some()));
    assert_eq!(b.offset().1, 0.0);
    s.send(old());
    s.settle().unwrap();
    assert_eq!((b.offset().1, s.presented().scroll[0].offset.1), (0.0, 0.0));
}
```
```rust
use gui::compositor::{Commit, WheelInput, WheelPhase, Wheeled};
use std::time::Instant;
#[test]
fn commit_cost_for_sparse_runs() {
    fn measure(n: u32, split: bool) -> u128 {
        let mut s = Scenario::measuring(move || {
            div().width(32.0).children((0..n).map(|_| div().height(8.0)
                .overflow_y(Overflow::Scroll).child(div().height(40.0)))).into_element()
        }, 32, n * 8, 1.0).unwrap();
        s.settle().unwrap();
        let seen = s.shown().seen();
        for i in 0..n {
            if split { s.wheel(0.0); let _cut = s.queue(Input::PointerLeft); }
            assert_eq!(s.compositor().wheel_input(WheelInput {
                point: (12.0, i as f32 * 8.0 + 3.0), delta: (0.0, 1.0),
                time: u64::from(i) * 1_000_000_000, precise: false,
                phase: WheelPhase::None, seen,
            }), Wheeled::Scrolled);
        }
        let c = s.compositor();
        let mut samples = Vec::new();
        for _ in 0..5 {
            let mut commit = Commit::default();
            commit.size = (32, n * 8); commit.scale = 1.0;
            let start = Instant::now(); c.apply(&mut commit);
            samples.push(start.elapsed().as_micros());
        }
        samples.sort(); samples[2]
    }
    let one = measure(256, false);
    let split = measure(256, true);
    assert!(split < 10 * one, "one run {one} us, 256 runs {split} us");
}
```
Codex replay log (private, compositor::replay tests):
"gui-input-log 2\nplatform other\nwindow 300 300 1\n0 move 150 100\n0.1 obs take input 0\n1 wheel lines 0 -1 none\n1.1 obs applied 1\n2 move 150 20\n2.1 obs cut 1\n2.2 obs take input 1\n3 down\n3.1 obs take input 1\n4 move 149 20\n5 move 150 20\n6 up\n6.1 obs take input 1\n6.2 obs take input 1\n7 obs grant 1\n7.1 obs take frame 1\n7.2 obs built 1\n7.3 obs commit 1\n" — top_and_list(); replay_observed; expect handle offset 0.
Opus replay log: same idea with down, three held moves (12.2/12.3/12.4), up, two takes; expected 0, predicted 40.

Files others edit now: F1 (engine.rs, reactive/*, component.rs, mailbox.rs, holder.rs, element.rs, interact.rs Interaction/Handles, tests/process_state.rs, tests/fork_doom.rs, primitives tooltip); clip review in progress (clip.rs, app.rs hover/converge, window.rs hover wake, compositor mod/thread/compose hover). Re-read before editing shared files; targeted edits only.
Checks: each fix fails without it (targeted revert of your own lines); fmt own files; clippy -p gui -p gui-display --all-targets -D warnings (note others'); gui lib filters plain and GUI_COLD_CHECK=1; layers/interaction/presented_routing; gui-display; primitives scroll_area; shadcn message_scroller.
Report: per item change + test + fails-without yes/no + measured numbers, files touched, command results, anything left.
