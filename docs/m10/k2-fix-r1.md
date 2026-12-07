# K2 fix round 1 (reviews: Codex Astra FAIL 6, Fable FAIL 1 + nits). Decisions are made; apply them.

Both reviewers independently found #1. I verified #1, #2/#3 (interact.rs lookup/bind, EARLY table, EARLY_WAITERS.wake(EVERY)), #5 (Waiters::wake scans every slot) in the code.

## Decisions

A. **A flag source registers on the HANDLE, not on the node's flags** (Codex 2, 3; Fable nit "early-bound wake is broad"; Fable out-of-scope "owner rebuilt"). Root cause: a source's registration belongs to whichever node the handle was bound to when it ran, and the handle→node mapping has no notification.
   - Each `Interaction` handle that has source readers owns one `Rc<Waiters>` in `HANDLES` (created on first watch, removed when its last `Wait` drops). It is independent of binding.
   - Writing a node's flag wakes the list of the handle bound to that node (the node's flags know their handle id).
   - Binding a handle to a node (first bind, rebind to a replacement row, rebuild after a show toggle) wakes that handle's list once (EVERY), since the value may have changed. Unbinding does the same.
   - Consequences: the capped `EARLY` table and `EARLY_WAITERS` go away for sources (the closure path keeps its own `bind` signal mechanism unchanged — closures are out of K2 scope; note the owner-rebuilt limit of closures in your report). No global wake; no eviction.
   - Tests: reader of a handle whose node is removed and the handle bound to a replacement node follows the replacement's hover; 65+ distinct unbound handles read, then one bound — only its readers run, and it follows hover; owner node rebuilt by a show toggle while another node reads it.

B. **`keep` compares the mask** (Codex 1, Fable 1). A rebind to another flag of the same handle updates the registration (update the mask in place, or re-register). Test: a mount rebound from Hovered to FocusVisible follows focus-visible and is not woken by hover.

C. **A group or hub never serves a stale value after a panic** (Codex 4). `armed` must only become true after `read` returned; a read that unwinds leaves the hub dirty so the next run reads again. Test: cache a read, change the signal, make the next read panic once, retry → new value.

D. **Wake cost follows live mounts, not peak** (Codex 5). Store waiters densely (swap-remove on drop, the moved waiter's `Wait` learns its new index through a shared cell, or equivalent). Registering in steady state still allocates nothing. Test: grow a group to N mounts, drop to 1, a change visits 1 waiter (count visits in test builds).

E. **Constant theme values do not subscribe** (Codex 6, Fable nit). `bind_corner(Corner::None|Px|Full)` and `bind_shadow(ShadowStep::None)` give a plain value, registering nowhere. Test: a radius change runs no `Corner::Full` mount.

F. **A one-mount signal source costs no more than the closure it replaces** (Fable nit, architectural). Measure allocations (heap measure used by the *_alloc tests) for one mount of `.background(sel.map(..))` vs `.background(move || ..)`, and make the source path ≤ the closure path (e.g. no hub until a second mount, or a hub that is the subscription itself). Add the allocation test.

G. **A map that reads a signal is a debug report** (Fable nit, long-term). `Mapped`/`Grouped` maps run untracked by design; in debug builds, a signal read inside the map panics with a message naming the setter call site (`#[track_caller]` location), telling the user to use a closure or a Group. Test.

H. **Hidden-node churn** (Fable nit): don't drop and re-make a hub held only by a hidden node on every parent resolve; reuse the hide mark and Vec. Test via a frame request path (not a direct `lay_out` call) that a node hidden by a source comes back, and that repeated parent resolves allocate nothing.

I. Minor: `ThemeHandle::groups()` reads the one field inside `with_untracked`, no whole clone. `Toggle` does one `HANDLES` lookup per run.

J. Tests also missing per Fable: a node hidden by a flag source of ANOTHER node (tooltip shown on trigger hover); waiter slot reuse across repeated mount/unmount (checks the waiter lists, not just the reactive graph).

## Rules
- /tmp/m10/rules.md applies. Each fix needs a test that fails without it, proven by a targeted revert of your own lines with Edit.
- Other agents are editing now: crates/gui/src/list/* and layout/engine/cache.rs (list bugs), crates/gui/src/gpu/* (shader check, V3), a new crate crates/gui-display/ plus small edits to clock.rs/window.rs/app.rs (D1; if the workspace manifest fails to load because gui-display is mid-creation, wait and retry), and V2's cold-check files. Re-read before each edit. Do not run rustfmt on whole files others are editing: rustfmt only files you own exclusively, and for shared files (interact.rs, layout/patch.rs, layout/tests.rs) format by hand.
- Checks: cargo test -p gui (sources, lib), -p shadcn (theme_groups, callbacks), GUI_COLD_CHECK=1 on the same, clippy -D warnings on gui+shadcn (others' files excepted), bench.sh 0 SLOWER, stress --run (shuffle known red, must not get worse).
- Report: per decision what changed, test name, fails-without-fix yes/no, files, command results, anything left.
