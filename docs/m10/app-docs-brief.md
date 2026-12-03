# APP-DOCS: the docs app becomes the sample app; examples/app goes (the user, 2026-12-02, D178)

The user decided that the separate sample app (`crates/shadcn/examples/app`, APP r2 + APP-SHOW, committed in
`ea891b8f` and `c7b9799d`) is removed. The sample app is the docs app (`crates/shadcn/examples/docs`), which already
has a page for every component.

**Keep what the sample app proved** by moving it into the docs app, then delete the sample app:

1. **Field recording (ADR-0040).**
   - The docs app records a field report when `GUI_FIELD` is set, wired the way an app author would wire it
     (`RunOptions::field`, `FieldConfig::new(dir, gui::field::app!())`). Check whether `gui::run` already reads
     `GUI_FIELD` by itself; don't wire it twice.
   - Move the record → seal → replay → `Reproduced` scenario (app `tests.rs::field_replays_a_form_submission` and its
     isolated driver) to the docs app, on a docs form page.
2. **Flows.**
   - The app's 26 scenarios covered real flows: navigation, form validation and submit, the 100,000-row table with
     sort, filter and dialog, the ⌘K palette, toasts over shortcuts, the context and dropdown menus, inbox triage,
     streaming, theme switching, OTP, alert dialog and carousel.
   - For each one, find the docs page and test that already covers it (`crates/shadcn/tests`, the docs scenarios).
     Port any assertion that has no equivalent to a docs-app or shadcn test that drives the docs page.
   - The `#[test]` count ratchet must not drop (`score.py`). If an app test was pure duplication, say so in the
     report rather than padding with empty tests. The orchestrator then records the drop by decision.
3. **APP-MEASURE.**
   - Port its locked properties to the docs app: navigation does not remount the shell, typing runs only its field's
     bindings, a big table does no per-row work, a dialog opens and closes, and a steady frame has 0 bindings.
   - Use a `DOCS-MEASURE` harness (or extend an existing docs measure) registered in `tools/measures.txt`, replacing
     the app line.
   - Each assertion must go red when its property is broken (class 28). Say how you showed it.
4. **`--record`.**
   - Move the recorder (`record.rs`: pointer, click ring, chapter captions drawn by a second scenario, key badges,
     raw RGBA to ffmpeg) to the docs app as `docs --record`.
   - Write a walk through the docs app's showcase pages: forms, a big table, dialogs, menus, command, charts, the
     style or theme switch, and dark mode. It should run 3–5 minutes with chapters.
   - Render `target/app-video/docs.mp4` and check stills: no debug overlay, readable captions, no blank page.
5. **Delete** `crates/shadcn/examples/app/` and the `[[example]] app` entry in `crates/shadcn/Cargo.toml`.
   - Update every reference: `tools/measures.txt`, `docs/release-notes-0.1.md`, `docs/field.md`, the READMEs, and
     `docs/m10/app-notes.md`, which gets a closing "Superseded by APP-DOCS (D178)" section.
   - Issues 251–261 cite app file:lines. Leave them open, and append to `docs/m10/app-notes.md` a line saying the
     cited app code was removed in APP-DOCS and where the docs equivalent lives, when one exists.

**Lane.** This is the port lane (D112), cap 2. Don't patch `gui`, `primitives` or `shadcn` src. File gaps with
`guard.py issue APP-DOCS POST-RELEASE`.

Other engineers are working in `crates/shadcn/src` (STY-FRAME-B/C) and `crates/gui/src` (GUI-BACKDROP).
GUI-BACKDROP has a temporary probe in `crates/shadcn/examples/app/tests.rs`. Don't delete `examples/app` until the
orchestrator tells you GUI-BACKDROP is done with it. Do steps 1–4 first.

**Run**
- The touched docs tests, plain and with `GUI_COLD_CHECK=1`.
- `cargo run -p shadcn --example docs -- --smoke`, if it exists, or the docs app's headless check.
- `python3 tools/score.py --measure`, which must exit 0.
- `tools/check.sh`.
- The recording.

Don't commit.
