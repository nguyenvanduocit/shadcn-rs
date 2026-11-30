# PORT-content round 1: review brief (port lane, D112, cap 2)

## Scope

The content family is now run-once, with `Lay` and typed parts: chart, code_block, message, message_scroller, bubble, attachment, questionnaire, trace, and their docs pages. The work is uncommitted in the shared tree on master.

Read `docs/m10/port-content-r1-report.md`, which lists the changes. Read `python3 .claude/guard/guard.py status` for the PORT-content claims. Issues 29, 116, 175 and 217 are folded in. PLOT-MARKS (c2449457) is committed and is not in scope.

## Report IMPORTANT findings only

A finding is IMPORTANT when it breaks app behaviour or data, or when a promised budget does not hold. Look for:
- **Defaults lost or overridden.** The port's default styling either loses a default the legacy component had, or overrides a style the caller set. This class repeated in PORT-data, so check the content family's mount and constructor paths for it.
- **Streaming and scrolling.** A same-key row replacement; the reader's position while a reply grows; the return to the tail; commands sent to a disposed handle; the one-binding streaming budget on the real docs chat page.
- **Charts.** Sizing from the slot, the aspect ratio and an explicit height; resize, append and recolour without a remount; hover after a resize; tick and grid positions.
- **Docs gallery (175).** The page render runs once. The Preview and Code tab state survives.
- **Questionnaire and trace scope rules.** A user flow they forbid that shadcn-vue allows.
- **A11y regressions,** compared with the legacy versions.

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run, plain and with `GUI_COLD_CHECK=1`. Name the file `crates/shadcn/tests/poc_<tag>.rs` and delete it before you reply.
- Run only narrow tests:
  - `flow_content` and the content family's test targets the report names, plain and cold;
  - the content measures through `python3 tools/score.py --measure`.

  Do not run the workspace test suite.
- Verdict: PASS or FAIL. Write `docs/m10/port-content-r1-codex.md`.
