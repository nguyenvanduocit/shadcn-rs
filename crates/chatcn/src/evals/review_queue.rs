//! Review queue: a person labels model answers one at a time. G, B, F and S label the item in view (good, bad,
//! flagged, skipped) and move to the next unlabeled one; Z undoes the last label. Every shortcut is also a button,
//! the progress is a polite live region, and the keys work while focus is anywhere inside the queue.
//!
//! The labels are controlled (`labels` with `on_label`) or kept by the queue (`default_labels`). The item in view is
//! remembered by its id, so items arriving or leaving never move it to a different answer.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::review_parts::{kbd_hint, tone_of};
use crate::data::DataTone;
use crate::data::parts::{fl, now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// An answer to label.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ReviewItem {
    /// Stable id; the label and the position are kept by it.
    pub id: String,
    /// What the model was asked.
    pub input: String,
    /// What it answered.
    pub output: String,
    /// One line about where it came from (a dataset, a run).
    pub meta: Option<String>,
}

impl ReviewItem {
    /// Item `id` asking `input`, answered `output`.
    #[must_use]
    pub fn new(id: impl Into<String>, input: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input: input.into(),
            output: output.into(),
            meta: None,
        }
    }
    setters!(meta: Option<String>);
}

/// A label a reviewer gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReviewLabel {
    /// The answer is right (G).
    Good,
    /// The answer is wrong (B).
    Bad,
    /// Needs a second look (F).
    Flag,
    /// Passed over for now (S).
    Skip,
}

impl ReviewLabel {
    /// Every label in button order.
    pub const ALL: [Self; 4] = [Self::Good, Self::Bad, Self::Flag, Self::Skip];

    /// Its button word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Bad => "Bad",
            Self::Flag => "Flag",
            Self::Skip => "Skip",
        }
    }

    /// The key that gives it.
    #[must_use]
    pub const fn key(self) -> char {
        match self {
            Self::Good => 'g',
            Self::Bad => 'b',
            Self::Flag => 'f',
            Self::Skip => 's',
        }
    }

    /// How a count of it reads (`2 flagged`).
    const fn past(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Bad => "bad",
            Self::Flag => "flagged",
            Self::Skip => "skipped",
        }
    }

    const fn tone(self) -> DataTone {
        match self {
            Self::Good => DataTone::Good,
            Self::Bad => DataTone::Bad,
            Self::Flag => DataTone::Warn,
            Self::Skip => DataTone::Neutral,
        }
    }

    const fn glyph(self) -> Icon {
        match self {
            Self::Good => Icon::Check,
            Self::Bad => Icon::X,
            Self::Flag => Icon::TriangleAlert,
            Self::Skip => Icon::ArrowRight,
        }
    }

    fn from_key(c: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|l| c.eq_ignore_ascii_case(&l.key().to_string()))
    }
}

/// A review queue's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ReviewQueueProps {
    /// The queue.
    pub items: Vec<ReviewItem>,
    /// The labels by item id, controlled; `None` lets the queue keep them.
    pub labels: Option<Vec<(String, ReviewLabel)>>,
    /// The first labels when the queue keeps them.
    pub default_labels: Vec<(String, ReviewLabel)>,
    /// Told each label as `(id, label)`; `None` clears it (an undo).
    pub on_label: Option<Callback<(String, Option<ReviewLabel>)>>,
    /// The heading.
    pub title: String,
}

impl ReviewQueueProps {
    setters!(items: Vec<ReviewItem>, labels: Option<Vec<(String, ReviewLabel)>>, default_labels: Vec<(String, ReviewLabel)>, title: String);

    /// Tell `f` each label.
    #[must_use]
    pub fn on_label(mut self, f: impl Fn((String, Option<ReviewLabel>)) + 'static) -> Self {
        self.on_label = Some(Callback::new(f));
        self
    }
}

fn label_in(labels: &[(String, ReviewLabel)], id: &str) -> Option<ReviewLabel> {
    labels.iter().find(|(k, _)| k == id).map(|(_, l)| *l)
}

/// The first unlabeled item after `from` (wrapping), or the first unlabeled one when `from` is gone.
fn next_open(items: &[ReviewItem], labels: &[(String, ReviewLabel)], from: Option<&str>) -> Option<String> {
    let start = from
        .and_then(|id| items.iter().position(|i| i.id == id))
        .map_or(0, |p| p.saturating_add(1));
    let n = items.len();
    (0..n)
        .filter_map(|k| items.get(start.saturating_add(k).checked_rem(n).unwrap_or(0)))
        .find(|i| label_in(labels, &i.id).is_none())
        .map(|i| i.id.clone())
}

