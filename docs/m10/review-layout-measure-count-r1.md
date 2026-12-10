You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except for repro tests.
- You may add a temporary repro file `crates/gui/tests/poc_lmc_<you>.rs`, where <you> is codex or claude. Delete it when done.
- Change no git state.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-LMC-<you>.
- No /tmp. No full suites.
- Other agents are editing clip, text, canvas, app.rs and profile right now. Ignore their diffs.

EVIDENCE. Every IMPORTANT finding needs:
1. its code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task LAYOUT-MEASURE-COUNT. Decision D334 (docs/decisions.tsv). Design: docs/research-2026-12-10-gpui-layout-cache-truncation.md, row LAYOUT-MEASURE-COUNT (~:320). The task adds counted tests proving that a text leaf is re-measured only when what it measures changes:
- an equal re-render, 0 measures;
- a colour change, 0;
- a clamp toggle, more than 0;
- a width change, more than 0;
- a content change, more than 0.

They run plain and with GUI_COLD_CHECK=1. A broken variant (forcing `leaf_changed = false` on a content change) must be caught.

IMPORTANT means a real defect inside that scope:
- a test that would pass with the behaviour broken;
- a broken-variant switch that leaks into normal builds or changes engine behaviour when off;
- a counter that does not count what it claims;
- a real over-measure the tests miss in the five cases;
- engine state (the `engine_local!` switch) that a cold frame or a second test can see wrongly.
Problems outside the scope go under OUT-OF-SCOPE, one line each. Minor problems are NITs. Verdict PASS when there is no IMPORTANT finding.

Files:
- crates/gui/tests/layout_measure_count.rs (new)
- crates/gui/src/layout/patch.rs (`break_leaf_changed`, behind `feature = "testing"`, as a `[Fresh]` engine_local!)
- crates/gui/src/layout/mod.rs (a cfg'd re-export)

See `git diff crates/gui/src/layout` and the new file.

Engineer's claims:
1. Counts, identical plain and cold: equal 0, colour 0, clamp 1, width 1, content 1. They come from the existing `FrameReport.layout.measures`; no engine API was added.
2. Broken variant: plain, the counts catch it (content measures 0). Cold, the cold check panics ("Text resized 200x96 -> 200x0"), and the test asserts the outcome for each mode.
3. The switch compiles out of normal builds.
4. Peer tests: GPUI taffy.rs:1377-1413 and :1483-1533; taffy cache.rs:412-424; yoga YGMeasureCacheTest.cpp:26-58.

Look for:
- Does `measures` count text measures of that leaf, or every measure in the frame? Could another node's measure hide a 0?
- Would each assertion fail if the engine re-measured on colour, or stopped re-measuring on clamp or width? Hand-reason or run a variant.
- The `[Fresh]` engine_local! switch: what if a test panics with it on? Can it leak to the next test on the same thread? Is it truly absent without the `testing` feature (`cargo check -p gui` without features)?
- Cases the design names but the tests skip, if any (font weight? letter-spacing? a style that changes the advance but not the colour?). Mention them as NIT or OUT-OF-SCOPE unless one is a real over-measure.

You may run `cargo test -p gui --features testing --test layout_measure_count`, plain and with GUI_COLD_CHECK=1, and your repro. Use the features the file needs.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro and output. Confirm the repro file is deleted. Be concise. Also write the report to docs/m10/review-layout-measure-count-r1-<you>.md, if you can write files.
