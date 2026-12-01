# SNAPSHOT-READ round 2: verify only (engine lane, cap 3)

Read first:
- `docs/m10/snapshot-read-r2-brief.md`;
- the "Round 2" section of `docs/m10/snapshot-read-r1-report.md`, from line 86;
- your own round 1 review (`snapshot-read-r1-codex.md` or `snapshot-read-r1-claude.md`);
- D158 in `docs/decisions.tsv`.

Do not hunt for new problems.

## Check

1. **Your round 1 repros.** Rebuild each one and mark it FIXED or NOT FIXED, with the observed values.
   - Codex:
     - (1) a `Scope::run` read inside a root body faults on write;
     - (2) the free `gui::trigger` faults like `Signal::trigger`, including several collected signals and consistent state after a rejection;
     - (3) `menu.content(div().dormant(true))` while open, and `content(div()).dormant(false)` with `keep_mounted` and the model false, both register 0 layers. Check both setter orders.
   - Claude:
     - F1, a body showing `Computed::get` then writing its source faults, and an equal or masked write does not if the design says so;
     - `run_owned` and `detached` inside a body;
     - N1, a `Collection` read names the app line and the signal label.
2. **Dormancy readout.**
   - The caller and primitive gates combine at `layout/patch.rs`, the one reader. No third cached flag, and no new binding.
   - Menu release counts stay 22/4/22, with 0 setups and 0 unmounts.
   - `dormant_when` is in the `access/bound.rs` inventory and in the closure test.
3. **Sweep fixes.** These must be real bindings or controls, or untracked only with a true reason:
   - `chart.rs`: the mark key, and hover keyed by structure with geometry as bindings;
   - `message_scroller.rs`: the untracked initial fallback;
   - `tooltip.rs`: the item is `(side, RGBA bits)` and the colour is rebuilt with `from_bits`, with no theme reread in the row.

   Each keeps its counts: chart resize gives 0 setups and 0 unmounts, and tooltip open and close are unchanged.
4. **K8's `Rows.next_row` patch in `control.rs`.** `cell_fields` passes, and the counter is no longer a shared `Cell`.
5. **Generator.** New seeded steps cover computed, nested owner scopes, `detached`, both trigger forms and collection reads. A broken variant fails each one.
6. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

Out of scope:
- API's in-progress `code_block` build and clippy errors (external);
- the seven LAY-ORACLE oracle failures.

If shadcn does not build because of API's code_block work, test `gui` and `primitives` first and retry shadcn later. Report it if it stays broken.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/snapshot-read-r2-codex.md`. Claude replies in text.