/// One label the queue gave: the item, what it had before and what it got.
type Given = (String, Option<ReviewLabel>, ReviewLabel);

/// A review queue.
#[must_use]
pub fn review_queue<M>(props: impl IntoValue<ReviewQueueProps, M>) -> Element {
    let source: Value<ReviewQueueProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local: Signal<Vec<(String, ReviewLabel)>> =
            Signal::new(gui::untracked(|| data.with(|p| p.default_labels.clone())));
        let labels = Computed::new(move || data.with(|p| p.labels.clone()).unwrap_or_else(|| local.get()));
        // The item the reviewer chose, by id; `None` follows the first unlabeled one.
        let chosen: Signal<Option<String>> = Signal::new(None);
        // The item in view: the chosen one while it exists, else the first unlabeled one; `None` when all are done.
        let current = Computed::new(move || {
            data.with(|p| {
                let picked = chosen
                    .with(|c| c.clone())
                    .filter(|id| p.items.iter().any(|i| i.id == *id));
                picked.or_else(|| labels.with(|l| next_open(&p.items, l, None)))
            })
        });
        let history: Signal<Vec<Given>> = Signal::new(Vec::new());
        let s1 = source;
        let set = move |id: &str, to: Option<ReviewLabel>| {
            let p = now(&s1);
            if p.labels.is_none() {
                local.update(|l| {
                    l.retain(|(k, _)| k != id);
                    if let Some(to) = to {
                        l.push((id.to_owned(), to));
                    }
                });
            }
            if let Some(f) = p.on_label {
                let _ = f.call((id.to_owned(), to));
            }
        };
        let give = {
            let set = set.clone();
            move |label: ReviewLabel| {
                let Some(id) = current.get_untracked() else {
                    return;
                };
                let before = labels.with_untracked(|l| label_in(l, &id));
                set(&id, Some(label));
                history.update(|h| h.push((id.clone(), before, label)));
                // Move on from what the labels are now (a controlled owner may not have taken it yet).
                let mut after = labels.get_untracked();
                after.retain(|(k, _)| *k != id);
                after.push((id.clone(), label));
                let next = data.with_untracked(|p| next_open(&p.items, &after, Some(&id)));
                chosen.set(next);
            }
        };
        let undo: Rc<dyn Fn()> = Rc::new(move || {
            // The newest label that still stands: one changed since (or an item gone) is not undone twice.
            while let Some((id, before, given)) = history.with_untracked(|h| h.last().cloned()) {
                history.update(|h| {
                    h.pop();
                });
                let exists = data.with_untracked(|p| p.items.iter().any(|i| i.id == id));
                if exists && labels.with_untracked(|l| label_in(l, &id)) == Some(given) {
                    set(&id, before);
                    chosen.set(Some(id));
                    return;
                }
            }
        });
        let can_undo = Computed::new(move || {
            history.with(|h| {
                h.iter()
                    .any(|(id, _, given)| labels.with(|l| label_in(l, id)) == Some(*given))
            })
        });
        let step = move |by: isize| {
            data.with_untracked(|p| {
                let n = p.items.len();
                if n == 0 {
                    return;
                }
                let at = current
                    .get_untracked()
                    .and_then(|id| p.items.iter().position(|i| i.id == id))
                    .unwrap_or(n);
                let to = if by < 0 {
                    at.checked_sub(1)
                        .unwrap_or(n.saturating_sub(1))
                        .min(n.saturating_sub(1))
                } else if at >= n.saturating_sub(1) {
                    0
                } else {
                    at.saturating_add(1)
                };
                chosen.set(p.items.get(to).map(|i| i.id.clone()));
            });
        };
        let give_key = give.clone();
        let (undo_key, undo_open, undo_done) = (undo.clone(), undo.clone(), undo);
        let i = Interaction::new();
        div()
            .named("review-queue")
            .interaction(i)
            .role(Role::Region)
            .focusable()
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .aria_label(move || {
                Some(data.with(|p| {
                    if p.title.is_empty() {
                        "Review queue".to_owned()
                    } else {
                        p.title.clone()
                    }
                }))
            })
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .on_key_down(move |ev| {
                let m = ev.modifiers;
                if m.control || m.command || m.alt {
                    return false;
                }
                let Some(t) = ev.text.as_deref() else {
                    return false;
                };
                if t.eq_ignore_ascii_case("z") {
                    undo_key();
                    return true;
                }
                match ReviewLabel::from_key(t) {
                    Some(l) if current.get_untracked().is_some() => {
                        give_key(l);
                        true
                    }
                    _ => false,
                }
            })
            .child(header(c, data, labels, current))
            .child(
                show(
                    move || current.with(Option::is_some),
                    move || {
                        let give = give.clone();
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(14.0)
                            .child(item_view(c, data, labels, current))
                            .child(actions(c, give, undo_open.clone(), step, can_undo))
                    },
                )
                .or_else(move || finished(c, data, labels, undo_done.clone(), can_undo, chosen)),
            )
            .into_element()
    })
    .into_element()
}

