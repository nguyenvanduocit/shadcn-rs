You are an independent design reviewer. Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. A second reviewer from another model family reviews the same documents in parallel. Neither of you sees the other's report.

## STRICTLY READ-ONLY
- Do not edit or create files in the repo, and do not change git state.
- Read the code and documents. You may run `cargo check` or narrow tests if needed, but you do not need to.
- Other agents are currently editing `crates/gui/src/value.rs`, `layout/binding.rs`, `gpu/`, `window/`, `Cargo.toml`, `text/fonts.rs` and `code_block/`. Ignore churn there.

## What to review
Two new ADRs, the design for the next large step:
- `docs/adr/0026-a-component-runs-once.md`: components run once, like Solid, Vue Vapor and Floem. It replaces ADR-0013's render-and-diff.
- `docs/adr/0028-a-frame-can-fork-in-release.md`: a forked frame in release builds, with a typed outbox for effects. It is the shared basis for cold checks, trials, replay and agent previews.

They implement the plan in `docs/plan-2026-11-21.md`:
- the section "Sắp xếp lại ngày 2026-11-23";
- the M11 section, including its list "ADR-0026 (K3) phải quyết" and K4a–K4f;
- the M13 section, F0–F4.

The background is in `docs/review-2026-11-23.md` §6, §12 and §18.5, and in `docs/research-2026-11-23-frontiers.md` §2 and §13. Read the existing ADRs 0012–0025 for context. ADR-0013 is the one being replaced; ADR-0024 and ADR-0025 are affected.

The user chose these directions and delegated the approval of the details. Do not re-argue the direction (run once; a fork in release with an outbox). Review whether **these decisions** are correct, complete and buildable against **the real code**.

## SCOPE and ranking
Rank a finding IMPORTANT if any of these hold:
- a decision is wrong for the real code (it would not work, or would break an existing behaviour or test);
- a decision contradicts the other ADR, the plan or an unchanged ADR;
- a required item from the plan's "phải quyết" list or from F0–F4 is missing or left vague;
- a decision forces a later rewrite of the work it gates (S8: about 75 components);
- an invariant cannot be enforced as described, for example a "type-level" claim that is really a convention.

Report minor issues as NIT. Report real problems outside these ADRs as OUT-OF-SCOPE, one line each.

## CLASS
Tag every finding with one of these classes:
- **systemic:** the same flaw appears across the design;
- **architectural:** a design or ownership flaw;
- **long-term:** costly later;
- **minor.**

For each systemic or architectural finding, name the root cause.

## Look for, at least
- **ADR-0026:**
  - Is the cold-frame definition a real independent referee? Would its "structural referee" catch a wrong keyed move, or a missing insert?
  - Does `NodeId` replacing `NodePath` work for focus, motion, a11y, inspect and the compositor? The compositor scroll identity uses path plus owner instance.
  - Is the K4c windowed `each` sound for a list of 10 million rows: stable origin, pinned rows, focus kept, anchor?
  - Does the K4d leaving-branch rule allow only one leaving branch per control node? Is that enough for fast toggles, toasts and stacked dialogs?
  - Is "Bind loses P" sound?
  - Do slots as receiver-called closures work for primitives that decorate a `Div` today (`tabs.trigger(root, …)`)?
  - Can the debug-time "tracked read outside a binding" report be enforced without false positives?
  - Is the frame phase order compatible with ADR-0015 (three threads) and ADR-0024 (layers, focus scopes)?
  - Are the six teardown steps compatible with the layer stack and focus return?
- **ADR-0028:**
  - Is "zero cost when closed" true for each policy?
  - Can the registry and lint scheme actually find the eight process-wide counters and the style interner?
  - Is "a captured `Sender` posts instead of sending while a fork is open" sound across threads?
  - Do commit-once by type and the panic rules hold?
  - Is release sampling after 60 s idle safe with the outbox?
  - Is the effect API "no synchronous result" compatible with the clipboard read and with accessibility actions?
- **Both:**
  - Do the two ADRs agree on what a cold frame re-runs?
  - Do they contradict ADR-0023, the cold-check definition?
- **Open questions:** the author left 9 open questions in a report you have not seen. Find what the ADRs leave undecided yourself.

## Final answer
Give a verdict of PASS or FAIL. Then rank the findings important / nit / out-of-scope, each with its class, the ADR section or file:line, and a concrete failure scenario. Be concise.

