//! Translate toggle: a message in two languages that never jumps. Both versions sit over one another in one box, so
//! the block is as tall as the longer one and switching moves nothing below it; the swap crossfades in 200 ms. The
//! line under the text says "Translated from Portuguese · Show original", or the language with "Translate to
//! English"; the button holds both of its labels in one box, so its width never changes.
//!
//! With no translation yet, the first press asks `on_translate` and says "Translating to English" while the original
//! stays readable; the translation shows when it arrives. The toggle is pressed while the translation shows; the
//! hidden version is out of the reader's tree. A status change is a polite announcement, a failure an alert.

use gui::component::{once, show};
use gui::layout::engine::typed::{Align as Place2, Place};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Div, Element, Icon, Model, NamedKey, Role, Signal, Toggled, div, icon, text_bound};
use shadcn::ShimmerExt;

use crate::conversation::parts::{announcer, call};
use crate::conversation::system_notice::notice_action;
use crate::motion;
use crate::theme::use_chatcn;

/// A language: its BCP 47 code and its name.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TranslateLanguage {
    /// The BCP 47 code, as `pt`.
    pub code: String,
    /// The name, as `Portuguese`.
    pub name: String,
}

impl TranslateLanguage {
    /// The language `code` named `name`.
    pub fn new(code: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            name: name.into(),
        }
    }
}

/// Which version shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TranslateView {
    /// The words as written.
    Original,
    /// The translation.
    #[default]
    Translation,
}

/// Where the translation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TranslateStatus {
    /// Not asked for.
    #[default]
    Idle,
    /// Asked for, not here yet.
    Translating,
    /// Here.
    Done,
    /// Could not be made.
    Error,
}

/// Every string the toggle says; `{from}` and `{to}` stand for the language names.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranslateToggleLabels {
    /// "Translated from {from}".
    pub translated_from: String,
    /// "Show original".
    pub show_original: String,
    /// "Show translation".
    pub show_translation: String,
    /// "Translate to {to}".
    pub translate_to: String,
    /// "Translating to {to}".
    pub translating: String,
    /// "Could not translate this message."
    pub error: String,
    /// "Try again".
    pub retry: String,
}

impl Default for TranslateToggleLabels {
    fn default() -> Self {
        Self {
            translated_from: "Translated from {from}".to_owned(),
            show_original: "Show original".to_owned(),
            show_translation: "Show translation".to_owned(),
            translate_to: "Translate to {to}".to_owned(),
            translating: "Translating to {to}".to_owned(),
            error: "Could not translate this message.".to_owned(),
            retry: "Try again".to_owned(),
        }
    }
}

impl TranslateToggleLabels {
    setters!(
        translated_from: String,
        show_original: String,
        show_translation: String,
        translate_to: String,
        translating: String,
        error: String,
        retry: String,
    );
}

/// `words` with the language names put in.
fn say(words: &str, from: &TranslateLanguage, to: &TranslateLanguage) -> String {
    words.replace("{from}", &from.name).replace("{to}", &to.name)
}

/// A message in two languages.
#[must_use = "a translate toggle does nothing until it is placed"]
pub struct TranslateToggle {
    original: Value<String>,
    translation: Value<Option<String>>,
    from: TranslateLanguage,
    to: TranslateLanguage,
    view: Bind<TranslateView>,
    status: Option<Value<TranslateStatus>>,
    on_translate: Option<Callback<()>>,
    disabled: Value<bool>,
    labels: TranslateToggleLabels,
}

/// `original`, written in `from`, which reads in `to` once translated.
pub fn translate_toggle<M>(
    original: impl IntoValue<String, M>,
    from: TranslateLanguage,
    to: TranslateLanguage,
) -> TranslateToggle {
    TranslateToggle {
        original: original.into_value(),
        translation: Value::Fixed(None),
        from,
        to,
        view: Bind::default_value(TranslateView::Translation),
        status: None,
        on_translate: None,
        disabled: Value::Fixed(false),
        labels: TranslateToggleLabels::default(),
    }
}

impl TranslateToggle {
    /// The translation, `None` until there is one.
    pub fn translation<M>(mut self, translation: impl IntoValue<Option<String>, M>) -> Self {
        self.translation = translation.into_value();
        self
    }

    /// The version showing is the caller's, both ways.
    pub fn view(mut self, view: impl Into<Model<TranslateView>>) -> Self {
        self.view = self.view.with_model(view);
        self
    }

