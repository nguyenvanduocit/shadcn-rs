# API round 2: fix brief (engine lane, cap 3)

Round 1 failed both reviews:
- Codex (`docs/m10/api-r1-codex.md`): 2 IMPORTANT.
- Claude, quoted below: 2 IMPORTANT.

Rebuild each repro as a real test or fixture, and show it fails before you fix it.

## Fix

### 1. The snapshot misses constructibility (Codex 1, classes 11 and 28)

Adding a private field to an all-public struct breaks every struct literal an app wrote. Today the snapshot stays byte-identical.

The renderer must record:
- whether each public struct is constructible, i.e. it has private fields or not;
- `#[non_exhaustive]` on structs and enums;
- enum variants and their field visibility.

Extend `tools/test_public_api.py` with Codex's `Position { x, #[cfg(proposed)] private }` case. It must fail on the change.

Then decide each options or props struct deliberately, starting with `CodeBlockContentProps`:
- either it is meant to be built by literal, so adding a field is a breaking change;
- or it gets `#[non_exhaustive]` plus a constructor or `Default`.

List the decisions in the report. Consult the architect (api-dx) through me if there's a pattern question.

### 2. Test counters in the default API (Codex 2)

Gate these behind `#[cfg(any(test, feature = "testing"))]`, with the forwarding:
- `holder.rs` `Keyed::work` and `Registry::visits`;
- primitives `Menu::sub_visits`.

Then sweep the snapshots for other counters or probes that only tests use: `visits`, `work`, `count`, `probe`, `held`, `passes`. Grep each one for production callers.

### 3. Each code block builds its own grammar assets (Claude 1)

`code_block_content` calls `Tokenizer::new` inside the block's own setup (`code_block.rs:452`). On a context miss, `highlighting()` (`highlighter.rs:89-95`) builds the 22 grammars and 2 themes and `provide`s them in that block's private scope. Each highlighted block costs about 126k allocations and 39 MB: 20 rust blocks take 2.7M allocations and 818 MB.

Fix: build the assets once per process or thread, as an immutable `OnceLock` like `SvgIcon.drawing` (class 17, audited Immutable), or resolve them in the caller's scope. Make the doc at `highlighter.rs:86` true.

Add a ratchet that fails today: with N rust blocks, allocations are flat in N apart from per-block state. Put it in CODE-MEASURE or a dedicated test.

### 4. Nothing runs the snapshot gate (Claude 2, class 28)

Wire `python3 tools/public_api.py` (the compare mode) and `tools/test_public_api.py` into `tools/check.sh`. Also wire it into `score.py --release` as the R8 API check, if score.py has a hook for it; ask me before you edit score.py.
- If the pinned nightly or `cargo-public-api` is missing, check.sh must fail with an install hint. It must not skip.
- No network at check time.

Show it red on a stale snapshot: add a throwaway `pub fn`, run check.sh, then remove the function.

## NITs (fix if cheap, otherwise say why)

- **Doctests build without mounting.** Today they do `let _ = …`. Mount each one headless, for example with `Scenario`, so a body that panics at mount fails.
- **The `testing` feature changes shipped code** (`code_block.rs:452-462`): a labelled signal and a write. Make the probe not change the release build, or justify it.
- **`gui::random::Rng`:** the doc says SplitMix64, but `Rng` is xorshift64. `Rng::below` uses modulo while the module's `below` uses Lemire's method. Pick one generator and one `below`. Is `Rng` public only for devtools and tests? Then it should be `pub(crate)` with a testing re-export.
- **Vague or garbled docs:**
  - `DismissPolicy::scroll`: it is a scroll of an ancestor of the anchor;
  - "button colors border";
  - `set_names`.

  Fix these, and sample 20 more in shadcn.
- **`stream.rs`:**
  - it re-parses the whole answer per chunk, which is quadratic, so make parsing incremental or append-only;
  - the fence `each` is keyed by the language string, so a language name that streams in pieces remounts the block. Key it by fence index.
- **trybuild drift.** Make the UI tests independent of the `IntoElement` implementor list where possible.
- **`tools/__pycache__/`:** add it to `.gitignore`. Ask me for the claim.

## New failure class (Claude proposal)

Class 29, "Shared resource provided from inside its consumer's own scope": a lazily provided cache that lands in the first consumer's private scope instead of where its siblings can see it. Write the text in the report, and I'll add it to `docs/failure-classes.md`.

## Run

- The snapshot fixture tests.
- `tools/check.sh` (it now includes the gate).
- Narrow tests plain and cold.
- The CODE-MEASURE harness.
- shadcn doctests.
- Verdict on code_block.

Add a "Round 2" section to `docs/m10/api-r1-report.md`. Don't commit.

## Claude's IMPORTANT findings, quoted

> **1.** Each code block builds its own grammar assets, though the doc comment says they are shared. `code_block.rs:452` `code_block_content` calls `Tokenizer::new(&language)` inside the block's own `once::component` setup. `highlighter.rs:110` `Tokenizer::new` calls `highlighting()`, which on a context miss (`highlighter.rs:89-95`) builds the highlighter (22 grammar JSONs and 2 themes) and `provide`s it in the block's own scope. Sibling blocks never see it. At HEAD, `highlighted_lines` ran in the caller's body, so blocks shared the context. Repro (release build, counting allocator, warm-up mount first): with lang="rust", n=1 gave 296,265 allocations and 75 MB, and n=20 gave 2,696,381 allocations and 818 MB.
>
> **2.** Nothing runs the API snapshot gate. `grep -c public_api tools/check.sh tools/score.py` gives 0 and 0, and `score.py` shows R8 as unchecked.
