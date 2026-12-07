//! Writing: the elements of chatcn's Writing category, laid out as [`crate::composer`] is: rewriting a passage
//! (summary length, tone controls), reviewing an assistant's edits (suggest changes), translating side by side,
//! notes and summaries of a meeting, a document beside its chat, and a deck drafted from an outline. Callers write
//! `chatcn::writing::summary_length(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// The four setters of a value an element keeps or its caller keeps (`gui::Bind`), on an element builder whose
// field `$field` holds the `Bind`.
macro_rules! bind_setters {
    ($field:ident: $ty:ty, $model:ident, $value:ident, $default:ident, $change:ident) => {
        #[doc = concat!("The ", stringify!($field), " is the caller's, both ways.")]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }

        #[doc = concat!("The ", stringify!($field), " is the caller's, shown as given; a change is only told.")]
        pub fn $value<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }

        #[doc = concat!("The ", stringify!($field), " starts at `value`, kept by the element.")]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }

        #[doc = concat!("Hears every change of the ", stringify!($field), ".")]
        pub fn $change(mut self, f: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(gui::Callback::new(f));
            self
        }
    };
}

mod parts;
pub use parts::word_count;

mod summary_length;
pub use summary_length::{SummaryLength, SummaryLengthProps, SummaryLevel, summary_length};

mod tone_controls;
pub use tone_controls::{ToneControls, ToneControlsProps, ToneRewrite, ToneValue, tone_controls};

mod side_by_side_translate;
pub use side_by_side_translate::{
    SideBySideTranslate, SideBySideTranslateProps, TranslateLanguage, TranslatePair, TranslateStatus,
    side_by_side_translate,
};

mod suggest_changes;
pub use suggest_changes::{
    ChangeKind, Decision, Segment, SuggestBlock, SuggestBlockKind, SuggestChanges, SuggestChangesProps,
    SuggestDecisions, SuggestStatus, SuggestedChange, resolve_suggested_text, suggest_changes,
};

mod enhanced_notes;
pub use enhanced_notes::{
    EnhancedNotes, EnhancedNotesProps, NoteAuthor, NoteLine, NoteSection, NotesStatus, enhanced_notes,
};

mod doc_chat_split;
pub use doc_chat_split::{
    DocBlock, DocBlockKind, DocChatSplit, DocChatSplitProps, DocChatStatus, DocMessage, DocQuote, DocRole, DocSend,
    doc_chat_split,
};

mod deck_generator;
pub use deck_generator::{
    DeckExportFile, DeckExportFormat, DeckExportJob, DeckGenerator, DeckGeneratorProps, DeckLayout, DeckOutlineItem,
    DeckSlide, DeckStat, DeckStatus, DeckTheme, SLIDE_WIDTH, deck_generator, deck_slide_view,
};

mod meeting_summary;
pub use meeting_summary::{
    MeetingAction, MeetingDecision, MeetingQuestion, MeetingStatus, MeetingSummary, MeetingSummaryProps,
    meeting_summary,
};
