# TREE-GREEN round 1

D282 assigns these four failing checks to TREE-GREEN. The user-visible
input invariant is that pressing a held virtual-list edge stops the scroll
at the content the user saw, even when the live frame has rebased the list.
The input geometry boundary belongs to `interact::shown::Shown` under
ADR-0015. A press uses the presented hit and an indexed live identity
lookup. The source audit detects a caller bypassing that boundary.

## Issue 766

`crates/gui/src/interact.rs:1726` read laid-out scroll geometry directly
in `cancel_held_scroll`. `Shown::held_scroll_stop` now hit-tests the
presentation, then maps its drawn offset into the current band and clamps
it for the handle write. The write retains the presented generation check.
The source audit also catches direct calls to `held_scroll_at`.

## Issue 767

`crates/gui/tests/shown_reads.rs:122` retained a `hand_gesture` exception
after FRAME-SLOT commit `18ec413a1` switched the function to
`frame.address(i)` (`crates/gui/src/interact.rs:2861` before this patch).
Removed the stale exception.

## Issue 745

The process-state audit found 20 declarations without a registration or
a stated exception. `crates/gui/tests/process_state.rs` now records each
exception by file and name under the existing ADR-0028 rule. These cover
the test panic hook and its recorder in `crates/gui/src/app.rs:3667`,
binary-wide allocators, the grammar and theme registry loaded once at
`crates/shadcn/src/code_block/highlighter.rs:86`, and fixed docs SVGs
whose drawings are parsed once. Each highlighting session retains its
own tokenization state.

The allocators are declared in `crates/gui/examples/layout_bench.rs:37`,
`crates/shadcn/examples/docs/main.rs:79`, and
`crates/shadcn/examples/stress/main.rs:52`. Under
`crates/shadcn/examples/docs/pages/`, the SVG declarations start at
`button.rs:7`, `button_group.rs:11`, `empty.rs:10`,
`input_group.rs:425`, and `toggle.rs:22`.

## Issue 740

The reported release failures came from tests using debug-only helpers
at `crates/gui/src/focus_selector_tests.rs:424` and
`crates/gui/src/text/ranges.rs:951`. Commit `e505ce065` already gates both
tests with `cfg(debug_assertions)`. The ignored benchmark lives in the
`scroll_space_resolve` integration target.

## Verification

All Cargo commands used `SHADCN_RS_AGENT=TREE-GREEN`. Cold runs also
set `GUI_COLD_CHECK=1`.

| Issue | Command | Before | After, plain | After, cold |
|---|---|---|---|---|
| 766 | `cargo test --locked -p gui --test shown_reads input_reads_geometry_only_through_what_was_shown` | Failed plain and cold on the `laid_scroll` read | Passed | Passed |
| 767 | `cargo test --locked -p gui --test shown_reads every_allowed_function_still_reads_geometry` | Failed plain on the stale `hand_gesture` entry | Passed | Passed |
| 745 | `cargo test --locked -p gui --test process_state no_static_holds_state_unregistered` | Failed plain on 20 declarations | Passed | Passed |
| 740 | `cargo test --release --locked -p gui --lib scroll_space_resolve_measure -- --ignored` | Historical failure already fixed by `e505ce065` | Compiled, 0 tests matched | Compiled, 0 tests matched |

The scoped check command was:

```sh
SHADCN_RS_AGENT=TREE-GREEN tools/check.sh \
  crates/gui/src/interact.rs crates/gui/src/interact/shown.rs \
  crates/gui/tests/shown_reads.rs crates/gui/tests/process_state.rs \
  crates/gui/tests/scroll_space_resolve.rs docs/m10/handoff-tree-green.md
```

The first run exited 1. The primitives API snapshot lacked the active
CMD-KEY changes. Filed issue 771 with CMD-KEY, which updated the snapshot
and resolved the issue. The shadcn doctest also hit a missing
`libprimitives` artifact in the shared build directory. The direct retry
`SHADCN_RS_AGENT=TREE-GREEN cargo +nightly-2026-09-07 test --offline --locked -p shadcn --doc typed_part_errors`
passed all 10 tests. The first run passed workspace type-checking,
formatting, the generic-edge scan, and strict GUI Clippy.

