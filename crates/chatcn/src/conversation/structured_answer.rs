//! Structured answer (Pro): an answer laid out like a magazine page. The one line answer as a heading, two to four
//! key facts between hairlines (a label, a tabular figure with a quieter unit, a one line note), the prose, then the
//! follow ups ([`crate::conversation::follow_ups`], with its streaming placeholders).
//!
//! Facts sit in two columns on a narrow answer and in one row from 520 px of its own width, divided by hairlines, never boxed. A fact
//! without its value yet holds skeleton bars at the final size, so a figure settles in place (fading in over
//! 150 ms) while the prose streams below without moving. A reply that stops says so under the prose with Retry
//! response; everything above stays.
//!
//! The answer is an `article` named by its title, the facts a description list; skeletons are hidden from the
//! reader.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::style::{Track, Tracks};
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::follow_ups::{FollowUp, FollowUpsProps, follow_ups};
use crate::conversation::parts::call;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// From this width of the answer itself the facts sit in one row. The page's 640 px is a window width; inside a
/// thread's padding that leaves an answer of about 520 px, where four cells still hold a figure (130 px each).
const ONE_ROW_FROM: f32 = 520.0;

/// A key fact: its label, its figure (`None` while it is still coming), a unit and a note.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct StructuredFact {
    /// What it is, as "Studio rent".
    pub label: String,
    /// The figure, as "€1,850"; `None` holds a skeleton.
    pub value: Option<String>,
    /// A quieter unit after it, as "a month".
    pub unit: Option<String>,
    /// A one line note under it.
    pub note: Option<String>,
}

impl StructuredFact {
    /// A fact labelled `label` whose value is still coming.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// The fact `label` with its `value`.
    pub fn of(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(label).value(Some(value.into()))
    }

    setters!(value: Option<String>, unit: Option<String>, note: Option<String>);
}

/// Where the answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StructuredStatus {
    /// Still being written.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Stopped before it finished.
    Error,
}

/// Every string the answer says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StructuredAnswerLabels {
    /// What a stopped answer says.
    pub error: String,
    /// "Retry response".
    pub retry: String,
    /// The follow ups' heading, "Related".
    pub related: String,
}

impl Default for StructuredAnswerLabels {
    fn default() -> Self {
        Self {
            error: "The answer stopped before it finished. Retry to write the rest.".to_owned(),
            retry: "Retry response".to_owned(),
            related: "Related".to_owned(),
        }
    }
}

impl StructuredAnswerLabels {
    setters!(error: String, retry: String, related: String);
}

/// A structured answer.
#[must_use = "a structured answer does nothing until it is placed"]
pub struct StructuredAnswer {
    title: Value<Option<String>>,
    facts: Value<Vec<StructuredFact>>,
    follow_ups: Value<Vec<FollowUp>>,
    on_follow_up: Option<Callback<String>>,
    status: Value<StructuredStatus>,
    expected_follow_ups: usize,
    error_text: Option<String>,
    on_retry: Option<Callback<()>>,
    labels: StructuredAnswerLabels,
    body: Vec<Element>,
}

/// An empty structured answer; give it a title, facts, prose and follow ups.
pub fn structured_answer() -> StructuredAnswer {
    StructuredAnswer {
        title: Value::Fixed(None),
        facts: Value::Fixed(Vec::new()),
        follow_ups: Value::Fixed(Vec::new()),
        on_follow_up: None,
        status: Value::Fixed(StructuredStatus::Done),
        expected_follow_ups: 3,
        error_text: None,
        on_retry: None,
        labels: StructuredAnswerLabels::default(),
        body: Vec::new(),
    }
}

