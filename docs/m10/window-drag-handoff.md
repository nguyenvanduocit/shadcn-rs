# WINDOW-DRAG handoff (cove request)

WINDOW-DRAG is an engine-lane task covering dispatch and the OS display boundary, with a cap of 3.

**Canonical:** decision **D464** in `docs/decisions.tsv`, with its reasoning in
`docs/research-2026-12-16-window-drag.md`.

**Depends on:** ORIGIN-SYNC, which merges origin/master into local master. WINDOW-DRAG needs `TitleBar::Unified`,
`WindowHooks` and `environment::window_buttons`, and those exist only on origin until then.

## Goal (the user via cove)

Under `TitleBar::Transparent` or `TitleBar::Unified`, only the elements the app marks move the window. Pane headers
elsewhere in the strip receive presses normally. cove marks only its sidebar title row.

## D464 summary

### API

`window_drag(on: impl IntoValue<bool, M>)` on gui elements is reactive, like `pass_through_all`. It decides by the
nearest node up the tree that is either flagged or handles presses. A disabled control still blocks, and a layer
stops inheritance. It works under every title bar mode.

### Under Transparent and Unified

Only flagged nodes move the window. A double-click follows `AppleActionOnDoubleClick`. The traffic lights need no
exclusion, because AppKit hit-tests them first. The docs state that an app which flags nothing cannot be dragged
with the mouse.

### Mechanism

- Paint records a drag-or-app answer on each hit entry, the same way it records the cursor.
- The platform thread judges each press inside its own winit dispatch, against the same frame and hit rule the press
  is routed by. There is no UI round trip, and a press is never judged against a stale point.
- When the answer is drag, the press never reaches the UI.
  - On macOS the window moves through `performWindowDragWithEvent(currentEvent)`.
  - On Windows and Linux it moves through a synchronous winit `drag_window()`.
- AppKit's own strip drag is suppressed with `_opaqueRectForWindowMoveWhenInTitlebar`, as Zed does.
  `isMovable = false` is the fallback. These are new unsafe sites in gui-display under ADR-0029.

## Probes first (decision-critical, before code)

1. Do clicks in the Unified strip reach the app? If they do not, Unified drops the NSToolbar and positions the
   traffic lights itself, as Zed does.
2. Does `performWindowDragWithEvent` work from inside winit's dispatch?

## Tests

- Red tests first for failure classes 26, 39, 37, 2, 3, 9 and 1.
- The dispatch generator gets an independent referee that walks the UI's own hit chain and catches the seven named
  broken variants.
- One D290 live macOS check, run with real pointer events (this needs the Accessibility permission). PASS/FAIL,
  nonzero exit, under a minute. It covers:
  - the title row drags the window;
  - the empty strip and the pane header do not move it;
  - a double-click;
  - a fast press right after a move;
  - opening a popover;
  - clicks in the Unified strip;
  - both the main path and the fallback path.

## Release

cove pins a hash. After merge and push, report the hash and the final API signature to the user and to cove.

## Note for ORIGIN-SYNC

origin's D338 (chatcn features) collides with local D338. Renumber it to the next free number after D464.

## r1 written (D471/D472)

Written by reading only: no cargo, check.sh, score.py, probe or live check was run (`/Volumes/Build` hung).
Signatures, match arms, struct literals and the objc2 0.6.5 / objc2-app-kit 0.3.2 / objc2-core-graphics 0.3.2
bindings were checked by grep against `~/.cargo/registry`; `tests/sites.rs`'s scan was emulated in Python (21
blocks, 23 lifts, every Apple call listed and every listed name called). Expect compile fixes at first build.

**Merge paths.**
- gui: `crates/gui/src/{element.rs, interact.rs, paint.rs, window.rs, app.rs, clip.rs, clip/index_gen.rs,
  compositor/mod.rs, compositor/thread.rs, compositor/input_log.rs, layout/frame.rs, layout/patch.rs,
  access/bound.rs}`, `crates/gui/Cargo.toml` (`[[example]] live_window_drag`), `crates/gui/tests/window_drag.rs`,
  `crates/gui/examples/live_window_drag.rs`.
- gui-display: `crates/gui-display/{Cargo.toml (NSUserDefaults feature), src/lib.rs, src/macos.rs,
  tests/sites.rs}`.
