# Clip tree — fix round 11. Reviews r11: Codex FAIL 4 (public PoCs run; /tmp/m10/wavec-d-codex-r11.md; full code via paseo get_agent_activity 9baae05c-04cc-42c9-9dc5-c6956a8492fa), Opus FAIL 1 (PoC run) + observations.
Rules: /tmp/m10/rules.md, AGENTS.md. Edit/Write only. FIRST STEP: every PoC is a regression test shown failing.

## Why it keeps looping
Rounds 9–11 each found another place where dispatch reads a SHOWN value from live state (span, caret map, cursor, now event bounds, removed-node cursor, IME rect, field scroll copied at paint). The rule is applied site by site. Make it structural:

## Decision: one reader type; live geometry is unreachable from dispatch
- Introduce one type (e.g. `Shown<'a>`: the routed frame for an event, the frame on screen for hover/cursor/IME) that is the ONLY way interact's dispatch, hover, cursor, caret, IME and drag code read geometry and presentation: boxes, bounds, local points, transforms and scroll offsets (from the frame's property trees — never values copied at paint), text records and offset maps, cursors, span identities.
- Dispatch reaches live state only through a narrow `Behaviours` view that looks up handlers/behaviour by identity and exposes NO geometry. Event payloads (bounds, local x/y, scroll, caret) are built from `Shown`. Make the split type-level so a future site cannot read live geometry by accident; add a process_state-style source lint that fails if interact's dispatch paths call live layout geometry accessors.
- Fixes: Codex 1 click_half (event bounds from the routed frame); Codex 2 removed_cursor (cursor read from the frame's Hit without needing a live recipient; a gone node shows its frame cursor until a frame without it shows); Codex 3 ime_anchor (IME rect from the caret the frame on screen shows — Opus considered live acceptable; we choose the shown frame for consistency: the candidate window follows the caret the user sees); Opus I1 textarea scrolled by the compositor (ShownText::Field records the content transform id; the scroll offset comes from the routed frame's property trees, so compositor-only scrolls are seen; drag-select and autoscroll use the same).
- Hover state and its convergence key change together (Codex 4 hover_after_unwind): set the key before calling user handlers, or update both in the unwind guard, so a panicking handler cannot leave hover on an older frame.
- span_at must not require a live behaviour to read the shown cursor (Opus obs) — same rule.
- Field with no box in its chain: placed nothing, as its comment says (Opus obs).
- ADR-0015: record that unkeyed spans keep identity by position (a reorder routes to the new occupant, as Chrome/Compose/React), and `.key()` fixes it; record the one-type rule and why (rounds 9–11).

Files others edit now: scroll fix r11 (compositor/thread.rs, scroll.rs, compose.rs thumbs, app.rs after_layout and message path, window.rs, input_log.rs, replay.rs), F1 fix r11 (engine.rs, component.rs Root::cold API, reactive/*). Re-read app.rs/window.rs/compositor/mod.rs before each edit; targeted edits.
Checks: fail-without; fmt own lines; clippy -p gui --all-targets -D warnings; gui lib filters plain + GUI_COLD_CHECK=1; shown_frames, presented_routing, compose_alloc, layers, interaction.
Report: per item change + test + fails-without, the new type and lint, files, command results, anything left.
