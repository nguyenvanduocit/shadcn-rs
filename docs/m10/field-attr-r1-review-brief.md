You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn; gui-display is the only crate allowed OS unsafe code, per ADR-0029). The working tree is uncommitted.

STRICTLY READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean, or create extra target dirs.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-ATTR-<your tag>.
- Build only what you need.
- Other agents are editing right now: FIELD-PRESENT owns compositor/, gpu/mod.rs, window.rs, observe.rs, inspect.rs, profile/{record,pool,tests}.rs, chunk/timing.rs, app.rs, field.rs and devtools.rs; FIELD-PAGE owns crates/primitives/src/tabs.rs and crates/shadcn/src/sidebar.rs. If the build breaks briefly in their files, wait and retry; their failures are not this round's.
- docs/api/gui.txt is known stale (issue 873) and will be regenerated at commit; do not report it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted.
   - You may create ONE file `crates/gui/tests/repro_<your-tag>.rs`, an integration test using the public API.
   - Run only that target: `cargo test -p gui --features testing --test repro_<your-tag>`.
   - Paste the output, then DELETE the file before you finish.
   - If the scenario needs crate-private API, give the repro as a unit test (with its module) and mark it "not run: needs private API". It still needs the full code path.

A finding without a repro is at most PLAUSIBLE. Performance findings need a measured number. Say plainly when a repro did not reproduce, and drop that finding.

SCOPE. FIELD-ATTR is defined by ADR-0051 §3 and §14 row 4, and by decisions D300, D308, D315 and D317 in docs/decisions.tsv; read them. Every layout, text and paint op carries:
- the component site it ran for;
- the cause that propagated to it;
- an outcome, where `unchanged` means waste.

The task covers:
- node sites;
- causes carried through layout propagation;
- LayoutRun, Shape and Record spans with outcomes;
- chunk sites in paint;
- the handler hook at the engine callback gate (issue 839);
- binding sites and outcomes (issue 840);
- the profile per window instead of per thread (issue 842);
- the automatic page API (D315: auto_page/AutoPage/page_site, explicit page wins, the outermost live claim wins, release on drop);
- the layout pool's cleanup slots reserved at creation (layout/leaf.rs);
- D308's shared sibling clock read;
- D317's tick clock: `gui::clock::ticks()` via a new gui-display site 20 calling mach_absolute_time, with ticks converted to ns once per tally entry.

Rank a finding IMPORTANT only if it is a real bug inside that scope. Examples:
- an op charged to the wrong site, cause or window;
- a cause lost or doubled through propagation (class 37: stale cause after a clean check);
- conservation broken (self times do not sum, counts lost through repair or folding);
- the wrong page winner;
- a claim not released;
- allocation on a steady UI frame (D300);
- unsound or undocumented unsafe in the new gui-display site;
- ticks to ns wrong (non-monotonic, wrong timebase, overflow);
- a panic.

Real problems outside that scope: OUT-OF-SCOPE, one line each. Minor: NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways (panics, calls back, is disposed while running, answers late) is in scope. Code built to defeat the engine is not.

CLASS. Tag each finding systemic / architectural / long-term / minor. For systemic or architectural findings, name the root cause in one line.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism or flip a discrete outcome.

Review FIELD-ATTR round 1 (first review). Files: `git status --short` and `git diff` over:
- crates/gui-display/src/{lib,macos}.rs and crates/gui-display/tests/sites.rs
- crates/gui/src/{clock.rs, engine/turn.rs, paint.rs, scene.rs, profile.rs}
- crates/gui/src/layout/{binding,frame,leaf,mod,patch,place,write}.rs, layout/engine/{api,mod}.rs, layout/engine/attr.rs (new)
- crates/gui/src/profile/{site,span,tally,wire}.rs, profile/wire/tests.rs, profile/wire/pages_tests.rs (new)
- crates/gui/src/reactive/runtime.rs, crates/gui/src/text/mod.rs
- crates/gui/tests/field_obs_measure.rs
- docs/adr/0029-one-crate-holds-the-os-display-boundary.md

The engineer's notes are in docs/m10/handoff-field-attr.md.

Claims:
1. Layout nodes carry their maker's site and the cause of their invalidation. Layout workers return attributed ops to the UI thread. Paint keeps a cause across several layout passes in one frame.
2. LayoutRun, Shape and Record report outcomes. Retained displays carry their component site. The frame record includes unchanged counts and shaping time.
3. Input handlers are charged at the engine callback gate, including ownerless callbacks. Bindings record their site and outcome. The preset capture path in value.rs is left open under issue 840.
4. Window turns keep separate tallies, input sequences and page claims. The D315 API behaves as specified.
5. App Data release, 5 fresh processes: added 11.2–12.9 µs (0.24–0.68%), timed_ops 920–921, field_alloc 0. Span cost is 13 ns, down from 45. All 25 case measurements meet D300.
6. Tests:
   - 24 focused gui tests pass plain and with GUI_COLD_CHECK=1, including `field_attr_*`, the page tests, the class 16/1/2/26 tests and self-time conservation (`profile/span.rs:500`).
   - The seeded attribution referee catches a dropped cause on seeds 1–16.
   - Three new clock tests went red first.
   - The pool cleanup test (`layout/leaf.rs:486`) went from 3 allocations to 0.
   - All 8 display-site inventory tests pass.

Look for:
- The classes in docs/failure-classes.md that this touches: conservation through repair and folding; class 37; class 16 (per window); class 1 (panic part-way); class 2 (re-entry); class 3 (disposal mid-flight); class 26. Say which you probed.
- Causes through propagation: a dirty node whose cause reaches ops in a later frame, or an op charged Unknown when a cause exists. Ops from layout workers merged back onto the wrong window or frame.
- Two windows on one UI thread: are work, pages and input sequences ever charged across them?
- AutoPage: nested claims, remount order, a drop after the window is gone, an explicit page set outside a window turn.
- The new unsafe site: its soundness, the extern signatures, the timebase read once, and the safety comments and lints per ADR-0029.
- Ticks to ns: overflow on long sessions, and division order for numer/denom.
- Would each named test still pass with its fix removed?
- Any generic fn over a closure or element added in gui (D262/D269 edge rule).

You may run (filter by name; never a whole crate):
- `cargo test -p gui --lib field_attr`
- `cargo test -p gui --lib profile::`
- `cargo test -p gui --lib clock`
- `cargo test -p gui-display --test sites`
- `cargo test -p gui --features testing --test field_obs_measure`
- your repro target

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. For each important finding give its class, code path (file:line), repro code, and repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
