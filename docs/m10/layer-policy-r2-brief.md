# LAYER-POLICY r2: fix brief (orchestrator, 2026-11-30)

Round 1 failed both reviews:
- Codex: FAIL, 3 IMPORTANT (`docs/m10/layer-policy-r1-codex.md`).
- Claude: FAIL, 1 IMPORTANT (its report is copied below).

This is an engine-lane task, cap 3, now in round 2. Fix at the root, and give each fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. The compositor keeps the old modal floor after an in-place toggle (Claude 1; classes 9 and 11)

**Code path:**
- `paint.rs:1655` (`tables`) builds the blocker hit and each scroller's `below_modal` from `Stack::of(frame).floor`.
- The partial `rewrite` (`paint.rs:1501-1556`) rebuilds the tables only when `compositing` is true, and `compositing` is set by placement, scroll, hit, cursor or text changes. A policy-only edit sets none of these.

**Result:**
- The page under a modal that was turned on in place still scrolls through the compositor wheel.
- After the modal is turned off, the page stays blocked.

**Fix:**
- A change of the stack floor or of a layer policy marks the compositor tables stale.
- The cold check (`layout/mod.rs:1058`, `layer_policy_mismatch`) also compares the compositor table floor, which closes the class 11 gap.

**Tests:** Claude's three cases, all through the compositor wheel:
- toggled on: the page must not scroll;
- toggled off: the page must scroll;
- mounted modal: the control case.

## 2. Removing the focus scope clears focus from a region with no focusable child (Codex 1)

**Code path:** `patch.rs:770` drops the region's implicit handle, then `focus.rs:1344` clears focus.

**Rule:** a policy edit never moves or clears focus. A region that holds fallback focus keeps it when its scope is released.

**Test:** Codex's check.

## 3. Closing restores focus to the superseded return target (Codex 2)

**Code path:** `focus.rs:1458` updates the retained scope but keeps the target list built at `:1503`, and closing reads that list at `:1444`.

**Rule:** a policy edit that changes the explicit `return_to` rebuilds the scope's saved target list.

**Coordinate with FOCUS-CHAIN (D135):** it replaces that list with a chain built once when a scope opens. The rebuild must update the chain's explicit head and keep the inherited tail.

**Test:** change the target from A to B with focus inside, then close. Focus must return to B.

## 4. The accessibility budget: a rule correction, not a code fix (Codex 3)

With eight earlier deferred roots, one toggle sends 10 entries. Codex confirms these roots do change hidden state under ADR-0024, so skipping them would leave stale accessibility.

The budget "at most 2" in the brief was wrong. The correct budget is:
- the toggled region, plus each parentless root whose hidden state actually changes;
- constant in page size;
- linear only in the number of roots that cross the floor.

Assert exactly that, at 4 and 1,024 page siblings and with 0 and 8 earlier deferred roots. Write the corrected budget in your report.

## 5. NIT

`patch.rs:235-260`: when the first evaluation panicked, the held `Some(None)` is flattened, so the cold build re-runs the closure. Use the held value.

## Claims

- `crates/gui/src/focus.rs` belongs to FOCUS-CHAIN, which is finishing round 1.
- Do items 1, 4 and 5 first. You may claim `crates/gui/src/paint.rs` (or wherever `tables` lives), `layout/patch.rs` and `layout/mod.rs`. If any of them is held, ask me.
- I will move `focus.rs` to you, or sequence items 2 and 3 after FOCUS-CHAIN commits. Ask me when you reach them.

## The Claude r1 check for item 1 (copied)

Setup:
- An 800×600 page with a 200×100 `overflow_y(Scroll)` list over 1,000 px of content.
- A mounted region: `deferred(Positioning::At{x:500,y:400}, div().layer(move || Layer::new().modal(modal.get()).dismiss(DismissPolicy::NONE).focus_scope(FocusScope::new().trap(modal.get()))))`.

Cases:
- `compositor_wheel_follows_modal_toggle`: start with modal false, then set it true, settle, and hover (50,80). The UI wheel gives (0,0), but `s.wheel(40.0)` returns true with offset (0,40). Expected: false.
- `compositor_wheel_after_modal_off`: start with modal true, then set it false, and hover (50,80). `s.wheel(40.0)` returns false. Expected: true.
- Control: start with modal true and never toggle it. `s.wheel(40.0)` returns false, which is correct.

Verified OK in round 1:
- Focus does not move on a toggle.
- A press outside is blocked and the trap holds while modal. The trap is released after.
- The a11y deltas match a full `access::tree`.
- Nesting under `show` inside a bound layer works.

## Rules

- Run only what you touched, plain and cold. Then run `python3 tools/score.py --measure`.
- Do not commit.
- Add a "Round 2" section to `docs/m10/layer-policy-r1-report.md`, then reply in a few lines.
