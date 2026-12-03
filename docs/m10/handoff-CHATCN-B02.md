# Handoff: CHATCN-B02 (Conversation 2), round 1

The context ran low. This is the state for the next engineer. Claimed paths: `crates/chatcn/src/conversation`,
`crates/chatcn/src/gallery/conversation`, `crates/chatcn/tests/conversation.rs`. Nothing is committed.

## Done: element, gallery page and tests (all in `tests/conversation.rs`, `mod conversation_2`)

| Element | Source | Tests |
|---|---|---|
| conversation-divider | conversation/conversation_divider.rs | conversation_divider_* (4) |
| message-skeleton | conversation/message_skeleton.rs | message_skeleton_* (2) |
| follow-ups | conversation/follow_ups.rs | follow_ups_* (3) |
| quote-reply | conversation/quote_reply.rs | quote_reply_* (4) |
| read-aloud (+ MessageAudio handle) | conversation/read_aloud.rs, message_audio.rs | read_aloud_* (5), message_audio_* (1) |
| export-menu (+ export helpers) | conversation/export_menu.rs, export.rs | export_* (5) |
| thread-summary | conversation/thread_summary.rs | thread_summary_* (4) |
| receipt-chat | conversation/receipt_chat.rs | receipt_lines_*, receipt_chat_* (4) |
| translate-toggle (Pro) | conversation/translate_toggle.rs | translate_toggle_* (3) |
| message-reactions (Pro) | conversation/message_reactions.rs | reaction_people_*, message_reactions_* (4) |

Every one has a gallery page registered in `gallery/conversation/mod.rs` `PAGES`.

Fixes made this round, outside a single element:
- receipt-chat foot: the show builds read the `meta` Computed at setup, which went stale (the gallery test panicked,
  issue filed by B03). The value rows are now bound (`two_bound`), and the barcode is a `dynamic_view` on the id.
  Regression test: `receipt_chat_foot_follows_a_message_that_changes_after_it_printed`.
- follow-ups: the Enter hint was a `show` on `Interaction::focus_visible()`, which failed the structural referee
  cold. It is now always mounted and fades with opacity. The engine side is filed as an issue (owner GATE).
- tests/conversation.rs is clippy-clean. The whole file, including Conversation 1's tests, had redundant clones,
  `RefCell` (now a `Log<Vec<T>>` helper over `Cell`), `let _ = once_cell.set(..)` and `% 2`.

## Not started: Pro elements left

low-confidence, structured-answer, artifact-card-inline, pinned-message, voice-message, read-along, answer-tabs,
paste-chip, compare-responses. For each, read `references/chatcn-docs/components/<name>.md` and the previews in
`references/chatcn-docs/previews/<name>-*.png`.
- voice-message and read-along go on `MessageAudio` (message_audio.rs): play, pause, seek, rate, position and
  ends. Use `format_clock` for times.
- follow-ups can be reused inside structured-answer.
- `group_digits` (conversation_divider.rs) formats counts.
- Two stacked versions in one box (answer, translation): `gui::stack(|lay| lay.child(Place{Start,Start}, ..))`, as
  in translate_toggle.rs.
- Roving grids: the picker in message_reactions.rs (`FocusHandle` per cell plus a `tab_stop` signal).
- Lessons: never put a `show` on interaction state; never read a Computed upstream of an `each` or show inside its
  build (bind it instead).

## Issues filed (CHATCN-B02)

- No static text selection (quote-reply).
- No position: sticky (divider).
- No audio or speech (MessageAudio is a typed handle).
- No file save or print (export-menu).
- No per-node `lang` and no blur filter (translate-toggle).
- `show` on `focus_visible` trips the structural referee (owner GATE).

## Checks at handoff

Run on my files: rustfmt --check clean; `cargo check --locked -p chatcn --all-targets` passes; clippy
`-D warnings` shows nothing in my files. `--test conversation` passes 93/93, plain and with `GUI_COLD_CHECK=1`.
`--test gallery` passes, plain and cold.
