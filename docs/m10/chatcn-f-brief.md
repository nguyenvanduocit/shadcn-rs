# CHATCN-F brief: chatcn foundation

Lane: port (D112), cap 2. Owner directive: the user, 2026-12-02. Plan and conventions: [chatcn-plan.md](chatcn-plan.md)
(read it first; its decisions are binding, including the architect's notes).

## Goal

Create `crates/chatcn` and everything the 52 element batches build on, so that a batch engineer only writes
element files, gallery pages and scenario tests. Prove the foundation with three real elements and their pages.

## Deliver

1. **Crate**: `crates/chatcn/Cargo.toml` (workspace package fields, `[lints] workspace = true`, deps per the
   architect's decision), `src/lib.rs` with `#![warn(missing_docs)]`, the `setters!` macro (copy the pattern from
   `crates/shadcn/src/lib.rs`), and an empty module per category from `chatcn-batches.tsv` (one `mod.rs` per
   category directory, with a `//!` naming the category), so batch engineers add files without touching `lib.rs`.
   Each category `mod.rs` will list its element modules; a batch only edits its own category's `mod.rs`.
2. **contract** (`src/contract.rs`): the data contract in `references/chatcn-docs/data-contract.md`: `ChatcnMessage`, `Role`,
   `ChatcnPart` (text with state streaming/done, reasoning, tool parts with `ToolState` and input/output/error/
   approval, dynamic tool, source-url, source-document, file, step-start, data parts), `ToolDisplayState`, helpers.
   Also read the agents' and message-parts' pages (`references/chatcn-docs/components/{message-parts,tool-call,
   reasoning,sources,chatbot}.md`) for the fields they read.
3. **stream** (`src/stream.rs`): scripted deterministic streams (builder as in the data-contract page), played on
   `gui::clock` into a `Signal<Vec<ChatcnMessage>>` or parts, paused at `await_approval` until `resolve(id, answer)`,
   with a status (`Ready`, `Submitted`, `Streaming`, `Error`) and `stop()` marking unfinished tools `Cancelled`.
   Unit tests with a fake clock.
4. **theme** (`src/theme.rs`): `use_chatcn()` → `Copy` token value (see the plan and `references/chatcn-docs/theming.md`),
   derived from the active shadcn theme reactively (light/dark switch re-reads), plus the ten presets as values a
   caller can install (`provide_chatcn(preset)` or as the architect decides). Status colours fixed across themes.
5. **motion** (`src/motion.rs`): the rules in `references/chatcn-docs/motion.md` as constants and helpers over `gui`
   motion (enter/exit, press scale, durations, reduced motion).
6. **hooks** (`src/hooks/`): `elapsed` (ticks once a second on `gui::clock`), `copy` (clipboard write plus a
   2 s confirmation state), and a stick-to-bottom controller if `shadcn::message_scroller` does not already give
   one (reuse it if it does).
7. **primitives** (`src/primitives/`): chatcn Menu, Popover, Dialog (`references/chatcn-docs/components/{menu,popover,dialog}.md`)
   over shadcn's dropdown menu, popover, dialog: the chatcn surface, concentric radii, and the doc's motion.
8. **Gallery app** (D181: pages live in the library as `chatcn::gallery`, behind a `gallery` feature off by default,
   using only gui types, listed in `chatcn::gallery::PAGES`; `crates/chatcn/examples/gallery/` is a thin shell): sidebar by category (all 847 names listed, those not yet
   built shown as "planned"), a page per built element, ⌘K search, light/dark toggle, theme preset picker,
   `--shots <dir> <name>` headless PNG output like `crates/shadcn/examples/docs`. A page registry where a batch
   adds one line per element (`pages/<category>/mod.rs`), so batches do not collide.
9. **Test harness**: `crates/chatcn/tests/support/` helpers (mount an element headless, read text/roles, step the
   clock), and the convention `tests/<category>.rs`.
10. **Three proof elements** with full doc parity, gallery pages and scenario tests (plain and `GUI_COLD_CHECK=1`):
    `send-button` (composer), `thinking-indicator` (conversation), `tool-call` (agents, on the stream contract,
    with approval).
11. `docs/m10/chatcn-batch-guide.md`: a one-page recipe for batch engineers (where files go, the per-element
    standard, how to add a page and a test, commands to run), written from what you built.

## Rules

- Touch only `crates/chatcn/**`, `Cargo.lock`, and `docs/m10/chatcn-*`. Do not edit `crates/shadcn`, `crates/gui`,
  `crates/primitives` (other tasks hold them). A gap there: `python3 .claude/guard/guard.py issue CHATCN-F <milestone>
  minor|long-term|architectural "<text>"`, and work with what exists.
- Edit with Edit/Write only. No stash/restore/reset/clean, no branches, no /tmp, no other target dir.
- Clean room: build from the behaviour in the docs; do not copy doc prose into rustdoc; no chatcn icon drawings.
- Checks: `cargo build -p chatcn --all-targets --locked` (Cargo.lock may change once for the new crate, so run
  without `--locked` the first time), `cargo test -p chatcn`, the same with `GUI_COLD_CHECK=1`,
  `cargo clippy -p chatcn --all-targets -- -D warnings`, `rustfmt --edition 2024` on your files only. Then
  `tools/check.sh`.
- Report: what exists (files), the API of each foundation module in a few lines, test names and results, issues filed,
  and anything left.
