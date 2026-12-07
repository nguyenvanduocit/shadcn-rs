//! One summary at several lengths on a stepped ruler, TL;DR to detailed, with the word count under each stop and an
//! instant swap of the text.
//!
//! The ruler is a radio group: each stop reads its label and word count, the chosen one is the group's one Tab stop,
//! the arrows move shorter or longer and Home and End go to the ends. A pointer pick fills the ruler over 180 ms by a
//! transform; a key pick jumps. A length whose text has not arrived says it is being written; one with an error says
//! what went wrong and offers Retry, once per failure. The chosen length is kept by its id, so levels arriving or
//! changing keep the choice; when its id leaves the levels, the shortest is shown.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, FocusHandle, NamedKey, Role, Signal, Toggled, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{Latest, col, fl, words};
use crate::evals::scores_parts::OnePress;
use crate::motion;
use crate::theme::use_chatcn;

/// One length of the summary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SummaryLevel {
    /// Unique id: the value the ruler keeps.
    pub id: String,
    /// The stop's name (`TL;DR`, `Detailed`).
    pub label: String,
    /// The summary at this length, once written; blank lines part paragraphs.
    pub text: Option<String>,
    /// How many words it has; unknown is left out, never guessed.
    pub words: Option<usize>,
    /// Why it failed and how to fix it.
    pub error: Option<String>,
}

impl SummaryLevel {
    /// A level `id` named `label`, not written yet.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Its text, with the word count taken from it when none was given.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if self.words.is_none() {
            self.words = Some(super::word_count(&text));
        }
        self.text = Some(text);
        self
    }

    setters!(words: Option<usize>, error: Option<String>);
}

/// What a summary length shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SummaryLengthProps {
    /// The lengths, shortest first.
    pub levels: Vec<SummaryLevel>,
    /// Names the control (`Summary length`).
    pub label: String,
    /// The line above the text (what was summarised).
    pub source: Option<String>,
    /// Locks the ruler.
    pub disabled: bool,
    /// Retry a failed length, by id. Without it a failure offers no Retry.
    pub on_retry: Option<Callback<String>>,
}

impl Default for SummaryLengthProps {
    fn default() -> Self {
        Self {
            levels: Vec::new(),
            label: "Summary length".to_owned(),
            source: None,
            disabled: false,
            on_retry: None,
        }
    }
}

impl SummaryLengthProps {
    /// The lengths `levels`, shortest first.
    #[must_use]
    pub fn new(levels: Vec<SummaryLevel>) -> Self {
        Self {
            levels,
            ..Self::default()
        }
    }

    setters!(levels: Vec<SummaryLevel>, label: String, source: Option<String>, disabled: bool);

    /// Retry a failed length: `f(id)`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
}

/// A summary length being built; see [`summary_length`].
#[must_use]
pub struct SummaryLength {
    props: Value<SummaryLengthProps>,
    value: Bind<String>,
}

/// One summary at several lengths, chosen on a ruler (`props` a value or a closure). The chosen id starts at the
/// shortest unless `default_value` or `value` says another.
pub fn summary_length<M>(props: impl IntoValue<SummaryLengthProps, M>) -> SummaryLength {
    SummaryLength {
        props: props.into_value(),
        value: Bind::default_value(String::new()),
    }
}

impl SummaryLength {
    bind_setters!(value: String, model, value, default_value, on_value_change);
}

/// The index `id` names among `levels`, or the shortest when it names none.
fn index_of(levels: &[SummaryLevel], id: &str) -> usize {
    levels.iter().position(|l| l.id == id).unwrap_or(0)
}

/// The stop's words for the reader: `Brief, 57 words`.
fn stop_name(l: &SummaryLevel) -> String {
    match l.words {
        Some(n) => format!("{}, {}", l.label, words(n)),
        None => l.label.clone(),
    }
}

