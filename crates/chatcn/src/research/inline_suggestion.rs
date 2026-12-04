//! Inline suggestion: a ghost completion after the caret in a plain text area. Tab accepts it, Escape dismisses it.
//!
//! The ghost is drawn in a mirror behind a transparent field with the same metrics, which also makes the field grow
//! with its text. Typing the next characters of the suggestion keeps the rest visible until a new suggestion comes, so
//! a debounced request never flickers. The ghost hides while an input method composes and whenever the caret is not at
//! the end. It is hidden from readers; a polite live region reads the suggestion and how to accept it. Tab without a
//! suggestion moves focus as usual. No motion: the ghost follows typing.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Model, NamedKey, Signal, TextField, div, span, text_input, text_spans};

use crate::research::parts::{Latest, announcer};
use crate::theme::use_chatcn;

/// What an inline suggestion shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InlineSuggestionProps {
    /// The completion for the text as it is now; shown after the caret when the caret is at the end.
    pub suggestion: Option<String>,
    /// The Tab hint after the ghost. On by default.
    pub hint: bool,
    /// The field's accessible name.
    pub label: Option<String>,
    /// The empty field's words.
    pub placeholder: String,
    /// The tallest the field grows before its box scrolls.
    pub max_height: Option<f32>,
    /// After Tab: the words accepted.
    pub on_accept: Option<Callback<String>>,
    /// After Escape.
    pub on_dismiss: Option<Callback<()>>,
}

impl Default for InlineSuggestionProps {
    fn default() -> Self {
        Self {
            suggestion: None,
            hint: true,
            label: None,
            placeholder: String::new(),
            max_height: None,
            on_accept: None,
            on_dismiss: None,
        }
    }
}

impl InlineSuggestionProps {
    setters!(
        suggestion: Option<String>,
        hint: bool,
        label: Option<String>,
        placeholder: String,
        max_height: Option<f32>,
    );

    /// Set [`on_accept`](Self::on_accept): `f(accepted)`.
    #[must_use]
    pub fn on_accept(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_accept = Some(Callback::new(f));
        self
    }

    /// Set [`on_dismiss`](Self::on_dismiss).
    #[must_use]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |()| f()));
        self
    }
}