impl StructuredAnswer {
    /// The answer in one line (a value or a closure).
    pub fn title<M>(mut self, title: impl IntoValue<Option<String>, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// The key facts, two to four (a value or a closure).
    pub fn facts<M>(mut self, facts: impl IntoValue<Vec<StructuredFact>, M>) -> Self {
        self.facts = facts.into_value();
        self
    }

    /// Where to go next (a value or a closure).
    pub fn follow_ups<M>(mut self, items: impl IntoValue<Vec<FollowUp>, M>) -> Self {
        self.follow_ups = items.into_value();
        self
    }

    /// Sends a follow up's text.
    pub fn on_follow_up(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_follow_up = Some(Callback::new(f));
        self
    }

    /// Where the answer is (a value or a closure).
    pub fn status<M>(mut self, status: impl IntoValue<StructuredStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Follow up rows to hold room for while streaming (default 3).
    pub fn expected_follow_ups(mut self, n: usize) -> Self {
        self.expected_follow_ups = n;
        self
    }

    /// What a stopped answer says, in place of the labels' `error`.
    pub fn error_text(mut self, words: impl Into<String>) -> Self {
        self.error_text = Some(words.into());
        self
    }

    /// Asked to write the rest; shows Retry response when stopped.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: StructuredAnswerLabels) -> Self {
        self.labels = labels;
        self
    }

    /// The prose, as many children as it takes.
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.body.push(el.into_element());
        self
    }
}

/// A skeleton bar `w` by `h`.
fn bar(c: ChatcnHandle, w: f32, h: f32) -> gui::Div {
    div()
        .width(w)
        .height(h)
        .radius(h / 2.0)
        .background(move || c.get().fill_active)
}

impl IntoElement for StructuredAnswer {
    fn into_element(self) -> Element {
        let Self {
            title,
            facts,
            follow_ups: items,
            on_follow_up,
            status,
            expected_follow_ups,
            error_text,
            on_retry,
            labels,
            body,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let t1 = title.clone();
            let heading = Computed::new(move || crate::read(&t1));
            let f1 = facts.clone();
            let facts = Computed::new(move || crate::read(&f1));
            let s1 = status.clone();
            let status = Computed::new(move || crate::read(&s1));
            let width = Signal::new(0.0_f32);
            let columns = Computed::new(move || {
                let n = facts.with(Vec::len).max(1);
                if width.get() >= ONE_ROW_FROM {
                    n.min(4)
                } else {
                    n.min(2)
                }
            });
            let title_el = show(
                move || heading.with(Option::is_some),
                move || {
                    text_bound(move || heading.get().unwrap_or_default())
                        .named("structured-answer-title")
                        .role(Role::Heading)
                        .aria_level(2_usize)
                        .text_size(20.0)
                        .line_height(LineHeight::Px(28.0))
                        .font_weight(600)
                        .tracking(-0.01)
                        .text_color(move || c.get().fg)
                },
            );
            let grid = show(
                move || facts.with(|f| !f.is_empty()),
                move || {
                    div()
                        .named("structured-answer-facts")
                        .role(Role::DescriptionList)
                        .display(Display::Grid)
                        .grid_columns(move || Tracks::repeat(columns.get(), Track::Fr(1.0)))
                        .margin_top(move || if heading.with(Option::is_some) { 16.0 } else { 0.0 })
                        .border_top(1.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .on_measured(move |gui::Placed { bounds: b, .. }| {
                            if (width.get_untracked() - b.width).abs() > 0.5 {
                                width.set(b.width);
                            }
                        })
                        .child(each(
                            move || facts.get().into_iter().enumerate().collect::<Vec<_>>(),
                            |(i, _): &(usize, StructuredFact)| *i,
                            move |row| fact_cell(c, row, columns),
                        ))
                },
            );
            let prose = div()
                .named("structured-answer-body")
                .min_width(0.0)
                .margin_top(20.0)
                .text_size(15.0)
                .line_height(LineHeight::Px(24.0))
                .text_color(move || c.get().fg)
                .children(body);
            let (retry_label, err) = (labels.retry.clone(), error_text.unwrap_or_else(|| labels.error.clone()));
            let stopped = show(
                move || status.get() == StructuredStatus::Error,
                move || {
                    let on_retry = on_retry.clone();
                    let retry_label = retry_label.clone();
                    div()
                        .named("structured-answer-error")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .margin_top(12.0)
                        .child(
                            div()
                                .role(Role::Alert)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .column_gap(6.0)
                                .text_size(13.0)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    icon(Icon::CircleAlert)
                                        .aria_hidden(true)
                                        .flex_shrink(0.0)
                                        .text_color(move || c.get().status.red.fg),
                                )
                                .child(text(err.clone())),
                        )
                        .children(on_retry.map(|f| {
                            button(ButtonVariant::Outline, ButtonSize::Xs)
                                .named("structured-answer-retry")
                                .icon_start(icon(Icon::RotateCcw))
                                .child(retry_label)
                                .on_click(move |_| call(Some(&f), ()))
                        }))
                },
            );
            let send = on_follow_up.clone();
            let related = follow_ups(
                FollowUpsProps::new(move || crate::read(&items))
                    .label(labels.related.clone())
                    .expected(expected_follow_ups)
                    .streaming(move || status.get() == StructuredStatus::Streaming)
                    .on_select(move |text, _| call(send.as_ref(), text)),
            );
            div()
                .named("structured-answer")
                .role(Role::Article)
                .aria_label(move || heading.get())
                .aria_busy(move || status.get() == StructuredStatus::Streaming)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .max_width(680.0)
                .min_width(0.0)
                .child(title_el)
                .child(grid)
                .child(prose)
                .child(stopped)
                .child(div().margin_top(24.0).child(related))
        })
        .into_element()
    }
}

