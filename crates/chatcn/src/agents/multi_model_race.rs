//! Multi-model race: one prompt sent to several models at once, one lane each. A lane shows the model, a track
//! that grows as tokens arrive (scaled to the lane with the most output, or to `expected_tokens`), the last line
//! of its answer, its time, tokens and time to first token. Places come from the finish times; lanes keep the
//! order given, so nothing jumps while they race. The winner is marked by place, weight and a flag, never by colour
//! alone; a failed lane says so in words with its reason. When the first lane finishes, a polite live region names
//! it and its time, once. With `on_select` finished lanes get a pick button ("Use answer from Claude Sonnet 5.5"),
//! the picked one pressed.

use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, ComponentElement, Computed, Live, Role, Signal, Toggled, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::glyphs;
use crate::agents::parts::Latest;
use crate::conversation::{StreamingCaretProps, streaming_caret};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a lane is.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum RaceStatus {
    /// Sent, nothing back yet.
    #[default]
    Waiting,
    /// Tokens arriving.
    Streaming,
    /// Answered.
    Done,
    /// Failed, with the reason.
    Failed(String),
}

/// One model's lane.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RaceLane {
    /// Its id, sent to `on_select`.
    pub id: String,
    /// The model: "Claude Sonnet 5.5".
    pub model: String,
    /// A note on how it runs: "reasoning low".
    pub detail: Option<String>,
    /// Where it is.
    pub status: RaceStatus,
    /// Tokens so far.
    pub tokens: u64,
    /// Time since the prompt went out (the finish time once done).
    pub elapsed: Duration,
    /// Time to the first token.
    pub first_token: Option<Duration>,
    /// The answer so far.
    pub text: String,
}

impl RaceLane {
    /// Lane `id` for `model`, waiting.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            detail: None,
            status: RaceStatus::Waiting,
            tokens: 0,
            elapsed: Duration::ZERO,
            first_token: None,
            text: String::new(),
        }
    }

    setters!(
        detail: Option<String>,
        status: RaceStatus,
        tokens: u64,
        elapsed: Duration,
        first_token: Option<Duration>,
        text: String,
    );
}

/// Every string a race shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MultiModelRaceLabels {
    /// The pick button.
    pub use_answer: String,
    /// The pick button's name: `{model}` is the model.
    pub use_answer_from: String,
    /// Said once when the first lane finishes: `{model}` and `{time}`.
    pub finished_first: String,
    /// A lane with nothing yet.
    pub waiting: String,
    /// Before a failed lane's reason.
    pub failed: String,
    /// The place, `{n}` the ordinal: "1st".
    pub place: String,
    /// "{n} tokens".
    pub tokens: String,
    /// "first token {t}".
    pub first_token: String,
}

impl Default for MultiModelRaceLabels {
    fn default() -> Self {
        Self {
            use_answer: "Use answer".to_owned(),
            use_answer_from: "Use answer from {model}".to_owned(),
            finished_first: "{model} finished first in {time}".to_owned(),
            waiting: "Waiting for the first token".to_owned(),
            failed: "Failed".to_owned(),
            place: "{n}".to_owned(),
            tokens: "{n} tokens".to_owned(),
            first_token: "first token {t}".to_owned(),
        }
    }
}

/// What a multi-model race shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MultiModelRaceProps {
    /// One lane per model, in the order shown.
    pub lanes: Vec<RaceLane>,
    /// The tracks' scale; `None` is the lane with the most output.
    pub expected_tokens: Option<u64>,
    /// The last line of each answer. Default true.
    pub show_text: bool,
    /// Adds a pick button to finished lanes.
    pub on_select: Option<Callback<String>>,
    /// The picked lane, shown pressed.
    pub selected_id: Option<String>,
    /// Every string.
    pub labels: MultiModelRaceLabels,
}

impl MultiModelRaceProps {
    /// A race of `lanes`.
    #[must_use]
    pub fn new(lanes: Vec<RaceLane>) -> Self {
        Self {
            lanes,
            expected_tokens: None,
            show_text: true,
            on_select: None,
            selected_id: None,
            labels: MultiModelRaceLabels::default(),
        }
    }

    setters!(
        expected_tokens: Option<u64>,
        show_text: bool,
        selected_id: Option<String>,
        labels: MultiModelRaceLabels,
    );

