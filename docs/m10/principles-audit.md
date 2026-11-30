# Principles audit (2026-11-30)

Goal (the user, 2026-11-30): every rule in force has an owner, a machine check or an explicit review-checklist
entry, and a revisit condition. This note lists what is in force today, where it is stated, what checks it, and
where sources disagree. It changes nothing; section 4 is a proposed replacement text.

Source keys: `AG:n` = AGENTS.md line n; `SK:n` = .claude/skills/review/SKILL.md; `RJ` = .claude/guard/roles.json
"principles" (numbered 1-4); `GD:n` = .claude/guard/guard.py; `FC` = docs/failure-classes.md; `SC:n` = tools/score.py;
`GL:n` = docs/m10/goals-2026-11-29.md; `RU` = docs/m10/rules.md (2026-11-27, stale); `ENG/EM/PDX/REV` =
.claude/agents/{engineer,engineering-manager,performance-dx-lead,reviewer}.md; `mem:x` = memory file x.md;
`Dnnn` = docs/decisions.tsv. Owners: PM, EM, ARCH, PDX, ENG (engineer), REV, ORCH.

## 1. Rules in force

Status: KEEP (in force, checked or acceptably review-only) / MERGE-into-Pk / SUPERSEDED-by-X / CONTRADICTS-Pk
(sources disagree; section 2 says what wins) / UNENFORCED (matters, no machine check).

### Product goals

| P | Rule | Sources | Owner | Enforcement today | Status |
|---|---|---|---|---|---|
| P1 | New limits on latency, replay, incrementality, text, colour/HDR, energy, agent-operated apps; millions of rows/points at display rate | AG:5-10 | PM | none (vision) | KEEP |
| P2 | MVP first: every component on run-once + typed layout, legacy path deleted, an app built from shadcn; perf and deep problems parked, not cancelled | D104, GL:3-4, ledger goal | PM | ledger parking (`guard.py park`), score.py legacy/app columns | KEEP |
| P3 | Build the final-shape design now; never defer or reject for cost or "measure first"; no backward compat | AG:12-15,70; mem:no-backward-compat; RU "Principles" | ARCH | none | CONTRADICTS-P2 |
| P4 | Simplest mechanism that delivers the guarantee; extra complexity must buy a named guarantee or budget | AG:12-14; RJ 2 | ARCH | none | UNENFORCED (review) |
| P5 | Port shadcn's value, not CSS/HTML/JS mechanics; design like Compose/Flutter; Chrome is reference, not ceiling | mem:port-core-values-not-css; mem:no-backward-compat; RU; AG:174-177 | ARCH | verdict floor (P20) covers the "reference" half only | UNENFORCED (review) |
| P6 | Hot reload is out of scope | AG:15 | PM | none needed | KEEP |
| P7 | Vertical slice (tabs, select, virtual list) proves a cross-layer contract before families migrate; GATE go/no-go | AG:59-69; D063; D104; D113 | PM/EM | ledger order only (no dependency field in ledger.json) | CONTRADICTS-P7 sources (AG:65-69 vs D113) |

### Engineering invariants

