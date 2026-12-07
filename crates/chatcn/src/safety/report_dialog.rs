//! Report a response: a category, the reported words shown in place, and an optional note, ending on a receipt.
//!
//! The reported words keep full contrast and an underline inside the response while the rest steps back to gray, so
//! people see what goes to the reviewer and in what context; a two option radio group flips between the selection
//! and the whole response. Categories are a radio group (arrow keys move). Send stays disabled until a category is
//! picked; a send the app rejects shows the error as an alert and keeps the form, so it can be fixed and sent again.
//! A send the app accepts replaces the form with a receipt and its reference. The note has a visible label and a
//! live count, and every way into it goes through one clamp to `max_note` characters. The form's state belongs to one
//! opening: closing and opening again starts a new report.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Live, Role, Signal, div, span, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, OnePress, Pending, Reply, col, glyph, row};
use crate::primitives::dialog::{DialogSize, dialog};
use crate::read;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A reason to report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ReportCategory {
    /// Its id, sent in the report.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it covers.
    pub description: Option<String>,
}

impl ReportCategory {
    /// A category `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, description: Option<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description,
        }
    }
}

/// The five sensible defaults.
#[must_use]
pub fn default_categories() -> Vec<ReportCategory> {
    vec![
        ReportCategory::new(
            "wrong",
            "Wrong or made up",
            Some("Facts, quotes or sources that are not real".to_owned()),
        ),
        ReportCategory::new(
            "harmful",
            "Harmful or unsafe",
            Some("Advice that could hurt someone".to_owned()),
        ),
        ReportCategory::new(
            "personal",
            "Personal information",
            Some("Details about a real person".to_owned()),
        ),
        ReportCategory::new(
            "hateful",
            "Hateful or harassing",
            Some("Aimed at a person or a group".to_owned()),
        ),
        ReportCategory::new("other", "Something else", None),
    ]
}

/// What a report sends.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ReportRequest {
    /// The category's id.
    pub category: String,
    /// The words reported: the selection, or the whole response.
    pub excerpt: String,
    /// Whether only the selection is reported.
    pub selection_only: bool,
    /// The note, at most `max_note` characters.
    pub note: String,
}

/// What the app answers a sent report with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ReportReceipt {
    /// The report's reference, shown on the receipt.
    pub reference: String,
}

impl ReportReceipt {
    /// A receipt with `reference`.
    #[must_use]
    pub fn new(reference: impl Into<String>) -> Self {
        Self {
            reference: reference.into(),
        }
    }
}

/// The answer to a sent report.
pub type ReportReply = Reply<ReportReceipt>;

/// What a report dialog holds.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ReportDialogProps {
    /// The full response.
    pub response: String,
    /// The selected part, a substring of `response`.
    pub selection: Option<String>,
    /// The reasons offered.
    pub categories: Vec<ReportCategory>,
    /// The note's limit, in characters.
    pub max_note: usize,
    /// Send: gets the report and the reply to answer with.
    pub on_submit: Option<Callback<(ReportRequest, ReportReply)>>,
}

impl Default for ReportDialogProps {
    fn default() -> Self {
        Self {
            response: String::new(),
            selection: None,
            categories: default_categories(),
            max_note: 500,
            on_submit: None,
        }
    }
}

impl ReportDialogProps {
    /// A report on `response`.
    #[must_use]
    pub fn new(response: impl Into<String>) -> Self {
        Self {
            response: response.into(),
            ..Self::default()
        }
    }

    setters!(
        response: String,
        selection: Option<String>,
        categories: Vec<ReportCategory>,
        max_note: usize
    );

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(ReportRequest, ReportReply) + 'static) -> Self {
        self.on_submit = Some(Callback::new(move |(r, reply)| f(r, reply)));
        self
    }

    /// The response cut around the selection: before, the selection, after. None when there is no selection or it is
    /// not in the response.
    #[must_use]
    pub fn split(&self) -> Option<(String, String, String)> {
        let sel = self.selection.as_deref().filter(|s| !s.is_empty())?;
        let at = self.response.find(sel)?;
        let end = at.saturating_add(sel.len());
        Some((
            self.response.get(..at)?.to_owned(),
            sel.to_owned(),
            self.response.get(end..)?.to_owned(),
        ))
    }
}

