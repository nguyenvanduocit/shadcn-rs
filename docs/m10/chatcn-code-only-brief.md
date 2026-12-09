# CHATCN-Bnn coder brief (D252: code now, one verifier tests later)

You are a **coder** for one chatcn batch. Owner directive 2026-12-07 (D252, supersedes D184): many coders run in
parallel and write code only; one verifier agent builds, tests, reviews and commits each batch afterwards.

Read first, they stay binding: [chatcn-batch-guide.md](chatcn-batch-guide.md) (the per-element recipe: sources,
props rule, run-once, tokens, file layout) and [chatcn-plan.md](chatcn-plan.md) (D180–D183). The worked examples are
`send_button`, `thinking_indicator`, `tool_call`, and every committed category (e.g. `crates/chatcn/src/writing`,
`crates/chatcn/src/app_builder`) shows the current shape and the review findings already fixed (windowed lists,
keyed each, press guards, no setup reads of changing props, ids not indexes, owned ticks via `gui::clock`).

## Your batch

The rows of [chatcn-batches.tsv](chatcn-batches.tsv) whose `batch` column is your `Bnn`. Build every element, free
and Pro, to the guide's standard: element file, gallery page (`render` + `script`), scenario tests.

## The rules of code-only

1. **Run no cargo at all** — no build, check, clippy, test, doc, run. No verdict, no score.py. The crate is 319k
   lines; one build costs ~2 GB and ~7 CPU-minutes and the machine runs many coders. `rustfmt --edition 2024
   <your files>` is allowed (it does not compile).
2. **Leave your files unwired, so the shared crate keeps compiling for everyone.** Do NOT add lines to
   `crates/chatcn/src/<category>/mod.rs`, `crates/chatcn/src/gallery/mod.rs`, `crates/chatcn/src/gallery/<category>/mod.rs`
   (create it only as a new file — it is not compiled until wired), `crates/chatcn/tests/it/main.rs`, or `lib.rs`.
   Write new files only:
   - `crates/chatcn/src/<category>/<element>.rs`
   - `crates/chatcn/src/gallery/<category>/<element>.rs` and a new `crates/chatcn/src/gallery/<category>/mod.rs`
   - `crates/chatcn/tests/it/<category>.rs` (new file, not yet in `main.rs`)
   If the category `mod.rs` already has content from an earlier batch, put the lines you need in the handoff.
3. Since nothing compiles your code, be your own compiler: check every API you call exists with that signature
   (`rg -n 'pub fn <name>' crates/gui/src crates/primitives/src crates/shadcn/src crates/chatcn/src`), copy patterns
   from committed chatcn code, keep imports exact, no invented methods. Write tests the verifier can run as-is.
4. Edit with Edit/Write only. Touch nothing outside your category's new files and your handoff. Do not edit
   `crates/gui`, `crates/primitives`, `crates/shadcn`, or another category. A gap there: write it in the handoff
   under "Engine gaps" (the verifier files it).
5. No git commands that change state, no commit, no /tmp, no branches, no helper agents.

## Handoff (your report)

Write `docs/m10/handoff-CHATCN-Bnn.md` with first line `Status: CODED` when every element is written:
- **Wiring**: the exact lines to add, per file (`<category>/mod.rs`: `mod x;` + `pub use x::{..};`; gallery category
  `mod.rs` and `PAGES`; `gallery/mod.rs` `pub mod` + `Category {..}` entry; `tests/it/main.rs` `mod <category>;`).
- Per element: file, public items, test names, what is uncertain (APIs you could not confirm).
- Engine gaps found.
If you run out of context first, write the same file with `Status: PARTIAL` and which elements are done.
Then reply with one line: `CHATCN-Bnn CODED` (or PARTIAL). Do not wait for or ask the verifier.
