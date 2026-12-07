# F1 — fix round 7 (root cause; no round cap for important). Reviews r7: Codex FAIL 6 (/tmp/m10/f1-codex-r7.md), Opus FAIL 1 + nits (confirmed RC1, RC3–RC6, ForkSlab RC2, ExtentTree::same, release cost). Rules: /tmp/m10/rules.md, AGENTS.md — cite mental models, references/, papers.

## RC1 — suspension is re-implemented per arena (Opus I1; Opus nit 1; Codex 2, 3, 4)
Symptoms: nested engine::live ends the reactive arena's suspension early (bool ColdLog::suspended vs engine depth counter) → a Shared init that first touches another Shared piece mints fork handles into Shared state (TooltipProvider::window, ID_CURSORS, clock pieces), and unswap runs at the inner resume; suspended reads see the fork's disposal of a live node (Scope::run panics, Codex 2); suspended s.set queues the effect in the fork's queue that rollback drops (Codex 3) and log_link/FreeLinkPush log while suspended (Opus nit 1); a mailbox made while suspended stores its receiver in the frame's Fresh vector and logs OPEN (Codex 4); component Tree::get_mut/take while suspended write the fork's copy.
Decision: ONE suspension state, owned by engine (a depth); every arena, slab, Fresh store, queue and log asks engine through one API and none keeps its own flag. While suspended, every read and write goes to live state, unlogged (reads see live values, not the fork's shadow/disposals), effects queue to the live queue, link frees are live, Fresh/OPEN registrations are live; swap/unswap only at the outermost boundary. Make the rule checkable: a process_state-style check (or debug assertion in each piece's access path) that every [Fork]/[Fresh] piece's write path consults the engine state. Tests: Opus's nested live(|| { live(|| ()); Signal::new(..) }) in a check → live key surviving rollback; TooltipProvider::window first touched in a check; Codex 2 (dispose live scope in fork, live(|| owner.run) works and scope live after rollback); Codex 3 (effect sees s=1 after rollback); Codex 4 (shared sender's send works after rollback); suspended dispose of a signal with subscribers leaves no dangling links.

## RC2 — handles are Send but their identity is thread-local (Codex 1)
Signal<T> is Send; identity = slot+generation from a thread-local runtime; a dead fork handle moved to another thread aliases that thread's signal. Decision with evidence: either handles are !Send (if no caller needs to move them — check the workspace), or identity includes the runtime's unique id checked on every access. Prefer the type-level answer. Test (compile-fail doc test or runtime check).

## RC3 — panics leave borrowed state behind (Codex 5, 6)
- mailbox: an effect panicking at batch exit (outside the per-handler catch, before BOXES restored) drops every receiver. Decision: BOXES restored by a drop guard; each handler AND its batch exit run under the per-handler catch.
- reorder_with with a panicking `to`: the loan handle is consumed, s.lent stays set. Decision: the loan is held by a guard that refuses/returns it on unwind. Audit other loan/borrow-out paths (lend_heights, Views) for the same.
Tests: Codex's two scenarios.

## RC4 — fork default answers (Opus nit 2, latent until M17 but a fork hole)
in_owner's unwrap_or_default makes a bool handler "not consumed" in a fork → engine default action runs in the fork only. Decision: each call site states its fork answer explicitly (as escape does with Veto); no blanket default; for consumed-flags the fork answer must make fork and live take the same engine path, or the dispatch refuses loudly in a fork. Test.

## Ordinary
- Opus nit 3: closure lint covers primitives and shadcn too; matches Rc<RefCell<dyn FnMut>>, Box<dyn Send + Fn>, Box<dyn 'static + Fn>, generic F: Fn fields; allowlist keyed by file+struct+field; fix tooltip.rs:139 close, tree.rs:91-95 (route through the gate or justify). Codex nit same.
- Codex nit: suspended create+dispose doesn't inflate counts (runtime.rs:715, 2383) — falls out of RC1.
- Opus nit 4/5: fine as noted.

Files others edit now: scroll agent is redesigning scroll (crates/gui/src/scroll.rs, clock.rs, compositor/*, interact.rs, app.rs input loop, window.rs, latch.rs, list/virtual_list.rs jump_to/keep_at, edit.rs) — coordinate: your virtual_list.rs edits are reorder/loan only, targeted; clip agent (clip.rs, gpu/*, devtools.rs, app.rs hover/presentation, compositor mod/thread/compose). Edit/Write only.
Each fix: a test failing without it (targeted revert of your own lines). Checks: fmt own files; clippy -p gui -p primitives -p shadcn --all-targets -D warnings (note others'); full gui lib plain and GUI_COLD_CHECK=1 (others' red noted); process_state; primitives; shadcn. Report: evidence, per RC change + test + fails-without + files, command results, anything left.