The second scoped run exited 0 and reported `check: PASS`. This includes
workspace type-checking, strict GUI Clippy, the public API snapshots,
motion checks, doctests and scoreboard ratchets.

## Round 2

- **Issue 745, highlighter lifetime.** `crates/shadcn/src/code_block/highlighter.rs:112`
  called irosashi's `Highlighter::session`. In irosashi 0.3.1,
  `src/highlighter.rs:523–531` shares its process-lived regex store with
  each session. `src/tokenizer/line.rs:442–459` expands Bash heredoc
  delimiters into regex sources retained by `src/regex/store.rs:12–29`.
  Shadcn now uses `Session::new` with the same shared registry and themes.
  Each CodeBlock session compiles and keeps its own regexes until the
  session drops. Fixed regexes can consequently be compiled again in
  another block. No dependency patch or deferred cache issue was needed.
  The reproduction at `crates/shadcn/tests/code_block_assets.rs` failed
  before the fix with 635,936–669,728 retained bytes for batches of 256 new
  delimiters versus 32–164 bytes for repeats.
- **Kept closures.** `crates/gui/src/app.rs:1939` retains the frame
  observer. The live UI calls it after the engine turn and disables it
  after a panic. `crates/gui/src/observe.rs:83` retains the input observer
  for live input; `attempt` catches panics and `Watch` disables it. The
  audit now records both boundaries along with the reported build-time
  closures, diagnostics and setters. Removed the superseded
  `BoundWrite.<F>` and `Mount.<F>` entries.
- **Shared handles.** `crates/gui/src/component.rs:592` stores the
  context map. Instance snapshots share it until `provide` writes
  through `Rc::make_mut`; the app payloads are opaque. The audit also
  records the other reported descriptions, arena-backed selector,
  preset definitions and test log fixtures. Removed the stale
  `Highlighting` entry.
- **Fork cells and counters.** `crates/gui/src/gpu/mod.rs:96` records
  per-thread wgpu allocation deltas for tests. It has no role in frame
  decisions. `crates/gui/src/interact.rs:156` holds a forked sweep
  threshold calculated from the remaining waiters; it issues no
  identity. Recorded both policies and the other reported measurement
  counters, scoped test hash seed, and shared design and preset handles.
  Removed the stale `READS` counter entry.
- **Shown scanner.** `crates/gui/tests/shown_reads.rs:74` matched calls
  to `held_scroll_at` only. It now matches the whole name and the fixtures
  cover both a direct call and a method item.

All Round 2 Cargo commands used `SHADCN_RS_AGENT=TREE-GREEN`. Cold runs
also set `GUI_COLD_CHECK=1`.

| Command | Plain | Cold |
|---|---|---|
| `cargo test --locked -p shadcn --test code_block_assets document_patterns_are_released_with_the_code_block -- --exact` | Passed after reproducing the retained heap | Passed |
| `cargo test --locked -p gui --test process_state no_static_holds_state_unregistered` | Passed | Passed |
| `cargo test --locked -p gui --test process_state every_kept_closure_is_reviewed` | Passed | Passed |
| `cargo test --locked -p gui --test process_state every_shared_handle_has_a_fork_policy` | Passed | Passed |
| `cargo test --locked -p gui --test process_state fork_entries_hold_no_shared_state_and_mint_no_identity` | Passed | Passed |
| `cargo test --locked -p gui --test shown_reads the_check_catches_a_read_through_any_expression` | Passed | Passed |
| `cargo test --locked -p gui --test shown_reads input_reads_geometry_only_through_what_was_shown` | Passed | Passed |

The three newly reported failing audits reproduced against the shared source
tree using the already built Round 1 audit binary while an in-flight GPU
edit temporarily blocked Cargo builds. The final runs above used Cargo.

The Round 2 scoped check command was:

