Status: CODED

# CHATCN-B30 · Apps SDK 1

B30 contributes 18 widget modules, 18 gallery pages, a new gallery category index, and the Apps SDK scenario file. The built-in gallery examples use independent sample data and include alternate states. Cargo, test binaries, and visual verdict were not run. The files are unwired.

## Wiring

Append to `crates/chatcn/src/apps_sdk/mod.rs`:

```rust
mod slides_widget;
pub use slides_widget::{slides_widget, SlidesWidgetProps, SlidesWidgetBar, SlidesWidgetTheme, SlidesWidgetSlide};
mod media_widget;
pub use media_widget::{media_widget, MediaWidgetProps, MediaWidgetChapter, MediaWidgetTransport, MediaWidgetKind};
mod translation_card;
pub use translation_card::{translation_card, TranslationCardProps, TranslationCardSide, TranslationCardPair};
mod location_picker;
pub use location_picker::{location_picker, LocationPickerProps, LocationPickerPoint, LocationPickerSpot, LocationPickerPosition, LocationPickerDescription, LocationPickerBase, LocationPickerFeature, LocationPickerFeatureKind};
mod sheet_widget;
pub use sheet_widget::{sheet_widget, SheetWidgetProps, SheetWidgetRow, SheetWidgetColumn, SheetWidgetChange, SheetWidgetCellKind, SheetWidgetCompute};
mod checklist_widget;
pub use checklist_widget::{checklist_widget, ChecklistWidgetProps, ChecklistWidgetItem};
mod rating_widget;
pub use rating_widget::{rating_widget, RatingWidgetProps, RatingWidgetAnswer, RatingWidgetKind};
mod file_picker_widget;
pub use file_picker_widget::{file_picker_widget, FilePickerWidgetProps, FilePickerWidgetEntry, FilePickerWidgetKind};
mod definition_card;
pub use definition_card::{definition_card, DefinitionCardProps, DefinitionCardEntry, DefinitionCardSense, DefinitionCardUsage};
mod currency_widget;
pub use currency_widget::{currency_widget, CurrencyWidgetProps};
mod business_profile;
pub use business_profile::{business_profile, BusinessProfileProps, BusinessProfileAction, BusinessProfileDetail, BusinessProfileHours, BusinessProfileLocalTime, BusinessProfileKind};
mod message_draft;
pub use message_draft::{message_draft, MessageDraftProps, MessageDraftRecipient, MessageDraftChannel, MessageDraftStatus};
mod doc_card;
pub use doc_card::{doc_card, DocCardProps, DocCardSection, DocCardQuote, DocCardKind, DocCardAccess, DocCardStatus};
mod news_stack;
pub use news_stack::{news_stack, NewsStackProps, NewsStackItem, NewsStackStatus};
mod widget_skeletons;
pub use widget_skeletons::{widget_skeletons, WidgetSkeletonsProps, WidgetSkeletonKind, WidgetLoadingPhase, WidgetLoadingProps, on_phase_change, widget_loading};
mod availability_picker;
pub use availability_picker::{availability_picker, AvailabilityPickerProps, AvailabilityPickerBooking, AvailabilityPickerStatus};
mod rsvp_card;
pub use rsvp_card::{rsvp_card, RsvpCardProps, RsvpCardGuests, RsvpCardEvent, RsvpCardSlot, RsvpCardReply, RsvpCardStatus};
mod poll_widget;
pub use poll_widget::{poll_widget, PollWidgetProps, PollWidgetOption, PollWidgetStatus};
```

The new `crates/chatcn/src/gallery/apps_sdk/mod.rs` already contains the page modules and `PAGES` entries. Add to `crates/chatcn/src/gallery/mod.rs`:

```rust
pub mod apps_sdk;
```

Add this entry to that file's `PAGES` array:

```rust
Category {
    title: "Apps SDK",
    pages: apps_sdk::PAGES,
},
```

Add to `crates/chatcn/tests/it/main.rs`:

```rust
mod apps_sdk;
```

## Element files and verifier checks

The source and gallery files use the same filename in their respective `apps_sdk` directories. The re-exports above list their public API. Scenario tests live in `crates/chatcn/tests/it/apps_sdk.rs`.

