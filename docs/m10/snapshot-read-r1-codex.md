# SNAPSHOT-READ round 1 — Codex

**FAIL.** Two public reactive paths miss stale captures. The continuously mounted menu also allows a closed panel to take a layer. All three findings have executed Scenario repros.

## IMPORTANT findings

1. **A synchronous child scope hides a root-body read.** Mount `move || Scope::new().run(|| gui::text(label.get().to_string()))`, settle, then call `label.set(2)`. The write succeeds while the root still holds the initial text. The helper only changes ownership of what it constructs. The returned text goes straight into the mounted description. `Scope::run` enters the shared guard at `crates/gui/src/reactive/scope.rs`, and `OwnerGuard::enter` takes the active body at `crates/gui/src/reactive/runtime.rs:697`. Consequently `capture` returns before recording the read. The PoC assertion expecting a fault failed plain and cold. Preserve the enclosing capture context for synchronous construction under another allocation owner. Keep explicit untracking and actual callback entry covered separately.

2. **The free `gui::trigger` bypasses the write check.** Mount a label from `value.with(|v| v.get()).to_string()` for a labelled `Signal<Rc<Cell<i32>>>` initially holding 1. After settle, run `value.with_untracked(|v| v.set(2))` and `gui::trigger(|| value.with(|_| ()))`. This is the public notification operation for in-place changes, also exercised in `reactive/tests.rs:302`. The expected fault never arrived, plain or cold. `Signal::trigger` checks the recorded capture at `crates/gui/src/reactive/signal.rs:342`. The free function's dependency loop at `crates/gui/src/reactive/runtime.rs:2691` goes directly from unlinking the temporary reader to propagating. Cover both public notification forms in the generator, including multiple collected signals so rejection leaves the temporary reader and delivery state consistent.

3. **A caller's dormancy setter and menu visibility overwrite one another.** `Menu::content` installs a binding on the supplied div at `crates/primitives/src/menu.rs:1184`. Div attributes use last-setter ownership at `crates/gui/src/element.rs:1371`. In a settled Scenario with an open menu, `menu.content(div().size(60.0).dormant(true))` registered one layer where zero were expected, plain and cold. The reverse order also exposed a closed menu in a cold Scenario. With `keep_mounted(true)` and the model initially false, `menu.content(div().size(60.0)).dormant(false)` registered one layer. The existing reopening test passes because its input div has no dormancy policy. The panel should participate only while both the menu and the caller permit it. Retain the styled dropdown's existing structural visibility owner and binding budget.

## Verification

| Test or evidence | Result |
| --- | --- |
| `cargo test -p gui --lib reactive`, plain and cold | 85 passed and two ignored per mode. Includes the seeded referee. |
| `cargo test -p gui --lib snapshot`, plain and cold | 11 passed per mode. The implementation report records the pre-change root test failing at the missing fault. |
| `cargo test -p primitives --test menus`, plain and cold | 56 passed and eight ANNOUNCE accessibility snapshot differences per mode. |
| Primitive menu library tests | Three passed per mode, including kept-panel reopening and the structurally owned panel. The recorded pre-fix reopening run saw zero layers on open. |
| Additional sweep samples | GUI `shown_reads` and shadcn `flow_content` passed in both modes, seven tests combined per mode. No further D158 diagnostic appeared in this sample. The two false negatives above limit what a clean sweep can establish. |
| Menu binding budget | The recorded release run in `docs/m10/snapshot-read-menu22.log` shows 22 bindings on open, four on highlight and 22 on submenu, with zero setups and unmounts. |

The capture tables, membership bit, read recording and diagnostic lookup are gated by debug assertions. Unrelated writes test the bit before touching the table. Inspection found no per-frame traversal. The common mount and row entry points install the body guard. Disposal removes links in both directions, the cold flag excludes fork reads, and equal sets return before checking for a capture. The existing nested-callback, panic, disposal and slot-reuse tests passed. The seeded referee derives expected faults from its own list of live mounts and read choices. Its broken variant actually calls the untracked accessor. Failure class 27 is present.

The opt-out comments match the lifetimes at their call sites. The dialog captures its opener on opening, the styled drawer takes its construction edge, the navigation panel chooses its own entrance motion, the form stores its original reset and blank values, and the caret query applies to the current edit. The navigation fixture passes the selected item from its source using trigger identity for equality.
