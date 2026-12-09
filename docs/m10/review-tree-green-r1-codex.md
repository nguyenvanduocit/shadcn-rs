# TREE-GREEN round 1 Codex review

**Verdict: FIX.** The issue 745 exception for `ASSETS` hides a process-wide cache of document-derived patterns that grows as distinct code is displayed. The three requested audits pass plain and cold, and the moved benchmark runs in release.

## IMPORTANT · issue 745 · long-term · failure class 13

`crates/gui/tests/process_state.rs:113–117` exempts `ASSETS` as fixed bundled data. `crates/shadcn/src/code_block/highlighter.rs:85–87` keeps the `Highlighter` for the life of the process. CodeBlock creates a tokenizer when it mounts (`crates/shadcn/src/code_block.rs:665–673`), and each grammar tokenizer opens a session on that highlighter (`highlighter.rs:103–118`) and feeds it document lines (`highlighter.rs:122–135`, `code_block.rs:771–778`).

The locked irosashi 0.3.1 passes the same regex store into every session (`src/highlighter.rs:523–531`). The bundled Bash grammar uses a captured heredoc delimiter in its end regex (`crates/shadcn/assets/irosashi/grammars/shellscript.json:1`). Irosashi substitutes the captured text into the end pattern (`src/tokenizer/line.rs:442–459`) and sends the result through the scanner (`src/tokenizer/memo.rs:60–72,82–102`, `src/regex/scanner.rs:121–129`). The store inserts the resulting source and compiled object into a strong, unbounded map (`src/regex/store.rs:12–29`). Closing a CodeBlock or dropping its world leaves those entries reachable from `ASSETS`. The repro establishes retained memory across worlds. It does not establish a difference in token output.

Keep sharing the fixed grammar/theme data and fixed patterns. Give document-derived patterns a lifetime or bound independent of how many different documents have passed through the process. An exception that describes the cache as fixed assets does not express this requirement.

### Repro

Ran the temporary integration test at `crates/shadcn/tests/repro_tree_green_assets.rs` and removed it afterward. Each measured batch warms the GUI with the same text in plain mode, displays 256 distinct Bash delimiters in a new scenario, drops that scenario, and repeats Bash with the same text in another scenario. The assertion allows 64 KiB of excess retained Rust heap on the first Bash run over the repeat. The independent irosashi session probe identifies the retained compilation.

```sh
SHADCN_RS_AGENT=TREE-GREEN-REVIEW cargo test --locked -p shadcn --test repro_tree_green_assets document_patterns_are_released_with_the_code_block -- --exact --nocapture
```

```text
Dependency session (compiles, shared hits): new (1, 67), same after drop (0, 68), different (1, 67)
CodeBlock after Scenario drop, new and repeated input, retained Rust heap bytes: [(653856, 1712), (635936, 32), (669728, 32)]
a dropped CodeBlock must release its input-derived patterns: [(653856, 1712), (635936, 32), (669728, 32)]
test document_patterns_are_released_with_the_code_block ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

```rust
use std::fmt::Write;

use gui::app::Scenario;
use irosashi::{HighlighterBuilder, TokenizeOptions};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

fn display(batch: usize, language: &str) {
    let mut source = String::new();
    for i in batch..batch + 256 {
        writeln!(source, "cat <<DOC_{i:06}\nexample\nDOC_{i:06}").unwrap();
    }
    let language = language.to_owned();
    let mut scenario = Scenario::measuring(
        move || shadcn::code_block(Default::default(), Default::default(), source.clone())
            .language(language.clone()),
        320,
        160,
        1.0,
    ).unwrap();
    scenario.frame("display Bash heredocs").unwrap();
}

