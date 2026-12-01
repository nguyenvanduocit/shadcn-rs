# GALLERY round 1

## Implementation

D148(2) makes each gallery body construct one Element in its instance's setup. Standalone shots, the inspector, the benchmark and both verdict passes mount a page through the same root factory. The documentation view lifts the demo descriptions during setup, keys the sections by filename and mounts each description in its preview tab. The contents highlight follows the reading position. Verdict rows subscribe to the verdict signal.

The catalog test compares the source index with lifted filenames across the catalog and rejects duplicate filenames. A separate mounted-page test counts body calls and exercises preview text, conditional content inside a demo, the playground, a theme change and verdict reload.

## Review

The reviewer reproduced keyboard focus loss on the code-wrap toggle, stale preview colors on a theme switch, stale select summaries, and a Vee password-strength indicator that stayed at zero. The wrap control now keeps its node and binds white-space and scrolling on the code viewport. The preview resolves its border against the current theme. Select summaries bind to the models, and the password meter counts the current field's satisfied rules. The wrap-focus and theme regressions failed before the fixes and passed afterward.

The reviewer reran the original reproductions after the fixes. All five checks passed. The trace script separately exposed a streaming timer owned by a disappearing button. Keeping Send/Reset and Replay mounted lets the stream finish, and the script reaches its final reset in plain and cold runs. Sonner finishes its opening and dismissal samples in both modes after the motion sampler switched to integer nanoseconds.

## Local verification

| Check | Result |
| --- | --- |
| Gallery script shots | 85/85 plain and 80/85 cold. The five cold failures are listed below. |
| Docs example tests | 19/19 plain and 19/19 with `GUI_COLD_CHECK=1` |
| `python3 tools/score.py` | docs-app 0 |
| `python3 tools/score.py --measure --flows` | 57 measure cases, zero regressions, 41/41 flows in both modes |
| `tools/check.sh` | PASS on the shared checkout |
| S9D-LAND handoff | Alert and spinner passed all 12 Vega floors. The docs example passed Clippy with `-D warnings` after the handoff. |
| Vega per-demo floors | All 389 rows scored across 85 pages. 388 met or exceeded their floor. AttachmentDemo is the sole exception. |
| Vega retests | ChatDemo 99.5, FieldSliderDemo 100.0 and DialogForm 100.0, each at its committed floor |

## Open acceptance gates

The cold alert-dialog script reports one repainted trigger button on frame 3 with identical geometry. The same script reproduces it when the scenario returns a prebuilt tree directly. Dialog, drawer, dropdown-menu and sheet also exhibited the mismatch. The five affected pages were the only failures in the final 170 invocations. The architect owns [issue 229](../issues.tsv#L230). The port preserves the motion samples and the independent cold check.

AttachmentDemo scores 99.9 against its 100.0 floor. The current `ours.png` has SHA-256 `556f30a8f0dad260ab331071b50b271e158a61db65a9cf3201de0f408686b018`, identical to the archived pre-port image. S9E owns [issue 219](../issues.tsv#L220).