- docs: `docs/adr/0029-one-crate-holds-the-os-display-boundary.md` (site 26, rung 1), `docs/api/gui.txt`,
  this handoff. (`window.rs`, `app.rs`, `access/bound.rs`, `clip.rs`, `compositor/*`, `layout/*` also carry
  other tasks' earlier dirty edits in the tree: the merger must split by hunk or merge after those land.)

**Final API.**
- `pub fn window_drag<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self` on `Node<K>`, reactive
  (`attr("window_drag", …)`). Nearest marked-or-press-handling node decides (`interact::handles_presses`); a
  layer root stops inheritance; modal, an open light-dismiss layer (`Presented::dismiss_open`) and full screen
  give `App`.
- `gui::compositor::{WindowPart {App, Drag}, window_part_at(&Shown, at, fullscreen)}`; `Hit.window`, resolved
  at paint parent-first (`Painter::window_of`), in the cold referee's broken list ("a hit's window part", "the
  light-dismiss flag").
- Platform: `forward` computes `Seen` once, judges a primary press against it (`drags_window`) before routing;
  a taken press is logged as `Told::WindowDrag { clicks }` (log line `window-drag <clicks>`; UI and Scenario do
  nothing with it). Deviation from the note's `{x, y, clicks}`: the pointer position is already in the log from
  the move before, so one position source.
- gui-display (macOS): `drag_window(window, point) -> WindowDrag {Moving, DoubleClick, NotThisPress, Refused}`
  (currentEvent must be a LeftMouseDown to this window within 1 pt of the judged point, else counted in
  `drag_counts().mismatches`), `title_bar_double_click(window)` (next loop turn via
  `UserEvent::TitleBarDoubleClick`; window gone or hidden does nothing; `AppleActionOnDoubleClick` →
  `performMiniaturize:`/`performZoom:`/nothing), `own_title_bar_drags()` (rung 1, site 26:
  `class_addMethod(WinitView, mouseDownCanMoveWindow)` answering NO for transparent + full-size-content windows,
  else `!isOpaque`), `double_click_action(Option<&str>) -> DoubleClickAction`. Testing: `ResizeWindow::{click
  (click count), hid (HID tap), moves(), movable(), strip_owned()}`, `ResizePointer::Move`,
  `may_post_hid_events()`; the check's frame now follows `NSWindowDidMove`/`DidResize`.
- Elsewhere: `decoration::Caption` double click → ToggleMaximize on the next turn, else `window.drag_window()`.
- Docs: `TitleBar::{Transparent, Unified}` say only marked nodes move the window.

**Owed (contract-tests: not run, D471/D472).**
- `cargo check` of gui and gui-display (testing on and off); clippy `-D warnings` on both, all targets.
- gui: `--test window_drag` (seeded generator, 48 seeds × 5 steps, referee from the test's own model + 6 broken
  variants; rules per §4.2.1; class 39 stamped frame; class 1 before-first/gone/miss/NaN; class 37 stray
  release), plain and `GUI_COLD_CHECK=1`; `--lib compositor::input_log::tests::a_window_drag_round_trips_with_its_click_count`;
  `--lib access::bound` (SETTERS gained `window_drag`); the paint cold referee's broken-variant test (list now 12).
- gui-display: `--test sites`; `--lib macos::tests::{a_drag_starts_only_on_the_press_it_was_judged_for,
  the_strip_moves_the_window_only_where_the_app_does_not_own_it, a_drag_off_the_main_thread_is_refused}`;
  `--lib tests::window_drag_double_click_follows_the_title_bar_setting`.
- Live (D290): `cargo run -p gui --features testing --example live_window_drag` — tier A (app-queue: A1 row
  press to the window server, A2 strip press reaches the app = probe 1 under Unified, A3 pane drag start/move/end,
  A4 double click per setting, A5 burst no-stale verdict, A6 popover first press closes, rung 1 + isMovable,
  mismatches 0 = probe 2's dispatch half), tier B (HID, Accessibility grant, else FAIL naming it: B1 move by
  (+120,+80) within 1 pt with windowWillMove, B2/B3 strip and pane header leave the frame, B4 quick drag).
- `python3 tools/public_api.py --write` (gui.txt was hand-edited for `window_drag`; `TitleBar`/`WindowHooks`
  were already missing from it before this task), `tools/check.sh`, `score.py --measure` (steady state: no new
  bindings, setups or unmounts), and the human drag in cove.

**Not written, by the brief.** Rungs 2 and 3, the #528 manual-move fallback, mygo's press retention.

**Open decisions (a probe can change them).**
- Probe 1 / A2 under Unified: if the empty NSToolbar swallows strip presses, Unified drops the toolbar and
  places the buttons itself (Zed's way); if B2 shows the strip still moves the window despite rung 1, go to
  rung 2. (`own_title_bar_drags` false at startup also prints a warning: a winit that defines the method.)
- A nonzero mismatch count (A-lines or field) → mygo's press retention (§9.2).
- B4 without `windowWillMove` or AppKit's "completed without beginning" → the §9.3 manual fallback. The 50 ms
  injected main-thread stall of §9.3 is not in the live check (no hook to stall the platform thread before
  dispatch); B4 is a zero-pause drag instead. Add the stall if B4 passes and #528 is still suspected.
- A6's light-dismiss rule is frame-wide: any open layer whose policy dismisses on an outside press (a popover,
  a menu) turns every drag region off until it closes. Matches D465; revisit if a tooltip-like layer with that
  policy is shown over a title bar.
- A disabled node with focus alone (no handler) stops counting as press-handling, because patch drops a
  disabled node's focus; a disabled button with a click handler still counts. Documented on `window_drag`;
  the generator keeps disabled boxes childless so it does not test this edge.
- The note's referee reads `frame.ancestors` and raw `Behaviour`; those are crate-private, so the test's referee
  judges from the test's own tree description instead (more independent; recipient checked by a real click).
  The LatestFrame, CachedPointerBool and RegionListFromRects variants are covered by the stamped-frame test,
  the A5 burst and the shared hit rule respectively, not as referee variants.
