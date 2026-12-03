# Handoff: CHATCN-B03 (Composer), round 1

Second engineer's state (2026-12-03). Nothing is committed.
The helpers' brief: [chatcn-b03-helpers.md](chatcn-b03-helpers.md).

## State

- All 29 elements are built, including `inline-edit-box` (new: element, page, 8 tests) and `voice-first-composer`
  (finished: tools and attachments slots, Escape stops a reply, focus via `on_mounted`; page, `Page::new` line, 8 tests).
- `tests/composer` (136 tests, including `every_composer_gallery_page_plays_its_script`) passes plain and with
  `GUI_COLD_CHECK=1`.
- Clippy `-D warnings` is clean on every composer lib, gallery and test file. Tests carry one crate-level
  `expect(disallowed_types)` for the rigs' `RefCell`s.
- `glyphs.rs` has no `allow(dead_code)`. The unused glyphs were removed.
- rustfmt was run on B03 files only.
- Issue 364 (render write in the composer gallery) is fixed: schedule-send and persona-picker now build their field
  from the starting text, as documented on `PromptEditor::field`. Red tests are in `pickers.rs`.
- Audit fixes:
  - The dictation-button hint now follows an error that changes while it is shown (red test).
  - schedule-send's custom date rejects years outside 1..=9999, so a typed year no longer overflows.

## Round 2 (Codex r1: 6 IMPORTANT, 1 PLAUSIBLE, 1 NIT), fixed with tests in `tests/composer/edges.rs`

1. inline-edit-box: the session range follows its words (`rebase`, `Inline::span`). A change that touches the words
   ends the session. Accept and ask write only over the words held at the opening.
2. rich-prompt-input: a known range moves the chips by position (`Doc::through`). An edit by hand is anchored at
   the caret.
3. prompt-input: `can_submit` refuses during preedit, so the handle, the button and the keys all refuse.
4. mention and slash menus: only a plain Enter or Tab picks.
5. `trigger_dismissal`: a dismissal lasts only as long as its trigger. Used by rich-prompt-input, persona-picker and
   the mention gallery.
6. files: an explicit suffix rule compares the whole suffix, case-insensitively.

Also fixed: prompt-enhancer, where a send while improving cancels the ask; and upload-queue, where the row glyph
reads the row.

## Open (not B03's)

- `tests/gallery.rs` panics on B02's receipt-chat page (stale snapshot). Filed against CHATCN-B02. The composer pages
  play in `tests/composer.rs`.
- Filed POST-RELEASE: gui has no text-range geometry, so inline-edit-box sits in flow under the paragraph instead of
  under the selection.

## Left

- Gallery shots against `references/chatcn-docs/previews` for a sample, if the build is free.
- `tools/check.sh` once the other batches' files compile.