    /// The version showing first, kept by the reader.
    pub fn default_view(mut self, view: TranslateView) -> Self {
        self.view = self.view.with_default(view);
        self
    }

    /// Hears every switch.
    pub fn on_view_change(mut self, f: impl Into<Callback<TranslateView>>) -> Self {
        self.view = self.view.on_change(f);
        self
    }

    /// The status, when the caller knows it; otherwise it is inferred (an error is only ever the caller's).
    pub fn status<M>(mut self, status: impl IntoValue<TranslateStatus, M>) -> Self {
        self.status = Some(status.into_value());
        self
    }

    /// Asked for a translation when there is none yet, and on "Try again".
    pub fn on_translate(mut self, f: impl Fn() + 'static) -> Self {
        self.on_translate = Some(Callback::new(move |()| f()));
        self
    }

    /// Whether the switch is off.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: TranslateToggleLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A version of the text: shown or faded out of the reader's tree.
fn version(
    name: &'static str,
    words: impl Fn() -> String + 'static,
    shown: impl Fn() -> bool + Clone + 'static,
) -> Div {
    let (s1, s2) = (shown.clone(), shown);
    div()
        .named(name)
        .width(pct(100.0))
        .min_width(0.0)
        .opacity(move || if s1() { 1.0 } else { 0.0 })
        .aria_hidden(move || !s2())
        .transition(Properties::OPACITY)
        .duration_ms(200.0)
        .child(text_bound(words))
}

impl IntoElement for TranslateToggle {
    fn into_element(self) -> Element {
        let Self {
            original,
            translation,
            from,
            to,
            view,
            status,
            on_translate,
            disabled,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let view = once::use_model(view.clone());
            // Asked for and not here yet: the inferred Translating.
            let asked = Signal::new(false);
            let (t1, t2) = (translation.clone(), translation.clone());
            let has = gui::Computed::new(move || crate::read(&t1).is_some());
            let state = gui::Computed::new(move || match &status {
                Some(s) => crate::read(s),
                None if has.get() => TranslateStatus::Done,
                None if asked.get() => TranslateStatus::Translating,
                None => TranslateStatus::Idle,
            });
            // The translation shows only once there is one.
            let showing = gui::Computed::new(move || {
                has.get() && state.get() != TranslateStatus::Error && view.get() == Some(TranslateView::Translation)
            });
            // Whether an arrival may switch the view: set when the reader asks, dropped by any view change after it
            // (from the reader or the caller, even one that comes back to the same view), so a late translation
            // never overrides a newer choice.
            let follow = Signal::new(false);
            let _viewed = gui::watch(move || view.get(), move |_, _| follow.set(false));
            // An arrival after asking: show it, unless the view changed since.
            let _arrived = gui::watch(
                move || has.get(),
                move |now, _| {
                    if *now && gui::untrack(|| asked.get()) {
                        asked.set(false);
                        if gui::untrack(|| follow.get()) {
                            follow.set(false);
                            view.set(TranslateView::Translation);
                        }
                    }
                },
            );
            let off = Value::clone(&disabled);
            let is_off = move || crate::read(&off);
            let ask = on_translate.clone();
            let press = move || {
                if is_off() || state.get_untracked() == TranslateStatus::Translating {
                    return;
                }
                if has.get_untracked() {
                    let next = if showing.get_untracked() {
                        TranslateView::Original
                    } else {
                        TranslateView::Translation
                    };
                    view.set(next);
                } else {
                    gui::batch(|| {
                        asked.set(true);
                        follow.set(true);
                    });
                    call(ask.as_ref(), ());
                }
            };
            let words = gui::Computed::new(move || crate::read(&t2).unwrap_or_default());
            let body = gui::stack(|lay| {
                let top = Place {
                    x: Place2::Start,
                    y: Place2::Start,
                };
                let original = original.clone();
                // Each version is read in its own language's voice.
                lay.child(
                    top,
                    version(
                        "translate-toggle-original",
                        move || crate::read(&original),
                        move || !showing.get(),
                    )
                    .lang(from.code.clone()),
                );
                lay.child(
                    top,
                    version(
                        "translate-toggle-translation",
                        move || words.get(),
                        move || showing.get(),
                    )
                    .lang(to.code.clone()),
                );
            })
            .named("translate-toggle-text")
            .width(pct(100.0))
            .text_size(14.0)
            .line_height(LineHeight::Px(24.0))
            .text_color(move || c.get().fg);
            let (l1, l2, l3) = (labels.clone(), labels.clone(), labels.clone());
            let (f1, t_1) = (from.clone(), to.clone());
            let (f2, t_2) = (from.clone(), to.clone());
            let (f3, t_3) = (from.clone(), to.clone());
            // "Translated from French" while the translation shows, the language otherwise.
            let lead = move || {
                if showing.get() {
                    say(&l1.translated_from, &f1, &t_1)
                } else {
                    f1.name.clone()
                }
            };
            let other = move || {
                if has.get() {
                    l2.show_translation.clone()
                } else {
                    say(&l2.translate_to, &f2, &t_2)
                }
            };
            let original_label = labels.show_original.clone();
            // The button: both labels in one box, so its width never changes.
            let button = {
                let named = other.clone();
                let name = original_label.clone();
                let off = Value::clone(&disabled);
                let off2 = Value::clone(&disabled);
                let p = press;
                notice_action(c, "translate-toggle-button", String::new)
                    .underline(false)
                    .aria_label(move || Some(if showing.get() { name.clone() } else { named() }))
                    .aria_pressed(move || Some(if showing.get() { Toggled::True } else { Toggled::False }))
                    .disabled(move || crate::read(&off))
                    .opacity(move || if crate::read(&off2) { 0.5 } else { 1.0 })
                    .on_click({
                        let p = p.clone();
                        move |_| p()
                    })
                    .on_key_down(move |ev| {
                        let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                        if hit {
                            p();
                        }
                        hit
                    })
                    .child(gui::stack(|lay| {
                        let top = Place {
                            x: Place2::Start,
                            y: Place2::Start,
                        };
                        let shown = original_label.clone();
                        lay.child(
                            top,
                            div()
                                .named("translate-toggle-button-original")
                                .aria_hidden(true)
                                .opacity(move || if showing.get() { 1.0 } else { 0.0 })
                                .child(gui::text(shown)),
                        );
                        lay.child(
                            top,
                            div()
                                .named("translate-toggle-button-translation")
                                .aria_hidden(true)
                                .opacity(move || if showing.get() { 0.0 } else { 1.0 })
                                .child(text_bound(other)),
                        );
                    }))
            };
            let retry = {
                let ask = on_translate.clone();
                let r = labels.retry.clone();
                notice_action(c, "translate-toggle-retry", move || r.clone()).on_click(move |_| {
                    gui::batch(|| {
                        asked.set(true);
                        follow.set(true);
                    });
                    call(ask.as_ref(), ());
                })
            };
            let dot = || gui::text("·").aria_hidden(true);
            let line = div()
                .named("translate-toggle-line")
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .column_gap(6.0)
                .margin_top(6.0)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .icon_size(14.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::Globe).aria_hidden(true).flex_shrink(0.0))
                .child(show(
                    move || state.get() == TranslateStatus::Translating,
                    move || {
                        let l = l3.clone();
                        let (f, t) = (f3.clone(), t_3.clone());
                        div()
                            .named("translate-toggle-translating")
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted)
                            .child(gui::text(say(&l.translating, &f, &t)).shimmer(motion::shimmer()))
                    },
                ))
                .child(show(move || state.get() == TranslateStatus::Error, {
                    let e = labels.error.clone();
                    move || {
                        div()
                            .named("translate-toggle-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .column_gap(6.0)
                            .child(
                                icon(Icon::CircleAlert)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(gui::text(e.clone()))
                            .child(dot())
                            .child(retry.clone())
                    }
                }))
                .child(show(
                    move || matches!(state.get(), TranslateStatus::Idle | TranslateStatus::Done),
                    move || {
                        let lead = lead.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .column_gap(6.0)
                            .child(text_bound(lead).named("translate-toggle-lead"))
                            .child(dot())
                            .child(button.clone())
                    },
                ));
            let (l4, f4, t4) = (labels.clone(), from.clone(), to);
            div()
                .named("translate-toggle")
                .width(pct(100.0))
                .min_width(0.0)
                .child(body)
                .child(line)
                .child(announcer("translate-toggle-status", move || match state.get() {
                    TranslateStatus::Translating => say(&l4.translating, &f4, &t4),
                    TranslateStatus::Done if showing.get() => say(&l4.translated_from, &f4, &t4),
                    TranslateStatus::Done => f4.name.clone(),
                    _ => String::new(),
                }))
        })
        .into_element()
    }
}
