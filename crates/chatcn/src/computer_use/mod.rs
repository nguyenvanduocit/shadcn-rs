//! Computer use: the elements of chatcn's Computer use category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::computer_use::agent_cursor(...)`.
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

mod glyphs;
pub(crate) mod parts;
pub use parts::{ActionKind, Screen, clock_text, host_of, split_url};
mod agent_cursor;
pub use agent_cursor::{
    AgentCursor, AgentCursorProps, CursorAction, CursorState, REDUCED_MS, RING_MS, agent_cursor, glide_ms,
};
mod agent_browser_frame;
pub use agent_browser_frame::{
    AgentBrowserFrame, AgentBrowserFrameProps, BrowserMode, BrowserTab, NavButton, PageLoad, TYPE_MS, TYPE_WITHIN_MS,
    agent_browser_frame, type_step_ms,
};
mod action_filmstrip;
pub use action_filmstrip::{
    ActionFilmstrip, ActionFilmstripProps, FilmstripLayout, FilmstripStep, NEWEST, PAGE_STEPS, StepStatus,
    action_filmstrip,
};
mod dom_action_log;
pub use dom_action_log::{
    DomAction, DomActionLog, DomActionLogProps, DomRole, DomStatus, DomTarget, dom_action_log, steps_text,
};
mod form_fill_review;
pub use form_fill_review::{
    Confidence, FieldSource, FieldStatus, FilledField, FormFillReview, FormFillReviewProps, ReviewStatus, SourceKind,
    fields_to_check, form_fill_review,
};
mod parallel_tabs;
pub use parallel_tabs::{ParallelTab, ParallelTabs, ParallelTabsProps, TabStatus, parallel_tabs, tab_columns};
mod sensitive_action_gate;
pub use sensitive_action_gate::{
    ConfirmMode, GateKind, GateStatus, HOLD_MS, KEY_ALIVE_MS, KEY_REPEAT_MS, RELEASE_MS, SensitiveActionGate,
    SensitiveActionGateProps, SiteCheck, WARN_SECONDS, check_site, gate_mode, sensitive_action_gate,
};
mod sign_in_handoff;
pub use sign_in_handoff::{HandoffState, Leg, RELAY_MS, SignInHandoff, SignInHandoffProps, relay, sign_in_handoff};
mod set_of_marks;
pub use set_of_marks::{
    CHOSEN_MS, Mark, MarksList, MarksStatus, STAGGER_MS, SetOfMarks, SetOfMarksProps, set_of_marks,
};
