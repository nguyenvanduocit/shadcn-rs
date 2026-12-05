//! Every field an agent filled in a form, with where the value came from and an edit, before the form is
//! submitted. Low confidence values carry the agent's doubt and must be checked or edited first.

use std::collections::HashMap;

use gui::component::{dynamic_view, each, on_mounted, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Element, FocusHandle, Icon, NamedKey, Role, Signal, TextField, div, text, text_bound,
    text_input,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{address, announcer, col, glyph, row};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Where a value came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceKind {
    /// The user's saved profile.
    #[default]
    Profile,
    /// A document.
    Document,
    /// An email.
    Email,
    /// A web page.
    Page,
    /// Something remembered from before.
    Memory,
    /// The agent's own guess.
    Inferred,
}

impl SourceKind {
    fn glyph(self) -> Icon {
        match self {
            Self::Profile => Icon::User,
            Self::Document => Icon::FileText,
            Self::Email => Icon::Mail,
            Self::Page => Icon::Globe,
            Self::Memory => Icon::Brain,
            Self::Inferred => glyphs::lightbulb(),
        }
    }
}

/// A value's source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldSource {
    /// What kind of source.
    pub kind: SourceKind,
    /// Its name (`Receipt email, Oct 28`).
    pub label: String,
    /// The passage the value came from.
    pub quote: Option<String>,
    /// The part of the passage that was extracted.
    pub highlight: Option<String>,
}

/// How sure the agent is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Confidence {
    /// Sure.
    #[default]
    High,
    /// Fairly sure.
    Medium,
    /// A guess: check it before submit.
    Low,
}

impl Confidence {
    const fn word(self) -> &'static str {
        match self {
            Self::High => "High confidence",
            Self::Medium => "Medium confidence",
            Self::Low => "Low confidence",
        }
    }

    const fn bars(self) -> usize {
        match self {
            Self::High => 3,
            Self::Medium => 2,
            Self::Low => 1,
        }
    }
}

/// Where one field stands on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldStatus {
    /// Filled.
    #[default]
    Filled,
    /// Being typed now.
    Filling,
    /// The site rejected it.
    Error,
}

/// One field the agent filled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilledField {
    /// Stable id.
    pub id: String,
    /// The form's label for it.
    pub label: String,
    /// The value the agent put in.
    pub value: String,
    /// The section it belongs to.
    pub group: Option<String>,
    /// Where the value came from.
    pub source: Option<FieldSource>,
    /// How sure the agent is.
    pub confidence: Option<Confidence>,
    /// The agent's doubt, in its words.
    pub note: Option<String>,
    /// Draw the value in the mono face (codes, amounts, dates).
    pub mono: bool,
    /// A secret: masked and read only.
    pub secret: bool,
    /// Where it stands.
    pub status: FieldStatus,
    /// What the site said was wrong.
    pub error: Option<String>,
}

impl FilledField {
    /// A field `id` labelled `label` holding `value`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }
}

/// Where the whole review stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewStatus {
    /// The agent is still filling.
    Filling,
    /// Ready for your review.
    #[default]
    Review,
    /// Submitting.
    Submitting,
    /// Submitted.
    Submitted,
    /// The site rejected the form.
    Error,
}

/// The review's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FormFillReviewProps {
    /// The fields in form order.
    pub fields: Vec<FilledField>,
    /// Where the review stands.
    pub status: ReviewStatus,
    /// Block submit on unchecked low confidence values.
    pub require_review: bool,
    /// The form's address.
    pub url: Option<String>,
    /// What the site said.
    pub error: Option<String>,
    /// What to say once submitted.
    pub submitted_note: Option<String>,
    /// The submit button's words.
    pub submit_label: String,
    /// The heading.
    pub title: String,
    /// Hears an edit: the field id and the new value.
    pub on_value_change: Option<Callback<(String, String)>>,
    /// Hears submit: every field id with its value, edits applied (secrets as given).
    pub on_submit: Option<Callback<Vec<(String, String)>>>,
    /// Hears cancel.
    pub on_cancel: Option<Callback<()>>,
}