| P | Rule | Sources | Owner | Enforcement today | Status |
|---|---|---|---|---|---|
| P8 | No `unsafe` outside `crates/gui-display`; there one op per site, `// SAFETY:`, `#[expect(unsafe_code, reason)]` | AG:108-111; ADR-0029; mem:os-display-unsafe-boundary | ARCH | Cargo.toml:17 `unsafe_code="forbid"`; crates/gui-display/Cargo.toml:17-24 (`undocumented_unsafe_blocks`, `multiple_unsafe_ops_per_block`); crates/gui-display/tests/sites.rs pins sites | KEEP (gap: nothing checks a new crate opts into `[lints] workspace = true`) |
| P9 | Denied lints: unwrap/expect/panic/todo/indexing/arithmetic/`as`/mem_forget/allow_attributes/redundant_clone | AG:108; Cargo.toml:20-36; clippy.toml | ARCH | clippy `-D warnings` (AG:156) | KEEP |
| P10 | Engine source lints: kept closures, process-wide state, engine `Drop`, component API | ADR-0015/0028/0035, D018, D021, D082 | ARCH | crates/gui/tests/{kept_closures,process_state,obligations,component_lints,signatures}.rs | MERGE-into-P9 (one "lints" line) |
| P11 | No dependency that relies on unsafe global state (alien-signals) | AG:111-113 | ARCH | none: deny.toml has no `[bans] deny` list | UNENFORCED |
| P12 | Layering shadcn -> primitives -> gui; gui = engine, primitives = behaviour/focus without styling, shadcn = styled | AG:123-125 | ARCH | direction: Cargo graph (crates/primitives/Cargo.toml:15, cycles impossible); "no styling in primitives": none | KEEP (direction) / UNENFORCED (no-styling) |
| P13 | Unit of incremental work is node x phase; a read invalidates only that phase of that node | AG:117-119; ADR-0023 | ARCH | `GUI_COLD_CHECK` (crates/gui/src/app.rs:1612); reactive oracle crates/gui/src/reactive/tests.rs:1292,1738 | KEEP |
| P14 | Typed layout: one pass, <=2 measures + 1 layout per node; CSS only where an item needs it, and all below it | AG:119-123; ADR-0027; D086/D087/D095 | ARCH | count gates crates/gui/tests/typed_layout.rs, layout referee; "CSS only where needed": none | KEEP / UNENFORCED (CSS part) |
| P15 | Every scenario step equals a cold rebuild; cold path/referee independent of live path, proven by a broken variant | AG:52-53,167-169; FC 11; ENG:29-30 | ARCH | `GUI_COLD_CHECK=1` runs; crates/gui/src/layout/referee/tests.rs:586,598 (broken variants) | KEEP |
| P16 | Threat model: ordinary wrong app code (panic, re-entry, disposal, late answer) is in scope with a test; hostile code gets a named fault only | AG:83-89; D065; SK:53; FC 1-3 | ARCH | crates/gui/tests/{dispatch_kinds,dispatch_faults}.rs | KEEP |
| P17 | Seeded generator + cold referee per engine area (structure, presence, dispatch, layout, list window, reactive) | AG:54-57; D064; SK:103-104 | ARCH/EM | reactive (reactive/tests.rs:1292), structure (tests/seeded.rs, referee/tests.rs:562), layout (typed_layout.rs, flex_rows.rs); dispatch is a fault matrix, not seeded; presence and list window: none found | UNENFORCED (3 of 6 areas) |
| P18 | Steady frame allocates nothing; per-page commit ceilings only go down | D045, D070, D072, D080 | PDX | crates/shadcn/examples/docs/bench.rs:66 `COMMIT_CAPS`; `*_alloc.rs` tests | CONTRADICTS-P30 (gate vs "recorded") |
| P19 | Three app-visible faults block: remount losing state, per-row work in a long list, a steady frame that redraws | D104; D114; GL:18; SC:17-18 | PDX | scattered: windowed_list.rs, shown_frames.rs, slice budgets D056; score.py does not check them | UNENFORCED (as a general gate) |
| P20 | Verdict: no demo below its floor; deliberate improvements in better.tsv or an ADR | AG:174-177; D104; GL:17 | PDX | crates/shadcn/verdict/run.sh:155-160 vs verdict/floor.tsv, baseline/<style>.tsv | KEEP |
| P21 | Sub-visible numeric differences are NIT unless they accumulate, break determinism or flip a discrete outcome | mem:tiny-numeric-error-ok; SK:64-67; D109 | REV | review brief | KEEP (review) |
| P22 | GPU-only painting; no CPU fallback renderer | mem:gpu-renderer; ADR-0011 | ARCH | none | KEEP (review) |
| P23 | Staged migration: temporary boundary in its ADR with removal milestone; run-once and legacy share one mount until K8 | AG:70-78; ADR-0037 | ARCH | score.py legacy ratchet SC:191-195 (prints RATCHET, exits 0: SC:261) | UNENFORCED (not a failing check) |
| P24 | Bridge rule: legacy-only or seam defects go to K8 unless they block a ported family, corrupt run-once state, or fail a test | AG:79-82; D064; D102; SK:55 | EM | review brief; issues owner K8 | CONTRADICTS (wording, section 2 C11) |

### Process

