# chatcn on shadcn-rs: plan and conventions

The user (2026-12-02, `/goal`): implement every chatcn element (https://chatcn.dev), free and Pro, as a crate named
`chatcn` built on shadcn-rs, shown in our app.

## Scope

- 752 components in 38 categories plus 95 microinteractions: 847 elements. The list, split into 52 batches,
  is [chatcn-batches.tsv](chatcn-batches.tsv) (`batch, category, name, tier`).
- The spec for each element is its doc page, downloaded to `references/chatcn-docs/components/<name>.md`
  (props, parts, keyboard, accessibility, motion, states). Its live examples ("Preview: https://chatcn.dev/preview/<p>",
  1739 in all, blocks and templates included) are captured rendered in `references/chatcn-docs/previews/<p>.{html,png}`
  (rendered DOM, dark theme, scripts stripped, after 5 s of play; `docs/m10/chatcn-capture.sh` captures more), and the site CSS with the exact
  token values is `references/chatcn-docs/css/`. `references/` is git-excluded. Foundations:
  `references/chatcn-docs/{data-contract,theming,motion,icons}.md`.
- **Clean room (licence).** chatcn is not open source and may not be redistributed as a kit
  (`references/chatcn-docs/license.md`); the Pro source is not public. We build from the behaviour described in
  the docs only: no chatcn source, no copied doc prose in rustdoc, no chatcn icon drawings (use `gui::Icon`, lucide).
  The crate stays `publish = false`. The user settled the licence question (2026-12-02): a Rust reimplementation from the public pages, so we proceed.

## Crate shape (`crates/chatcn`)

- Depends on `shadcn`, `primitives`, `gui` directly (D180; edges point down only: `chatcn` → `shadcn` →
  `primitives` → `gui`, and no crate below names `chatcn`, not even as a dev-dependency). A shadcn component is
  used where one exists; a primitive directly only for behaviour shadcn has no component for. It changes none
  of them: a missing engine or shadcn capability is filed with `guard.py issue CHATCN-<batch> ...`, never patched
  (port lane, D112).
- One external crate (D183): `serde_json = { version = "1", features = ["preserve_order"] }`, re-exported as
  `chatcn::Json` (`serde_json::Value`). It is already in the graph through shadcn's irosashi, so it adds nothing.
  No serde derives on chatcn types, no partial-JSON crate; anything else needs a new architect decision.
- `src/lib.rs` declares foundation modules and one module per category; a category is a directory with one file
  per element: `src/conversation/message_feedback.rs`. Public items carry the element's prefix
  (`MessageFeedbackProps`, `message_feedback(...)`); callers write `chatcn::conversation::message_feedback(...)`.
  No glob re-exports at the root; only foundation types (`contract`, `stream`, `theme`, `motion`, `Json`) sit
  there. No cargo feature per category (D182): heavy categories bring no external crate. If an incremental
  `cargo check -p chatcn` after a one-file edit passes 10 s, or a clean build 90 s, the crate splits by category
  group under an ADR. Element builders stay non-generic past their entry setters.
- Foundation (CHATCN-F):
  - `contract`: `ChatcnMessage { id, role, parts }`, `ChatcnPart` (text, reasoning, tool, source-url,
    source-document, file, step-start, data), `ToolState` and `ToolDisplayState` (adds `Cancelled`), helpers
    (`is_tool_part`, tool call props from a part). Mirrors AI SDK `UIMessage` parts. Tool input/output and data
    parts are `Json`; streaming tool input is parsed by a small best-effort closer over `serde_json`.
  - `stream`: deterministic scripted streams (`script().assistant().tool_call(..).stream_input(..)
    .await_approval(..).output(..).build()`), played on `gui::clock`, resolved by `resolve(id, answer)`. Every demo
    and test runs on it.
  - `theme`: the `--chatcn-*` tokens as a `Copy` value read with `use_chatcn()`: fg, fg_muted, fg_subtle,
    border, bg, surface, card, inset, primary (+fg, hover), accent (+fg), gray ramp 100–1000, status colours
    (red, green, amber, blue), radii xs–2xl. Derived from the active `shadcn::theme` so the kit follows the app's
    theme, light and dark; the ten presets (ink, slate, cobalt, lagoon, forest, olive, sand, clay, plum, contrast)
    as values.
  - `motion`: the rules as constants and helpers (enter from scale 0.96 + opacity, exits ~3/4 of enter, press 0.97,
    under 300 ms, nothing keyboard-triggered animates, reduced motion keeps fades only).
  - Shared hooks the docs name (`elapsed`, copy-to-clipboard with confirmation, stick-to-bottom, etc.) as they are
    first needed, in `src/hooks/`.
  - `primitives`: chatcn's Menu, Popover and Dialog, over shadcn's dropdown menu, popover and dialog.
- Gallery (D181). The pages live in the library behind the non-default feature `gallery`:
  `src/gallery/<category>/<name>.rs`, each with `pub fn render() -> gui::Element` and
  `pub fn script(&mut gui::Scenario) -> Result<(), gui::ScenarioError>` (gui types only, no docs-app helpers),
  listed in `chatcn::gallery::PAGES`. `examples/gallery` is a thin shell over `PAGES`: a sidebar by category,
  ⌘K search, light and dark, and `--shots <dir> <name>` for headless PNGs. Final shape: a later task moves the
  docs app (D178) out of `crates/shadcn/examples/docs` into its own binary crate `crates/docs` depending on
  `shadcn` and `chatcn[gallery]`, mounts `PAGES` as a section and deletes the shell. No shadcn example ever
  depends on chatcn (that is a dev-dependency cycle).
- Tests: `crates/chatcn/tests/<category>.rs`, a scenario per element that mounts it headless, drives its states
  and keys from the doc page, and asserts what the page promises. Every scenario also runs with
  `GUI_COLD_CHECK=1`.

## Per-element standard (what "done" means)

1. Every prop, part and variant in the doc's tables, as Rust builders (`setters!` style); controlled and
   uncontrolled state as `gui::Bind` like shadcn (`.model`, `.value`, `.default_*`, `.on_change`).
2. Every state the page lists (empty, loading, streaming, error, disabled, ...) has its look.
3. Keyboard table and accessibility roles as listed (focus order, Escape, arrows, live regions).
4. Motion with the listed durations through `gui` motion, respecting reduced motion.
5. Built from shadcn components where one exists (button, badge, tooltip, popover, dropdown menu, dialog,
   tabs, select, progress, avatar, code block, table, chart, ...), styled with `use_chatcn()` tokens.
6. Time only through `gui::clock`, randomness only through `gui::random`; no unsafe; no panics (workspace lints).
7. A gallery page (`src/gallery/`) and a scenario test (plain and cold).
8. Where `gui` lacks a capability (video decode, audio capture, map tiles, TeX layout, Mermaid layout, camera,
   web content), the element takes the data as a typed input (frames, samples, a laid-out diagram, a poster)
   and draws everything else; the gap is filed as an issue naming the element.

## Order

CHATCN-F (foundation, gallery, primitives) first, then batches B01–B52 in `chatcn-batches.tsv` order, at most
three at once, each a port-lane task `CHATCN-Bnn` (cap 2, one Codex review for IMPORTANT findings), committed
when its review passes. Blocks and templates come last since they compose the rest.

## Progress

See [chatcn-progress.md](chatcn-progress.md).