impl Default for FormFillReviewProps {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            status: ReviewStatus::Review,
            require_review: true,
            url: None,
            error: None,
            submitted_note: None,
            submit_label: "Submit".to_owned(),
            title: "Review before submitting".to_owned(),
            on_value_change: None,
            on_submit: None,
            on_cancel: None,
        }
    }
}

impl FormFillReviewProps {
    setters!(
        fields: Vec<FilledField>,
        status: ReviewStatus,
        require_review: bool,
        url: Option<String>,
        error: Option<String>,
        submitted_note: Option<String>,
        submit_label: String,
        title: String
    );

    /// Hear each edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(move |(id, v)| f(id, v)));
        self
    }

    /// Hear submit.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(Vec<(String, String)>) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Hear cancel.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }
}

/// The ids of the fields still to check: low confidence and not reviewed. `reviewed` maps an id to the agent's
/// value you checked or edited; a check or an edit of an older value does not count for a new one.
#[must_use]
pub fn fields_to_check(fields: &[FilledField], reviewed: &HashMap<String, String>) -> Vec<String> {
    fields
        .iter()
        .filter(|f| f.confidence == Some(Confidence::Low) && !f.secret)
        .filter(|f| reviewed.get(&f.id) != Some(&f.value))
        .map(|f| f.id.clone())
        .collect()
}

/// The ids of the fields the site rejected that you have not edited since: the form goes again once none is left.
fn rejected_left(fields: &[FilledField], edits: &HashMap<String, Edit>) -> usize {
    fields
        .iter()
        .filter(|f| f.status == FieldStatus::Error && !f.secret)
        .filter(|f| edit_of(edits, f).is_none())
        .count()
}

/// Your edit of a field, made against the agent's value it has now. An edit of an older value or of a field that
/// turned secret does not apply.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    /// The agent's value you edited.
    base: String,
    /// What you made of it.
    value: String,
}

fn edit_of<'a>(edits: &'a HashMap<String, Edit>, f: &FilledField) -> Option<&'a String> {
    edits
        .get(&f.id)
        .filter(|e| !f.secret && e.base == f.value)
        .map(|e| &e.value)
}

/// A builder for the review.
#[must_use]
pub struct FormFillReview {
    props: Value<FormFillReviewProps>,
}

/// The filled form for review.
pub fn form_fill_review<M>(props: impl IntoValue<FormFillReviewProps, M>) -> FormFillReview {
    FormFillReview {
        props: props.into_value(),
    }
}

#[derive(Clone, Copy)]
struct State {
    c: ChatcnHandle,
    edits: Signal<HashMap<String, Edit>>,
    /// Each checked field with the agent's value you checked.
    checked: Signal<HashMap<String, String>>,
    editing: Signal<Option<String>>,
    source_open: Signal<Option<String>>,
    locked: Computed<bool>,
}

