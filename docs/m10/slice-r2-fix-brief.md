# SLICE r2: fix brief (orchestrator, 2026-11-30)

Review r1: both reviewers FAIL. Reports are `docs/m10/slice-r1-codex.md` and `docs/m10/slice-r1-claude.md`.
SLICE is an engine-lane task with cap 3, so this is round 2. Fix at the root, and give each fix a test that fails
without it. The original SLICE engineer's session is gone; you take over the uncommitted SLICE work in the tree.
Read `docs/m10/slice-plan.md` and `git diff HEAD` for the SLICE paths (`python3 .claude/guard/guard.py status`
lists the claim).

## What to fix

### F1. A late call into a disposed owner: `once::UseModel` (Codex, IMPORTANT, failure class 19)
- **Failure.** `use_model(Bind::model(value))` runs in a child scope. The child scope is disposed, then
  `answer.set(2)` panics with "this signal was disposed". The panic comes from `once.rs:131`, which checks
  the parent's live `shown` and then writes the child's disposed `write` (`once.rs:87`, `reactive/signal.rs:213`).
- **Root rule.** A handle that outlives its owner is dropped quietly, never panics. Peers do the same: a Solid
  setter after its owner is disposed is a no-op, and `Callback::call` here returns `Option`.
- **What to change.** Check the liveness of the slot actually written (use a `try_` path), or allocate `write`
  in the owner that also holds `shown`. Pick whichever keeps one rule for every handle that `once` hands out.
- **Audit.** Check every other handle `once` hands out the same way: `get` after dispose, and the `on_change`
  of a bind dropped while the list sleeps.
- **Test.** The Codex repro, plus the same check through shadcn tabs and select (unmount, then a late write).

### F2. Read once where it used to be read again (Claude, IMPORTANT, failure class 18)
- **Rule for run-once bodies.** Theme and Design reads, and any input that can change, go through bindings:
  closure attributes (K4b, "every Div attribute takes a value or a closure") or a structure control. Never
  read them as a value captured at setup. This is the pattern every PORT family will copy, so make it explicit
  and easy: a short helper is fine (for example a `themed(|t| ...)` closure attribute), but no new mechanism.
- **Select (`select.rs`).** Bind the trigger colours (:128-134), the list's popover and border (:311-323) and
  the item colours and check (:545-559) to `theme()`. The root at :244 is an old `component(flags, …)`;
  inputs that can change (flags such as `invalid`) become values or closures read in bindings.
- **Command (`command.rs`).** `max_h`, `names`, the sections and the footer are read untracked (:393, :425, :463).
  Where these come from a legacy parent that renders again with a new closure, that part is bridge (K8), and
  you only need to note it. The scheme switch is not bridge: the combobox demo's rows capture `t`. Make the row
  builder read the theme in bindings, and fix the demo (`examples/docs/pages/combobox.rs`).
- **Tabs.** They already follow the scheme; keep them as the control in the test.
- **Test.** The Claude repro `scheme_switch_reaches_the_select_trigger`: the select trigger, list and items
  change colour on a scheme switch. Add the same for the combobox demo rows.

### F3. The cold check never rebuilds run-once bodies (issue 122, the referee)
- **Failure.** `component.rs:748-751`: a cold frame stores props and renders again, but never re-runs the
  setup of a live instance, and a run-once body is all setup. Anything a body captured is invisible to the
  referee, so class 18 passes `GUI_COLD_CHECK=1` everywhere. Every PORT family would then pass with a stale
  capture. Fix it here, before the ports start.
- **Rule.** The cold rebuild builds run-once instances fresh: it runs the body again in the detached cold tree,
  under the same Theme and context. A value that live captured at setup and has since changed then differs from
  the cold result.
- **Referee proof.** Before you apply F2, the select scheme-switch scenario must FAIL the cold check (a
  mismatch, not just an assertion). Show that: it is the broken variant the referee must catch.
- **Escalation.** If this turns into a redesign of the cold path (rather than a local change in how cold frames
  treat run-once instances), stop and ask the architect agent for a design step. Record the decision with
  `guard.py`.

### F4. Smaller items (must be done; they fail local tests or weaken claims)
- **Issue 119.** `cargo test -p gui --test process_state` fails. Register `Deferred.bound`, `members::ValueOf`,
  `SelectRoot.body`, `SelectContent.items` and `TabsRoot.body` in CLOSURES, each with its reason, and fix
  `SelectContext`'s SHARED_CELLS entry, as the test says.
- **Codex NITs.** Make the million-row command test fail if ArrowDown does nothing
  (`shadcn/tests/slice.rs:520`). Make the select re-entry test fail if the list ends closed
  (`primitives/tests/slice.rs:274`).

## Rules
- AGENTS.md "Principles" is canonical. This is the engine lane: tests first (classes 18 and 19 are new in
  `docs/failure-classes.md`), each test red before its fix.
- Work only in SLICE's claimed paths (`guard.py status`). Other agents run beside you:
  - FIELD-REC: `field.rs`, `app.rs`, `window.rs`, `engine/turn.rs`, `compositor/*`, `random.rs`, `clock.rs`,
    `reactive/*`.
  - ENGFIX: `interact.rs`, `gpu/`, `chunk/`.

  If `component.rs` needs a change in one of their files, ask the engineering-manager.
- Edit only with file edit tools. Never use sed -i, redirections into source, stash, restore, reset, clean,
  branches, worktrees, `/tmp`, or another target dir. Never run `cargo fmt --all`.
- Test only what you changed, plain and with `GUI_COLD_CHECK=1`: shadcn `slice`, `initially_open`,
  `parts_need_roots`; primitives `slice`; gui `component::slice_tests`, `component::once`, `process_state`.
  Then run `tools/check.sh`.
- Do not commit. When done, write `docs/m10/slice-r2-report.md`: each fix, its root cause, its test (red before,
  green after), and the referee proof for F3. Then reply in a few lines. The orchestrator runs the verify review.