#[test]
fn document_patterns_are_released_with_the_code_block() {
    let highlighter = HighlighterBuilder::without_bundled_assets().build().unwrap();
    highlighter.load_language("shellscript", include_bytes!("../assets/irosashi/grammars/shellscript.json").as_slice()).unwrap();
    let run_session = |delimiter: &str| {
        let mut session = highlighter.session("shellscript").unwrap();
        let begin = format!("cat <<{delimiter}");
        let state = session.tokenize_line(&begin, &session.initial_state(), true, TokenizeOptions::default()).state;
        session.tokenize_line(delimiter, &state, false, TokenizeOptions::default());
        (session.stats().pattern_compiles, session.stats().pattern_shared_hits)
    };
    run_session("WARM");
    let new = run_session("DOCUMENT_A");
    let reused = run_session("DOCUMENT_A");
    let other = run_session("DOCUMENT_B");
    eprintln!("Dependency session (compiles, shared hits): new {new:?}, same after drop {reused:?}, different {other:?}");

    display(0, "bash");
    let mut samples = Vec::new();
    for batch in [256, 512, 768] {
        display(batch, "plain");
        let before = gui::heap::now().unwrap().live;
        display(batch, "bash");
        let first = gui::heap::now().unwrap().live;
        display(batch, "bash");
        let repeat = gui::heap::now().unwrap().live;
        samples.push((i128::from(first) - i128::from(before), i128::from(repeat) - i128::from(first)));
    }
    eprintln!("CodeBlock after Scenario drop, new and repeated input, retained Rust heap bytes: {samples:?}");
    assert!(
        samples.iter().all(|(first, repeat)| first - repeat < 64 * 1024),
        "a dropped CodeBlock must release its input-derived patterns: {samples:?}"
    );
}
```

## Held-scroll and Shown · issues 766 and 767

`crates/gui/src/app.rs:864–870` still tries the stop before refreshing the live tree. `Shown::held_scroll_stop` picks from the presentation using the same modal-filtered hit and scroller walk (`crates/gui/src/compositor/mod.rs:1112–1125`). It refreshes the same scroll index and resolves the live node by presented key and owner (`crates/gui/src/interact/shown.rs:423–433`, `crates/gui/src/interact.rs:1416–1436`). The new code applies the old exact expression `drawn + (laid.start - node.start)` through the same `motion` helpers and clamps to the same current laid range. The handle lookup is read-only (`interact.rs:1450–1464`), so placing that calculation before the lookup changes no write or abort. The stop still uses the presented generation and rejects stale generations before changing the handle (`interact.rs:1723–1735`, `crates/gui/src/scroll.rs:654–677`).

This puts presented picking and live geometry conversion behind `Shown` and leaves the handle write in `InputState`. The live scroll-index reads that remain serve membership. `hand_gesture` now uses the frame's slot address and its exception is gone. This is a source comparison of the held-scroll behavior. The audit runs verify the source boundary and allowlist.

**NIT · minor · failure class 14.** The `held_scroll_at(` entry in `crates/gui/tests/shown_reads.rs:74` catches the direct call shape. A method item such as `Presented::held_scroll_at` passed as a callable would bypass that literal, and the scanner fixtures at `shown_reads.rs:418–426` omit the new helper. The current production path has no such bypass.

## Other process-state exceptions · issue 745

| Entries | Ownership and effect |
|---|---|
| `HEARD`, `HOOK` | Debug unit-test fixture only. The hook chains the previous hook, records only the unique sentinel, and the fixture is its sole reader. `crates/gui/src/app.rs:3654–3708` |
| Three `HEAP` entries | Binary-selected allocators. The docs and stress counters measure process and thread heap activity. The engine reads them as diagnostics. `crates/gui/examples/layout_bench.rs:37`, `crates/shadcn/examples/docs/main.rs:73–85`, `crates/shadcn/examples/stress/main.rs:46–58`, `crates/gui/src/app.rs:1452–1455` |
| `GIT_BRANCH`, `PLUS`, `FOLDER_CODE`, `CLOUD`, `BELL`, `CHECK`, `COPY`, `INFO_CIRCLE`, `STAR`, `REFRESH`, `BRAND_JAVASCRIPT`, `CORNER_DOWN_LEFT`, `BOOKMARK`, `FILLED_BOOKMARK` | Each static caches a parse of fixed SVG bytes. The parse uses no world or replay input. `crates/gui/src/icon.rs:185–203,245–247`, `crates/gui/src/svg.rs:55–110`. Declarations in `crates/shadcn/examples/docs/pages/` are at `button.rs:7`, `button_group.rs:11`, `empty.rs:10–12`, `input_group.rs:425–436` and `toggle.rs:22–23`. |

**NIT · minor.** The test hook and recorder are process-lifetime fixtures. The hook remains installed after the test and clones string payloads before checking its sentinel (`crates/gui/src/app.rs:3667–3685`), so even unrelated test panics can incur those allocations. The recorder's state is consumed only by the fixture. No engine-state interaction was reproduced.

## Verification

All Cargo invocations used `SHADCN_RS_AGENT=TREE-GREEN-REVIEW`. The cold column used `GUI_COLD_CHECK=1`.

| Scoped check | Plain | Cold |
|---|---|---|
| `shown_reads::input_reads_geometry_only_through_what_was_shown` | ok | ok |
| `shown_reads::every_allowed_function_still_reads_geometry` | ok | ok |
| Other two tests in `--test shown_reads` | 2 passed | 2 passed |
| `process_state::no_static_holds_state_unregistered` | 1 passed | 1 passed |
| `process_state::every_static_allowed_is_still_there` | ok | ok |

The broader plain `--test process_state` reported 12 passed and 3 failed. A cold run filtered to the two static audits and those three failing tests reported 2 passed and 3 failed. The additional failures concern separate checks. Their verdict paths do not consult the new `ALLOWED` entries, and their reported declarations and writes fall outside this patch.

- `every_kept_closure_is_reviewed` reported `FrameObserver.0` among its unreviewed closures. `crates/gui/tests/process_state.rs:2408`, `crates/gui/src/app.rs:1930`
- `every_shared_handle_has_a_fork_policy` reported `ContextValues` among its unlisted handles. `crates/gui/tests/process_state.rs:1837`, `crates/gui/src/component.rs:592`
- `fork_entries_hold_no_shared_state_and_mint_no_identity` reported `FOREIGN` and `SWEEP_AT` among its entries. `crates/gui/tests/process_state.rs:2531`, `crates/gui/src/gpu/mod.rs:96`, `crates/gui/src/interact.rs:156,238`

For issue 740, commit `e505ce065` gates the two debug-only tests (`crates/gui/src/focus_selector_tests.rs:420–425`, `crates/gui/src/text/ranges.rs:941–951`). The release lib-test binary compiled and ran with 1,648 tests filtered out. The integration target ran the one ignored benchmark and passed its 10,000-visit check for every iteration.

```sh
SHADCN_RS_AGENT=TREE-GREEN-REVIEW cargo test --release --locked -p gui --lib --test scroll_space_resolve scroll_space_resolve_measure -- --ignored --exact --nocapture
```

```text
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1648 filtered out
FRAME-MEASURE resolve_10k: resolve_visits 10000 resolve_us 68
test scroll_space_resolve_measure ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The benchmark run verifies execution and its visit assertion. No timing comparison was made.

## Round 2

**Verdict: FIX.** The original heredoc retention failure is fixed. The new session ownership fails the existing CodeBlock mount allocation budget because it also recompiles fixed grammar patterns.

All Cargo commands used `SHADCN_RS_AGENT=TREE-GREEN-REVIEW`.

| Round 1 finding | Status | Evidence |
|---|---|---|
| Issue 745, `ASSETS` retains document-derived regexes after the CodeBlock drops | **FIXED** | The original repro and the new permanent regression test each passed plain and cold. `crates/shadcn/src/code_block/highlighter.rs:112–120` opens a `Session::new` on the shared parsed registry without the highlighter's process-wide regex store. |
| `shown_reads` misses method references to `held_scroll_at` | **FIXED** | `crates/gui/tests/shown_reads.rs:74` now matches the method name and lines 422–423 exercise both a direct call and a method item. `the_check_catches_a_read_through_any_expression ... ok` plain and cold. |
| Test panic hook stays installed and allocates for unrelated string payloads | **NOT FIXED (NIT)** | Source still shows `HOOK.call_once`, `set_hook`, and payload cloning before the sentinel check at `crates/gui/src/app.rs:3667–3685`. The process-state audit passed plain and cold. |

### Heredoc repro

Recreated the original CodeBlock test above and ran it alongside the permanent test. Both configurations emitted the same output from the temporary test. The direct irosashi probe still uses the upstream `Highlighter::session` constructor as the control.

```text
Dependency session (compiles, shared hits): new (1, 67), same after drop (0, 68), different (1, 67)
CodeBlock after Scenario drop, new and repeated input, retained Rust heap bytes: [(1056, 164), (32, 32), (32, 32)]
test document_patterns_are_released_with_the_code_block ... ok
```

Each sample gives first and repeated Bash runs for a batch of 256 delimiters. Round 1 retained 635,936–669,728 bytes for the first Bash runs. Round 2 retained 32–1,056 bytes. Removed the temporary test file after the repro and mount comparison completed.

### Audit results

Ran `cargo test --locked -p gui --test process_state --test shown_reads` plain and with `GUI_COLD_CHECK=1`. Both runs returned 15 passed, 0 failed for `process_state` and 4 passed, 0 failed for `shown_reads`. Each previously failing check now passes in both runs.

```text
test every_kept_closure_is_reviewed ... ok
test every_shared_handle_has_a_fork_policy ... ok
test fork_entries_hold_no_shared_state_and_mint_no_identity ... ok
```

### Fixed grammar pattern cost

`crates/shadcn/src/code_block/highlighter.rs:112–120` still shares parsed grammars and themes, but every newly mounted grammar CodeBlock now uses a fresh regex memo (`irosashi 0.3.1/src/tokenizer/mod.rs:124–135`). Its first use of a fixed pattern compiles it again (`src/regex/scanner.rs:121–135`). A temporary comparison used the bundled Rust grammar and a warmed registry, then created a fresh session with each constructor and tokenized the existing mount test's single line. Session statistics and counted Rust heap work from the debug test were:

```text
Rust `let x = 1;`, (compiled, shared hits): old warm (0, 79), per-session (79, 0); Rust allocation counts and bytes: ThreadHeap { allocations: 203, allocated: 30228 } versus ThreadHeap { allocations: 6368, allocated: 642314 }
test compare_warm_shared_and_per_session_regex_work ... ok
```

The end-to-end budget in `crates/shadcn/tests/content_measure.rs:50–78` allows fewer than 3,000 Rust allocations and 1,500,000 allocated bytes for three additional highlighted siblings after warm-up. The filtered debug run of `highlighted_siblings_share_grammar_assets` failed with 19,997 allocations and 2,538,665 bytes.

The release run also failed, with 19,672 allocations and 2,495,825 bytes. These measurements count allocations and bytes.

```sh
SHADCN_RS_AGENT=TREE-GREEN-REVIEW cargo test --release --locked -p shadcn --test content_measure highlighted_siblings_share_grammar_assets -- --ignored --exact --nocapture --test-threads=1
```

```text
CODE-MEASURE code/three_more_blocks: alloc 19672 bytes 2495825
three extra blocks allocated 19672 times, 2495825 bytes
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 19 filtered out
```
