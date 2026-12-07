# Wave C (a) scroll — fix round 8 on the ADR-0032 design. Reviews r8: Codex FAIL 6 (/tmp/m10/wavec-a-codex-r8.md), Opus FAIL 2 + nits (design sound and simplest; citations correct). Both say the model is right; these are protocol gaps. Rules: /tmp/m10/rules.md, AGENTS.md — cite evidence.

## RC1 — the grant publishes a watermark without closing its run (Codex 1 = Opus I1)
grant (compositor/thread.rs:866) sends through=applied but never cuts the outbox; a wheel applied before the UI's take lands in the same open run, so open_due fails and the frame takes nothing → handle/anchor stale through continuous scrolling; Headless uses through=u64::MAX (mod.rs:622, 1715) so no test sees it. cc avoids it because PullDeltaForMainThread snapshots on the compositor thread at BeginMainFrame. Decision: the grant IS a cut: the render thread cuts the outbox at `applied` when it grants (same thread, in order; one grant owed → bounded). Headless uses the real applied. Update ADR-0032 I2 text (say why cc gets this for free). Test: wheel applied between grant and take → the frame takes exactly the wheels up to the grant; continuous wheel over N frames keeps the anchor within one frame.

## RC2 — two producers enqueue UI input (Codex 2)
The platform sends clicks; the renderer sends wheels it hands to UI handlers; their enqueue order is not the platform order → a click can be handled before an earlier wheel's callback (or after a later one). Decision: the UI handles input in platform sequence order — every UI-bound input carries its platform sequence number (I1 already numbers events), and the UI loop merges the two sources by sequence, holding a later-numbered input until every earlier-numbered one it was told exists has arrived (the platform tells the UI the highest number it routed via the renderer — e.g. the `w` already carried). Test: wheel over a declining-handler list during a UI stall, then click Top → the handler's wheel is dispatched before the click; the list ends at Top.

## RC3 — the log does not record the observation the outcome depends on (Codex 3; Opus nit)
Decision: the input log records every grant's `through`, every take (which runs it took), commit activation/abort, and main-frame times; replay drives takes from the log, not from synchronous application. ADR-0032's replay text says exactly that. Test: a live-like schedule where the wheel is applied after the click's take (residual race) reproduces in replay (ends at 40 both times), and the opposite schedule reproduces 0.

## RC4 — a list write between a take and layout erases the taken scroll (Opus I2)
virtual_list keeps the reader's added scroll on the handle until laid_out takes it into the anchor (virtual_list.rs:1733); every write path moved→place→keep_at→ScrollHandle::put (scroll.rs:308) recomputes from the stale anchor and zeroes `added`, even for Move::Rebase — splice (1602), height change (967), reorder commit (1243), follow_tail (1287), set_end_space (1312), take(built) with followed (1975-1984). Decision: one owner — the anchor absorbs the handle's `added` at every list write (one function all write paths call), so Rebase is additive as ADR-0032 I5 says; a Jump assigns. Tests: wheel, take at an input, splice in that handler, settle → offset keeps the wheel; live-sorted list re-sorting each frame while wheeling → scroll progresses each frame.

## RC5 — motion loses its provenance (Codex 4, 5)
- Range shrink reclassifies surviving synthetic fling as real (scroll.rs:771) → survives a jump (interact.rs:1855). Decision: clamping scales/cuts each kind separately; real and synthetic stay separate sums through every transform. Test: run of +30 synthetic, range shrinks to 10, jump to Top before take → stays at Top.
- Prediction recorded before the edge clamp (scroll.rs:143, 598, 410) → settle correction moves content back from the edge. Decision: record the displacement the edge accepted, not the requested one. Test: Codex's 80→100 case ends at 100.

## RC6 — commit work O(N²) under the outbox mutex (Codex 6)
ids.contains and linear run lookup (scroll.rs:721, outbox.rs:111). Decision: runs keyed by container identity (map), commit O(N) with N moved; nothing quadratic under the mutex. Test: 5,000 moved containers in one run, count comparisons.

## Ordinary (Opus nits)
- After a render-thread panic, Compositor::after loses owed/gesture state so a jump's check is false (compositor/scroll.rs:741): rebuild keeps owed provenance or treats all untaken motion as synthetic for the first commit — decide, test.
- Tap: drop the Tap with its window (no NSWindow address reuse); catch_unwind in the AppKit block (abort → report).
- ADR abort text: qualify main_frame_applied_deltas (cc property_tree.cc:2282).
- tick dropping a gesture's real rest when a modal opens (scroll.rs:584): state intended or fix.
- UI-side (key, owner) remount glitch (interact.rs:1838): note or fix.

Files others edit now: clip agent (clip.rs, gpu/*, devtools.rs, app.rs hover/converge, window.rs hover wake, compositor mod/thread/compose timeline, interact.rs event mapping); F1 (engine.rs, reactive, component.rs, holder.rs, element.rs, interact.rs Interaction/Handles, tests/process_state.rs) — F1 is removing suspension; their list/view/columns tests may be red meanwhile. Targeted edits, Edit/Write only.
Each fix: a test failing without it (targeted revert). Checks: fmt own files; clippy -p gui -p gui-display --all-targets -D warnings (note others'); narrow tests as last round plain and GUI_COLD_CHECK=1. Report: evidence, per RC change + test + fails-without + files, command results, anything left.
