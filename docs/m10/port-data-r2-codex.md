# PORT-data round 2 verification — FAIL

| Round 1 repro | Verdict | Observed plain and with `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| Vertical resizable group in a 200 px parent | FIXED | The group fills 200 × 200 px. Its two equal panels share the space left by the 1 px handle. Caller width and live height overrides also passed. |
| Caller-white table row through selection and deselection | NOT FIXED | The row painted white → theme muted → white. The resting background is repaired. Selecting the row still covers the explicit caller color. |

The supplied six `style_defaults` tests passed in both modes. The table test explicitly expects muted during selection. I reran it with the round-1 expectation of white at that step. It failed in both modes, with RGB channels of 0.96058697 instead of 1.0. Before the port, a caller could apply white after the selected-row default. The current mount applies the selected background after the caller's write. This is the selected case of the original finding. [Mount path](../../crates/shadcn/src/table.rs#L159)

All four related checks passed in both modes. The sidebar filled 220 × 130 px with the caller's white background. Stepper retained its default 8 px gap and centered alignment, and accepted a 17 px gap with start alignment. The carousel region followed a 40 px spacer by default and moved to y = 0 with caller-supplied absolute positioning. Table rows retained a 3 px side border, and reordering restored either the default 1 px or caller-supplied 4 px bottom border when a row ceased to be last.

## Orchestrator resolution (2026-11-30): the table row is FIXED by the reference

The "NOT FIXED" verdict assumes the caller's white should survive selection. The reference says otherwise.

**The reference.** shadcn's TableRow is `border-b transition-colors hover:bg-muted/50 data-[state=selected]:bg-muted` (`references/shadcn-ui/apps/v4/public/r/styles/new-york/table.json`). shadcn-vue matches it.

**Why muted wins.** A caller's `bg-white` merges with the defaults; tailwind-merge keeps both, because they carry different variants. The selected variant's `[data-state=selected]` attribute selector then outranks the plain class. In the browser, a selected row therefore shows `bg-muted` even when the caller set white. Unselected, it shows white, and after deselection, white again.

**The verdict.** The round-2 behaviour (white → muted → white) is the port-brief rule (`port-data-r2-brief.md` item 2), and it matches Chrome. The round-1 complaint about the unselected state is fixed. The selected case is the reference's intended behaviour, not a regression.

PORT-data round 2 is accepted as PASS.
