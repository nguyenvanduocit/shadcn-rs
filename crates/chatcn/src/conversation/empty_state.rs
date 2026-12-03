//! Empty state: the first screen of a chat. A greeting, one line, the composer, and up to four suggestions; no
//! illustration. Centred, chips under the composer; or top aligned for an agent with a clear set of jobs, the
//! suggestions as rows.
//!
//! The greeting is a heading; the suggestions are buttons in a labelled group, and picking one hands its prompt to
//! `on_suggestion` (fill the composer with it rather than send, so it can be adjusted). The greeting fades up 4 px
//! over 300 ms and the suggestions stagger in 40 ms apart, once; under reduced motion both only fade.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Element, Role, div, text_bound};

use crate::conversation::parts::{call, rise};
use crate::conversation::suggestions::{Suggestion, SuggestionsVariant, suggestions};
use crate::theme::use_chatcn;

/// Where the empty state sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EmptyStateAlign {
    /// In the middle of the space, chips under the composer.
    #[default]
    Center,
    /// At the top, suggestions as rows.
    Top,
}

/// The most suggestions shown.
pub const EMPTY_STATE_SUGGESTIONS: usize = 4;

/// What an empty state shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct EmptyStateProps {
    /// The greeting (a value or a closure).
    pub title: Value<String>,
    /// One line under it (a value or a closure).
    pub description: Value<String>,
    /// Up to four suggestions; more are ignored (a value or a closure).
    pub suggestions: Value<Vec<Suggestion>>,
    /// Centred or top aligned.
    pub align: EmptyStateAlign,
    /// Hears the picked suggestion's prompt.
    pub on_suggestion: Option<Callback<String>>,
}

impl Default for EmptyStateProps {
    fn default() -> Self {
        Self {
            title: Value::Fixed(String::new()),
            description: Value::Fixed(String::new()),
            suggestions: Value::Fixed(Vec::new()),
            align: EmptyStateAlign::Center,
            on_suggestion: None,
        }
    }
}

impl EmptyStateProps {
    setters!(align: EmptyStateAlign);

    /// Set [`title`](Self::title): a value or a closure.
    #[must_use]
    pub fn title<M>(mut self, title: impl IntoValue<String, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// Set [`description`](Self::description): a value or a closure.
    #[must_use]
    pub fn description<M>(mut self, description: impl IntoValue<String, M>) -> Self {
        self.description = description.into_value();
        self
    }

    /// Set [`suggestions`](Self::suggestions): a value or a closure.
    #[must_use]
    pub fn suggestions<M>(mut self, suggestions: impl IntoValue<Vec<Suggestion>, M>) -> Self {
        self.suggestions = suggestions.into_value();
        self
    }

    /// Set [`on_suggestion`](Self::on_suggestion).
    #[must_use]
    pub fn on_suggestion(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_suggestion = Some(Callback::new(f));
        self
    }
}

/// An empty state with `composer` between the greeting and the suggestions (`Element::Empty` for none).
#[must_use]
pub fn empty_state(props: EmptyStateProps, composer: impl IntoElement) -> ComponentElement {
    let composer: Element = composer.into_element();
    once::component(move || {
        let c = use_chatcn();
        let EmptyStateProps {
            title,
            description,
            suggestions: items,
            align,
            on_suggestion,
        } = props;
        let center = align == EmptyStateAlign::Center;
        let shown = move || {
            let mut all = crate::read(&items);
            all.truncate(EMPTY_STATE_SUGGESTIONS);
            all
        };
        let picks = suggestions(shown)
            .variant(if center {
                SuggestionsVariant::Chips
            } else {
                SuggestionsVariant::Rows
            })
            .on_select(move |p| call(on_suggestion.as_ref(), p));
        div()
            .named("empty-state")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .flex_grow(1.0)
            .width(pct(100.0))
            .max_width(720.0)
            .margin_x(Length::Auto)
            .padding_x(24.0)
            .align_items(if center { Align::Center } else { Align::Start })
            .justify_content(if center { Justify::Center } else { Justify::Start })
            .padding_top(if center { 0.0 } else { 40.0 })
            .padding_bottom(48.0)
            .child(
                div()
                    .named("empty-state-greeting")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(if center { Align::Center } else { Align::Start })
                    .gap(8.0)
                    .animation(rise(4.0, 0.3))
                    .child(
                        text_bound(move || crate::read(&title))
                            .named("empty-state-title")
                            .role(Role::Heading)
                            .aria_level(2_usize)
                            .text_size(32.0)
                            .line_height(LineHeight::Px(40.0))
                            .font_weight(500)
                            .text_align(if center { TextAlign::Center } else { TextAlign::Start })
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(move || crate::read(&description))
                            .named("empty-state-description")
                            .text_size(15.0)
                            .max_width(440.0)
                            .text_align(if center { TextAlign::Center } else { TextAlign::Start })
                            .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(
                div()
                    .named("empty-state-composer")
                    .width(pct(100.0))
                    .margin_top(32.0)
                    .child(composer),
            )
            .child(
                div()
                    .width(pct(100.0))
                    .margin_top(if center { 16.0 } else { 32.0 })
                    .display(Display::Flex)
                    .justify_content(if center { Justify::Center } else { Justify::Start })
                    .child(picks),
            )
    })
}