/// Counts per label over the items that exist.
fn counts(items: &[ReviewItem], labels: &[(String, ReviewLabel)]) -> [usize; 4] {
    let mut out = [0_usize; 4];
    for it in items {
        if let Some(l) = label_in(labels, &it.id)
            && let Some(slot) = ReviewLabel::ALL
                .iter()
                .position(|x| *x == l)
                .and_then(|k| out.get_mut(k))
        {
            *slot = slot.saturating_add(1);
        }
    }
    out
}

fn header(
    c: ChatcnHandle,
    data: Computed<ReviewQueueProps>,
    labels: Computed<Vec<(String, ReviewLabel)>>,
    current: Computed<Option<String>>,
) -> Div {
    let tally = Computed::new(move || data.with(|p| labels.with(|l| counts(&p.items, l))));
    let total = move || data.with(|p| p.items.len());
    let done = move || tally.with(|t| t.iter().sum::<usize>());
    let position =
        move || current.with(|id| data.with(|p| id.as_ref().and_then(|id| p.items.iter().position(|i| i.id == *id))));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .gap(12.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.title.is_empty() {
                                "Review queue".to_owned()
                            } else {
                                p.title.clone()
                            }
                        })
                    })
                    .role(Role::Heading)
                    .text_size(14.0)
                    .font_weight(600)
                    .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || format!("{} of {} labeled", done(), total()))
                        .named("review-queue-progress")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            // The share of each label, in item order; hidden: the words above carry it.
            div()
                .named("review-queue-bar")
                .aria_hidden(true)
                .display(Display::Flex)
                .height(6.0)
                .radius(999.0)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .children(ReviewLabel::ALL.into_iter().enumerate().map(move |(k, l)| {
                    div()
                        .height(6.0)
                        .flex_shrink(0.0)
                        .width(move || {
                            let n = tally.with(|t| t.get(k).copied().unwrap_or(0));
                            let share = fl(n) / fl(total().max(1));
                            pct(px32(share * 100.0))
                        })
                        .background(move || tone_of(c, l.tone()))
                })),
        )
        .child(show(
            move || position().is_some(),
            move || {
                text_bound(move || format!("Item {} of {}", position().map_or(0, |p| p.saturating_add(1)), total()))
                    .named("review-queue-position")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

fn item_view(
    c: ChatcnHandle,
    data: Computed<ReviewQueueProps>,
    labels: Computed<Vec<(String, ReviewLabel)>>,
    current: Computed<Option<String>>,
) -> Div {
    let item = Computed::new(move || {
        current
            .with(|id| data.with(|p| id.as_ref().and_then(|id| p.items.iter().find(|i| i.id == *id).cloned())))
            .unwrap_or_default()
    });
    let given = Computed::new(move || item.with(|it| labels.with(|l| label_in(l, &it.id))));
    let section = move |label: &'static str, body: Element| {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(4.0)
            .child(
                text(label)
                    .text_size(11.0)
                    .font_weight(500)
                    .text_color(move || c.get().fg_subtle),
            )
            .child(body)
    };
    div()
        .named("review-queue-item")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .gap(8.0)
                .child(
                    text_bound(move || item.with(|it| it.meta.clone().unwrap_or_default()))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || given.with(Option::is_some),
                    move || {
                        let l = move || given.get().unwrap_or(ReviewLabel::Skip);
                        div()
                            .named("review-queue-given")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .padding_x(8.0)
                            .height(22.0)
                            .radius(999.0)
                            .background(move || tone_of(c, l().tone()).opacity(0.14))
                            .text_size(12.0)
                            .text_color(move || c.get().fg)
                            .child(text_bound(move || format!("Labeled {}", l().past())))
                    },
                )),
        )
        .child(section(
            "Input",
            text_bound(move || item.with(|it| it.input.clone()))
                .named("review-queue-input")
                .text_size(13.0)
                .text_color(move || c.get().fg)
                .into_element(),
        ))
        .child(section(
            "Output",
            div()
                .padding(12.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().inset)
                .child(
                    text_bound(move || item.with(|it| it.output.clone()))
                        .named("review-queue-output")
                        .text_size(13.0)
                        .line_height(1.55)
                        .text_color(move || c.get().fg),
                )
                .into_element(),
        ))
}