- `slides_widget.rs` — `slides_widget_shows_sample_data`. The projector uses a shadcn modal. The host owns export. Check focus return, filmstrip roving focus, and slide-type rendering.
- `media_widget.rs` — `media_widget_handles_primary_action`, `media_widget_pauses_the_playhead`. Transport uses a deterministic playhead and an optional host transport callback. Host playback, PiP, and native media events need a media adapter.
- `translation_card.rs` — `translation_card_shows_sample_data`, `translation_card_follows_tone_while_mounted`. Speech is delegated through on_listen. Verify phrase navigation, localized labels, and per-language accessibility.
- `location_picker.rs` — `location_picker_handles_primary_action`, `location_picker_reopens_a_confirmed_point`. Takes vector feature data and named stops. Verify geometry and pointing against the actual viewport, including drag, snap, and keyboard movement.
- `sheet_widget.rs` — `sheet_widget_handles_primary_action`, `sheet_widget_rejects_invalid_numbers_and_commits_formulas`. Check formula parsing, editor focus restoration, and computed cells under cold replay.
- `checklist_widget.rs` — `checklist_widget_handles_primary_action`. Check handle drag, controlled list updates and Space/Alt+Arrow paths.
- `rating_widget.rs` — `rating_widget_handles_primary_action`. Verify arrow navigation, submitted state and updating available tags.
- `file_picker_widget.rs` — `file_picker_widget_handles_primary_action`, `file_picker_widget_does_not_attach_excluded_types`. Check folder navigation, recursive search, accept/cap behavior, and selected files retained across folders.
- `definition_card.rs` — `definition_card_shows_sample_data`, `definition_card_follows_a_changed_lookup`. Speech is delegated through on_listen. Check the language/tab semantics and number of senses in the selected entry.
- `currency_widget.rs` — `currency_widget_shows_sample_data`, `currency_widget_reverses_the_rate`. Uses the existing minor-unit table. Verify parsing/formatting and reverse conversion while editing.
- `business_profile.rs` — `business_profile_handles_primary_action`. Uses typed image sources and known ScheduleZone rules with a host override for local date and time.
- `message_draft.rs` — `message_draft_handles_primary_action`, `message_draft_undo_cancels_delivery`, `message_draft_shows_the_sending_state_until_reply`. Delivery starts at the clock deadline and can answer synchronously or through ActionReply. Verify IME and focus behavior, plus timer cancellation when the owner changes status.
- `doc_card.rs` — `doc_card_shows_sample_data`, `doc_card_reports_access_request_failure`. Document and permission metadata remain typed. Access and copy accept synchronous results or deferred replies.
- `news_stack.rs` — `news_stack_handles_primary_action`, `news_stack_closes_the_disclosed_article`. Relative dates use the GUI wall clock. Verify disclosure keyboard handling and retained selection on feed updates.
- `widget_skeletons.rs` — `widget_skeletons_shows_sample_data`, `widget_loading_waits_and_holds_the_placeholder`. Check wait, minimum display, handoff, and dismissal before the delay.
- `availability_picker.rs` — `availability_picker_handles_primary_action`, `availability_picker_latches_book_until_owner_replies`. Slot times are UNIX seconds and zones use ScheduleZone. Verify day rollover, empty days, and booking guard behavior.
- `rsvp_card.rs` — `rsvp_card_shows_sample_data`, `rsvp_card_reports_a_reply`. Event times are UNIX seconds. Check daylight transitions, conflict boundaries, and proposal state.
- `poll_widget.rs` — `poll_widget_handles_primary_action`, `poll_widget_rejected_vote_can_be_retried`. Voting and closing accept synchronous results or deferred replies. Check rollback, press guards and integer percentages.

There are 33 focused scenarios. The coder checked file inventory and rustfmt parsing only. Build, plain scenarios, cold scenarios, and rendered comparison belong to the verifier.

## Engine and host gaps

- `media_widget` needs host playback for decoded audio/video and native picture-in-picture. It accepts a typed poster and emits position, play state and rate to the host.
- `translation_card` and `definition_card` take speech callbacks. GUI has no speech synthesis or speech-boundary service.
- Calendar elements use `ScheduleZone` rule data. Arbitrary IANA names and locale-aware formatting require host services or shared tables.
- Export, copy/access, vote and delivery accept ActionReply for deferred answers. Verify late-answer behavior and every state’s keyboard and accessibility behavior after wiring.

Current follow-up areas are phone-specific presentation, full locale coverage, native media events, map glide and pinch, and exact per-state motion and focus behavior. The Rust gallery uses its own layout, sample content, and host adapters.
