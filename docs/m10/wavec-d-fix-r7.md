# Wave C (d) clip tree — fix round 7 (root cause; no round cap for important). Reviews r6: Codex FAIL 7 (/tmp/m10/wavec-d-codex-r6.md), Opus FAIL 1 (= Codex 3) + nits; Opus confirmed RC1, RC3, RC4 and ordinary fixes otherwise. Rules: /tmp/m10/rules.md, AGENTS.md — cite mental models, references/, papers/specs.

Mental model to apply everywhere: the presentation timeline is the single source of truth for "what the user could see at time t"; every consumer (routing, hover, devtools, memory) derives from it, never from a second notification path.

## RC1 — things that change what input hits but not pixels never reach the timeline (Codex 1)
A commit that changes only hits (box starts taking the pointer) on a clean window causes no blit, so the timeline stays on A forever. Decision: a commit's snapshot reaches the timeline at the next vblank whether or not pixels changed — when pixels are identical to the shown frame, it is admitted without a blit (the screen shows identical pixels, so the new hit table is truthfully "on screen" from that vblank). Test: hit-only commit on a clean window → click lands after the next vblank with no other damage.

## RC2 — the BeforeFirst snapshot is a second builder (Codex 2; Opus N6)
interact::laid leaves Presented.scrollers empty → first wheel in an ordinary overflow list is dropped before the first present. Decision: ONE constructor builds a Presented from a committed scene (hits, properties, scrollers, stages-empty) used by compose and BeforeFirst alike, so they cannot diverge; both threads key it by the same commit id. Test: ordinary overflow list (no UI wheel handler) scrolls on its first wheel before first present.

## RC3 — hover recheck triggered by a notification, not by the timeline (Codex 3 = Opus I1)
Presented(B) reaches the UI before B's vblank; a move stamped A after it re-hovers A; nothing rechecks. Decision: hover converges to the frame shown at `now`: the recheck is a clock timer at the frame's present_at (removes the admitted early check), and any input routed in a frame older than the newest shown one schedules a recheck in the newest. Test: Presented(B), then a move stamped A, idle → B's box hovered once B's vblank passed.

## RC4 — memory outside the budget (Codex 4; Opus N2)
Every present enqueues a strong Arc<Presented> on the unbounded UI channel; a stalled UI pins N frames (≈53 MB at 20k); pool forced to fresh copies; UI holders (checked, input_state.shown, held moves) also hold copies outside the pool count. Decision: notifications carry frame ids (coalesced: the UI only ever needs the latest), and the UI resolves ids through the timeline; the only strong holders are the timeline, the pool and at most a fixed number of UI references — compute the true bound, record it in ADR-0015, and assert it in a test (stalled UI, 100 presents, ≤ bound Presented alive).

## RC5 — whole-frame walks per hit/hover (Codex 5; Opus N3)
take_turns (interact.rs:1689) scans all nodes to learn transforms are identity; take_shift (1724) walks all with a scroll offset; HitView::hit (clip.rs:312) composes and inverts each candidate's transform chain before the rect check. With rehover per present this is O(N) per frame on the UI thread. Decision: everything per-frame is computed once when the Presented is built (identity flag, shifts), and hit candidates are pre-rejected by a canvas-space bound (or a spatial index) before any transform work — O(log N + k) per hit. Test: 20,000 boxes that take the pointer, count ALL node visits/transform compositions on click, hover and rehover-on-present.

## RC6 — "target unknowable" collapsed into "bare ground" (Codex 6; Opus N8)
Shown::Gone → empty Presented → hit None → outside press closes a popup. Decision: Gone input is never dispatched as a hit: a press/release/wheel stamped Gone is dropped (no outside-press, no dismiss), a move only triggers the current-frame rehover. And retention is by time, not count: keep frames covering the longest input delay we accept (e.g. ≥ 250 ms, cite a source for typical input latency bounds), with the RC4 bound still holding via sharing. Tests: delayed press stamped Gone does not close a popup opened after; a wheel after a 50 ms platform stall still routes.

## RC7 — snapshot identity assigned at compose but capture publishes another (Codex 7; Opus thought capture safe — decide with a test)
publish_layers clones the presented frame and changes its stages while keeping id/present_at; Headless::capture appends it → two snapshots share one id. Decision: identity is assigned where a snapshot is published: any snapshot with different contents gets a new id. Test: Codex's scenario — wheel and click at the fractional-clip edge agree.

## Ordinary
- Opus N1: one "takes the pointer" predicate (a Frame method) used by paint ×2 and devtools.
- Opus N4: devtools named command whose live bounds differ from the presented frame waits (Done::Again) instead of failing.
- Opus N7: debug_assert present_at monotonic in presented().

Files others edit now: scroll agent (compositor/scroll.rs, latch.rs, compositor/tests.rs scroll tests, scroll.rs, clock.rs, interact.rs wheel/stamp parts, window.rs input stamps, gui-display) — coordinate in window.rs/interact.rs/compositor/mod.rs with targeted edits; F1 (engine.rs, holder.rs, reactive, list/*, component.rs, focus.rs, element.rs, layer.rs). Edit/Write only.
Each fix: a test failing without it (targeted revert of your own lines). Checks: fmt own files; clippy -p gui --all-targets -D warnings (note others'); cargo test -p gui --lib -- clip interact devtools compositor gpu:: app:: window:: ; --test presented_routing --test compose_alloc; GUI_COLD_CHECK=1 on the same. Report: evidence, per RC change + test + fails-without + files, command results, anything left.
