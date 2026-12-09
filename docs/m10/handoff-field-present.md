# Handoff: FIELD-PRESENT (engine lane, dispatch and presentation), round 1, in progress

The first engineer, a Claude subagent, hit a usage limit partway through implementation on 2026-12-10. Its
uncommitted work is in the tree. Continue from it and do not discard it. Nothing has been reviewed yet.

The previous engineer's transcript is
`~/.claude/projects/-Users-firegroup-projects-shadcn-rs/a9374fa0-d513-4622-84fa-70f76397ad1c/subagents/agent-a205b4cda7c897db3.jsonl`
(5.9 MB). Read it only with jq or grep. For example, to list its own notes in order:
`jq -r 'select(.type=="assistant") | .message.content[]? | select(.type=="text") | .text' <file>`. Do not resume or
message that agent.

Its last steps were:
- the Out side, Sink attach, Feed and a PresentSink;
- replacing a thread_local with an engine piece;
- the pool constructor and Feed;
- tagging chunk/timing.rs sets by GPU frame, with a ring index helper;
- new RenderThread fields;
- thread.rs callers and tests, and the tests' wheel calls;
- main-loop handling of RoutedInput, Wheel and Gesture;
- rewriting the attach section to use types moved into compositor/present.rs.

When it stopped, it was checking `git diff` of profile/pool.rs and "restoring the original import line and blank
line exactly". So pool.rs may be half reverted. Read its diff first. The tree may also not compile; start with
`SHADCN_RS_AGENT=FIELD-PRESENT cargo check -p gui --tests`.

Files it edited:
- chunk/timing.rs
- compositor/{mod,thread}.rs
- compositor/present.rs (new) and compositor/present/tests.rs (new)
- gpu/mod.rs
- profile/{pool,record,tests}.rs
- window.rs
- docs/research-2026-12-10-field-present.md (the peer note)

## The brief (canonical)

Canonical sources:
- docs/adr/0051-field-data-explains-every-frame.md: §4.3 PresentRecord (64 B, one per render-thread frame), §3.5,
  §10 (accuracy fixes: `vsync_us` was always 0, and `over_*` counted CPU time only), §9 (D300), §14 row 5.
- ADR-0015 (three threads, timed by presentation) and ADR-0050 (a UI turn reads one logged time).
- D300.
- The code is the source of truth (D304).

Goal: field data says, for each input, when its result was actually shown (input-to-shown) and which frame showed
it (shown-by). It also gives GPU time per frame joined by commit sequence, real vsync and present times, and one
scroll gesture as one unit. Release builds record all of this too. `Timings::vsync`, which is always 0, is
removed.

Issue 851: expose the displays and their refresh rates in gui, so telemetry can fill `displays` later (FIELD-SEND-B
does the hookup; do not touch crates/gui-telemetry). Exact OS present times (gui-display) are parked as
FIELD-PRESENT-OS: use what the compositor knows today.

Claimed paths (`python3 .claude/guard/guard.py status`):
- compositor/{thread,mod}.rs, compositor/present.rs, compositor/present/
- gpu/mod.rs, window.rs, observe.rs, inspect.rs
- profile/{record,pool,tests}.rs
- chunk/timing.rs
- crates/gui/tests/shown_frames.rs
- docs/research-2026-12-10-field-present.md
- docs/api/gui.txt: your lines only

FIELD-ATTR runs in parallel. It owns layout/, paint.rs, text/, scene.rs, profile.rs, profile/wire.rs,
profile/wire/, profile/{span,tally,site}.rs, reactive/runtime.rs and engine/turn.rs. If you need a change there,
write it down and report it; do not edit. crates/gui/src/mailbox.rs, crates/shadcn/src/run.rs and refx.toml have
uncommitted changes that belong to no one: leave them alone.

Engine-lane rules:
- The peer note exists. Finish it if it is incomplete: Chromium frame timing and presentation feedback, Flutter
  FrameTiming, with file:line citations from references/ and their failure reports.
- Write the failure-class tests first (ordering, per-window accounting, conservation, and any class the change
  touches) and show them red.
- Extend the dispatch area's seeded generator or referee: every input gets exactly one shown-by frame. Show that a
  deliberately broken variant is caught. Report the seeds.
- OS integration is proved by small property tests, plus one live check only if you touch a real OS path (D290).
- Keep D300 on the UI thread. The render thread must not allocate per steady frame either: measure it. Run
  `cargo test -p gui --features testing --test field_obs_measure`, plus `--ignored`.
- Filtered tests only, plain and with GUI_COLD_CHECK=1. Never run a whole crate or the workspace. Prefix cargo with
  SHADCN_RS_AGENT=FIELD-PRESENT.
- Finish with `SHADCN_RS_AGENT=FIELD-PRESENT tools/check.sh <claimed paths>`.
- Edit only with your apply_patch or file edit tool: no sed, perl or python rewrites. No git writes, no commit,
  nothing in /tmp.

Report, briefly:
- what changed per concern;
- each test name, and whether it was red before (yes/no);
- the generator seeds and result;
- measure numbers;
- the check.sh result;
- anything left open, filed with `guard.py issue`.