```sh
SHADCN_RS_AGENT=TREE-GREEN tools/check.sh \
  crates/gui/src/interact.rs crates/gui/src/interact/shown.rs \
  crates/gui/tests/process_state.rs crates/gui/tests/shown_reads.rs \
  crates/gui/tests/scroll_space_resolve.rs \
  crates/shadcn/src/code_block/highlighter.rs crates/shadcn/tests/code_block_assets.rs \
  docs/m10/handoff-tree-green.md
```

Filed issue 775 for CMD-KEY's in-flight ambiguity reporting compilation
errors seen by the motion build at `crates/primitives/src/command.rs:62,312`.
The public API pass saw CMD-KEY snapshot drift covered by issue 776, and
workspace type-checking hit the `ItemBody` bounds covered by issue 777.
Filed issue 778 for strict GUI Clippy errors in REPLAY-DOCS's
`crates/gui/tests/field_replay.rs`. The first scoped run exited 1. It
also flagged the new regression fixture's helper calls to `expect` and
a redundant clone. The helpers now propagate errors and use a borrowed
language name.

The retry passed workspace type-checking, formatting, the generic-edge
scan, the motion checks in the scoped script, API snapshots, doctests,
strict shadcn Clippy, and scoreboard ratchets. The command exited 1
because strict GUI Clippy failed on the
unrelated `crates/gui/tests/backdrop_review_repro.rs` fixture, which used a
non-exhaustive `Backdrop` literal and lacked the `Color` import. This is
already tracked as BACKDROP-ISO issue 779.

## Round 3

The Round 2 change used `Session::new` to isolate document patterns.
That constructor creates a private pattern table for every block. The
review measured 79 fixed Rust regex recompilations per mount and 19,672
allocations totaling 2,495,825 bytes for three extra blocks in release.
The existing thresholds are fewer than 3,000 allocations and 1,500,000
bytes.

Irosashi 0.3.1 has two session constructors available to shadcn.
`Highlighter::session` routes every compiled source through one store
(`src/highlighter.rs:523–531`). `Session::new` routes every source
through a private memo (`src/tokenizer/mod.rs:124–135`).
`Session::footprint` counts local memo entries. The shared store and its
test-only length are private (`src/regex/store.rs:12–35`), and there is
no public eviction or source-specific routing. Replacing the highlighter
would recompile fixed patterns and leave existing sessions holding the
old store, where further edits could still insert patterns.

Restored the shared store under the requested fallback. The ASSETS
exception and POST-RELEASE issue 780 record the exact entry growth:
one strongly held entry per distinct expanded regex source, including
one per distinct delimiter for the tested unquoted Bash heredoc form.
The process-lifetime store has no bound in terms of documents seen.
Byte cost depends on the expanded source and compiled regex. The
retention regression remains runnable with `--ignored --exact` and is
marked with issue 780. The panic-hook fixture stays as reviewed.

All Cargo commands used `SHADCN_RS_AGENT=TREE-GREEN`. The cold run also
set `GUI_COLD_CHECK=1`.

| Command | Result |
|---|---|
| `cargo test --release --locked -p shadcn --test content_measure highlighted_siblings_share_grammar_assets -- --ignored --exact --nocapture` | Passed with 1,501 allocations and 685,487 bytes for three extra blocks |
| `cargo test --locked -p shadcn --test code_block_assets document_patterns_are_released_with_the_code_block -- --ignored --exact` | Reproduced issue 780 plain and cold with identical retained-byte pairs of (653,856, 164), (635,936, 32), and (669,728, 32). Each pair measures 256 new delimiters and then their repeat. |
| `cargo test --locked -p gui --test process_state no_static_holds_state_unregistered -- --exact` | Passed plain and cold |

The scoped check used the same paths as Round 2 and exited 1.
Workspace type-checking, formatting, motion checks, API snapshots,
doctests, the generic-edge scan and scoreboard ratchets completed.
Strict Clippy hit in-flight BACKDROP-ISO changes. The GUI test target
failed on arithmetic lints in `crates/gui/src/gpu/tests.rs:2360`, and
the subsequent shadcn Clippy build saw a missing `page` in a
`BackdropInput` initializer at `crates/gui/src/gpu/frame.rs:2658`.
Filed both under BACKDROP-ISO issue 783.