impl IntoElement for SummaryLength {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let value = once::use_model(value);
            let n = Computed::new(move || data.with(|p| p.levels.len()));
            let current = Computed::new(move || {
                let id = value.get().unwrap_or_default();
                data.with(|p| index_of(&p.levels, &id))
            });
            let level = Computed::new(move || {
                let i = current.get();
                data.with(|p| p.levels.get(i).cloned())
            });
            let disabled = Computed::new(move || data.with(|p| p.disabled));
            // Pointer picks fill over 180 ms; key picks jump, and move focus to the stop they chose.
            let by_key = Signal::new(false);
            let pick = move |i: usize, key: bool| {
                // Picking the length already shown is no change, whatever id the value held.
                if disabled.get_untracked() || i == current.get_untracked() {
                    return;
                }
                let Some(id) = data.with_untracked(|p| p.levels.get(i).map(|l| l.id.clone())) else {
                    return;
                };
                by_key.set(key);
                value.set(id);
            };
            let keys = move |e: &gui::KeyEvent| {
                let i = current.get_untracked();
                let last = n.get_untracked().saturating_sub(1);
                let to = if e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowUp) {
                    i.saturating_sub(1)
                } else if e.is(NamedKey::ArrowRight) || e.is(NamedKey::ArrowDown) {
                    i.saturating_add(1).min(last)
                } else if e.is(NamedKey::Home) {
                    0
                } else if e.is(NamedKey::End) {
                    last
                } else {
                    return false;
                };
                pick(to, true);
                true
            };
            // Retry is answered by the app: held only while its callback runs.
            let retry = OnePress::new(|| ());
            let fill = move || {
                let n = n.get();
                if n < 2 {
                    1.0
                } else {
                    fl(current.get()) / fl(n.saturating_sub(1))
                }
            };
            let ruler = div()
                .named("summary-length-ruler")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .disabled(move || disabled.get())
                .position(Position::Relative)
                .opacity(move || if disabled.get() { 0.5 } else { 1.0 })
                .on_key_down(keys)
                .child(
                    // The track runs from the first stop's centre to the last's; the fill is a full-width bar slid
                    // into place (a transform, never a width).
                    div()
                        .named("summary-length-track")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .top(7.0)
                        .height(1.0)
                        .left(move || pct(50.0 / fl(n.get().max(1))))
                        .right(move || pct(50.0 / fl(n.get().max(1))))
                        .overflow(Overflow::Hidden)
                        .background(move || c.get().border)
                        .child(
                            div()
                                .named("summary-length-fill")
                                .size(pct(100.0))
                                .background(move || c.get().fg)
                                .translate_x(move || gui::style::Calc::fraction(fill() - 1.0))
                                .transition(Properties::TRANSFORM)
                                .ease(motion::EASE_OUT)
                                .duration_ms(move || if by_key.get() || motion::reduced() { 0.0 } else { 180.0 }),
                        ),
                )
                .child(
                    div()
                        .display(Display::Grid)
                        .grid_columns(move || vec![gui::style::Track::Fr(1.0); n.get().max(1)])
                        .child(each(
                            move || data.with(|p| p.levels.clone()),
                            |l: &SummaryLevel| l.id.clone(),
                            move |row| {
                                let focus = FocusHandle::new();
                                let i = Interaction::new();
                                let checked = move || current.get() == row.index();
                                let reached = move || row.index() <= current.get();
                                // A key pick moves focus with the choice.
                                let _follow = gui::watch(checked, move |on, _| {
                                    if *on && by_key.get_untracked() {
                                        focus.focus();
                                    }
                                });
                                col(2.0)
                                    .named("summary-length-stop")
                                    .role(Role::RadioButton)
                                    .track_focus(focus)
                                    .interaction(i)
                                    .aria_checked(move || Some(if checked() { Toggled::True } else { Toggled::False }))
                                    .aria_label(move || Some(row.with_item(stop_name)))
                                    .focusable()
                                    .tab_stop(move || checked() && !disabled.get())
                                    .disabled(move || disabled.get())
                                    .align_items(Align::Center)
                                    .cursor(move || {
                                        if disabled.get() {
                                            Cursor::Default
                                        } else {
                                            Cursor::Pointer
                                        }
                                    })
                                    .on_click(move |_| pick(row.index(), false))
                                    .child(
                                        div()
                                            .aria_hidden(true)
                                            .height(14.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Center)
                                            .child(
                                                div()
                                                    .size(move || if checked() { 12.0 } else { 6.0 })
                                                    .radius(6.0)
                                                    .background(move || {
                                                        if checked() || reached() {
                                                            c.get().fg
                                                        } else {
                                                            c.get().fg_faint
                                                        }
                                                    })
                                                    .ring(move || {
                                                        i.focus_visible().then(|| Ring::new(2.0, c.get().accent))
                                                    }),
                                            ),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(|l| l.label.clone()))
                                            .margin_top(10.0)
                                            .aria_hidden(true)
                                            .text_size(12.0)
                                            .font_weight(move || if checked() { 600 } else { 400 })
                                            .text_color(move || {
                                                if checked() || i.hovered() {
                                                    c.get().fg
                                                } else {
                                                    c.get().fg_muted
                                                }
                                            }),
                                    )
                                    .child(
                                        text_bound(move || {
                                            row.with_item(|l| l.words.map(words).unwrap_or_else(|| " ".to_owned()))
                                        })
                                        .named("summary-length-words")
                                        .aria_hidden(true)
                                        .text_size(11.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle),
                                    )
                            },
                        )),
                );
            let has_error = move || level.with(|l| l.as_ref().is_some_and(|l| l.error.is_some()));
            let writing = move || level.with(|l| l.as_ref().is_some_and(|l| l.error.is_none() && l.text.is_none()));
            let has_text = move || level.with(|l| l.as_ref().is_some_and(|l| l.error.is_none() && l.text.is_some()));
            let body = col(12.0)
                .named("summary-length-body")
                .child(show(
                    move || data.with(|p| p.source.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.source.clone().unwrap_or_default()))
                            .named("summary-length-source")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(has_text, move || {
                    // The text swaps in place: one paragraph per blank-line part, no fade.
                    col(12.0).named("summary-length-text").child(each(
                        move || {
                            level.with(|l| {
                                l.as_ref()
                                    .and_then(|l| l.text.as_deref())
                                    .unwrap_or_default()
                                    .split("\n\n")
                                    .map(str::trim)
                                    .filter(|p| !p.is_empty())
                                    .enumerate()
                                    .map(|(n, p)| (n, p.to_owned()))
                                    .collect::<Vec<_>>()
                            })
                        },
                        // Keyed by place: two equal paragraphs are two rows, and a swap rebinds their words.
                        |p: &(usize, String)| p.0.to_string(),
                        move |row| {
                            text_bound(move || row.with_item(|p| p.1.clone()))
                                .named("summary-length-paragraph")
                                .text_size(14.0)
                                .line_height(LineHeight::Px(24.0))
                                .text_color(move || c.get().fg)
                        },
                    ))
                }))
                .child(show(writing, move || {
                    col(10.0)
                        .named("summary-length-writing")
                        .child(
                            text_bound(move || {
                                level.with(|l| {
                                    format!(
                                        "Writing the {} version",
                                        l.as_ref().map(|l| l.label.to_lowercase()).unwrap_or_default()
                                    )
                                })
                            })
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .shimmer(motion::shimmer()),
                        )
                        .children([94.0, 86.0, 90.0, 48.0].map(|w| {
                            div()
                                .aria_hidden(true)
                                .width(pct(w))
                                .height(10.0)
                                .radius(5.0)
                                .background(move || c.get().fill)
                        }))
                }))
                .child(show(has_error, move || {
                    col(10.0)
                        .named("summary-length-error")
                        .role(Role::Alert)
                        .padding(12.0)
                        .radius(move || c.get().radius.lg)
                        .border(1.0)
                        .border_color(move || c.get().status.red.border)
                        .background(move || c.get().status.red.bg)
                        .child(
                            text_bound(move || {
                                level
                                    .with(|l| l.as_ref().and_then(|l| l.error.clone()))
                                    .unwrap_or_default()
                            })
                            .text_size(13.0)
                            .text_color(move || c.get().fg),
                        )
                        .child(show(
                            move || data.with(|p| p.on_retry.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(gui::text("Retry"))
                                    .into_div()
                                    .named("summary-length-retry")
                                    .align_self(Align::Start)
                                    .on_click(move |_| {
                                        let Some(id) = level.with_untracked(|l| l.as_ref().map(|l| l.id.clone()))
                                        else {
                                            return;
                                        };
                                        retry.run(|| {
                                            if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                f.call(id);
                                            }
                                        });
                                    })
                            },
                        ))
                }));
            col(24.0)
                .named("summary-length")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .text_color(move || c.get().fg)
                .child(ruler)
                .child(body)
        })
        .into_element()
    }
}
