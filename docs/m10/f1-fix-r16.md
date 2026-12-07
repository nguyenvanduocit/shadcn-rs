# F1 — fix round 16. Reviews r16: Codex FAIL 2 (/tmp/m10/f1-codex-r16.md; full repro code: paseo get_agent_activity 8968f814-7865-4aa4-8292-7059d23ebaa7 limit 1), Opus FAIL 1 systemic with 3 repros (/tmp/m10/f1-opus-r16.md; full code in /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/ad85eaa41f1cc3057.output, last assistant message).
FIRST STEP: all repros (Codex 1a root-through-get, 1b nested slab, 2 standalone root; Opus three pin tests) as regression tests, shown failing.

## Why round 15 did not close the class
Two gaps, each one structural:
- **The quarantine pins whatever it forgets.** Forgetting is the right answer for values we cannot inspect, but anything the fork holds can reach live values: engine-made copies of live Rc (logged map entries, scroll State shares), [Fork] cells pointed at live handles, and opaque closures capturing live Rc. Round 15 tried to make each box "not hold live things" one path at a time (Parts for Rc only). Opus I1 and Codex 2 show both the engine paths and the opaque path still pin. The opaque path cannot be closed by inspection, ever.
- **A read lends live interior state.** `ForkMap::get` on an untouched key lends `&V` of the live value. Any V with interior mutability (Cell, RefCell, a nested ForkSlab/ForkMap with its own shadow) lets the check change live state or leak its shadow into the next check (Codex 1). S7's "values are Copy, ForkClone or replace-only" is not enforced on V.

## Decisions
1. **Revise S2: disposal continues past a fault; only a runaway is set aside.** This replaces "forget the rest after the first fault".
   - Each disposal box is dropped under its own catch, in the fork world, under the watch.
   - The first fault wins the report; later faults are recorded as secondary. The check is still `Faulted` and checks on the engine are still poisoned.
   - Disposal does NOT stop at the first fault. It continues through every box, then through the fixed point.
   - This is Rust std's own rule for drop_in_place of a slice (the remaining elements are still dropped after one panics). The only difference is that std then aborts on a second panic, while we catch each one separately, so there is no abort.
   - Setting aside (mem::forget) happens only when the fixed point exceeds its round or box bound (a runaway). That is the one case where running more user code cannot terminate.
   - Consequence: nothing an ordinary fault touches is pinned. Engine copies, [Fork] cells and opaque closures all drop, so the Opus 3 repros, Codex 2, and the admitted no-scope Views/Sender cases are all closed by the same rule.
   - ADR-0034 S2: record the change, why the committee's "stop running user code" is narrowed to the runaway case (user Drops here run in the fork world, where they are legitimate; each is caught; the payload is normalised), and the std precedent.
   - Tests:
     - two faulting boxes in one batch plus a live-handle box after them: both faults are reported in order, the live handle is released, and nothing is pinned;
     - a runaway still sets aside and terminates;
     - V3 generated sequences with multiple faults.
2. **Obligations still never depend on a refcount, even under a runaway.** A runaway set-aside can still pin, so S4 must hold without relying on disposal.
   - Root::new (standalone, detached scope) registers its unmount with the creating owner: the current scope, or else the current window (the clip agent is making every outside entry a turn of a window and having windows own scheduled work; coordinate on the hook). If neither exists, Root::new is a debug panic and documented.
   - The obligations lint gets a class "ends on last Rc", which is forbidden.
   - Test: Codex 2 with a runaway instead of a single fault.
3. **Seal V for logged collections, and make reads unable to reach live interior state.**
   - `ForkMap<K, V>` / `ForkSlab<T>` require `V: ForkValue`, a sealed trait implemented for:
     - Copy types;
     - engine ForkClone states audited to expose no interior mutation through `&`;
     - replace-only handles.
   - Cell/RefCell/ForkMap/ForkSlab/Rc<RefCell<..>> as V is a compile error (fixtures). Nested logged collections are refused at compile time.
   - Audit each engine ForkClone state (scroll State, list, columns, WindowFocus, MemoBox) for interior mutation reachable from `&`: e.g. scroll's shared `hook`/`take`/`reveal`/`on_wheel` Rc. A check calling a shared live callback through `&` must not mutate live state, or the field must be copied on first write. List each field and its rule in ADR-0034 S7.
   - Tests: Codex 1a and 1b as compile-fail fixtures; positive controls.
4. **Disposal cost scales with what needs user code.**
   - Parts splits only values whose Drop may run app code. Std types with a known, user-code-free Drop are dropped whole in bulk, through a sealed `InertDrop` set: String, Box<str>, Vec/VecDeque/HashMap/BTreeMap of InertDrop, and Copy.
   - Measure in release: teardown after a check that builds a 1M-entry `HashMap<u64, String>` and a 1M-entry `HashMap<u64, Box<dyn FreshValue>>`. Report ns per entry and allocations against a plain std drop of the same map. Target for the inert case: within 1.2× of std. For the user-Drop case, report the number and the per-box overhead.
   - Opus N1 (2M boxes) is covered by the same rule.
5. **Oracles.**
   - V2 generates faults after engine writes to logged pieces holding Rc/Arc and to scroll/list handles, with several faults per run, then live owner releases. Compare strong counts / drop flags of live values.
   - Mutants:
     - "stop disposal at first fault" (the old S2) must be caught;
     - "V unsealed" via the compile-fail fixture;
     - "Root::new without owner registration".

Files others edit:
- Clip (r16): engine/turn.rs (Turn capability, Here), app.rs Pipeline close turn, focus.rs CURRENT, list/view.rs owned_by_window, mailbox.rs. Clip owns the window-owned registration; you own the S4 lint table. Coordinate on Root::new's owner hook by re-reading turn.rs before you edit.
- Scroll: compositor/*, window.rs, edit.rs.
Checks: fail-without; fmt own lines; clippy -p gui --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; fork_owns_only_its_own, fork_doom, obligations, process_state; primitives; shadcn lib; release measurement for decision 4.
Report as before, including the ADR-0034 S2/S4/S7 diffs.
