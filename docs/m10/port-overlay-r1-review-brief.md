You are an independent QA reviewer for a port-lane task (AGENTS.md D112). Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- PORT-menu: menu files, and the `chat.rs` and `message_scroller.rs` docs pages, where PORT-overlay made coordinated overlay-call edits.
- LAY-DIRTY: gui `layout/*`.
- TAB-AFTER-REF: gui `element.rs`, `layer.rs`, `focus.rs` and others.

## Task

PORT-overlay round 1 ports the overlay family to run-once, `Lay` and K6 typed parts (family legacy sites → 0):
- primitives: dialog, alert_dialog, drawer, popover, hover_card, tooltip, toast;
- shadcn: dialog, alert_dialog, sheet, drawer, popover, hover_card, tooltip, sonner;
- the docs pages, the stress scenes and the app examples.

**New root shapes.** No backward compatibility is needed:
- `dialog("Title", |p| p.description(..).child(..))`
- `sheet(side, "Title", |p| ..)`
- `drawer(dir, "Title", |p| ..)`
- `alert_dialog("Title", |p| p.description(..).footer(|f| f.cancel(..).action(..)))`
- `popover(trigger, |panel| ..)`

Each supports `.trigger`, `.open` and `.default_open`.

**Engine features it uses (committed).** LAYER-POLICY (D134, a live layer policy) and FOCUS-CHAIN (D135).

**Budget.** D139 sets the floor: open bindings of 12/4/13 for dialog/tooltip/toast, with 0 setups and 0 unmounts.

**Files.**
- Report: `docs/m10/port-overlay-r1-report.md`.
- Claimed files: the PORT-overlay row of `python3 .claude/guard/guard.py status`. Review only the diff in those files.

## IMPORTANT findings

Rank a finding IMPORTANT only if it is one of these:
- A component whose output a user would see changed: style or geometry against its Vega floor, or a lost behaviour (focus trap and return, Escape and outside dismiss, modality, scroll lock, a11y role/modal/labelled-by, toast timing and stacking, tooltip delay and placement).
- A value read once at setup that must follow a signal (class 18). This includes a modal or dismiss policy that does not follow its prop.
- A remount or lost state on update, such as an open dialog's form state on a prop change.
- A part that compiles under the wrong parent when K6 says it must not.
- A ported test that no longer proves what the old one proved, or a deleted test.
- A scoreboard ratchet or measure REGRESS beyond D139.
- A required-title API shape that blocks the final design, or loses an a11y label path.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/shadcn/tests/qa_portoverlay.rs` (or `crates/primitives/tests/qa_portoverlay.rs`), run it, and DELETE it before you finish.

A finding with no run is at most PLAUSIBLE.

Other findings:
- A legacy-only defect is OUT-OF-SCOPE, noted as "bridge, K8".
- An engine contract gap is OUT-OF-SCOPE; name its owner.
- A sub-visible numeric difference is a NIT.

## Allowed runs

Plain and with `GUI_COLD_CHECK=1`:
- `cargo test --locked -p primitives --test overlays`
- `cargo test --locked -p shadcn --test flow_overlay --test overlay_parts --test callbacks --test initially_open`

Also allowed:
- `cargo test --locked --release -p shadcn --test overlay_measure -- --ignored --nocapture --test-threads=1`
- `python3 tools/score.py`
- `crates/shadcn/verdict/run.sh` on one or two overlay demos, if needed

Do not run the workspace suite. If the shared tree does not build because of another task's files, say so and review by reading.

## Output

Write `docs/m10/port-overlay-r1-codex.md` with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
