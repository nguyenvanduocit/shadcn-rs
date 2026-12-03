# Handoff: CHATCN-B03 (Composer), round 1

Written by the orchestrator from the first engineer's final report (it stalled on a hook timeout). Nothing is committed.
The helpers' brief: [chatcn-b03-helpers.md](chatcn-b03-helpers.md).

## State

- 27 of 29 elements built. The crate built clean just before the stall.
- Lead's own elements, verified (20 tests in `tests/composer.rs`, pass plain and cold; gallery passed): prompt-input,
  send-button, attachment, drop-zone. The rich-text helper added a `PromptEditor` hook in `prompt_input.rs` (accepted).
- Helpers' elements, NOT verified by anyone:

| Group | Elements | Tests | Status |
|---|---|---|---|
| Pickers and meters | model-picker, reasoning-effort, mode-switcher, context-chips, character-counter, token-estimate, dictation-button, persona-picker, schedule-send | 33 in `tests/composer/pickers.rs` | helper said pass plain; cold not run |
| Rich text and menus | inline-chip, mention-menu, slash-menu, rich-prompt-input, prompt-autocomplete, template-composer, prompt-enhancer | 32 in `tests/composer/rich.rs` | not run |
| Composites | upload-queue, multimodal-tray, region-capture, pill-composer, search-composer, steer-input, cli-composer | 31 in `tests/composer/composites.rs` | not run; CLI composer tests were in progress |

At the stall, `composer/voice_first_composer.rs` did not compile (missing `Keyframe`/`Pose` imports), which blocked
other batches' builds.

## Left to do

1. Make the crate compile (voice_first_composer).
2. `inline-edit-box`: no element, page or tests.
3. `voice-first-composer`: no gallery page, no `Page::new` line, no tests.
4. Run every composer test file plain and `GUI_COLD_CHECK=1`; gallery plain and cold; clippy `-D warnings` (about 130
   errors were in composer files); rustfmt on B03 files only.
5. Check the helpers' elements against the guide's "Lessons from reviews".
6. Compare gallery shots with previews (only prompt-input was compared).
7. Remove the temporary `#![allow(dead_code)]` in `src/composer/glyphs.rs` if possible.

## Issues filed (POST-RELEASE)

No OS file drag/picker/clipboard image in gui; no dashed border; no touch vs mouse; no fixed positioning. The helpers may
have filed more (docs/issues.tsv, task CHATCN-B03).

## Process slips (do not repeat)

Three parallel helpers; two shell edits. Edit only with Edit/Write.

## Files

`crates/chatcn/src/composer/`, `src/gallery/composer/`, `tests/composer.rs`, `tests/composer/{pickers,rich,composites}.rs`.
