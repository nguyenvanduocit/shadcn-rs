# F1b fix, round 2 (cap 5)

Round-1 results:
- Opus: PASS (a01d31d9), with nits and one out-of-scope item.
- Codex: FAIL (f7840550), four IMPORTANT findings, all with repros that ran. The full code is in paseo agent f7840550-d23b-4102-ac61-edcdaac04f6d (get_agent_activity, limit 1); the repro file is quoted below.

FIRST STEP: add the four repros as permanent tests in tests/fork_r19.rs, or in a new fork_f1b2.rs. Show each one failing.

```rust
use gui::testing::check;
#[test] fn action_lend() {
    use gui::window::decoration::{Actions, WindowAction};
    let mut actions = Actions::default();
    let queue = std::rc::Rc::get_mut(&mut actions).unwrap().get_mut();
    let result = check(|| queue.push(WindowAction::Close));
    assert!(actions.take().is_empty(), "live Close queued, {result:?}");
}
#[test] fn page_lend() {
    let scope = gui::Scope::new();
    let series = scope.run(gui::chunk::plot::series);
    series.push(1, 1.0);
    let snapshot = series.snapshot_untracked();
    let (page, _, _) = snapshot.pages().next().unwrap();
    let result = page.with(|data| check(|| data.y[0]));
    scope.dispose();
    assert!(result.is_err(), "switched with live page borrowed, {result:?}");
}
#[test] fn retirement() {
    struct Dispose(gui::Scope);
    impl Drop for Dispose { fn drop(&mut self) { self.0.dispose(); } }
    let victim = gui::Scope::new();
    let result = check(|| {
        let owner = gui::Scope::new();
        let root = owner.run(|| gui::Root::new(move || {
            let guard = Dispose(victim);
            gui::reactive::on_cleanup(move || drop(guard));
            panic!("render");
        }));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| root.resolve()));
        victim.is_alive()
    });
    assert!(victim.is_alive(), "rollback restored the live scope");
    victim.dispose();
    assert!(matches!(&result, Err(gui::engine::CheckReport::Faulted(s)) if s.contains("Foreign")), "{result:?}");
}
#[test] fn signal_lend() {
    let value = gui::Signal::new(7);
    value.update(|slot| { let _ = check(|| *slot = 9); });
    assert_eq!(value.get_untracked(), 7);
}
```
Observed: action_lend `Ok(())` with a live Close queued; signal_lend 9 vs 7; page_lend `Ok(1.0)`; retirement `Ok(false)`, where a Foreign fault was expected.

## Root causes and decisions

### A. A check opened while a live reference is lent to user code (Codex 1, 2, 4: systemic, T1)
`Signal::update` lends `&mut T` (reactive/signal.rs:331). `WorldRefCell::get_mut` returns `&mut T` (world_cell.rs:230). `Page::with` lends the page under its read lock (chunk/series.rs:265). In each case the user's closure can open a check, and the check is admitted (frame.rs:552).

D4 registered lends for WorldRefCell/LogCell `with`/`with_mut` only. Closing these three sites one by one is enumeration again: the next lending API reopens the class.

Decision: close the class by construction. Pick the mechanism that does this and record it in ADR-0035 D4.
- (a) **Engine-only admission.** A check is opened only at engine-controlled points (the frame boundary, where no user closure is on the stack). Every engine path that runs user code (call_out, Signal::update/with, any `with`-style lend, handlers) raises one "user code running" depth. Check admission refuses when that depth is above 0, and reports `Skipped(InUserCode)`. Then `testing::check` called from inside any callback is refused, whatever reference that callback holds.
- (b) If (a) is impossible, every API that lends a reference to user code goes through one lend helper, and a lint forbids returning `&mut` or `&` from world/logged state outside it.

`WorldRefCell::get_mut` (on an exclusive `&mut self`, as with RefCell) must not let a check write live state. Covering it with (a) is enough, provided nothing can hold that `&mut` across a check admission. Otherwise remove it, or route it through the lend.

Mutant: remove the refusal or the depth bump at one entry point (for example Signal::update). The matching test must fail.

### B. retiring stays active through the destruction of app values (Codex 3: architectural, T1)
Root::poison (component.rs:1711) holds retiring across unmount. Unmount runs settle, which drops cleanup closures the check made. A captured app destructor then disposes an unrelated live scope, and the check reports success.

The architect's D3 says retiring authorises only the named engine disposal. Decision:
- retiring must cover exactly the engine's own `Scope::dispose` call: the specific scope ids being retired, for example a set of permitted ids, or a guard re-checked per dispose call against its target.
- It must not cover any disposal reached while dropping app values: cleanup closures, captured values or settle.
- Equivalently, drop app values outside the retiring window.
- The same applies to render's each_to_completion site.

### C. Nits (Opus)
- `Page::with` lends the whole page, including points appended after the snapshot, not "its prefix" as D5 states. Lend exactly the snapshot's prefix (a slice up to the snapshot length), or correct D5.
- `push` on the same series inside `with` deadlocks on the RwLock. With A in place, decide whether `with` may run app code at all. A safer shape: copy or lend a slice without holding the lock across user code, or document and debug-assert against re-entry.
- Note for F2 in ADR-0035: the D3 refusal, retiring, LENDS and WORLDS are debug-only today. F2 must switch them on together with is_cold.

### D. Out of scope (filed against F1b M11, long-term)
A live value set aside by a runaway check is never ended, and the fault text says "the live state is whole". Do not fix the mechanism this round. Do fix the fault text so it does not claim "whole" when values were set aside, and add T1's carve-out to ADR-0035.

## Checks
- fmt, own lines.
- clippy --workspace --all-targets -D warnings. K4a may be red in component/control; report it, do not touch it.
- fork_* suites, obligations, cell_fields, process_state, window_owns_work.
- gui lib engine:: reactive:: list:: chunk::, plain and with GUI_COLD_CHECK=1.
- primitives tests and shadcn lib tests.
- teardown_cost: one release run, compared with round 1's numbers.
- Revert proof for A and for B.

Report: the mechanism chosen for A, with file:line and a list of the user-code entry points it covers; the B fix; the tests going from failing to passing; mutants; ADR edits; cost.
