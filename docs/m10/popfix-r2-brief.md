# POPFIX r2: fix brief (orchestrator, 2026-11-30)

Round 1 reviews:
- Codex FAIL: `docs/m10/popfix-r1-codex.md`.
- Claude PASS with NITs: `docs/m10/popfix-r1-claude.md`.

The architect ruled on the contract as D132. The amended text is in ADR-0037 §3; read it first. This is an engine-lane task with cap 3, now in round 2. Fix at the root, and give every fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. NodeRef semantics (Codex IMPORTANT 1, resolved by D132 as "not a bug")

A `NodeRef` is a caller-owned name. It points to whichever live node carries it this frame. Change the behaviour to match:
- A node whose exit animation is playing answers no ref.
- Two live nodes carrying one ref are reported once as a misuse. Layout and accessibility both take the first in tree order. Today `access.rs:580` and `:679` keep the last inserted while `layers.rs:197` takes the first, so make them agree.

Tests:
- Codex's first repro, with expected offsets 20, 0, 20.
- A ref on both the leaving and the entering mount during an exit resolves to the entering one.
- Two live carriers give one report, and layout and accessibility pick the same node.

## 2. A bound anchor change schedules no frame (Codex IMPORTANT 2)

At `layout/write.rs:382`, replace `reactive::untracked` with `Tracker::run` (`layout/binding.rs:166`):
- The bound positioning gets its own tracker on the layer root, marked with `need::PLACE`.
- A signal it reads re-places only that layer and calls `frame_due`.
- The layer-reuse filter treats that mark as a change.
- Fix the doc comment at `element.rs:2290` so it no longer says "untracked".

Tests:
- Codex's second repro, unchanged: a frame is due and the popup moves 20 px.
- A positioning closure that panics under the tracker is contained (class 1).

## 3. Claude NITs folded in

- **Class 11.** The identity generator (`layout/referee/tests.rs`) also attaches owner-issued refs. A deliberately broken lookup (for example, matching by key) must be shown caught.
- **Layer reuse.** The `Over` layer-reuse condition in `write.rs` gets a test that fails without it.
- **Stderr noise.** Drop the per-frame "Over alignment target missing" stderr print, or report it once per layer per transition. It is an ordinary case now.

## Claims and rules

- Your claim now also includes:
  - `crates/gui/src/access.rs`;
  - `crates/gui/src/layout/binding.rs`.
- Other agents are working at the same time:
  - LAY-OVERFLOW (`layout/engine`) is in review, so do not edit it.
  - PORT-base and PORT-rest are editing too.
- Edit only with Edit/Write, never `/tmp`, and format only your own files.
- Run the touched tests plain and cold: `k4green_identity`, the referee lib tests, `select_lists`, `shadcn slice`, `shadcn --lib select::`. Then run `python3 tools/score.py`.
- Delete the leftover reviewer repro files if any are still present: `crates/gui/tests/poc_popfix_codex_mount.rs` and `repro_popfix_*`.
- Do not commit. Append a "Round 2" section to `docs/m10/popfix-r1-report.md`, then reply in a few lines.