impl IntoElement for FormFillReview {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let edits = Signal::new(HashMap::<String, Edit>::new());
            let checked = Signal::new(HashMap::<String, String>::new());
            let editing = Signal::new(None::<String>);
            let source_open = Signal::new(None::<String>);
            let sent = Signal::new(false);
            let status = Computed::new(move || data.with(|p| p.status));
            let locked = Computed::new(move || !matches!(status.get(), ReviewStatus::Review | ReviewStatus::Error));
            // A check or an edit belongs to the value it was made against: a new value from the agent, a field that
            // left or turned secret drops it (and closes its editor and source); a secret never keeps an edit.
            let fields = Computed::new(move || {
                data.with(|p| {
                    p.fields
                        .iter()
                        .map(|f| (f.id.clone(), (f.value.clone(), f.secret)))
                        .collect::<HashMap<_, _>>()
                })
            });
            let _prune = gui::watch(
                move || fields.get(),
                move |now, _| {
                    let same =
                        |id: &String, value: &String| now.get(id).is_some_and(|(v, secret)| v == value && !secret);
                    edits.update(|e| e.retain(|id, edit| same(id, &edit.base)));
                    checked.update(|k| k.retain(|id, value| same(id, value)));
                    let open_stale = |open: Option<String>| open.is_some_and(|id| !now.get(&id).is_some_and(|f| !f.1));
                    if open_stale(editing.get_untracked()) {
                        editing.set(None);
                    }
                    if open_stale(source_open.get_untracked()) {
                        source_open.set(None);
                    }
                },
            );
            let _editor = gui::watch(
                move || (editing.get(), fields.get()),
                move |(open, now), (_, before)| {
                    // The value under an open editor changed: the draft was of the old one.
                    if let Some(id) = open
                        && now.get(id).map(|f| &f.0) != before.get(id).map(|f| &f.0)
                    {
                        editing.set(None);
                    }
                },
            );
            // A status change lifts the one-submit guard; once the form is on its way no editor stays open.
            let _status = gui::watch(
                move || status.get(),
                move |_, _| {
                    sent.set(false);
                    if locked.get_untracked() {
                        editing.set(None);
                    }
                },
            );
            let pending = Computed::new(move || {
                data.with(|p| {
                    if !p.require_review {
                        return Vec::new();
                    }
                    let mut reviewed = checked.get();
                    edits.with(|e| {
                        for (id, edit) in e {
                            reviewed.insert(id.clone(), edit.base.clone());
                        }
                    });
                    fields_to_check(&p.fields, &reviewed)
                })
            });
            let rejected = Computed::new(move || data.with(|p| edits.with(|e| rejected_left(&p.fields, e))));
            // Ready to go: in review, or rejected with every rejected field edited since; nothing left to check.
            let ready = move || {
                let open = match status.get() {
                    ReviewStatus::Review => true,
                    ReviewStatus::Error => rejected.get() == 0,
                    _ => false,
                };
                open && pending.with(Vec::is_empty)
            };
            let can_submit = move || ready() && !sent.get();
            let st = State {
                c,
                edits,
                checked,
                editing,
                source_open,
                locked,
            };
            let live_submit = live.clone();
            let submit = move || {
                // One gate for every path: the review state, the checks and the one-report guard.
                if !gui::untrack(ready) || sent.get_untracked() {
                    return;
                }
                let values = gui::untrack(|| {
                    data.with(|p| {
                        edits.with(|e| {
                            p.fields
                                .iter()
                                .map(|f| (f.id.clone(), edit_of(e, f).unwrap_or(&f.value).clone()))
                                .collect::<Vec<_>>()
                        })
                    })
                });
                let f = gui::untrack(|| read(&live_submit).on_submit);
                if let Some(f) = f {
                    sent.set(true);
                    f.call(values);
                }
            };
            let live_cancel = live.clone();
            col(0.0)
                .named("form-fill-review")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || Some(c.get().border))
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(announcer("form-fill-review-status", move || match status.get() {
                    ReviewStatus::Filling => "The agent is filling the form".to_owned(),
                    ReviewStatus::Review => String::new(),
                    ReviewStatus::Submitting => "Submitting".to_owned(),
                    ReviewStatus::Submitted => "Submitted".to_owned(),
                    ReviewStatus::Error => "The site rejected the form".to_owned(),
                }))
                .child(
                    row(10.0)
                        .padding_x(16.0)
                        .padding_top(14.0)
                        .padding_bottom(6.0)
                        .align_items(Align::Start)
                        .child(
                            col(4.0)
                                .flex_grow(1.0)
                                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                                .child(show(
                                    move || data.with(|p| p.url.is_some()),
                                    move || {
                                        row(6.0)
                                            .text_size(12.0)
                                            .text_color(move || c.get().fg_muted)
                                            .child(glyph(Icon::Globe, 13.0))
                                            .child(address(c, move || data.with(|p| p.url.clone()).unwrap_or_default()))
                                    },
                                )),
                        )
                        .child(
                            text_bound(move || match pending.with(Vec::len) {
                                0 => String::new(),
                                n => format!("{n} to check"),
                            })
                            .named("form-fill-review-to-check")
                            .text_size(12.0)
                            .font_weight(600)
                            .text_color(move || c.get().status.amber.fg),
                        ),
                )
                .child(show(
                    move || status.get() == ReviewStatus::Error,
                    move || {
                        banner(
                            c,
                            Icon::CircleAlert,
                            move || {
                                data.with(|p| p.error.clone())
                                    .unwrap_or_else(|| "The site rejected the form.".to_owned())
                            },
                            true,
                        )
                    },
                ))
                .child(show(
                    move || status.get() == ReviewStatus::Submitted,
                    move || {
                        banner(
                            c,
                            Icon::CircleCheck,
                            move || {
                                data.with(|p| p.submitted_note.clone())
                                    .unwrap_or_else(|| "Submitted.".to_owned())
                            },
                            false,
                        )
                    },
                ))
                .child(col(0.0).padding_x(16.0).child(each(
                    move || {
                        data.with(|p| {
                            let mut last: Option<String> = None;
                            p.fields
                                .iter()
                                .map(|f| {
                                    let starts = f.group.is_some() && f.group != last;
                                    last.clone_from(&f.group);
                                    (f.clone(), starts)
                                })
                                .collect::<Vec<_>>()
                        })
                    },
                    |(f, _): &(FilledField, bool)| f.id.clone(),
                    move |item| field_row(st, item, live.clone()),
                )))
                .child(show(
                    move || !matches!(status.get(), ReviewStatus::Submitted),
                    move || {
                        let live_cancel = live_cancel.clone();
                        let submit = submit.clone();
                        row(8.0)
                            .padding_x(16.0)
                            .padding_y(12.0)
                            .border_top(1.0)
                            .border_color(move || Some(c.get().border))
                            .child(
                                text_bound(move || match (status.get(), rejected.get(), pending.with(Vec::len)) {
                                    (ReviewStatus::Filling, ..) => "The agent is still filling the form.".to_owned(),
                                    (ReviewStatus::Submitting, ..) => "Submitting…".to_owned(),
                                    (ReviewStatus::Error, 1, _) => "Fix 1 field the site rejected.".to_owned(),
                                    (ReviewStatus::Error, n @ 2.., _) => format!("Fix {n} fields the site rejected."),
                                    (.., 0) => String::new(),
                                    (.., 1) => "Check 1 field before submitting.".to_owned(),
                                    (.., n) => format!("Check {n} fields before submitting."),
                                })
                                .named("form-fill-review-hint")
                                .flex_grow(1.0)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .child(text("Cancel"))
                                    .into_div()
                                    .named("form-fill-review-cancel")
                                    .on_click(move |_| {
                                        let f = gui::untrack(|| read(&live_cancel).on_cancel);
                                        if let Some(f) = f {
                                            f.call(());
                                        }
                                    }),
                            )
                            .child(
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .child(text_bound(move || data.with(|p| p.submit_label.clone())))
                                    .into_div()
                                    .named("form-fill-review-submit")
                                    .unavailable(move || !can_submit())
                                    .on_click(move |_| submit()),
                            )
                    },
                ))
        })
        .into_element()
    }
}

