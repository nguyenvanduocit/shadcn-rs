# Wave C (d) clip tree — fix round 6 (root cause; no round cap for important). Reviews r5: Codex FAIL 6 (/tmp/m10/wavec-d-codex-r5.md), Opus FAIL 1 + nits (confirmed A–D, N3, N4 otherwise). Rules: /tmp/m10/rules.md, AGENTS.md — cite mental models, references/, papers/specs for each root cause.

## Root cause 1 — "what the screen showed" is answered by destructive or ambiguous state (Codex 1, 2, 3; Opus nit 3)
- Codex 1 (verified): OnScreen::at (compositor/mod.rs:640) pops queued frames into `shown` — a query for an older event time after any reader asked about a newer time returns the newer frame; tests.rs:1060 asserts that backward lookup.
- Codex 2 (verified at thread.rs:1043): did_present/kept admission is `!owed`, true also for draws that skipped presentation (clean window, no blit); five such draws evict A while A's buffer still shows.
- Codex 3 (verified at mod.rs:1049): stamp 0 means both "before first presentation" and "latest"; a click uses the painted scene, a wheel with 0 uses the newest composed snapshot with GPU stages → different targets at one pixel.
- Opus nit 3: a live capture (thread.rs:691 publish_layers) swaps capture stages into the frame `kept` holds.
Decision: one presentation timeline, owned by the render thread, append-only per actual presentation: entries (frame id, present_at) pushed only when a present actually happened (a skipped blit pushes nothing, a failed one nothing); `at(t)` is a pure query over the timeline (no mutation), bounded by the same retention as `kept`; kept frames are immutable once on the timeline (captures publish their stages elsewhere). The stamp is a type, not a sentinel: `Seen::BeforeFirst | Seen::Frame(id)`; BeforeFirst routes every input kind through the same painted-scene Presented (cached per painted scene — Opus nit 2). Tests: Codex 1 scenario (query t_A after t_B → A), Codex 2 (five skipped draws keep A routable), Codex 3 (click and wheel at the fractional-clip fixture pixel before first present pick the same target), capture doesn't change a kept frame's stages.

## Root cause 2 — UI work keyed to layout, target keyed to presentation (Codex 6)
Hover recheck runs right after layout commit (app.rs:649, window.rs:500) while the old frame still shows; when the new frame presents, render feedback only updates stats → stale hover. Decision: the rehover is triggered by the presentation timeline advancing (the frame on screen changed), not by layout; it routes on that frame. Look at Chromium's synthetic mouse move after layout/scroll (references/chromium if present, else spec/docs) and cite. Test: B moved under a resting pointer → after B presents, B gets enter and A leave, with no further input.

## Root cause 3 — named devtools actions without a positive target (Codex 4, 5; Opus nit 4)
- point_of (devtools.rs:942/931) accepts (None, Some(i)) and an ancestor; drag and reveal ignore Done::Again. Decision: a named action dispatches only when the shown target IS the named node (or its descendant inside the named node); anything else (none, ancestor, other) is refused with an error naming what shows. Same rule for click/drag/reveal/hover.
- Timeout (devtools.rs:2360): the deadline is checked only inside Attached::run; a hidden window leaves UI blocked in recv(). Decision: the deadline is a scheduled wake on the UI loop's timer (clock), so it fires with no other activity. Test must not call run_at again itself.

## Root cause 4 — click/hover cost (Opus I1)
interact.rs:1587-1593 node_of hashes every node path per hit (and per candidate under a modal). Decision: use NodeIndex::find(frame, HitTarget) (key + owner, O(log N)) for every path; remove node_of's scan. Add a 20,000-node click/hover cost test like the wheel's. Opus nit 1: HitView::hit (clip.rs:317) — evaluate cheap `accept` before `takes`.

## Also (ordinary)
- Opus nit 5: EffectNode.mask Gradient Vec clones allocate in catch_up — share gradients (Arc) so copies don't allocate; extend compose_alloc with a masked effect.
- Opus nit 6: record the memory budget of kept+pool Presented copies in ADR-0015 (or share unchanged property chunks); measure at 20k.
- Codex nit: compose_alloc.rs:128 assert the wheel scrolled and call did_present/advance the timeline in the measured workload.

Files others edit now: scroll agent (compositor/scroll.rs, latch.rs, scroll.rs, clock.rs, interact.rs wheel parts, window* — coordinate in shared files, targeted edits), F1 agent (engine.rs, reactive, list/*, holder.rs, component.rs, focus.rs). Re-read before editing; Edit/Write only.
Each fix: a test failing without it (targeted revert of your own lines). Checks: fmt own files; clippy -p gui --all-targets -D warnings (note others'); cargo test -p gui --lib -- clip interact devtools compositor gpu:: app:: window:: ; --test presented_routing --test compose_alloc; GUI_COLD_CHECK=1 on the same. Report: evidence, per root cause change + test + fails-without + files, command results, anything left.
