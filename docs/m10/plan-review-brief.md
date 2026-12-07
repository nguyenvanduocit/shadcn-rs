# Independent review: shadcn-rs plan reorganization of 2026-11-23

You are an independent reviewer. A second reviewer from a different model family reviews the same thing in parallel. Neither of you sees the other's output. Work alone.

## STRICTLY READ-ONLY
- Do not edit, create, move or delete any file in /Users/firegroup/projects/shadcn-rs.
- Do not run cargo, build, test, git commands that change state, or anything that writes to the repo or target/.
- Read files, grep and `git diff`/`git show`/`git log` only.
- Write your report as your final message. Do not write it to a file.

## What to review
Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI: crates `gui` ← `primitives` ← `shadcn`).

In `docs/plan-2026-11-21.md` (Vietnamese), review these sections:
- "Sắp xếp lại ngày 2026-11-23"
- M11 (component chạy một lần)
- M12 (layout theo kiểu)
- M13 (frame rẽ nhánh trong release)
- M14
- M15
- M16
- M17
- the new rows in §2 "Mục tiêu tổng"
- the new graph in §3
- the edited S8 row and the M10 status block

These sections reorder the remaining work. The plan's author believes the following; test each belief against the code and the documents:
- The user approved the direction "a component runs once, like Solid / Vue Vapor / Floem" (review 12.1), replacing render-and-diff (ADR-0013).
- S8 (rewriting about 75 shadcn components) must therefore wait for M11 and M12's API, so components are rewritten once.

Inputs to read:
- `docs/review-2026-11-23.md`, especially §6, §12, §13, §15 and §18.5.
- `docs/research-2026-11-23-frontiers.md`, especially §2 and §13.
- `docs/open-issues-2026-11-23-wave-c.md`: wave C's open debt.
- `docs/adr/0013-*`, `0022-*`, `0023-*`, `0024-*`, `0025-*`.
- `AGENTS.md`.
- The real code:
  - `crates/gui/src/component.rs` and `component/`
  - `crates/gui/src/layout/`, `value.rs`, `engine.rs`, `access.rs`
  - `crates/primitives/src/`
  - `crates/shadcn/src/`

Project principles, from `AGENTS.md` and the user:
- Build the final-shape design at once, with no cheap version first and no backward compatibility or shims.
- Port core values, not CSS mechanics. Design like Compose and Flutter.
- Chrome is the reference, not the ceiling.
- Every rule lives in one place.
- Fix root causes.
- Measurements prove a design; they are not a gate before building.
- Resources are not a constraint, but rewriting the same code twice is waste.

## Questions to answer
1. **Ordering and dependencies.**
   - Is the critical path right: K1/K2, then ADR-0026, then K4, then K7 + S8, then K8? Is M12 right relative to M11 and S8? Is M13 placed after K4 for the right reasons?
   - Is there a hidden dependency or cycle? For example: K8 depends on S8, S8 depends on M11, and K8 is inside M11.
   - Can more run in parallel safely? Does anything planned in parallel actually collide on the same files?
2. **The migration path.**
   - "K4 adds show/each/dyn beside the old render path; K7 and S8 convert group by group; K8 deletes the old path in the same wave." Is this sound and consistent with the no-shim principle?
   - Is there a better cut-over? Judge by the real code: how render, expand and Part are used today in shadcn and primitives.
3. **Completeness.**
   - What from review §15, review §6/§12/§13/§18.5, frontiers §13 or the wave C open issues is missing or mis-assigned?
   - What new work does "component runs once" create that the plan does not list? Examples to check: devtools and inspect, GUI_COLD_CHECK, Members, Slot, `use_model` and `Bind`, motion and presence for exit animations under `show`, virtual list integration with `each`, the docs and stress examples, `AGENTS.md`, `crates/shadcn/README.md` port rules (S14), the verdict.
4. **Goals.**
   - Are the new goals in §2 and in M11–M13 measurable and correct?
   - Is any number or claim wrong when checked against the code? Examples: the 42 `use_context`, the 154 `component(`, the names listed for deletion in K8, and the file paths.
5. **Wave C debt triage.** Is "fix only what survives M11" applied correctly? Which open items are wrongly kept or wrongly dropped?
6. **Risk.** What is the biggest way this plan fails, and what change prevents it?

## Classify every finding
Tag each finding with:
- **Class:**
  - **systemic:** the same class of mistake recurs across the plan;
  - **architectural:** a design, ownership or ordering flaw;
  - **long-term:** right now but costly later;
  - **minor.**
- **Severity:** important or nit.

Give evidence for each finding as `file:line` or a doc section.

## Output
1. **Verdict:** sound / sound with changes / needs rework.
2. **Findings**, most important first. Each one has: class, severity, evidence, and a concrete proposed change to the plan text (what to add, move or delete).
3. **Your proposed wave order**, as a compact table, if it differs from the plan's.
4. **Claims you checked** that hold, briefly, so the author knows what was verified.

Be concrete and terse. Do not pad.

