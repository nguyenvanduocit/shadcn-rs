# F1 — fix round 6 (root cause; no round cap for important). Reviews r6: Codex FAIL 7 (/tmp/m10/f1-codex-r6.md); Opus PASS but its nits 1, 2, 3, 4, 5 are the same holes as Codex 5, 4, 1, 6, 2 — under the user's rule (fork holes, leaks, hangs are important) they are all fixed now, since ADR-0028 accepts Fork in release and M17 replays input in a fork. Rules: /tmp/m10/rules.md, AGENTS.md — cite mental models, references/, papers/specs.

## RC1 — the gate is where closures are installed, not where they are dispatched (Codex 1; Opus nit 3)
Element event handlers (element.rs:144 via in_owner app.rs:418), Layer::on_dismiss (layer.rs:279), Div::on_measured (layout/write.rs:466), Members::on_laid_out (members.rs:106) call raw closures. Decision: every caller closure the engine stores has ONE type whose only call path is call_out (reuse Callback or a Handler newtype); no raw `dyn Fn` caller closure is stored in gui/primitives/shadcn engine state. Add a process_state-style lint that fails on a raw `Box<dyn Fn`/`Rc<dyn Fn` field in gui engine structs not on a reviewed list. Tests: Codex's on_click in in_cold_frame scenario (counter unchanged after rollback), on_dismiss in a fork.

## RC2 — suspension is not a clean "live" boundary (Codex 3, 4; Opus nit 2)
- Codex 3: a suspended (live) allocation after a fork allocation takes slot 1 and keeps it; the no-check run gives slot 0 — live id sequence perturbed by a check. Reactive arena the same (runtime.rs:657).
- Codex 4: engine::live(|| owner.run(Keyed::new)) on an existing owner: memo kept, but on_cleanup goes to the owner's logged node and is rolled back → leak.
- Opus nit 2: writes/removes during suspension to pre-fork entries are logged and undone; a suspended remove of a kept entry leaks the slot.
Decision: suspension means "exactly as if no fork were open": nothing done while suspended is in the fork's log, and fork allocations never occupy positions live allocation would take (fork entries live in a fork-only region — separate slot range or side vector — so live slot numbering is identical with or without a check). Same for every arena (ForkSlab, reactive runtime, component tree, memos). Tests: Codex 3 slot equality vs a no-check run (slab and reactive), Codex 4 owner.dispose() after rollback frees the memo, suspended write/remove of a pre-fork entry stands after rollback, suspended remove of kept entry frees its slot.

## RC3 — a live-owned thing dropped in a fork (Codex 6; Opus nit 4)
FocusRoot::drop in a fork: removal + disposals logged and rolled back → leak. Decision: the RC4 rule from r5 is general — any Drop of a live-owned thing during a fork defers its effects to when_live. Audit every Drop impl in gui/primitives that touches process state (list them in the report) and route them. Test: Codex's FocusRoot scenario, no entry/signals left after.

## RC4 — batch runner loses work on panic (Codex 5; Opus nit 1)
run_when_live: each action under its own catch_unwind; remaining actions still run; panic re-raised/logged after. Audit other batch runners (effects flush, mailbox deliver, timers, cleanups) for the same. Test: panicking action then a Views release → waiter wakes.

## RC5 — read set omits focus (Codex 2; Opus nit 5)
ReadSet records the window focus the follow was worked out from (focus signal value/revision), commit validates it. Test: first `to` moves focus A→B → refused (or commits B), never A.

## RC6 — fork copy of a memo is O(size) (Codex 7)
fork_clone clones the whole HashMap on first fork write. Decision: fork writes cost O(changed): a per-fork overlay of written keys over the live map (copy-on-write per key), or a persistent map. Test: 1,000,000-key memo, one insert in a fork copies O(1) keys (counter), result correct, live untouched.

Files others edit now: scroll agent (compositor/*, scroll.rs, clock.rs, interact.rs, window*, gui-display, edit.rs), clip agent (clip.rs, gpu/*, devtools.rs, app.rs, compositor mod/thread, window.rs). element.rs/layer.rs/layout/write.rs/members.rs edits: targeted only. Edit/Write only.
Each fix: a test failing without it (targeted revert of your own lines). Checks: fmt own files; clippy -p gui -p primitives -p shadcn --all-targets -D warnings (note others'); narrow gui lib set plain and GUI_COLD_CHECK=1; process_state; primitives; shadcn. Report: evidence, per RC change + test + fails-without + files, command results, anything left.