/// The ghost for `value`: the rest of `base + suggestion` once `value` has typed its start, `None` otherwise.
#[must_use]
pub fn ghost_after(base: &str, suggestion: &str, value: &str) -> Option<String> {
    if suggestion.is_empty() || value.len() < base.len() || !value.starts_with(base) {
        return None;
    }
    let typed = value.get(base.len()..)?;
    let rest = suggestion.strip_prefix(typed)?;
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// An inline suggestion being built: the text is the caller's (`value`) or its own (`default_value`).
#[must_use]
pub struct InlineSuggestion {
    props: Value<InlineSuggestionProps>,
    value: Bind<String>,
}

/// A text area with ghost completions, showing `props` (a value or a closure).
pub fn inline_suggestion<M>(props: impl IntoValue<InlineSuggestionProps, M>) -> InlineSuggestion {
    InlineSuggestion {
        props: props.into_value(),
        value: Bind::default(),
    }
}

impl InlineSuggestion {
    /// The text is the caller's, both ways.
    pub fn value(mut self, value: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }

    /// The text to start with, kept by the field.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }

    /// Hears every change of the text.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

/// The field's metrics, shared by the field and its mirror.
const SIZE: f32 = 14.0;
const LINE: f32 = 22.0;
const PAD_X: f32 = 12.0;
const PAD_Y: f32 = 9.0;

impl IntoElement for InlineSuggestion {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let text = once::use_model(value);
            let field = TextField::new(text.get_untracked().unwrap_or_default());
            gui::watch(move || field.text(), move |t, _| text.set(t.clone()));
            gui::watch(
                move || text.get(),
                move |t, _| {
                    if let Some(t) = t
                        && field.edit.with_untracked(|e| e.text() != *t)
                    {
                        field.set_text(t.clone());
                    }
                },
            );
            let suggestion = Computed::new(move || data.with(|p| p.suggestion.clone()));
            // The text the suggestion completes: what the field held when it came.
            let base = Signal::new(field.edit.with_untracked(|e| e.text().to_owned()));
            let dismissed = Signal::new(false);
            gui::watch(
                move || suggestion.get(),
                move |_, _| {
                    base.set(field.edit.with_untracked(|e| e.text().to_owned()));
                    dismissed.set(false);
                },
            );
            gui::watch(move || field.text(), move |_, _| dismissed.set(false));
            let ghost = Computed::new(move || {
                if dismissed.get() {
                    return None;
                }
                let s = suggestion.get()?;
                field.edit.with(|e| {
                    let at_end = e.selection() == (e.text().len(), e.text().len());
                    if e.preedit().is_some() || !at_end {
                        return None;
                    }
                    base.with(|b| ghost_after(b, &s, e.text()))
                })
            });
            let keys = move |ev: &gui::KeyEvent| {
                if ev.is(NamedKey::Tab) && !ev.modifiers.shift {
                    let Some(rest) = ghost.get_untracked() else {
                        return false;
                    };
                    field.edit.update(|e| {
                        let end = e.text().len();
                        e.place(end, false);
                        e.insert(&rest);
                    });
                    if let Some(f) = latest.now(|p| p.on_accept.clone()) {
                        let _ = f.call(rest);
                    }
                    return true;
                }
                if ev.is(NamedKey::Escape) && ghost.get_untracked().is_some() {
                    dismissed.set(true);
                    if let Some(f) = latest.now(|p| p.on_dismiss.clone()) {
                        let _ = f.call(());
                    }
                    return true;
                }
                false
            };
            let mirror = text_spans(move || {
                let t = c.get();
                let hint = data.with(|p| p.hint);
                let mut out = vec![span(field.text()).text_color(t.fg.opacity(0.0))];
                if let Some(g) = ghost.get() {
                    out.push(span(g).text_color(t.fg_subtle));
                    if hint {
                        out.push(span(" "));
                        out.push(
                            span("Tab")
                                .text_size(11.0)
                                .text_color(t.fg_muted)
                                .background(t.fill)
                                .radius(t.radius.xs),
                        );
                    }
                }
                // A last empty line still takes its height.
                out.push(span("\u{200b}"));
                out
            })
            .named("inline-suggestion-mirror")
            .aria_hidden(true)
            .padding_x(PAD_X)
            .padding_y(PAD_Y)
            .text_size(SIZE)
            .line_height(LineHeight::Px(LINE));
            let area = text_input(&field)
                .multiline()
                .named("inline-suggestion-field")
                .aria_label(move || data.with(|p| p.label.clone()))
                .placeholder(move || data.with(|p| p.placeholder.clone()))
                .placeholder_color(move || Some(c.get().fg_subtle))
                .selection_color(move || Some(c.get().accent.opacity(0.35)))
                .position(Position::Absolute)
                .inset(0.0)
                .padding_x(PAD_X)
                .padding_y(PAD_Y)
                .text_size(SIZE)
                .line_height(LineHeight::Px(LINE))
                .text_color(move || c.get().fg)
                .on_key_down(keys);
            div()
                .named("inline-suggestion")
                .position(Position::Relative)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .max_height(move || data.with(|p| p.max_height.map_or(Length::Auto, Length::Px)))
                .overflow(move || {
                    if data.with(|p| p.max_height.is_some()) {
                        Overflow::Scroll
                    } else {
                        Overflow::Visible
                    }
                })
                .min_height(LINE + 2.0 * PAD_Y)
                .child(div().position(Position::Relative).child(mirror).child(area))
                .child(announcer("inline-suggestion-announce", move || {
                    ghost.get().map(|g| format!("Suggestion: {g}. Press Tab to accept."))
                }))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ghost_is_the_rest_of_the_suggestion_after_what_was_typed() {
        assert_eq!(
            ghost_after("Dear ", "team, thanks", "Dear "),
            Some("team, thanks".to_owned())
        );
        assert_eq!(
            ghost_after("Dear ", "team, thanks", "Dear te"),
            Some("am, thanks".to_owned())
        );
        assert_eq!(ghost_after("Dear ", "team", "Dear team"), None, "all typed");
        assert_eq!(ghost_after("Dear ", "team", "Dear x"), None, "typed something else");
        assert_eq!(ghost_after("Dear ", "team", "Dea"), None, "deleted into the base");
    }
}
