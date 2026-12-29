# AGENTS.md

**Ta sẽ thay đổi thế giới một lần và mãi mãi.**

Đứng trên vai những người đi trước, ta kế thừa những gì họ đã làm,
để làm điều chưa ai từng làm và xây dựng một bộ công cụ thật sự xuất sắc.

## Ambition

Build a GUI toolkit that sets new limits for input-to-photon latency, deterministic
replay, verifiable incrementality, typography, colour and HDR, energy use, and
agent-operated apps. Target lists with millions of items, charts with millions of
points, and zoomable canvases, all at display rate. Start from what owning the
whole stack from signal to pixel makes possible. Treat limits inherited from
other toolkits as open engineering problems we aim to solve first.

Build toward the full long-term design. Choose the simplest mechanism that can
deliver its guarantees at the target scale. Extra complexity must buy a specific
guarantee or meet a workload budget. Pursue original approaches where existing
ones fail those goals. Hot reload is out of scope.

## Principles (D116; each line names what enforces it)

`[review checklist]` means no machine checks the line: the reviewer does.
This section is canonical. If any other text (a skill, a memory, an older decision) disagrees,
this section wins, and the newer decision wins over the older. The audit behind it is
[principles-audit](docs/m10/principles-audit.md).

Product
- First release = [the release standard](docs/release-standard.md). After that, the user builds real apps, and
  field data from them ranks what improves next. There is no sample app on the path (D115). [`score.py --release`]
- Build the final shape with no backward compatibility. Parking is allowed; a cheaper wrong shape is not. [review checklist]
- Port the value of shadcn, not its CSS mechanics. Render shadcn React in Chrome, with Vue fallbacks per D185.
  [verdict floor, `better.tsv`]
- Use the simplest mechanism that gives the guarantee. Extra complexity names the guarantee or budget it buys. [review checklist]
- Pace (the user, 2026-12-16, D473, D475): work goes features first, then visual bugs, then functional and logic
  bugs. While building, nothing is optimised: write the simplest code that makes the feature, layout, compute and
  rendering work and correct, with no perf gate, perf review finding or perf rule to satisfy. Performance is run
  and fixed all at once only when a major version `n.0.0` is cut (`perf-check` skill). Each item follows the
  `aio-make-it-work` skill (Make it work, then make it right; make it fast later), and Rust code follows the
  `aio-rust` skill (no panic paths, its replacement table) inside this workspace's lints and the `gui-display`
  unsafe exception. [review checklist]

Engineering invariants
- No unsafe code outside `crates/gui-display` (ADR-0029). [`forbid(unsafe_code)`; gui-display site lints]
- Library code cannot panic or silently change a value. [workspace clippy denies]
- No dependency on unsafe global state (alien-signals). [`deny.toml` bans, checked at RELEASE by `tools/release-check.sh`]
- Dependencies go `shadcn` → `primitives` → `gui`, and primitives carry no styling. [crate graph; styling: review checklist, no machine check yet]
- A read invalidates one phase of one node. Every step equals a cold rebuild, judged by a referee that a broken
  variant shows can catch the bug. [`GUI_COLD_CHECK=1` on scenarios; seeded generators]
- Ordinary wrong app code (a panic, re-entry, disposal mid-flight, a late answer) leaves the engine correct.
  Hostile code gets a fault that names it. [`docs/failure-classes.md`: existing tests; review checklist]
- No remount that loses state (a correctness bug, fixed like any bug). [scenario tests]
- Time and randomness go only through `gui::clock` and `gui::random`, so replay is deterministic.
  [component lints; clippy.toml bans]
- A small change costs its own size, whatever holds it: the same edit in ten times the content visits no more nodes
  and redraws no more pixels (D519). Counts, not times. A new kind of container, or a new way for one node to change,
  is a line in the test. A loop that plays needs no UI frame, unless it lays out (D521): a new property to animate is
  a line there too. [`crates/gui/tests/small_change.rs`: at RELEASE, and in a task that changes what it counts]

Performance targets, checked and fixed only at a major version `n.0.0` (D475; `perf-check` skill)
- No per-row work in a long list, no redraw in a steady frame; setups, unmounts and bindings per interaction do
  not rise. [`score.py --measure`]