fn actions(
    c: ChatcnHandle,
    give: impl Fn(ReviewLabel) + Clone + 'static,
    undo: Rc<dyn Fn()>,
    step: impl Fn(isize) + Copy + 'static,
    can_undo: Computed<bool>,
) -> Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(8.0)
        .children(ReviewLabel::ALL.into_iter().map(move |l| {
            let give = give.clone();
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("review-queue-label")
                .aria_label(format!("{}, key {}", l.word(), l.key().to_ascii_uppercase()))
                .child(
                    icon(l.glyph())
                        .aria_hidden(true)
                        .text_color(move || tone_of(c, l.tone())),
                )
                .child(l.word())
                .child(kbd_hint(c, l.key().to_ascii_uppercase()))
                .on_click(move |_| give(l))
        }))
        .child(div().flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("review-queue-undo")
                .aria_label("Undo, key Z")
                .child(icon(Icon::RotateCcw).aria_hidden(true))
                .child("Undo")
                .child(kbd_hint(c, 'Z'))
                .into_div()
                .unavailable(move || !can_undo.get())
                .on_click(move |_| {
                    if can_undo.get_untracked() {
                        undo();
                    }
                }),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                .named("review-queue-previous")
                .aria_label("Previous item")
                .child(icon(Icon::ChevronLeft).aria_hidden(true))
                .on_click(move |_| step(-1)),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                .named("review-queue-next")
                .aria_label("Next item")
                .child(icon(Icon::ChevronRight).aria_hidden(true))
                .on_click(move |_| step(1)),
        )
}

fn finished(
    c: ChatcnHandle,
    data: Computed<ReviewQueueProps>,
    labels: Computed<Vec<(String, ReviewLabel)>>,
    undo: Rc<dyn Fn()>,
    can_undo: Computed<bool>,
    chosen: Signal<Option<String>>,
) -> Div {
    let tally = Computed::new(move || data.with(|p| labels.with(|l| counts(&p.items, l))));
    let summary = move || {
        let parts: Vec<String> = tally.with(|t| {
            ReviewLabel::ALL
                .iter()
                .zip(t.iter())
                .filter(|(_, n)| **n > 0)
                .map(|(l, n)| format!("{n} {}", l.past()))
                .collect()
        });
        if parts.is_empty() {
            "Nothing to label.".to_owned()
        } else {
            format!("{}.", parts.join(", "))
        }
    };
    div()
        .named("review-queue-finished")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_y(24.0)
        .child(
            icon(Icon::CircleCheck)
                .aria_hidden(true)
                .size(22.0)
                .text_color(move || c.get().status.green.fg),
        )
        .child(
            text_bound(move || {
                data.with(|p| {
                    if p.items.is_empty() {
                        "The queue is empty".to_owned()
                    } else {
                        "Queue finished".to_owned()
                    }
                })
            })
            .text_size(14.0)
            .font_weight(600)
            .text_color(move || c.get().fg),
        )
        .child(
            text_bound(summary)
                .named("review-queue-summary")
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .padding_top(4.0)
                .child(show(
                    move || can_undo.get(),
                    move || {
                        let undo = undo.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("review-queue-undo")
                            .aria_label("Undo, key Z")
                            .child(icon(Icon::RotateCcw).aria_hidden(true))
                            .child("Undo")
                            .on_click(move |_| undo())
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.items.is_empty()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("review-queue-restart")
                            .child("Review from the start")
                            .on_click(move |_| {
                                chosen.set(data.with_untracked(|p| p.items.first().map(|i| i.id.clone())))
                            })
                    },
                )),
        )
}