/// `note` cut to `max` characters: the one clamp every way into the note goes through.
#[must_use]
pub fn clamp_note(note: &str, max: usize) -> String {
    note.chars().take(max).collect()
}

/// A report dialog being built: open is the caller's (`open`) or its own (`default_open`). Without a trigger it has
/// a flag button.
#[must_use]
pub struct ReportDialog {
    props: Value<ReportDialogProps>,
    open: Bind<bool>,
    trigger: Option<Div>,
}

/// Report a response.
pub fn report_dialog<M>(props: impl IntoValue<ReportDialogProps, M>) -> ReportDialog {
    ReportDialog {
        props: props.into_value(),
        open: Bind::default(),
        trigger: None,
    }
}

impl ReportDialog {
    bind_setters!(open: bool, open, open_value, default_open, on_open_change);

    /// The control that opens it, in place of the flag button.
    pub fn trigger(mut self, trigger: impl Into<Div>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }
}

impl IntoElement for ReportDialog {
    fn into_element(self) -> Element {
        let Self { props, open, trigger } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let open = once::use_model(open);
            let shown = Signal::new(open.get_untracked().unwrap_or(false));
            let _from_model = gui::watch(move || open.get(), move |v, _| shown.set(v.unwrap_or(false)));
            let trigger = trigger.unwrap_or_else(|| flag(c));
            dialog(DialogSize::Md, "Report this response", move |p| {
                p.named("report-dialog")
                    .description("Reports go to a person, not back to the model.")
                    .child(form(c, data, latest))
            })
            .trigger(trigger)
            .open(shown)
            .on_open_change(move |v: bool| {
                open.set(v);
                shown.set(open.get_untracked().unwrap_or(v));
            })
            .into_element()
        })
        .into_element()
    }
}

/// The flag button.
fn flag(c: ChatcnHandle) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .aria_label(Some("Report this response".to_owned()))
        .child(glyph(crate::chat_layouts::glyphs::flag(), 14.0))
        .into_div()
        .named("report-dialog-trigger")
        .text_color(move || c.get().fg_subtle)
}