- A generic fn in gui, primitives or shadcn that takes a closure or an element only boxes it or forwards it to a
  non-generic or per-T helper, except a small inlinable hot path whose cold and debug-only steps are out of line;
  dyn at most once per user-code call, never per read. [generic-edge scan in `tools/release-check.sh`; mono-stats]
- Bench timings, allocations, memory and frame budgets. [bench, `docs/plan-2026-11-21.md` budgets]

Process
- No role agents and no guard (the user, 2026-12-16, D474). Every agent can do every job through the project
  skills in `.claude/skills`: `implement-task`, `review`, `architect`, `plan-next`, `perf-check`,
  `batch-code-then-test`. Every decision is a row in `docs/decisions.tsv` with its why; a later row supersedes it.
  [review checklist]
- Engine lane (a gui contract): research note, each failure class answered from the code, Codex + Claude review,
  one hunt then verify only, cap 3. Port lane: port, score not worse, one Codex review for IMPORTANT findings,
  cap 2; engine changes are filed, not patched (D112). [review skill]
- An IMPORTANT finding needs a code path and a repro that was run. A fix for a reproduced bug needs a test that
  fails without it. [review checklist]
- Round caps are hard. Up to base+2 with a written reason; beyond that is the user's call. A class that
  repeats goes to the `architect` skill, not into another round. [rounds counted in the task's card]
- Notice loops without being asked, including loops that span tasks. Signs: a rule rewritten three times or
  superseded within a day; a chain of partial fixes; new findings each time an area is fixed; the same class in r2; an
  issue re-homed twice; a referee that agreed with the bug. Then stop the fix rounds, start a fresh architect researcher
  that applies named mental models and reads at least two or three peers, plus every other peer in `references/`
  that solves the same contract (to understand, not to copy), and close the class by design.
  [the user, 2026-12-12; [loop breaking](docs/process-loop-breaking.md); review checklist]
- Out-of-scope findings become issues on the owner's kanban card ("Issues and decisions" below). A task with
  open issues is not done. A re-home names a reason a reviewer can check, not only "later". [review checklist]
- A test that is needed (D535) is written the way the closest two or three peers in `references/` test the same
  behaviour. For OS and platform integration (windows, surfaces, resize, displays, input devices) that is small
  property tests plus one live check that drives the real OS path (for example rune's `live_resize_check`: real
  drag events, PASS/FAIL, nonzero exit, under a minute), not headless simulations of the OS. Seeded generators,
  referees and measure harnesses are for gui engine contracts. The user running the app and seeing it work is
  evidence (D290). [review checklist]
- Develop, test and verify on macOS only. Windows and Linux (X11, Wayland) stay supported, and code for them is
  written to the same design, but it is assumed to work: no cross-target checks, no live checks on other OSes,
  and no fixes for them until an issue is reported from that OS (D302). [review checklist]
- Read first, test second (D535, "Verification"). Full suites run only at RELEASE, launched by the owner (D238).
  Format, clippy and the covering tests of what you changed pass before each commit (D562, "Verification"). Local runs
  decide; CI does not (D102). [review checklist]
- One checkout on `master`. Edit with Edit/Write only. No stash, restore, reset, clean, branch, worktree, hand-set
  target dir or `/tmp`. Once a task's review passes and the steps before a commit pass, the
  agent that did the task commits only its own paths (`git add <paths> && git commit -m "..." -- <paths>`; D474,
  superseding the merger of D336). Never commit another agent's files; push only when asked. [review checklist]
- One writer at a time (the user, 2026-12-11, D340). Only one engineer edits source at a time; never run engineers
  in parallel. Reviewers are read-only and may run alongside it, with repro tests only in their own
  `crates/<crate>/tests/poc_*.rs` files. When a task goes to review, the next task's engineer may start. Keep the
  tree compiling after every edit. [orchestrator; review checklist]
- Build with plain `cargo`: the pinned `shadcn-forge` toolchain's cargo (`tools/bin/cargo`) runs Forge and gives
  each agent its own target dir (D236, D237). New machine: `tools/setup-toolchain.sh`. [`rust-toolchain.toml`]

Measurement
- `tools/score.py` ratchets: legacy sites only go down, the test count never does, flows only go up, verdict
  stays at or above floor. Write a row at each family done and at each release. [`score.py` exit code]
- Performance runs only at a major version `n.0.0` (D473, D475). Before tagging `n.0.0`, the `perf-check` skill runs
  every perf check (`score.py --measure`, bench, generic-edge scan, mono-stats, budgets) and every finding is fixed
  before the tag. Between majors no task runs them, writes perf code or blocks on them; a perf idea is at most an
  issue on the `PERF-<n>` card. A user-reported slowdown that makes a feature unusable is a functional bug.
  [`perf-check` skill]
- Take timings only on a quiet machine (load below the CPU count).
- Sub-visible numeric differences are a NIT unless they drift, break determinism or flip an outcome. [review checklist]

## How we decide and build

### Standing on the shoulders of giants

For engine decisions, use the [peer-research skill](.agents/skills/peer-research/SKILL.md)
and the [pinned source inventory](tools/peers.lock). Start with the closest two or
three implementations, including a test or failure report. Trace their solution
to the assumption that makes it correct. Record the exact revision and lines,
the assumption that holds here, and the counterexample or budget that would
justify a different design. Keep upstream sources outside this repository.
Use `python3 tools/peers.py research AREA "QUESTION"` to find code and evidence.
The local trees are sparse. Follow missing paths upstream before concluding
that a peer lacks a mechanism. See [setup and coverage](docs/peer-research.md).

### Explain the path in both directions

Make it possible to follow a write to its readers and rendered consequences,
and a visible pixel back to the recorded operations and bindings that can affect it.
Keep observed writes, subscriptions, paint records, and measured pixel changes
distinct. A shared frame number alone establishes no causal link. When adding a
binding or paint role, check its visibility to [devtools](docs/frame-evidence.md).
Say which links remain unknown. Preserve app state while investigating.
Use [incident investigation](docs/incidents.md) to locate the first observed
divergence, check damage, try detached layout changes and reduce a reproducible
query. Keep recordings private. An agent may inspect a selected artifact via
the read-only MCP server. Replay only trusted scripts against a trusted app.

- State the user-visible goal, the invariant and its owner, the target workload,
  and what evidence would change the decision. For architectural work, read the
  relevant implementations in `references/` and their failure reports.
  Consult relevant specs or papers for hard contracts such as layout, sampling,
  clocks, and concurrency. Record the alternatives, tradeoffs and revisit
  conditions in the ADR. A changed standing decision gets a new ADR that
  supersedes the old one.
- **Two lanes (the user, 2026-11-30, D112).** The rules in the next bullet (peer research, failure
  classes, seeded generators) and a two-family review apply to the **engine lane**: a change to a gui contract
  (reactive, identity and structure, layout, dispatch, presence, list window). The **port lane** (moving
  components, demos and tests to run-once, `Lay` and typed parts) has none of that: it ports, keeps
  [the scoreboard](tools/score.py) from getting worse, gets one Codex review for IMPORTANT findings only,
  and has cap 2. A port that needs an engine contract changed stops and files it as an issue.
  Tasks and prompts: [goals](docs/m10/goals-2026-11-29.md).
- An engine-lane task starts from its failure modes:
  - **Peer research.** If its ADR has no peer section for the contract the task builds, read how the
    implementations in `references/` do it and where they break: issues, tests named after bugs,
    crbug links. Record this in `docs/research-<date>-<task>.md` with file:line citations.
    `references/` holds local checkouts of the peers and is not in git: when it is missing, read
    the peers on GitHub. Search it with [refx](https://github.com/nguyenvanduocit/refindex)
    (MCP server `refindex` in `.mcp.json`, or the `refx` CLI on `PATH`; `refx.toml` configures it) before grep.
    It finds code by meaning and by our vocabulary as well as by name: `refx peers <contract> -a <area>` for the best hits of each peer as
    citations, `refx class <n>` for peer tests and bug-linked code of a failure class, `refx about
    ADR-0026|K4b|"Leptos #4457"` for everything tied to an ADR, task or peer bug. Use grep for exact strings.
  - **Start from prior art.** Most sub-problems are already solved: node identity, keyed diffing,
    cancellation, queue order, lint resolution. Adopt the proven rule and its known edge cases for those,
    so the team does not rediscover them through review rounds. Design something new only where prior art
    misses one of this project's goals. The research note names that gap.
  - **Keep research targeted.** Read the two or three peers that solved the closest contract, not a
    survey: their implementation, their tests and their bug reports. Stop when the rule and its failure
    cases are clear.
  - **Failure classes.** Go through each class in [failure classes](docs/failure-classes.md) that the change
    touches and say from the code why it holds. Write a test only for a class that reading cannot settle or a bug
    that was reproduced, and see that test fail first.
  - **Independent referees.** A cold check or referee computes its answer independently of the live path
    and reads the real output. A deliberately broken variant shows that it catches the bug.
  - **A seeded generator per engine area.** Each engine area (structure and identity, presence, dispatch,
    layout, list window, reactive) has a generator that makes seeded random edits and a referee that judges
    every step against a cold rebuild. Run the area's generator once, on the final code. Extend it only when the
    change adds a state or an order of events it cannot reach and reading cannot settle it. The same rule decides
    whether a hole found in review becomes a generator edit; a reproduced one gets a test.
  - **New classes.** When review finds a bug that fits no listed class, add the class.
- Check decision-critical assumptions early with the relevant fixture, model,
  trace, or benchmark. Exercise new cross-layer contracts in a production-quality
  vertical slice before broad rollout. Expand when the slice meets its acceptance
  criteria. Revise the design if the evidence invalidates an assumption.
  For M11/M12, use tabs, select, and a virtual-list page through GUI, primitives,
  shadcn, demos, and tests before the component families migrate.
  **Gate before the families (D063, made lighter by D113).** The PORT-<family> tasks start only after ledger
  task `GATE` passes. GATE is a single scoreboard run on the slice (run-once, K6 typed parts and `Lay`) against
  the legacy numbers in `docs/m10/measures.tsv`, plus a go/no-go note. A no-go sends the failing contract back
  to the architect before any family is ported.
- Change internal APIs, modules, and crates freely. Update callers, examples,
  and tests with the change. A staged migration may use a temporary boundary
  documented in its ADR, with a removal milestone and a workspace-wide check.
  For M11, run-once and old components share one mount until K8
  ([ADR-0037](docs/adr/0037-the-slice-select-sleeps-on-one-node-and-run-once-shares-the-mount-until-k8.md));
  there is no `legacy(element)` node. Run-once bodies use the run-once API,
  and a run-once description inside an old render is built in its setup.
  K8 removes the old path once the workspace has no callers. Extend
  render, `Part`, or `on_updated` only when working on the legacy path.
  **Bridge rule (the user, 2026-11-29).** A defect that exists only on the legacy path, or only where the two
  paths meet (the shared mount, `Waiting`, the exit ghost, `PathSeg` chains, `motion::inert`), is recorded
  with owner K8 and is not fixed, because K8 deletes that code. Fix it only when it blocks a migrated
  family, corrupts state the run-once path reads, or fails a test that the change touches.
- **Threat model for user code (the user, 2026-11-29).** The engine must stay correct when app code is
  wrong in ordinary ways: it panics, calls back into the engine, is disposed while running, or sends a
  late answer. These are in scope. App code built to defeat the engine is out of
  scope: `mem::forget` on an engine guard, a check opened inside `PartialEq`, `Debug` or `Hash`, interior
  mutability hidden in a value the engine was told is immutable, a destructor that reschedules itself
  without end. For those the engine reports a fault that names the cause, and no more. The workspace
  forbids unsafe code, so the worst outcome is a wrong check or a fault, never memory unsafety.
- Fix serious findings where the broken invariant is owned. Reproduce the
  failure, identify the state transition or ordering that breaks the invariant,
  and verify the fix with regression coverage. A local defect can be established
  by the reproducer and code path. Architectural fixes also explain how relevant
  reference failures, specs, or papers inform the chosen design. Round caps
  are hard. A consequential finding that is still open at the cap goes to the
  architect for a different design, or is closed as a filed issue; it does not
  get extra rounds. File deferred ordinary findings as issues.
- **Shared working tree.** Several agents share this checkout (one engineer writing and committing its own
  paths, reviewers reading; D340, D474):
  - Edit source only with file edit tools. Never use `sed -i`, redirections, `git stash`, `restore`,
    `checkout --`, `reset --hard` or `clean`. No hook enforces this; every agent follows it.
  - Leave the tree compiling when you hand work back.
  - Trunk-based: everyone works in this one checkout on `master`. No branches per task, no worktrees, no
    scratch copies, no hand-set `--target-dir` or `CARGO_TARGET_DIR`. Code is edited here. `cargo` resolves to
    `tools/bin/cargo` (through the pinned toolchain), which compiles through Forge and builds into this agent's own directory on the build
    volume (`tools/bin/target-dir` prints it), so agents never wait on each other's build lock; Forge's store
    shares compiled crates between those directories. Scripts read built binaries from `$CARGO_TARGET_DIR`
    or `tools/bin/target-dir`, never from `target/` directly. Never write to `/tmp`.
  - Coordination notes (progress, briefs, findings, handoffs, research drafts) go in `docs/m10/` and are
    committed with each task's checkpoint; `*.log` and `*.output` there are ignored.
- **Safety holds.** Keep the workspace's `forbid(unsafe_code)` and denied lints.
  [ADR-0029](docs/adr/0029-one-crate-holds-the-os-display-boundary.md) defines the
  sole OS boundary exception in `crates/gui-display`, with site-level expectations,
  safety comments, and review of each unsafe change. Keep dependencies that rely
  on unsafe global state, such as alien-signals, out of the dependency graph.
  Their source can inform safe implementations.

## Mobile app layouts

When building or reviewing a phone app, follow [mobile layout](docs/mobile-layout.md).
Check all four edges on every screen. Give each system inset a single owner and avoid
stacking page, carousel, grid and card spacing. Let short pages fill the available height.

## Seeing the UI

For Metal, WGSL and SIMD work use the [metal-simd skill](.agents/skills/metal-simd/SKILL.md)
and [shader workflow](docs/metal-simd.md). Run `python3 tools/metal.py doctor` to locate the Apple tools.

Look at what you change through `gui::devtools`, a plain-text command line (`help` lists every command;
[README](crates/shadcn/README.md), [ADR-0010](docs/adr/0010-gui-is-debugged-from-the-command-line.md)).
`D="cargo run -q -p shadcn --example docs --"`:

- **A still:** `$D --inspect dialog -e 'click "Open Dialog"' -e 'screenshot PATH'`, then look at the PNG.
- **A motion:** `$D --inspect dialog -e 'motion play' -e 'click "Open Dialog"' -e 'strip PATH --every=40'` puts its
  frames on one labelled PNG. Use it for any change to a transition or animation; one screenshot does not show it.
  Headless only.
- **What the user points at:** when the user says they commented in a running app, run `$D --attach comments`
  (`--after=N` for those after number N). Each has their words, the node, those it sits in and a screenshot with it
  outlined. The user makes one with Shift+F12, a click on the node, the text, and Enter, in an app started with
  `$D --serve`, `GUI_DEVTOOLS=1` or `DebugTools.attach`. Nothing announces a new comment: ask for them.

## Architecture and sources

The unit of incremental work is a node and a phase. A signal read while building,
laying out, painting, or compositing a node invalidates only that phase of that
node. Layout is typed: `row`, `column` and `stack` take children through
slots on a `Lay` (`fixed`, `hug`, `fit`, `fill`, `spacer`, `overlay`) and
lay out in one pass, at most two measures and one layout per node. A
container keeps CSS (`flex()`, grid, block) only where one of its items
needs CSS, and then everything under it is CSS. Dependencies flow from `shadcn` to `primitives` to `gui`. [gui](crates/gui/)
owns engine mechanisms, [primitives](crates/primitives/) owns behaviour and focus
without styling, and [shadcn](crates/shadcn/) owns styled components.

| Work area | Entry points and decisions |
|---|---|
| Reactive core and components | [reactive](crates/gui/src/reactive/), [ADR-0012](docs/adr/0012-the-reactive-core-is-alien-signals-on-an-arena.md), [current render path](crates/gui/src/component.rs), [run-once migration](docs/adr/0026-a-component-runs-once.md) |
| Layout and large lists | [layout](crates/gui/src/layout/), [`Lay`](crates/gui/src/layout/lay.rs), [typed engine](crates/gui/src/layout/engine/typed.rs), [list](crates/gui/src/list/), [retained layout](docs/adr/0014-layout-runs-on-a-retained-tree-in-parallel-islands.md), [typed layout](docs/adr/0027-a-typed-container-lays-out-in-one-pass.md) |
| Paint, input and presentation | [GPU](crates/gui/src/gpu/), [compositor](crates/gui/src/compositor/), [threading and clocks](docs/adr/0015-gui-runs-on-three-threads-timed-by-presentation.md), [property trees and chunks](docs/adr/0016-paint-goes-through-property-trees-and-retained-chunks.md), [GPU data chunks](docs/adr/0018-gpu-data-chunks-carry-charts-and-canvases.md), [path and clip findings](docs/adr/0031-path-coverage-is-the-area-of-the-filled-and-clipped-region.md) |
| Text and accessibility | [text](crates/gui/src/text/), [accessibility](crates/gui/src/access.rs), [text rendering](docs/adr/0019-text-is-shaped-by-parley-and-rasterized-by-gui.md), [a11y deltas](docs/adr/0021-accessibility-sends-only-what-changed.md) |
| Behaviour and styles | [layers and focus](docs/adr/0024-the-engine-keeps-the-layer-stack-and-focus-scopes.md), [behaviour rules](docs/adr/0025-primitives-hold-behaviour-in-one-rule-per-concern.md), [typed design and theme](docs/adr/0022-a-style-is-a-typed-value-components-read.md), [style research](docs/research-2026-11-21-style.md) |
| Frame replay and verification | [fork and cold check](docs/adr/0028-a-frame-can-fork-in-release.md), [testing](crates/gui/src/testing.rs), [verification ADR](docs/adr/0023-gui-verifies-itself-by-thread-seed-and-phase.md) |

There are no role agents. Any agent does any job by loading the matching skill in
[.claude/skills](.claude/skills/) (D474): `implement-task` to build or fix, `review` to review or be a reviewer,
`architect` for design decisions and loop breaking, `plan-next` for what comes next and triage, `perf-check` at a
major version, `batch-code-then-test` for bulk work. Rust code also follows the `aio-rust` skill, and the order
of work follows the `aio-make-it-work` skill (D473).

### Issues and decisions

The [kanban board](.kanban/board.md) lists tasks in the columns Backlog, Todo, Doing, Done and Blocked; each
entry links its card in `.kanban/tasks/`. The board is in git: commit a board edit with the work it records. Edit
the board and cards with Edit/Write, then run `python3 tools/kanban.py`: it checks the line formats and prints the
next free issue number. `score.py` reads the board through it. A card with `- lane: critical` in Todo, Doing or
Blocked holds the release (R2, R7).
Open issues live only on the board. [issues.tsv](docs/issues.tsv) is the record of issues 1 to 967 as they were
settled; a row marked `moved` names its card. Numbers 968 to 1199 belonged to an earlier board that was never in
git and is lost, so take the number `tools/kanban.py` prints and never reuse one of those.
- **File an issue:** on the owner's card (`Issues assigned to <OWNER>`, or the task's own card), add a line under
  `### Open issues` with the next free number across the board:
  `- #N (open, <systemic|architectural|long-term|minor>) · <date> · <who> · from <TASK> · owner <OWNER>: <text>`,
  and a Gherkin block under `## Criteria`:

  ```gherkin
  Scenario: Issue #N
    Given content shrinkage clamped offset 50 to 20
    When the content grows again
    Then the offset stays at 20
  ```
- **Resolve:** change `open` to `fixed` (or `wontfix`) and append ` | <date> <who>: <how, test or sha>`.
  **Re-home:** move the line to the new owner's card with ` | <date> <who>: re-homed A->B: <checkable reason>`.
- **Move a task:** move its board line to the new column and set `- status:` on its card (`parked` Backlog,
  `planned` Todo, `active` Doing, `done` Done, `blocked` Blocked); count review rounds in `- round:`.
- **Record a decision:** append a tab-separated row to `docs/decisions.tsv` with the next `Dnnn`:
  `id date by area owner status decision why supersedes` (`by` is `owner` for the user's calls, else `agent`).

Imported findings with only triage or disposition evidence carry that evidence in Criteria. Refine those
steps against the actual workload when taking the issue.

Use the [ADR index](docs/adr/README.md) for decisions and the
[milestone plan](docs/plan-2026-11-21.md) for sequencing, status, and acceptance
criteria. Check code and tests before relying on a proposed or partly implemented
contract. Update the plan and ADR status when the milestone's checks demonstrate
its goals. See the [architecture research](docs/research-2026-11-21.md) for design rationale, and
[engineering](docs/engineering.md) for the catalogue of engineering problems (problem, why it is hard, our
approach, status, source); update its entry when a task changes an ADR's status.

## Verification

- **Local is the source of truth (the user, 2026-11-30).** Every test, check and benchmark runs locally;
  GitHub CI is not a gate for any task, and git only tracks the work. The
  [CI workflow](.github/workflows/ci.yml) lists the canonical commands; run them here.
- **Read first, test second (the user, 2026-12-26, D535).** Prove a change by reading first: state its invariants,
  the order of its state changes and its edge cases. Then run only the tests that settle what the reading cannot,
  and add a test only for a bug that was reproduced or a contract the types do not show. Report what was not run
  and why.
  Run the cold check (`GUI_COLD_CHECK=1`) once, on the final code, for the test files the change touches. Start a
  run of more than about 5 minutes only when the reading leaves a doubt it would settle, and name the doubt.
  Existing tests stay.
- **Before a commit (the user, 2026-12-28, D562)**, run these, only for the files and crates you changed:
  1. `rustfmt --edition 2024 --check <changed .rs files>`
  2. `cargo clippy -p <touched crate> --all-targets --locked -- -D warnings`
  3. the filtered tests that cover the change (D535)

  `tools/release-check.sh` runs every check on every crate. It is heavy and runs only at RELEASE, launched by the
  owner; `--flows` adds the composition flows, `--measure` the measure harnesses of a major version.
  **No full suite, ever, during work (the user, 2026-12-07, D238).** Full suites are extremely heavy; they run
  only at RELEASE, launched by the owner. No agent runs on its own initiative `cargo test --workspace` (plain
  or cold), a whole crate's tests (`cargo test -p <crate>` without a filter), the stress suite, the docs bench
  over every page or a full verdict. Filter every test command; run verdict only on the demos the change
  touches. Reviewers run only their repro tests.
- **Release standard and scoreboard (D111, D114, D115).** The first release has a definition:
  [release standard](docs/release-standard.md). It lists criteria R1–R8 for the toolkit, a standard C1–C10 for
  each component, and invariants E that always hold. Each one has a machine check. `python3 tools/score.py`
  measures them:
  - legacy call sites per family, which only go down;
  - the `#[test]` count, which never goes down;
  - flows across components (`crates/shadcn/tests/flow_*.rs`), which pass plain and cold;
  - deterministic counts per interaction (`<NAME>-MEASURE` lines from harnesses listed in `tools/measures.txt`),
    only with `--measure` at a major version (D475);
  - verdict against its floor, bench numbers and process cost.

  Append a row with `--write` when a family is done and at each release. The command exits non-zero on a RATCHET,
  or on a measure REGRESS when `--measure` runs at a major version.
- Every scenario step must match a cold rebuild. Keep the cold path independent
  enough to detect missed writes and structural changes.
- At a major version, measure render paths with deterministic counts first (`<NAME>-MEASURE` harnesses in
  `tools/measures.txt`, `score.py --measure`), then timings with the [bench](crates/shadcn/bench.sh) on a quiet
  machine, comparing like workloads and build settings. Record the workload, environment and results.
- Use [verdict](crates/shadcn/verdict/run.sh) for visual changes. Compare the affected
  demos against the applicable per-style baseline and the mapped React example or Vue fallback in Chrome. Treat
  regressions as bugs and document deliberate improvements in
  [better.tsv](crates/shadcn/verdict/better.tsv), or in an ADR for a general rule.