| P | Rule | Sources | Owner | Enforcement today | Status |
|---|---|---|---|---|---|
| P25 | Each decision has one owning role, is logged with its why, superseded by a later one | RJ 4; AG:136-140 | EM | `guard.py decide` refuses a non-owner area (GD:543) but role is self-declared `--as` (GD:481) | KEEP (honor system) |
| P26 | ADR states goal, invariant+owner, workload, alternatives, revisit condition; a changed decision gets a new superseding ADR | AG:19-25 | ARCH | none | UNENFORCED (review) |
| P27 | Two lanes: engine lane (gui contracts) full process; port lane (PORT-*, PORT-rest, APP) port + scenario tests + score not worse, one Codex review, cap 2; a port needing an engine change stops and files it | D112; AG:26-33; GL:26-37; SK:15-19 | EM | none: ledger `lane` means critical/side; APP cap is 3 in ledger.json; D112 still `proposed` | UNENFORCED |
| P28 | Engine lane before code: targeted peer research note with file:line (refx first); adopt prior art for solved sub-problems, new design only at a named gap | AG:34-49; mem:research-and-failure-classes-before-code; mem:research-finds-problems-not-recipes; ENG:21-26 | ENG | none | UNENFORCED (review) |
| P29 | Failure-class tests written first and shown failing; new class added when review finds an unlisted bug | AG:50-51,58; FC:3-5; ENG:27-28; SK:76 | ENG/REV | none (report table) | KEEP (review) |
| P30 | Performance recorded, not gated, until APP: >20% worse prints WARN and becomes an issue | D114; AG:161-166; SC:17,204-205 | PDX | score.py WARN line (no exit code) | CONTRADICTS-P31 |
| P31 | Never trade performance away: a budget miss or like-for-like regression blocks; past budget needs a named payoff | RJ 2; mem:perf-not-traded-not-extreme; PDX:21-24; EM:31; REV:15; ENG:38-39; AG:170-173 | PDX | bench.rs `--prev` SLOWER, COMMIT_CAPS | SUPERSEDED-by-D114 until APP (keep the "named payoff" half) |
| P32 | Minimal testing: touched modules' tests, covering test files, repro, own scenarios (+cold); pre-commit build all-targets, fmt, clippy on touched crates; no workspace/stress/all-page bench/full verdict routinely | D106; AG:153-160; mem:minimal-testing | EM | none (guard cargo gates removed 2026-11-27, GD:406-408) | UNENFORCED (pre-commit set not scripted) |
| P33 | Local is the source of truth; ci.yml lists canonical commands, run locally | D102; AG:150-152; mem:local-is-source-of-truth | EM | trivially (no CI gate) | KEEP |
| P34 | Scoreboard: legacy sites only down, app flows only up, verdict >= floor; a row at family done, GATE, K8, APP | D111; AG:161-166; GL:7-24; SC:13-19 | EM | score.py prints RATCHET (SC:191-199) but `main` returns 0 (SC:261); D111 still `proposed` | UNENFORCED (no failing check) |
| P35 | Review, engine lane: Codex + Claude, round 1 is the only hunt, rounds 2+ verify with kept reviewers; holes become generator edits | SK:8,93-108; D064; mem:verify-old-findings-with-kept-reviewer; mem:gate-and-review-rules | EM/REV | review skill (manual) | KEEP (review) |
| P36 | Two-family review of every task | SK:8; mem:reviews-use-codex; RU last line; mem:do-everything-mandate | EM | - | SUPERSEDED-by-D112 (port lane one Codex) and D104 |
| P37 | IMPORTANT finding needs code path + a run repro test; else PLAUSIBLE; perf findings need a measured number | SK:45-49,119; mem:review-findings-need-poc | REV | merge step (manual) | KEEP (review) |
| P38 | Hard round cap: base 3, EM may grant up to base+2, beyond is the user's call; tagged launches above cap refused | GD:226-231,662-667; RJ 3; mem:orchestration-guard; EM:14 | EM | guard hook on `[guard:TASK rN]` launches (untagged unchecked) | KEEP |
| P39 | No cap for important findings; keep reviewing until resolved; no deferral | AG:94-95; mem:fix-thoroughly-no-deferral; mem:reviews-use-codex; mem:root-cause-evidence; SK:131 heading | - | - | SUPERSEDED-by-P38 (2026-11-26) and D104 |
| P40 | Round 2 repeating a round-1 class goes to the architect, not round 3 | SK:134; guard summary GD:183-187 | EM | none | KEEP (review) |
| P41 | Rotate the fix agent after 3 non-converging rounds with a handoff file | SK:150-164; mem:fresh-fix-agent-after-3-rounds | EM | none | MERGE-into-P38/P40 (cap 2-3 makes it the cap itself) |
| P42 | Stuck >=3 rounds -> research phase before next fix | SK:138-142; mem:long-stuck-issues-need-research | EM | none | MERGE-into-P28/P40 |
| P43 | Root-cause fix with a regression test that fails without it, proven by a targeted revert of own lines; architectural fixes cite references/specs | AG:90-94; SK:168-169; ENG:37; RU; mem:root-cause-evidence | ENG | none | KEEP (review) |
| P44 | Out-of-scope findings go to `guard.py issue`; a task is not done while open issues name it | AG:139-140; RJ 1; ENG:34-36; GD:632-641 | EM | guard `done` refuses (GD:632-641) | KEEP |
| P45 | Deferred findings go to "the wave's open-issues document" / docs/m10/backlog.md | AG:95-96; SK:131,146-148; mem:wave-c-timeboxed | - | - | SUPERSEDED-by-P44 |
| P46 | Shared tree: edit source only with Edit/Write; no sed -i, redirection, stash, restore, checkout --, reset --hard, clean | AG:97-100; mem:no-destructive-file-edits; RU; ENG:42 | EM | guard hook GD:371-413 (Claude agents only; Codex honor; `cp` into source not blocked) | KEEP |
| P47 | Leave the tree compiling when handing back a claim | AG:101; SK:136 | ENG | none | UNENFORCED |
| P48 | Trunk-based: one checkout on master; no branches, worktrees, copies, other `--target-dir`; never write to /tmp; notes in docs/m10 | AG:102-106; mem:work-in-main-checkout; mem:files-live-in-project | EM | none (guard does not check git branch/worktree, `--target-dir`, or /tmp; GD:361-365 excludes /tmp from "source") | UNENFORCED |
| P49 | Claim paths before start; do not edit another task's claim | ENG:11-12; AG:138 | EM | `guard.py start` needs paths and refuses overlaps at `claim` (GD:603-616); edits unchecked (`check_file_write` is a no-op, GD:415-416) | UNENFORCED (at edit time) |
| P50 | Commit each task when its review passes, only its paths, fmt/clippy/tests green | SK:136; GL:36 | ORCH | none | CONTRADICTS-RU ("do not commit") |
| P51 | Perf measured only on a quiet machine (1-min load < CPU count, no build beside it) | AG:107; D092; D109 | PDX | none (guard bench gate removed; `BENCH_RE` GD:368 unused) | UNENFORCED |
| P52 | Concurrency: at most two port engineers (D113); <=3 Opus agents (MEMORY index) | D113; mem:no-destructive-file-edits | EM | none: ledger `wip` = 1000, `cargo_concurrent` = 1000 (D042) | UNENFORCED |
| P53 | Model tiering: never default to the top tier; no Fable for reviews | SK:13,23-29; mem:reviews-use-codex | ORCH | none | KEEP (review); skill description line 3 still says "Claude Fable" |
| P54 | Work outside the plan is recorded, not done on the side | RJ 1; ENG:34-36 | EM | P44 mechanism | MERGE-into-P44 |
| P55 | Orchestrator: resume errored agents without asking, never wait on a rate limit, report outcomes only | mem:auto-resume-after-limits; mem:no-waiting-on-rate-limit; mem:report-outcomes-only; mem:orchestrator-role | ORCH | none | KEEP (session behaviour, not a toolkit principle) |
| P56 | Working tree snapshotted every minute to refs/snapshots/auto | mem:no-destructive-file-edits | EM | dead: newest ref is refs/snapshots/auto/20261127-081717; /tmp/janitor is gone | SUPERSEDED-by-P46 (stale claim) |
| P57 | Every rule lives in one place (one rule per concern) | RU; ADR-0025 | ARCH | none | KEEP (review) |

