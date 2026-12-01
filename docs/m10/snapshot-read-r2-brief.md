# SNAPSHOT-READ round 2: fix brief (engine lane, cap 3)

Round 1 failed both reviews:
- Codex (`docs/m10/snapshot-read-r1-codex.md`): 3 IMPORTANT.
- Claude (`docs/m10/snapshot-read-r1-claude.md`): 1 IMPORTANT, which overlaps with Codex 1.

Read both. Rebuild each repro as a real test and show it fails before you fix anything.

## Fix

### 1. Missed reads through `Computed` and `Scope::run` (Claude F1, Codex 1)

`Runtime::capture` records only a direct `Signal::with` made while `rt.body` is set and `active_sub == NONE`.

**Computed.** A body that reads a `Computed` never captures the computed's sources (`computed.rs:105-119`). Fix:
- Record body reads of a computed.
- Fault when a write marks a captured computed dirty.

Tests:
- A body shows `doubled.get()`, then the source is written. This must fault.
- A computed whose value does not change, because the write is equal or masked, must not fault, if your design can tell. If it can't, say why.

**Owner guards.** `OwnerGuard::enter` takes `rt.body` (`runtime.rs:697`), so `Scope::run`, `run_owned` and `detached` inside a body hide its reads. Fix:
- Synchronous construction under another owner keeps the enclosing body context.
- Only `untracked` and real callback or handler entry clear it.

Tests: one each for `Scope::run`, `run_owned` and `detached`, all inside a body.

### 2. `gui::trigger` bypasses the write check (Codex 2)

`runtime.rs:2691` goes straight from unlinking the temporary reader to propagating. Fix:
- Route it through the same `check_write` as `Signal::trigger` (`signal.rs:342`).
- With several collected signals, a rejection leaves the temporary reader and the delivery state consistent.

### 3. Competing dormancy setters on the menu (Codex 3)

`Menu::content` installs a binding on the caller's div (`menu.rs:1184`), and div attributes are last-setter-wins (`element.rs:1371`). The bad cases:
- `menu.content(div().dormant(true))` with the menu open registers a layer.
- `content(div()).dormant(false)` with `keep_mounted` and the model false registers a layer.

Fix: the panel participates only while both the menu and the caller allow it. Either combine the two values, as menu AND caller, or make a caller-set dormancy on menu content a named fault. Keep the styled dropdown's structural owner and its 22-binding budget.

### 4. Collection reads name the library line (Claude N1)

`Collection::len` and `iter` should forward `track_caller` in debug, and the signal label should show in the fault.

## Generator

Each gap above becomes a seeded step:
- computed reads;
- nested owner scopes;
- `detached` inside a body;
- both trigger forms, with several signals;
- collection reads.

Show that a broken variant fails each new step.

## Sweep

After the fixes, rerun the workspace sweep on the gui, primitives and shadcn tests, plain and cold. The new detector can now see computed snapshots and snapshots taken under a scope. Classify every new hit the same way as in round 1:
- **(a) real bug:** list it for K8;
- **(b) intended:** use `get_untracked`, with a reason;
- **(c) false positive:** fix the detector.

Ignore failures that come only from the ANNOUNCE Log snapshots.

## Run

Run each of these plain and cold:
- `-p gui --lib reactive` and `snapshot_`;
- `-p primitives --test menus`;
- `menu_measure`, in release.

Also run three-crate clippy.

Add a "Round 2" section to `docs/m10/snapshot-read-r1-report.md`. Don't commit.
