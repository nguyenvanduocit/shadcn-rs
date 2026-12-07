# [guard:K4g r1] Review brief: K4g, signatures and lints for run-once components

Code review of a Rust UI toolkit (nothing security related). Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style, uncommitted working tree. Read AGENTS.md, the signatures-and-lints part of docs/adr/0026-a-component-runs-once.md, and ADR-0028 (confirm-then-act). The implementer's report is in /tmp/m10/k4g-progress.txt.

## Rules
- Read-only. You may write one repro file, crates/<crate>/tests/repro_k4g_<you>.rs; delete it afterwards.
- No git writes, no cargo clean, never delete anything under target/.
- CARGO_BUILD_JOBS=4, one cargo command at a time. Other agents (K4c, K4e) build too, so wait if the guard reports the limit.
- Every IMPORTANT finding needs its code path (file:line) and a repro you ran. Without a run repro, mark it PLAUSIBLE.
- Tag each finding systemic / architectural / long-term / minor.

## Claims
1. **`gui/src/port.rs` (new): `Port`, `port`, `spawn`, `Task`, `Cancel`.**
   - A post is delivered at once.
   - A post made during delivery is queued and delivered after, never re-entered.
   - Inside a fork a post is dropped and no job starts.
   - A port closes with its scope or its window.
   - A job is cancelled when its owner ends.
   - Tests: port/tests.rs.
2. **`mailbox::Sender::send` returns `Result<(), Closed>`.** Inside a fork it counts as Ok. `close_window` closes the window's ports.
3. **`clipboard::write(text, context, answer)`.** The answer comes back through a port, and `copy` is gone.
   - Cut is confirm-then-act (interact.rs ~4040-4130): it deletes only on an Ok answer, and only if the text has not changed since the copy.
   - code_block shows "copied" only on the answer.
4. **`Callback::call` returns `Option<R>`.** It is None if the owner is disposed, a fork is open, or the callback panicked inside a dispatch. Veto callers compare with `Some(Veto)`.
5. **`Signal::new` requires `T: Clone`**, and so do Holder::new and Registry::new. Three cells changed from WorldCell to WorldRefCell.
6. **`gui::random`** (random.rs) is SplitMix64. A check draws from a copy, and the live sequence does not move.
7. **Duplicate-key reports go into `FrameReport.duplicate_keys`**, bounded at 64, with no eprintln.
8. **Lints** (tests/component_lints.rs): a signal holding a cell; an Rc<Cell> captured in primitives/shadcn; clock or rand reads; clippy bans (clippy.toml in primitives and shadcn); and the CLIP kept-closure lint gaps (tests/kept_closures.rs). Each has a fixture and a revert copy.

## Hunt for
- Port/spawn:
  - re-entrancy and ordering;
  - delivery after the owner is disposed;
  - a job finishing after its window closes;
  - fork and cold-frame isolation (a check must not start a thread or deliver live);
  - thread joins and leaks;
  - a panic inside a delivered closure.
- Clipboard Cut:
  - races, such as the text changing between copy and answer, or two cuts in flight;
  - undo;
  - the answer arriving after the field is unmounted.
- Callback::call returning None:
  - any caller that now treats None as "allow" where it should treat it as "deny" (veto semantics), and the reverse.
- The `Signal::new: Clone` change:
  - any place where a clone now duplicates a handle that should be unique, such as a WorldRefCell changed so it could be cloned.
- Lints:
  - false negatives on common spellings (aliases, `use` renames, fully qualified paths, macros);
  - allow-list entries whose reasons are wrong.
- gui::random: determinism across a fork, and a check that the live sequence does not move.

## Report
Give a verdict, PASS or FAIL, and findings with class, file:line, repro name and output. Write it to /tmp/m10/k4g-<you>-r1.md.