    /// Set [`on_select`](Self::on_select): `f(lane id)`.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// Each finished lane's place, 1 for the fastest, by lane id; ties keep the given order.
    #[must_use]
    pub fn places(&self) -> Vec<(String, usize)> {
        let mut done: Vec<&RaceLane> = self.lanes.iter().filter(|l| l.status == RaceStatus::Done).collect();
        done.sort_by_key(|l| l.elapsed);
        done.into_iter()
            .enumerate()
            .map(|(i, l)| (l.id.clone(), i.saturating_add(1)))
            .collect()
    }

    fn scale(&self) -> u64 {
        self.expected_tokens
            .unwrap_or_else(|| self.lanes.iter().map(|l| l.tokens).max().unwrap_or(0))
            .max(1)
    }
}

/// "1st", "2nd", "3rd", "11th", "22nd".
#[must_use]
pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// "3.0 s".
#[must_use]
pub fn format_race_time(d: Duration) -> String {
    format!("{:.1} s", d.as_secs_f64())
}

/// A multi-model race showing `props` (a value, or a closure).
#[must_use]
pub fn multi_model_race<M>(props: impl IntoValue<MultiModelRaceProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let places = Computed::new(move || data.with(MultiModelRaceProps::places));
        // Said once per race: the first lane to finish. A race with no lane finished (run again) is a new one.
        let said: Signal<String> = Signal::new(String::new());
        let _first = gui::watch(
            move || {
                places.with(|p| p.first().map(|(id, _)| id.clone())).and_then(|id| {
                    data.with(|p| {
                        p.lanes.iter().find(|l| l.id == id).map(|l| {
                            p.labels
                                .finished_first
                                .replace("{model}", &l.model)
                                .replace("{time}", &format_race_time(l.elapsed))
                        })
                    })
                })
            },
            move |words, _| match words {
                Some(w) if said.with_untracked(String::is_empty) => said.set(w.clone()),
                Some(_) => {}
                None if !said.with_untracked(String::is_empty) => said.set(String::new()),
                None => {}
            },
        );
        div()
            .named("multi-model-race")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(
                text_bound(move || said.get())
                    .named("multi-model-race-live")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .position(Position::Absolute)
                    .width(0.0)
                    .height(0.0)
                    .overflow(Overflow::Hidden),
            )
            .child(
                div()
                    .role(Role::List)
                    .aria_label("Models")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(each(
                        move || data.with(|p| p.lanes.clone()),
                        |l: &RaceLane| l.id.clone(),
                        move |row| lane(c, latest, data, places, row),
                    )),
            )
    })
}