fn banner(c: ChatcnHandle, g: Icon, words: impl Fn() -> String + 'static, bad: bool) -> gui::Div {
    row(8.0)
        .named("form-fill-review-banner")
        .margin_x(Length::Px(16.0))
        .margin_y(Length::Px(6.0))
        .padding(10.0)
        .radius(move || c.get().radius.lg)
        .background(move || {
            Some(if bad {
                c.get().status.red.bg
            } else {
                c.get().status.green.bg
            })
        })
        .text_color(move || {
            if bad {
                c.get().status.red.fg
            } else {
                c.get().status.green.fg
            }
        })
        .child(glyph(g, 14.0))
        .child(text_bound(words))
}

fn bars(c: ChatcnHandle, level: impl Fn() -> Option<Confidence> + Copy + 'static) -> gui::Div {
    row(2.0)
        .named("form-fill-review-confidence")
        .role(Role::Image)
        .aria_label(move || level().map(|l| l.word().to_owned()).unwrap_or_default())
        .align_items(Align::End)
        .height(12.0)
        .children((1..=3_usize).map(move |i| {
            let h = 4.0 + 3.0 * f32::from(u8::try_from(i).unwrap_or(3));
            div()
                .width(3.0)
                .height(h)
                .radius(1.0)
                .background(move || {
                    let Some(l) = level() else {
                        return Some(c.get().fill);
                    };
                    Some(if i > l.bars() {
                        c.get().fill_active
                    } else if l == Confidence::Low {
                        c.get().status.amber.fg
                    } else {
                        c.get().fg_muted
                    })
                })
                .into_element()
        }))
}

