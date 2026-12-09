# GUI-MONO brief: cutting chatcn's build cost at gui's generic API edge

GUI-MONO is an engine-lane task. Its ledger entry was added by the owner on 2026-12-09, at the user's request.

## Problem

The chatcn debug lib is about 3 GB. Each edit costs about 7 CPU-minutes, and a chatcn test binary links about
4 GB of objects in about 5 minutes. D236 notes about 2.1M closure monomorphizations through gui generics.

Example: `crates/gui/src/element.rs:974` `on_click(f: impl Fn(&ClickEvent) + 'static)`. Its whole body
(`Rc::new`, the nested closures, the implicit-link role logic) is compiled again for every distinct closure type.
The same holds for every builder or handler that takes `impl Fn` or `impl IntoElement` and does real work before
erasing.

## Direction the user approved (2026-12-09)

Erase at the API edge, in one build mode.
- The public generic fn keeps its signature, so callers do not change.
- Its body becomes one line: box the argument (`Rc<dyn Fn>` or `AnyElement`-style) and call a non-generic inner
  fn that holds all the logic.

Do NOT add a second build mode, such as Leptos's `--cfg erase_components`. The user and the supervisor rejected it
for these reasons:
- what is tested differs from what ships;
- the measure and bench numbers would no longer be comparable;
- replay could diverge between the modes;
- every check would run twice;
- changing RUSTFLAGS rebuilds the whole dependency graph;
- release builds stay slow;
- the extra cfg branches add complexity.

## Peer evidence so far (extend it in the research note)

- GPUI: `references/zed/crates/gpui/src/elements/div.rs:615`. `on_click` is `click_listeners.push(Rc::new(listener))`.
  Children erase through `into_any_element()` (`references/zed/crates/gpui/src/element.rs:140-165`).
- Leptos: `references/leptos/tachys/src/erased.rs` and `references/leptos/leptos/Cargo.toml:139-146` (`erase_components`).
  This is the two-mode approach we rejected. Read their issues and notes for why they needed it; that is the
  failure evidence.
- std: the inner non-generic fn pattern, e.g. `fs::read<P: AsRef<Path>>` calls `inner(path.as_ref())`.
- Also look at Dioxus (`Callback` / `EventHandler`), Xilem (`AnyView`), Floem and iced, using refx
  (`refx peers ... -a behaviour`) or grep. Look for how each takes handlers and children, and for any
  compile-time or monomorphization bug reports.

## Phases

Each phase ends with a short report to the supervisor.

1. **Measure (no source edits).** Install `cargo-llvm-lines` if it is missing. Run it once on the chatcn lib with
   features as in its tests (`SHADCN_RS_AGENT=GUI-MONO cargo llvm-lines -p chatcn --lib`, adding `--features
   gallery` if that is what the tests build). Record:
   - the top 40 functions by lines × copies, grouped by the gui, primitives or shadcn fn they come from;
   - the total llvm lines;
   - the chatcn rlib size;
   - wall time of `cargo check -p chatcn` after touching one chatcn file.

   Write these to `docs/m10/measure-gui-mono.md`. Run one build at a time, because other engine builders are active.
2. **Research note:** `docs/research-2026-12-09-gui-mono.md`, with peer file:line citations as above. It names
   which gui/primitives/shadcn fns to thin, in what order, and with what erasure: `Rc<dyn Fn>`, `Box<dyn>`, an
   inner fn taking `&dyn`, or `AnyElement`. It also covers the risks:
   - the hot-path cost of one indirect call per event;
   - `'static` and borrow changes;
   - `#[track_caller]` and lint sites that must keep working;
   - the cold check and replay, which must be unchanged.
3. **Decision:** the architect records it with `guard.py decide architecture ...`. performance-DX signs the budget:
   targets for total llvm lines, the rlib size, the check time after one edit, and no REGRESS in
   `score.py --measure`.
4. **Implement:** one engineer, engine lane, cap 3. Start only after GUI-INTRINSIC releases `crates/gui/src/element.rs`
   and `styled.rs`. Re-measure with the phase-1 commands and record before and after in the measure doc. Run the
   touched modules' tests only (D238). Codex + Claude review.

5. **Guardrails (the user approved them on 2026-12-09).** These land after phase 4, so the ratchet and the check
   start from the reduced baseline.
   - Add this AGENTS.md Principles line under Engineering invariants: "A public generic fn of gui, primitives or
     shadcn that takes a closure or an element only boxes it and calls a non-generic inner fn.
     [`tools/check.sh` generic-edge check; `score.py` llvm-lines ratchet]".
   - Add a `tools/check.sh` step: a small `syn`-based scan of `pub fn`s in gui, primitives and shadcn. A fn with
     an `impl Fn*`, `impl IntoElement` or generic parameter fails when its body is longer than a few statements and
     does not forward to a non-generic fn at once. Exceptions are listed with a reason, as lint sites are. It must
     run in seconds.
   - Add a `score.py` ratchet: the chatcn lib's `-Zdump-mono-stats` total (instantiations and size estimate), written
     at GATE, K8 and RELEASE. It is measured with mono-stats, not llvm-lines, because llvm-lines swapped the 16 GB
     machine on chatcn and mono-stats takes about 5 min. The total never rises past a small tolerance.
   - The phase-1 measure showed that the biggest costs are not `pub` (`runtime::with`, `value::set`, `in_owner`, the
     gate fns, the `Mount`/`Rows` impls, `gui_tls::with`). So the scan covers every visibility in gui, gui-tls,
     primitives and shadcn, not only `pub fn`.
   - Add one item to the `review` skill checklist.
   - As built (GUI-MONO-GUARD): `tools/edgescan` and its `allow.tsv`, the AGENTS.md line, the review item; the
     score.py and measures.txt part is specified in [handoff](handoff-gui-mono.md) "Pending for score.py/measures.txt".

## Rules

AGENTS.md Principles apply:
- edit with Edit/Write only;
- no /tmp;
- no full suites (D238);
- `tools/check.sh <paths>` before commit;
- never commit `.claude/`;
- notifyOnFinish false.