fn lane(
    c: ChatcnHandle,
    latest: Latest<MultiModelRaceProps>,
    data: Computed<MultiModelRaceProps>,
    places: Computed<Vec<(String, usize)>>,
    row: gui::component::Row<RaceLane, String>,
) -> gui::Div {
    let place = move || places.with(|p| p.iter().find(|(id, _)| *id == row.key()).map(|(_, n)| *n));
    let first = move || place() == Some(1);
    let status = move || row.with_item(|l| l.status.clone());
    let failed = move || matches!(status(), RaceStatus::Failed(_));
    let share = move || {
        let t = row.with_item(|l| l.tokens);
        let s = data.with(MultiModelRaceProps::scale);
        let permille = t.min(s).saturating_mul(1000).checked_div(s).unwrap_or(1000);
        f32::from(u16::try_from(permille).unwrap_or(1000)) / 1000.0
    };
    let label = move |f: fn(&MultiModelRaceLabels) -> &String| data.with(|p| f(&p.labels).clone());
    let picked = move || data.with(|p| p.selected_id.as_deref() == Some(row.key().as_str()));
    let model = move || row.with_item(|l| l.model.clone());
    div()
        .named("multi-model-race-lane")
        .role(Role::ListItem)
        .aria_label(move || {
            let mut words = vec![model()];
            if let Some(n) = place() {
                words.push(label(|l| &l.place).replace("{n}", &ordinal(n)));
            }
            words.push(match status() {
                RaceStatus::Waiting => label(|l| &l.waiting),
                RaceStatus::Streaming => format!("{} tokens", row.with_item(|l| l.tokens)),
                RaceStatus::Done => format_race_time(row.with_item(|l| l.elapsed)),
                RaceStatus::Failed(why) => format!("{}: {why}", label(|l| &l.failed)),
            });
            Some(words.join(", "))
        })
        .display(Display::Flex)
        .gap(16.0)
        .padding_y(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("multi-model-race-place")
                .width(36.0)
                .flex_shrink(0.0)
                .align_self(Align::Start)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .icon_size(13.0)
                .text_size(13.0)
                .font_weight(move || if first() { 600 } else { 400 })
                .text_color(move || if first() { c.get().fg } else { c.get().fg_muted })
                .child(text_bound(move || {
                    place()
                        .map(|n| label(|l| &l.place).replace("{n}", &ordinal(n)))
                        .unwrap_or_default()
                }))
                .child(show(first, || {
                    div().named("multi-model-race-flag").child(icon(glyphs::flag()))
                })),
        )
        .child(
            div()
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(8.0)
                        .child(
                            text_bound(model)
                                .named("multi-model-race-model")
                                .text_size(13.0)
                                .font_weight(move || if first() { 700 } else { 600 })
                                .truncate(true)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            text_bound(move || row.with_item(|l| l.detail.clone().unwrap_or_default()))
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(
                    div()
                        .named("multi-model-race-track")
                        .aria_hidden(true)
                        .height(4.0)
                        .radius(999.0)
                        .overflow(Overflow::Hidden)
                        .background(move || c.get().fill)
                        .child(
                            div()
                                .named("multi-model-race-fill")
                                .height(4.0)
                                .width(Length::Fraction(1.0))
                                .radius(999.0)
                                .background(move || {
                                    if failed() {
                                        c.get().status.red.fg
                                    } else if first() {
                                        c.get().fg
                                    } else {
                                        c.get().fg_muted
                                    }
                                })
                                .translate_x(move || Calc::fraction(share() - 1.0))
                                .transition(Properties::TRANSFORM)
                                .duration_ms(move || if motion::reduced() { 0.0 } else { 300.0 })
                                .ease(motion::EASE_OUT),
                        ),
                )
                .child(show(
                    move || data.with(|p| p.show_text) || failed() || status() == RaceStatus::Waiting,
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .min_width(0.0)
                            .child(
                                text_bound(move || match status() {
                                    RaceStatus::Waiting => label(|l| &l.waiting),
                                    RaceStatus::Failed(why) => format!("{}: {why}", label(|l| &l.failed)),
                                    RaceStatus::Streaming | RaceStatus::Done => row.with_item(|l| {
                                        l.text.lines().rfind(|s| !s.trim().is_empty()).unwrap_or("").to_owned()
                                    }),
                                })
                                .named("multi-model-race-text")
                                .truncate(true)
                                .text_size(12.0)
                                .text_color(move || {
                                    if failed() {
                                        c.get().status.red.fg
                                    } else {
                                        c.get().fg_muted
                                    }
                                }),
                            )
                            .child(show(
                                move || status() == RaceStatus::Streaming,
                                || streaming_caret(StreamingCaretProps::default()),
                            ))
                    },
                )),
        )
        .child(
            div()
                .flex_shrink(0.0)
                .width(110.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .gap(4.0)
                .text_size(11.0)
                .tabular_nums(true)
                .child(
                    text_bound(move || match status() {
                        RaceStatus::Waiting => String::new(),
                        _ => format_race_time(row.with_item(|l| l.elapsed)),
                    })
                    .named("multi-model-race-time")
                    .text_size(13.0)
                    .font_weight(600)
                    .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || label(|l| &l.tokens).replace("{n}", &row.with_item(|l| l.tokens).to_string()))
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    text_bound(move || {
                        row.with_item(|l| l.first_token)
                            .map(|t| label(|l| &l.first_token).replace("{t}", &format_race_time(t)))
                            .unwrap_or_default()
                    })
                    .text_color(move || c.get().fg_subtle),
                )
                .child(show(
                    move || status() == RaceStatus::Done && data.with(|p| p.on_select.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("multi-model-race-pick")
                            .into_div()
                            .margin_top(4.0)
                            .aria_label(move || Some(label(|l| &l.use_answer_from).replace("{model}", &model())))
                            .aria_pressed(move || Some(Toggled::from(picked())))
                            .background(move || picked().then(|| c.get().fill_active))
                            .on_click(move |_| {
                                if let Some(f) = latest.now(|p| p.on_select.clone()) {
                                    let _ = f.call(row.key());
                                }
                            })
                            .child(text_bound(move || label(|l| &l.use_answer)))
                    },
                )),
        )
}