fn field_row(
    st: State,
    item: gui::component::Row<(FilledField, bool), String>,
    live: Value<FormFillReviewProps>,
) -> gui::Div {
    let State {
        c,
        edits,
        checked,
        editing,
        source_open,
        locked,
    } = st;
    let id = item.key();
    let f = move || item.with_item(|(f, _)| f.clone());
    let secret = move || item.with_item(|(f, _)| f.secret);
    let mono = move || item.with_item(|(f, _)| f.mono || f.secret);
    let edited = Computed::new(move || edits.with(|e| item.with_item(|(f, _)| edit_of(e, f).cloned())));
    let shown = move || {
        if secret() {
            "•".repeat(item.with_item(|(f, _)| f.value.chars().count().clamp(4, 12)))
        } else {
            edited.get().unwrap_or_else(|| item.with_item(|(f, _)| f.value.clone()))
        }
    };
    let low = move || item.with_item(|(f, _)| f.confidence == Some(Confidence::Low) && !f.secret);
    let is_checked = Computed::new(move || checked.with(|k| item.with_item(|(f, _)| k.get(&f.id) == Some(&f.value))));
    let is_checked = move || is_checked.get();
    let open_id = id.clone();
    let is_editing = Computed::new(move || editing.with(|e| e.as_deref() == Some(open_id.as_str())));
    let is_editing = move || is_editing.get();
    let src_id = id.clone();
    let source_shown = Computed::new(move || source_open.with(|s| s.as_deref() == Some(src_id.as_str())));
    let source_shown = move || source_shown.get();
    let edit_trigger = FocusHandle::new();
    let (toggle_id, source_id) = (id.clone(), id);
    // The draft's first text is taken when the editor opens, here in the handler: the editor body then holds no
    // snapshot of the row, which the agent may rewrite (or make secret) while the editor is open.
    let seed = Signal::new(String::new());
    let start = move || {
        if !gui::untrack(|| locked.get() || secret() || is_editing()) {
            seed.set(edits.with_untracked(|e| item.with_item(|(f, _)| edit_of(e, f).unwrap_or(&f.value).clone())));
            editing.set(Some(item.key()));
        }
    };
    col(0.0)
        .named("form-fill-review-field")
        .child(show(
            move || item.with_item(|(_, starts)| *starts),
            move || {
                text_bound(move || item.with_item(|(f, _)| f.group.clone()).unwrap_or_default())
                    .padding_top(12.0)
                    .padding_bottom(2.0)
                    .text_size(12.0)
                    .font_weight(600)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(
            row(12.0)
                .align_items(Align::Start)
                .padding_y(12.0)
                .border_bottom(1.0)
                .border_color(move || Some(c.get().border))
                .child(
                    text_bound(move || item.with_item(|(f, _)| f.label.clone()))
                        .width(140.0)
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    col(6.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .child(show(
                            move || !is_editing(),
                            move || {
                                row(6.0)
                                    .flex_wrap(true)
                                    .child(
                                        div()
                                            .named("form-fill-review-value")
                                            .role(Role::Button)
                                            .aria_label(move || {
                                                item.with_item(|(f, _)| {
                                                    if f.secret {
                                                        format!("{}, hidden, read only", f.label)
                                                    } else {
                                                        format!("Edit {}", f.label)
                                                    }
                                                })
                                            })
                                            .focusable()
                                            .track_focus(edit_trigger)
                                            .unavailable(move || locked.get() || secret())
                                            .on_click(move |_| start())
                                            .on_key_down(move |e| {
                                                if e.is(NamedKey::Enter) {
                                                    start();
                                                    return true;
                                                }
                                                false
                                            })
                                            .child(
                                                text_bound(shown)
                                                    .font_family(move || {
                                                        if mono() { c.mono() } else { gui::FontFamily::default() }
                                                    })
                                                    .transition(Properties::COLORS)
                                                    .duration_ms(motion::FAST * 1000.0),
                                            ),
                                    )
                                    .child(show(
                                        move || item.with_item(|(f, _)| f.status == FieldStatus::Filling),
                                        move || {
                                            div()
                                                .named("form-fill-review-caret")
                                                .width(1.0)
                                                .height(14.0)
                                                .background(move || Some(c.get().fg))
                                                .animation(motion::blink())
                                        },
                                    ))
                                    .child(show(
                                        // An edit applies only to a field that is not secret: the struck value
                                        // never shows a secret.
                                        move || edited.with(Option::is_some) && !secret(),
                                        move || {
                                            text_bound(move || item.with_item(|(f, _)| f.value.clone()))
                                                .named("form-fill-review-was")
                                                .line_through(true)
                                                .text_size(12.0)
                                                .text_color(move || c.get().fg_subtle)
                                        },
                                    ))
                            },
                        ))
                        .child(show(is_editing, move || {
                            editor(st, item, seed, edit_trigger, live.clone())
                        }))
                        .child(show(
                            move || low() && item.with_item(|(f, _)| f.note.is_some()),
                            move || {
                                row(6.0)
                                    .align_items(Align::Start)
                                    .text_size(12.0)
                                    .text_color(move || c.get().status.amber.fg)
                                    .child(glyph(Icon::TriangleAlert, 13.0))
                                    .child(text_bound(move || {
                                        item.with_item(|(f, _)| f.note.clone()).unwrap_or_default()
                                    }))
                            },
                        ))
                        .child(show(
                            move || item.with_item(|(f, _)| f.error.is_some()),
                            move || {
                                row(6.0)
                                    .named("form-fill-review-field-error")
                                    .text_size(12.0)
                                    .text_color(move || c.get().status.red.fg)
                                    .child(glyph(Icon::CircleAlert, 13.0))
                                    .child(text_bound(move || {
                                        item.with_item(|(f, _)| f.error.clone()).unwrap_or_default()
                                    }))
                            },
                        ))
                        .child(show(
                            move || low() && edited.with(Option::is_none) && !locked.get(),
                            move || {
                                let toggle_id = toggle_id.clone();
                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                    .child(glyph(Icon::Check, 12.0))
                                    .child(text("Looks right"))
                                    .into_div()
                                    .named("form-fill-review-check")
                                    .aria_pressed(move || Some(is_checked()))
                                    .background(move || is_checked().then(|| c.get().fill_active))
                                    .on_click(move |_| {
                                        let value = item.with_item(|(f, _)| f.value.clone());
                                        checked.update(|k| {
                                            if k.get(&toggle_id) == Some(&value) {
                                                k.remove(&toggle_id);
                                            } else {
                                                k.insert(toggle_id.clone(), value);
                                            }
                                        });
                                    })
                            },
                        ))
                        // A secret's source would show the secret: it stays closed.
                        .child(show(
                            move || source_shown() && !secret(),
                            move || {
                                col(4.0)
                                    .named("form-fill-review-source")
                                    .padding(10.0)
                                    .radius(move || c.get().radius.md)
                                    .background(move || Some(c.get().inset))
                                    .text_size(12.0)
                                    .child(gui::text_spans(move || {
                                        let src = item.with_item(|(f, _)| f.source.clone()).unwrap_or_default();
                                        let quote = src.quote.unwrap_or_default();
                                        let mark = src.highlight.filter(|h| !h.is_empty());
                                        match mark.and_then(|h| quote.find(&h).map(|at| (at, h))) {
                                            Some((at, h)) => {
                                                let end = at.saturating_add(h.len());
                                                vec![
                                                    gui::span(quote.get(..at).unwrap_or_default().to_owned()),
                                                    gui::span(h).font_weight(600).background(c.get().status.amber.bg),
                                                    gui::span(quote.get(end..).unwrap_or_default().to_owned()),
                                                ]
                                            }
                                            None => vec![gui::span(quote)],
                                        }
                                    }))
                            },
                        )),
                )
                .child(
                    row(10.0)
                        .width(220.0)
                        .flex_shrink(0.0)
                        .justify_content(Justify::End)
                        .child(show(
                            move || item.with_item(|(f, _)| f.source.is_some()),
                            move || {
                                let source_id = source_id.clone();
                                let has_quote = move || {
                                    // A secret's passage holds the secret: its source names, never opens.
                                    item.with_item(|(f, _)| {
                                        !f.secret && f.source.as_ref().is_some_and(|s| s.quote.is_some())
                                    })
                                };
                                row(6.0)
                                    .named("form-fill-review-source-toggle")
                                    .role(Role::Button)
                                    .focusable()
                                    .unavailable(move || !has_quote())
                                    .aria_expanded(move || has_quote().then(source_shown))
                                    .aria_label(move || {
                                        item.with_item(|(f, _)| {
                                            f.source.as_ref().map(|s| format!("Source: {}", s.label))
                                        })
                                        .unwrap_or_default()
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                                    .on_click(move |_| {
                                        if has_quote() {
                                            source_open.update(|s| {
                                                *s = if s.as_deref() == Some(source_id.as_str()) {
                                                    None
                                                } else {
                                                    Some(source_id.clone())
                                                };
                                            });
                                        }
                                    })
                                    .child(dynamic_view(
                                        move || {
                                            item.with_item(|(f, _)| f.source.as_ref().map(|s| s.kind))
                                                .unwrap_or_default()
                                        },
                                        |k| glyph(k.glyph(), 13.0),
                                    ))
                                    .child(
                                        text_bound(move || {
                                            item.with_item(|(f, _)| f.source.as_ref().map(|s| s.label.clone()))
                                                .unwrap_or_default()
                                        })
                                        .underline(has_quote)
                                        .truncate(true),
                                    )
                            },
                        ))
                        .child(bars(c, move || f().confidence)),
                ),
        )
}

fn editor(
    st: State,
    item: gui::component::Row<(FilledField, bool), String>,
    seed: Signal<String>,
    trigger: FocusHandle,
    live: Value<FormFillReviewProps>,
) -> gui::Div {
    let State { c, edits, editing, .. } = st;
    let id = item.key();
    // The draft is this edit session's: made here, freed when the editor closes.
    let field = TextField::new(seed.get_untracked());
    let focus = field.focus;
    on_mounted(move || focus.focus());
    let close = move || {
        editing.set(None);
        trigger.focus();
    };
    let save = move || {
        let value = field.text();
        let original = item.with_item(|(f, _)| f.value.clone());
        edits.update(|e| {
            if value == original {
                e.remove(&id);
            } else {
                e.insert(
                    id.clone(),
                    Edit {
                        base: original,
                        value: value.clone(),
                    },
                );
            }
        });
        let f = gui::untrack(|| read(&live).on_value_change);
        if let Some(f) = f {
            f.call((id.clone(), value));
        }
        close();
    };
    let save_key = save.clone();
    row(6.0)
        .child(
            text_input(&field)
                .named("form-fill-review-input")
                .aria_label(move || item.with_item(|(f, _)| f.label.clone()))
                .flex_grow(1.0)
                .height(30.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || Some(c.get().border_strong))
                .text_color(move || c.get().fg)
                .on_key_down(move |e| {
                    if e.is(NamedKey::Enter) {
                        // Enter picks an input method's candidate; it saves only once nothing is composed.
                        if field.edit.with_untracked(|t| t.preedit().is_none()) {
                            save_key();
                        }
                        return true;
                    }
                    if e.is(NamedKey::Escape) {
                        close();
                        return true;
                    }
                    false
                }),
        )
        .child(
            button(ButtonVariant::Default, ButtonSize::Xs)
                .child(text("Save"))
                .into_div()
                .named("form-fill-review-save")
                .on_click(move |_| save()),
        )
}