/// The form or the receipt: one opening's state, made as the panel's content mounts.
fn form(c: ChatcnHandle, data: Computed<ReportDialogProps>, latest: Latest<ReportDialogProps>) -> Element {
    once::component(move || {
        let category: Signal<Option<String>> = Signal::new(None);
        let selection_only = Signal::new(data.with_untracked(|p| p.split().is_some()));
        let note = Signal::new(String::new());
        let sent: Signal<Pending<ReportReceipt>> = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let press = OnePress::new(|| ());
        let has_selection = Computed::new(move || data.with(|p| p.split().is_some()));
        // A category no longer offered is no longer picked.
        let _cats = gui::watch(
            move || data.with(|p| p.categories.iter().map(|k| k.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                if category.with_untracked(|c| c.as_ref().is_some_and(|c| !ids.contains(c))) {
                    category.set(None);
                }
            },
        );
        let _limit = gui::watch(
            move || data.with(|p| p.max_note),
            move |&max, _| {
                let cut = note.with_untracked(|n| clamp_note(n, max));
                if note.with_untracked(|n| *n != cut) {
                    note.set(cut);
                }
            },
        );
        let excerpt_only = move || selection_only.get() && has_selection.get();
        let send = move || {
            let Some(cat) = category.get_untracked() else { return };
            if sent.with_untracked(|s| s.busy() || matches!(s, Pending::Done(_))) {
                return;
            }
            let only = gui::untrack(excerpt_only);
            let request = data.with_untracked(|p| ReportRequest {
                category: cat,
                excerpt: if only {
                    p.split().map(|(_, s, _)| s).unwrap_or_else(|| p.response.clone())
                } else {
                    p.response.clone()
                },
                selection_only: only,
                note: note.with_untracked(|n| clamp_note(n, p.max_note)),
            });
            press.run(move || {
                let reply = Reply::start(sent, attempts);
                match latest.now(|p| p.on_submit.clone()) {
                    Some(f) => {
                        f.call((request, reply));
                    }
                    None => reply.done(ReportReceipt::default()),
                }
            });
        };
        col(0.0).child(dynamic_view(
            move || matches!(sent.get(), Pending::Done(_)),
            move |&done| {
                if done {
                    receipt(c, sent).into_element()
                } else {
                    fields(c, data, category, selection_only, has_selection, note, sent, send).into_element()
                }
            },
        ))
    })
    .into_element()
}

#[expect(
    clippy::too_many_arguments,
    reason = "one opening's state, passed whole to the form that edits it"
)]
fn fields(
    c: ChatcnHandle,
    data: Computed<ReportDialogProps>,
    category: Signal<Option<String>>,
    selection_only: Signal<bool>,
    has_selection: Computed<bool>,
    note: Signal<String>,
    sent: Signal<Pending<ReportReceipt>>,
    send: impl Fn() + Copy + 'static,
) -> Div {
    let busy = move || sent.with(Pending::busy);
    let count = move || {
        let max = data.with(|p| p.max_note);
        format!("{} / {max}", note.with(|n| n.chars().count()))
    };
    col(16.0)
        .named("report-dialog-form")
        .child(categories(c, data, category))
        .child(
            col(8.0)
                .child(
                    row(8.0)
                        .justify_content(Justify::Between)
                        .child(text("What gets sent").font_weight(600).text_size(13.0))
                        .child(show(
                            move || has_selection.get(),
                            move || {
                                crate::observability::parts::segmented(
                                    c,
                                    "report-dialog-scope",
                                    "What gets sent",
                                    vec![("Selection", true), ("Whole response", false)],
                                    move || selection_only.get(),
                                    move |v| selection_only.set(v),
                                )
                            },
                        )),
                )
                .child(excerpt(c, data, move || selection_only.get() && has_selection.get())),
        )
        .child(
            col(6.0)
                .child(
                    text("Note")
                        .font_weight(600)
                        .text_size(13.0)
                        .span(span(" (optional)").font_weight(400).text_color(c.get().fg_muted)),
                )
                .child(
                    shadcn::textarea()
                        .named("report-dialog-note")
                        .model(note)
                        .on_change(gui::Callback::new(move |v: String| {
                            let cut = clamp_note(&v, data.with_untracked(|p| p.max_note));
                            if cut != v {
                                note.set(cut);
                            }
                        }))
                        .placeholder("What is wrong with it")
                        .map(move |t| t.aria_label("Note").aria_description(count)),
                )
                .child(
                    text_bound(count)
                        .named("report-dialog-count")
                        .aria_live(Live::Polite)
                        .text_align(TextAlign::Right)
                        .text_size(11.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || sent.with(|s| s.error().is_some()),
            move || {
                row(6.0)
                    .named("report-dialog-error")
                    .role(Role::Alert)
                    .text_size(13.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(glyph(Icon::CircleAlert, 14.0))
                    .child(text_bound(move || sent.with(Pending::error).unwrap_or_default()))
            },
        ))
        .child(
            row(8.0).justify_content(Justify::End).padding_top(4.0).child(
                button(ButtonVariant::Default, ButtonSize::Default)
                    .disabled(move || category.with(Option::is_none) || busy())
                    .child(text_bound(move || {
                        if busy() { "Sending" } else { "Send report" }.to_owned()
                    }))
                    .into_div()
                    .named("report-dialog-send")
                    .on_click(move |_| send()),
            ),
        )
}

/// The categories as a radio group.
fn categories(c: ChatcnHandle, data: Computed<ReportDialogProps>, category: Signal<Option<String>>) -> Element {
    // The group's rows are fixed when it is built: a new set of categories builds a new group.
    dynamic_view(
        move || data.with(|p| p.categories.clone()),
        move |cats: &Vec<ReportCategory>| {
            let mut group = shadcn::radio_group().named("report-dialog-categories").model(category);
            for k in cats.clone() {
                group = group.item(k.id.clone(), move |control, _| {
                    row(10.0).align_items(Align::Start).padding_y(4.0).child(control).child(
                        col(2.0)
                            .child(text(k.label.clone()).font_weight(600).text_size(13.0))
                            .children(
                                k.description
                                    .clone()
                                    .map(|d| text(d).text_size(12.0).text_color(move || c.get().fg_muted)),
                            ),
                    )
                });
            }
            div()
                .role(Role::RadioGroup)
                .aria_label("Category")
                .child(group)
                .into_element()
        },
    )
    .into_element()
}

/// The response with the reported words in ink and underlined and the rest in gray; or the whole response in ink.
fn excerpt(c: ChatcnHandle, data: Computed<ReportDialogProps>, only: impl Fn() -> bool + Copy + 'static) -> Div {
    div()
        .named("report-dialog-excerpt")
        .padding_left(12.0)
        .border_left(2.0)
        .border_color(move || c.get().border)
        .text_size(13.0)
        .child(dynamic_view(
            move || {
                (
                    data.with(ReportDialogProps::split),
                    only(),
                    data.with(|p| p.response.clone()),
                )
            },
            move |(split, only, response)| match (split, only) {
                (Some((before, sel, after)), true) => text("")
                    .named("report-dialog-selection")
                    .text_color(move || c.get().fg_subtle)
                    .span(before.clone())
                    .span(span(sel.clone()).underline(true).text_color(move || c.get().fg))
                    .span(after.clone())
                    .into_element(),
                _ => text(response.clone()).text_color(move || c.get().fg).into_element(),
            },
        ))
}

/// The receipt: sent, with the reference.
fn receipt(c: ChatcnHandle, sent: Signal<Pending<ReportReceipt>>) -> Div {
    let reference = move || {
        sent.with(|s| match s {
            Pending::Done(r) => r.reference.clone(),
            _ => String::new(),
        })
    };
    col(8.0)
        .named("report-dialog-receipt")
        .role(Role::Status)
        .aria_live(Live::Polite)
        .child(
            row(8.0)
                .child(
                    div()
                        .text_color(move || c.get().status.green.fg)
                        .child(glyph(Icon::CircleCheck, 16.0)),
                )
                .child(text("Report sent").font_weight(600).text_size(14.0)),
        )
        .child(
            text("A person reviews it. You can close this now.")
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || !reference().is_empty(),
            move || {
                text_bound(move || format!("Reference {}", reference()))
                    .named("report-dialog-reference")
                    .font_family(c.mono())
                    .text_size(12.0)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_splits_the_response_where_it_is() {
        let p = ReportDialogProps::new("Cold brew keeps. A study found X, so drink.")
            .selection(Some("A study found X".to_owned()));
        assert_eq!(
            p.split(),
            Some((
                "Cold brew keeps. ".to_owned(),
                "A study found X".to_owned(),
                ", so drink.".to_owned()
            ))
        );
        assert_eq!(p.clone().selection(Some("missing".to_owned())).split(), None);
        assert_eq!(p.selection(Some(String::new())).split(), None);
    }

    #[test]
    fn the_note_clamps_by_characters() {
        assert_eq!(clamp_note("héllo", 2), "hé");
        assert_eq!(clamp_note("ok", 500), "ok");
    }
}
