# K4d review round 2 — merged (FAIL; class 15 repeats round 1 → architect design step)

Verify (kept reviewers):
- Codex 097da751: all 4 round-1 findings FIXED (two roots/windows, deadline+source panic, revival 133/260 compares, referee Misplace).
- Opus a4896146: timer finding FIXED; NEW (run): a leaving branch's ScrollHandle::on_layout hook runs every frame of the exit (10 calls). Path scroll.rs:572 (call_out(Site::ScrollLayout) with no owner) → scroll.rs:684-692 after_layout.

Hunt (fresh reviewers):
- Opus a2764e16 FAIL: scroll on_layout (6 calls) and Members::on_laid_out (6 calls) run in a frozen row. Root: holds checked per queue; engine::call_out(Site, f) has no owner. Same pattern by reading: VirtualList::on_layout (virtual_list.rs:1799, ListLayout), ScrollHandle::on_reveal (scroll.rs:619). Minor: released held work runs per mechanism, not in due order (repro ran: ["post","hook"] vs ["hook","post"]). Plausible: HELD entries of an effect disposed alone stay until the next sweep.
- Codex 9637f222 FAIL (3 run):
  1. Held port post runs after its row freezes again: sweep_held (scope.rs:93) moves the closure to RELEASED without its owner (mod.rs:205); a second removal freezes the row before run_post drains (component.rs:2996); port.rs:212 delivers. Root: release records eligibility at thaw, delivery never rechecks.
  2. A new descendant effect observes deselection before its parent commits removal: first_run_or_defer (effect.rs:58) checks rendering and already-frozen owners (runtime.rs:2016), then runs at runtime.rs:2023; only later runs use the pending-ancestor gate (runtime.rs:2034).
  3. One revival commit reverses held posts across rows: each row's thaw sweeps independently (scope.rs:93, mod.rs:203/205) in source order (control.rs:948); expected [2,1], got [1,2].

Repros: Codex hunt — paseo get_agent_activity 9637f222-4924-44d4-ad90-3a5cdbfb8357 limit 1 (refrozen_before_delivery, first_effect_while_parent_commit_pending, revival_delivery_order). Opus hunt — scroll and members repros described in its report (each [1,2] rows, leaving(div()).overflow_y(Scroll).track_scroll(&h), h.on_layout counter; rows→[1], wait 20ms x5, resize; expect 0 calls).

Common root: "frozen/pending" is decided at several places (per queue at enqueue, at thaw, at first run) instead of at the single moment user code is about to run, with the owner known there.