Counts (57 rows): KEEP 24 (9 of them review-only), UNENFORCED 18 (4 of them better demoted to review), CONTRADICTS 6,
SUPERSEDED 5, MERGE 4. Rows with two halves count once, by their worse half.

## 2. Contradictions and stale rules (what wins)

The newest user statement wins. The newest are D102, D104, D106, D111-D114 (2026-11-30).

- **C1 Perf blocks vs perf recorded (P31 vs P30).** RJ 2, PDX:21, EM:31, REV:15, ENG:38 and AG:170-173 say a regression
  blocks. D104 and D114 say it is recorded until APP, and only the three faults of P19 block. bench.rs `COMMIT_CAPS`
  still fails a page above its cap. **Wins: D114 until APP.** Keep COMMIT_CAPS as a ratchet that only goes down.
  It runs only at GATE and APP, since D106 bars routine benches. Restore P31 at APP.
- **C2 Test scope (P32).** RU "Checks", ENG:40, SK:171 (docs bench, verdict pages), mem:local-is-source-of-truth ("done
  when the local workspace run passes"), D104 ("local workspace green") and D102 all ask for wider runs. **Wins: D106.**
  The minimal set is the done criterion. A workspace run happens only at GATE, K8 and APP.
- **C3 Review shape (P35/P36).** SK:8 says two families for every task, and SK:3 names "Claude Fable" against SK:29.
  D104 says "one round". D112 says port lane: one Codex, cap 2. **Wins: D112.** Engine lane: two families, hunt
  once, base cap 3. Port lane: one Codex for IMPORTANT findings, then one verify round (cap 2).
- **C4 Uncapped rounds (P39 vs P38).** AG:94-95 says "keep reviewing consequential findings until the evidence
  resolves them". mem:fix-thoroughly-no-deferral, mem:reviews-use-codex and mem:root-cause-evidence say important
  findings have no cap, and SK:131 has the heading "Round cap — ordinary findings only". **Wins: the guard cap
  (2026-11-26) plus D104.** At the cap: commit green, file issues, close or send to the architect.
- **C5 Final shape now vs MVP first (P3 vs P2).** mem:no-backward-compat and RU say never defer for cost. AG:12 says
  build toward the full design. **Wins: D104 for sequencing.** Parking a task is allowed. Shipping a cheaper wrong
  shape is not. No backward compatibility and no throwaway public API still hold.
- **C6 GATE and families (P7).** AG:65-69 says GATE gives perf numbers against legacy before "K7 and S8". D104 makes it
  functional. D113 makes it one scoreboard run plus a note (cap 1) and merges K7/S8 into PORT-<family>.
  ledger.json still has K7-*/S8-* rows and no PORT-* rows. **Wins: D113.**
- **C7 /tmp, worktrees, branches (P48).** RU:9 says "Scratch files go in /tmp". RU:3 says "branch m10-style".
  mem:build-volume says worktrees may live on /Volumes/Build. mem:no-destructive-file-edits relies on /tmp/janitor.
  D029 sends notes to /tmp/m10. **Wins: AG:102-104 (2026-11-27).** RU and those memory lines are stale.
- **C8 Commit policy (P50).** RU says "Do not commit; the orchestrator commits". mem:do-everything-mandate says commit
  at wave checkpoints, and D013 used joint checkpoints. **Wins: SK:136 and GL:36.** Commit per task when its review
  passes.
- **C9 Where deferred findings go (P45).** AG:96 says the open-issues doc. SK:131 and SK:146-148 say
  docs/m10/backlog.md. **Wins: docs/issues.tsv via `guard.py issue`.** It is the only store a machine checks.
- **C10 Bridge-rule exception wording (P24).** "fails a CI test" (SK:55, D064) became "a test in the local workspace
  run" (AG:82, D102), but D106 removed routine workspace runs. **Proposed:** "fails a test in the change's minimal
  set, or an APP flow".
- **C11 Guard description vs code.** mem:orchestration-guard says claim/start gating and role gates were removed.
  The code still requires a claim before `start` (GD:610), refuses overlapping claims, and checks the role per
  command, but the role comes from the self-declared `--as`. AG:136-140 says the guard "holds" claims. Edits are
  not checked against claims. **Fix the text to match the code** (or the reverse).
- **C12 The decisions behind the new rules are not approved.** D111, D112, D113 and D114 are `proposed` in
  docs/decisions.tsv. AG:26-33 and AG:161-166 already state them as rules. **Approve them**, since the user approved
  them in chat (D112 and D114 "why").
- **C13 Snapshot safety net is dead (P56).** The MEMORY index says "tree snapshotted every minute". The newest
  snapshot is from 2026-11-27 08:17. Either revive it in-repo (tools/, writing refs only) or drop the claim.
- **C14 engineer.md is stale.** ENG:21-31 requires research and failure-class tests for every task, with no lane
  split. ENG:41 says "the guard allows two cargo builds at a time", but D042 removed that limit. ENG:38 says perf
  must stay in budget (C1). Update it to the lanes (D112) and to D106/D114.
- **C15 Waiting on rate limits.** mem:auto-resume-after-limits says "waits for the limit reset with a timed wait".
  mem:no-waiting-on-rate-limit, written later the same day, says never. **Wins: no-waiting.**
- **C16 Ledger vs the lane rules.** The APP cap is 3, but D112 says port lane cap 2. ledger `lane` holds
  critical/side, not engine/port. `wip` is 1000, but D113 allows at most two port engineers.
- **C17 Research stance (P28).** mem:research-finds-problems-not-recipes says don't copy their fix. AG:43-46 says
  adopt the proven rule. **Reconciled by AG:43-46.** Adopt prior art for solved sub-problems, and design new only at
  a named gap that the note states.
- **C18 docs/m10/rules.md is stale as a whole.** Its branch, /tmp, commit, checks and gate sections all conflict with
  AGENTS.md. Retire it or point it to AGENTS.md.

## 3. Unenforced rules that matter: cheapest check, or demote

| Rule | Proposal | Where | Cost |
|---|---|---|---|
| P34/P23 ratchets | Add `--check`: exit 1 on any RATCHET line; `--family X` exits 1 when the count is >0. `guard.py done PORT-<f>` runs `score.py --family <f>` and refuses on nonzero | tools/score.py:191-199,209-261; GD:632 | ~20 lines, 1 s |
| P32 pre-commit set | `tools/check.sh`: crates touched from `git diff --name-only HEAD`, then `cargo build --workspace --all-targets --locked`, `cargo fmt --all --check`, `cargo clippy -p <touched> --all-targets --locked -- -D warnings`, `cargo deny check bans` | tools/check.sh; cite it in AG Verification and ENG | one script; same cost as today's manual steps |
| P11 no alien-signals | `[bans] deny = [{ name = "alien-signals" }]` | deny.toml, run by check.sh | 1 line |
| P8 lints opt-in | A test that every crates/*/Cargo.toml except gui-display has `[lints] workspace = true` | crates/gui-display/tests/sites.rs (already a workspace-shape test) or a new crates/gui/tests/workspace_shape.rs | ~20 lines |
| P19 three app faults | APP harness asserts per flow: kept-state nodes keep NodeId (0 remounts), row work equal at 1k and 100k rows, the steady frame after settle paints 0 chunks. score.py adds `app_faults` (must be 0) | crates/shadcn/examples/app/tests.rs; SC:146 | one helper over FrameReport |
| P27 lanes and caps | `guard.py add` takes `--kind engine\|port`, and port gets cap 2. `start` on engine kind warns when no `docs/research-*-<TASK>.md` exists. Fix APP cap to 2 | GD:588-594, GD:604-622; ledger.json | ~15 lines |
| P48 trunk/no /tmp | Extend `shell_source_write` to deny `git worktree add`, `git switch -c`, `git checkout -b`, `--target-dir`, `CARGO_TARGET_DIR=` and redirection or `cp`/`mv` into `/tmp`. `check_file_write` denies Write outside ROOT | GD:371-404, GD:415 | ~15 lines |
| P51 quiet machine | bench.sh and verdict/run.sh refuse (or stamp the row `noisy`) when 1-min `vm.loadavg` >= `hw.ncpu`; score.py shows the stamp | crates/shadcn/bench.sh, verdict/run.sh | ~6 lines each |
| P49 claims at edit | `check_file_write`: warn (additionalContext, not deny) when the path is under another active task's claim | GD:415 | ~10 lines |
| P47 compiling hand-back | `guard.py release`/`done` prints a reminder to run tools/check.sh, or runs the build step (EM's choice: it costs a build) | GD:617,632 | small |
| P17 generators | `crates/gui/tests/generators.rs`: a table area -> seeded test name, failing for an area with none. Presence, list window and dispatch get theirs from the next engine task that touches them (already the rule) | crates/gui/tests/ | table + the 3 missing generators |
| P12 no styling in primitives | Source lint like component_lints.rs: primitives/src names no shadcn design/theme type and no colour literal | crates/primitives/tests/no_style.rs | ~40 lines |
| P14 CSS only where needed | Demote to review until K8; after K8 a lint flags `flex()` whose children are all typed slots | review checklist | - |
| P52 concurrency | Set ledger `wip` to the real limit (the EM decides), or demote to the orchestrator checklist | ledger.json `limits` | 0 |
| P26 ADR shape | Demote to review checklist. Optional: a script that greps accepted ADRs for "Alternatives" and "Revisit" | review checklist | - |
| P4, P5, P28, P29, P43 | Demote to the review checklist (judgement rules) | SK §2 "Look for" | - |
| P41, P42, P45, P56 | Drop: merged into P38/P40/P44, or stale | memory index, SK, AGENTS | - |

## 4. Proposed canonical principles section (replaces the scattered rules)

```markdown
## Principles

Product goals
- MVP first: every component on run-once + typed layout, legacy deleted, an app built from shadcn; perf and deep problems are parked, not cancelled; revisit at APP (D104). [score.py legacy/app columns; ledger park]
- Final shape, no backward compat: parking is allowed, a cheaper wrong shape or a throwaway public API is not. [review checklist]
- Port shadcn's value, not CSS mechanics; Chrome/shadcn-vue is the reference, not the ceiling. [verdict/run.sh floor; better.tsv; review checklist]
- Simplest mechanism that delivers the guarantee; extra complexity names the guarantee or budget it buys. [review checklist]

Engineering invariants
- No unsafe outside crates/gui-display, one op per site with SAFETY. [Cargo.toml forbid(unsafe_code); gui-display lints; tests/sites.rs; lints-opt-in test]
- Denied lints and engine source lints hold. [clippy -D warnings; tests/{kept_closures,process_state,obligations,component_lints}.rs]
- No dependency on unsafe global state (alien-signals). [deny.toml bans, via tools/check.sh]
- shadcn -> primitives -> gui; primitives carry no styling. [Cargo graph; primitives/tests/no_style.rs]
- A read invalidates one phase of one node; every step equals a cold rebuild from an independent referee shown to catch a broken variant. [GUI_COLD_CHECK; seeded oracles]
- Typed containers: one pass, <=2 measures + 1 layout per node; CSS only under an item that needs it. [typed_layout.rs counts; review until K8]
- Ordinary wrong app code (panic, re-entry, disposal, late answer) leaves the engine correct; hostile code gets a named fault. [dispatch_kinds.rs, dispatch_faults.rs]
- Each engine area has a seeded generator with a cold referee. [tests/generators.rs registry]
- Until APP, no remount that loses state, no per-row work in a long list, no redraw in a steady frame. [APP harness; score.py app_faults = 0]
- Steady commits stay at or under their per-page caps, which only go down. [bench.rs COMMIT_CAPS, at GATE/APP]

Process
- Every decision has one owning role and a row in docs/decisions.tsv; a later row supersedes it. [guard.py decide/approve]
- Engine lane (a gui contract): research note, red failure-class tests, generator edit, Codex+Claude, hunt once, cap 3. [guard cap; review checklist]
- Port lane (PORT-*, APP): port, scenario tests also cold, score not worse, one Codex review for IMPORTANT, cap 2; engine changes are filed, not patched. [guard cap by kind; score.py --family]
- IMPORTANT needs a code path and a run repro; a fix needs a test that fails without it. [review checklist]
- Hard round cap: EM grants up to base+2, beyond is the user's call; a repeated class goes to the architect. [guard hook]
- Out-of-scope findings go to guard.py issue; a task with open issues is not done. [guard done]
- Test what changed; before commit run tools/check.sh; workspace runs only at GATE, K8, APP. Local, not CI, decides. [tools/check.sh]
- Commit per task when its review passes, its paths only. [review checklist]
- One checkout on master; edit with Edit/Write only; no stash/restore/reset/clean, branch, worktree, other target dir or /tmp. [guard hook]
- Leave the tree compiling at hand-back; respect other tasks' claims. [guard release/done reminder; claim warning]

Measurement
- tools/score.py: legacy only down, app flows only up, verdict >= floor; a row at family done, GATE, K8, APP. [score.py --check]
- Perf is recorded until APP; >20% worse files an issue; budgets block again at APP. [score.py WARN]
- Benchmarks only on a quiet machine (load < CPU count, no build beside). [bench.sh/run.sh load check]
- Sub-visible numeric differences are NIT unless they drift, break determinism or flip an outcome. [review checklist]
```

Follow-ups this note does not do: approve D111-D114; retire docs/m10/rules.md; update ENG, PDX, EM and REV, SK:3,131,146-148,
and AG:65-69,94-96 to section 2; mark the stale memory entries (C4, C7, C13, C15) superseded.
