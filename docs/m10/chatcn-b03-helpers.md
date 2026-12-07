# CHATCN-B03 helpers: shared brief

You build part of ledger task CHATCN-B03 (chatcn Composer batch, port lane) for its engineer, who integrates and
reports. Read, in order: `AGENTS.md` (Principles), `docs/m10/chatcn-batch-brief.md`, `docs/m10/chatcn-batch-guide.md`
(the recipe; its "Lessons from reviews" section is binding), then the code already built in this category:

- `crates/chatcn/src/composer/prompt_input.rs`: the composer. Parts read it with `use_prompt_input()`
  (`PromptInputHandle`: `text`, `set_text`, `field`, `submit`, `stop`, `status`, `is_empty`, `files`); slots
  `.header(shown, || ..)`, `.attachments(shown, || ..)`, `.tools(|| ..)`, `.actions(|| ..)`; the ghost toolbar
  button `prompt_input_button(icon, label)`; `prompt_input_submit()`, `prompt_input_attach_button()`.
- `crates/chatcn/src/composer/files.rs`: `ComposerFile`, `FileDrop` (files arrive typed: gui reads no OS drag,
  picker or clipboard image), `FileRules`, `FileRejection`; `attachment.rs` (`attachment`, `attachment_list`),
  `drop_zone.rs`, `pie.rs` (a small progress pie), `send_button.rs`, `glyphs.rs` (Lucide glyphs gui lacks: add yours
  there, bodies from `references/blinc/crates/blinc_icons/assets/lucide/<name>.svg`; `gui::Icon` has the rest).
- Tests: `crates/chatcn/tests/composer.rs` (the `Composer` rig, helpers `typed`, `key`, `primary`) and its group
  files under `crates/chatcn/tests/composer/`.
- Precedents in other categories: `crates/chatcn/src/agents/tool_call.rs`, `crates/chatcn/src/conversation/*`,
  `crates/chatcn/src/planning/*` (menus, popovers, keyboard lists, `each`, `show`, timers).

## Per element

Spec: `references/chatcn-docs/components/<name>.md` plus its previews
(`grep -o 'preview/[a-z0-9-]*' references/chatcn-docs/components/<name>.md`, then
`references/chatcn-docs/previews/<preview>.{html,png}`; strip `<svg>` and `src="data:..."` when you read the HTML).
Meet the guide's per-element standard. Files:

- `crates/chatcn/src/composer/<element>.rs`
- `crates/chatcn/src/gallery/composer/<element>.rs` (`render`, `script`)
- tests in your group file `crates/chatcn/tests/composer/<group>.rs`, named `<element>_<what it proves>`.

Shared files: add lines only directly under your group's anchor comment, never reorder or rewrite others' lines:
`crates/chatcn/src/composer/mod.rs` (`mod x;` and `pub use x::{..};`), `crates/chatcn/src/gallery/composer/mod.rs`
(`pub mod x;` and the `Page::new` line), `crates/chatcn/src/composer/glyphs.rs` (append to the `glyph!` list).
Edit them with the Edit tool only, re-reading right before each edit (other helpers edit them too).

## Rules (from AGENTS.md and the guide)

- Edit with Edit/Write only; no shell rewrites (`sed -i`, `>`/`>>`, python writes), no stash/restore/reset/clean, no
  branches, no `/tmp`, no other target dir. Never `cargo fmt --all`; `rustfmt --edition 2024 <your files>` only.
- Do not edit `crates/gui`, `crates/primitives`, `crates/shadcn`, other categories, or other helpers' files. A gap there:
  `python3 .claude/guard/guard.py issue CHATCN-B03 POST-RELEASE minor|long-term "<text>"`, then build with what
  exists. Check `docs/issues.tsv` first so you do not file a duplicate.
- Keep every saved file compiling and clippy-clean (`cargo clippy -p chatcn --all-targets --features gallery -- -D
  warnings`); other batches build the same crate. If the build fails in a file that is not yours, wait a minute and
  retry; do not fix it.
- No `unwrap`/`expect`/indexing/`as` in library code; time via `gui::clock`, randomness via `gui::random`; no
  `RefCell`/thread-locals in library code.
- Known engine trap (issue in `docs/issues.tsv`): a `show()` whose condition reads a `Computed` can break the branch's
  own state when the Computed's source re-runs to an equal value. Prefer conditions that read the props `Value` or a
  `Signal` directly.
- `macOS` has no `timeout` command; run cargo directly.

## Checks before you report

```sh
cargo build -p chatcn --all-targets --features gallery --locked
cargo test -p chatcn --test composer
GUI_COLD_CHECK=1 cargo test -p chatcn --test composer
cargo test -p chatcn --features gallery --test gallery      # and GUI_COLD_CHECK=1
cargo clippy -p chatcn --all-targets --features gallery -- -D warnings
cargo run -p chatcn --features gallery --example gallery -- --shots target/chatcn-shots <name> --dark
```

Look at each page's shot beside its preview PNG and fix what differs. Do not commit. Report per element: done or what
is left, its test names, issues filed, files touched, command results.