/// One fact: its label, its figure or the skeleton, its unit and note, with hairlines between cells.
fn fact_cell(
    c: ChatcnHandle,
    row: gui::component::Row<(usize, StructuredFact), usize>,
    columns: Computed<usize>,
) -> gui::Div {
    let i = row.key();
    let first_in_row = move || i.checked_rem(columns.get().max(1)) == Some(0);
    let below_first = move || i >= columns.get();
    let has_value = move || row.with_item(|(_, f)| f.value.is_some());
    div()
        .named("structured-answer-fact")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .min_width(0.0)
        .padding_y(12.0)
        .padding_right(16.0)
        .padding_left(move || if first_in_row() { 0.0 } else { 16.0 })
        .border_left(move || if first_in_row() { 0.0 } else { 1.0 })
        .border_top(move || if below_first() { 1.0 } else { 0.0 })
        .border_color(move || c.get().border)
        .child(
            text_bound(move || row.with_item(|(_, f)| f.label.clone()))
                .role(Role::Term)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .text_color(move || c.get().fg_subtle)
                .truncate(true),
        )
        .child(
            div()
                .role(Role::Definition)
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Baseline)
                .column_gap(4.0)
                .min_height(28.0)
                .child(show(has_value, move || {
                    text_bound(move || row.with_item(|(_, f)| f.value.clone().unwrap_or_default()))
                        .named("structured-answer-value")
                        .text_size(18.0)
                        .line_height(LineHeight::Px(28.0))
                        .font_weight(500)
                        .tracking(-0.01)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg)
                        .animation(motion::fade_in(motion::FAST))
                }))
                .child(show(
                    move || row.with_item(|(_, f)| f.value.is_some() && f.unit.is_some()),
                    move || {
                        text_bound(move || row.with_item(|(_, f)| f.unit.clone().unwrap_or_default()))
                            .text_size(13.0)
                            .text_color(move || c.get().fg_subtle)
                            .animation(motion::fade_in(motion::FAST))
                    },
                ))
                .child(show(
                    move || !has_value(),
                    move || {
                        div()
                            .named("structured-answer-skeleton")
                            .aria_hidden(true)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(6.0)
                            .padding_top(6.0)
                            .child(bar(c, 80.0, 10.0))
                            .child(bar(c, 76.0, 6.0))
                    },
                )),
        )
        .child(show(
            move || row.with_item(|(_, f)| f.note.is_some()),
            move || {
                text_bound(move || row.with_item(|(_, f)| f.note.clone().unwrap_or_default()))
                    .role(Role::Definition)
                    .text_size(12.0)
                    .line_height(LineHeight::Px(16.0))
                    .text_color(move || c.get().fg_subtle)
                    .line_clamp(2)
            },
        ))
}
