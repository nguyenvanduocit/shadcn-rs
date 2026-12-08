//! Turn latency bar.

use super::live_captions::{hint, ordered_ids, panel, status_text};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Div, Role, div};

/// A stage that contributes to a voice turn’s latency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyStage {
    /// Speech transcription stage.
    Transcriber,
    /// End-of-speech detection stage.
    Endpointing,
    /// Language model stage.
    Llm,
    /// Voice generation stage.
    Voice,
    /// Transport stage.
    Transport,
}

impl LatencyStage {
    fn names(self) -> &'static str {
        match self {
            Self::Transcriber => "Transcriber",
            Self::Endpointing => "Endpointing",
            Self::Llm => "Model",
            Self::Voice => "Voice",
            Self::Transport => "Transport",
        }
    }
}
const STAGES: [LatencyStage; 5] = [
    LatencyStage::Transcriber,
    LatencyStage::Endpointing,
    LatencyStage::Llm,
    LatencyStage::Voice,
    LatencyStage::Transport,
];

/// Optional timings for each stage of a voice turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LatencyStages {
    /// Transcription time in milliseconds, if measured.
    pub transcriber: Option<u64>,
    /// End-of-speech detection time in milliseconds, if measured.
    pub endpointing: Option<u64>,
    /// Model time in milliseconds, if measured.
    pub llm: Option<u64>,
    /// Voice generation time in milliseconds, if measured.
    pub voice: Option<u64>,
    /// Transport time in milliseconds, if measured.
    pub transport: Option<u64>,
}

impl LatencyStages {
    fn value(&self, stage: LatencyStage) -> Option<u64> {
        match stage {
            LatencyStage::Transcriber => self.transcriber,
            LatencyStage::Endpointing => self.endpointing,
            LatencyStage::Llm => self.llm,
            LatencyStage::Voice => self.voice,
            LatencyStage::Transport => self.transport,
        }
    }
}

/// Overall status of a turn’s latency measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LatencyStatus {
    /// The turn completed.
    #[default]
    Complete,
    /// The turn is still pending.
    Pending,
    /// The turn failed.
    Failed,
    /// The turn was interrupted.
    Interrupted,
}

/// Display size of a turn latency bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LatencyBarSize {
    /// Use a medium latency bar.
    #[default]
    Md,
    /// Use a small latency bar.
    Sm,
}

/// Latency measurements and status for one voice turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnLatency {
    /// Turn identifier.
    pub id: String,
    /// Optional display label for the turn.
    pub label: Option<String>,
    /// Measured timings for the stages of the turn.
    pub stages: LatencyStages,
    /// Overall status of the turn.
    pub status: LatencyStatus,
    /// Stage where the failure occurred, if known.
    pub failed_at: Option<LatencyStage>,
}

impl TurnLatency {
    /// Returns the saturating sum of measured stage durations in milliseconds.
    #[must_use]
    pub fn total(&self) -> u64 {
        STAGES
            .into_iter()
            .filter_map(|s| self.stages.value(s))
            .fold(0, u64::saturating_add)
    }
}

pub(super) fn windowed<E: IntoElement>(
    keys: impl Fn() -> Vec<String> + 'static,
    build: impl Fn(String) -> E + 'static,
) -> Div {
    let ids = Computed::new(move || ordered_ids(keys()));
    let list = gui::list::ListState::new(44.0);
    list.fit_rows(Some(320.0));
    gui::list::virtual_each(
        &list,
        move || u64::try_from(ids.with(Vec::len)).unwrap_or(u64::MAX),
        move |index| {
            ids.with(|all| {
                usize::try_from(index)
                    .ok()
                    .and_then(|i| all.get(i))
                    .map_or(0, |id| gui::key_of(id))
            })
        },
        move |row| {
            let id = ids
                .with_untracked(|all| {
                    usize::try_from(row.index_untracked())
                        .ok()
                        .and_then(|i| all.get(i))
                        .cloned()
                })
                .unwrap_or_default();
            build(id)
        },
    )
}

fn ratio(value: u64, scale: u64) -> f32 {
    let a = value.min(scale).to_string().parse::<f32>().unwrap_or_default();
    let b = scale.max(1).to_string().parse::<f32>().unwrap_or(1.0);
    a / b
}

fn percentile(sorted: &[u64], percent: usize) -> Option<u64> {
    let rank = sorted.len().saturating_mul(percent).div_ceil(100);
    sorted.get(rank.saturating_sub(1)).copied()
}

fn label(turn: &TurnLatency, budget: Option<u64>) -> String {
    let total = turn.total();
    match turn.status {
        LatencyStatus::Pending => "In progress".to_owned(),
        LatencyStatus::Failed => turn
            .failed_at
            .map_or_else(|| "Failed".to_owned(), |stage| format!("Failed at {}", stage.names())),
        LatencyStatus::Interrupted => "Interrupted".to_owned(),
        LatencyStatus::Complete if budget.is_some_and(|budget| total > budget) => format!("{total} ms · over budget"),
        LatencyStatus::Complete => format!("{total} ms"),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the bar reads each computed input independently"
)]
fn render_bar(
    turn: Computed<TurnLatency>,
    size: Computed<LatencyBarSize>,
    p50: Computed<Option<u64>>,
    p90: Computed<Option<u64>>,
    budget: Computed<Option<u64>>,
    scale: Computed<Option<u64>>,
    selected: Computed<bool>,
    callback: Option<gui::Callback<()>>,
) -> Div {
    let c = crate::theme::use_chatcn();
    let direction = primitives::use_direction(None);
    let amount = move || {
        scale.get().filter(|s| *s > 0).unwrap_or_else(|| {
            turn.with(TurnLatency::total)
                .max(p90.get().unwrap_or_default())
                .max(budget.get().unwrap_or_default())
                .max(1)
        })
    };
    let tracks = crate::observability::parts::sketch(move || {
        use crate::observability::parts::{Mark, Sketch};
        let colors = c.get();
        let inks = [
            colors.status.blue.fg,
            colors.status.green.fg,
            colors.primary,
            colors.status.amber.fg,
            colors.fg_muted,
        ];
        let mut marks = Vec::new();
        let mut previous = 0_u64;
        let logical = |x| {
            if direction.get() == gui::Direction::Rtl {
                1.0 - x
            } else {
                x
            }
        };
        turn.with(|turn| {
            for (stage, color) in STAGES.into_iter().zip(inks) {
                if let Some(ms) = turn.stages.value(stage) {
                    let next = previous.saturating_add(ms);
                    let a = logical(ratio(previous, amount()));
                    let b = logical(ratio(next, amount()));
                    marks.push(Mark::Fill {
                        pts: vec![(a, 0.28), (b, 0.28), (b, 0.82), (a, 0.82)],
                        color,
                    });
                    previous = next;
                }
            }
        });
        for (at, color) in [
            (p50.get(), colors.fg_muted),
            (p90.get(), colors.fg),
            (budget.get(), colors.status.amber.fg),
        ] {
            if let Some(at) = at {
                let x = logical(ratio(at, amount()));
                marks.push(Mark::Line {
                    pts: vec![(x, 0.02), (x, 1.0)],
                    color,
                    width: 1.0,
                    dash: None,
                });
            }
        }
        Sketch { marks, relative: true }
    })
    .width(pct(100.0))
    .height(18.0)
    .aria_hidden(true);
    let words = move || turn.with(|turn| label(turn, budget.get()));
    let visible = crate::observability::parts::col(6.0)
        .width(pct(100.0))
        .child(gui::component::show(
            move || size.get() == LatencyBarSize::Md,
            move || {
                crate::observability::parts::row(8.0)
                    .justify_content(Justify::Between)
                    .child(hint(move || {
                        turn.with(|turn| turn.label.clone().unwrap_or_else(|| "Turn latency".to_owned()))
                    }))
                    .child(status_text(words))
            },
        ))
        .child(tracks)
        .child(gui::component::show(
            move || size.get() == LatencyBarSize::Md,
            move || {
                hint(move || {
                    turn.with(|turn| {
                        STAGES
                            .into_iter()
                            .filter_map(|s| turn.stages.value(s).map(|ms| format!("{} {ms} ms", s.names())))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    })
                })
            },
        ));
    let description =
        move || Some(turn.with(|turn| format!("{} · {}", turn.label.as_deref().unwrap_or("Turn"), words())));
    if let Some(callback) = callback {
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
            .into_div()
            .named("turn-latency-bar")
            .width(pct(100.0))
            .height(Length::Auto)
            .padding(6.0)
            .aria_label(description)
            .aria_pressed(move || super::voice_controls::toggle(selected.get()))
            .on_click(move |_| {
                callback.call(());
            })
            .child(visible)
    } else {
        div()
            .named("turn-latency-bar")
            .role(Role::Group)
            .aria_label(description)
            .child(visible)
    }
}

/// Inputs and callbacks for the turn latency chart.
#[derive(Clone)]
#[non_exhaustive]
pub struct TurnLatencyChartProps {
    turns: Value<Vec<TurnLatency>>,
    budget: Value<Option<u64>>,
    scale: Value<Option<u64>>,
    on_select_turn: Option<gui::Callback<TurnLatency>>,
    active_turn_id: Value<Option<String>>,
    loading: Value<bool>,
    empty: Value<String>,
    hide_summary: Value<bool>,
    label: Value<String>,
}
impl Default for TurnLatencyChartProps {
    fn default() -> Self {
        Self {
            turns: Value::Fixed(Vec::new()),
            budget: Value::Fixed(Some(800)),
            scale: Value::Fixed(None),
            on_select_turn: None,
            active_turn_id: Value::Fixed(None),
            loading: Value::Fixed(false),
            empty: Value::Fixed("No turns yet".to_owned()),
            hide_summary: Value::Fixed(false),
            label: Value::Fixed("Response latency by turn".to_owned()),
        }
    }
}
impl TurnLatencyChartProps {
    /// Sets the turns displayed in the chart.
    pub fn turns<M>(mut self, v: impl IntoValue<Vec<TurnLatency>, M>) -> Self {
        self.turns = v.into_value();
        self
    }
    /// Sets the optional latency budget in milliseconds.
    pub fn budget<M>(mut self, v: impl IntoValue<Option<u64>, M>) -> Self {
        self.budget = v.into_value();
        self
    }
    /// Sets an optional horizontal scale in milliseconds.
    pub fn scale<M>(mut self, v: impl IntoValue<Option<u64>, M>) -> Self {
        self.scale = v.into_value();
        self
    }
    /// Registers a callback for selecting a turn.
    pub fn on_select_turn(mut self, v: impl Into<gui::Callback<TurnLatency>>) -> Self {
        self.on_select_turn = Some(v.into());
        self
    }
    /// Sets the identifier of the highlighted turn.
    pub fn active_turn_id<M>(mut self, v: impl IntoValue<Option<String>, M>) -> Self {
        self.active_turn_id = v.into_value();
        self
    }
    /// Sets whether to show the loading state.
    pub fn loading<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.loading = v.into_value();
        self
    }
    /// Sets the message shown when there are no turns.
    pub fn empty<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.empty = v.into_value();
        self
    }
    /// Sets whether to hide the aggregate latency summary.
    pub fn hide_summary<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.hide_summary = v.into_value();
        self
    }
    /// Sets the accessible name of the chart.
    pub fn label<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.label = v.into_value();
        self
    }
}

/// Shows latency bars for multiple turns with an optional summary.
#[must_use]
pub fn turn_latency_chart(props: TurnLatencyChartProps) -> Element {
    gui::once::component(move || {
        let turns = Computed::new(super::parts::live(&props.turns));
        let budget = Computed::new(super::parts::live(&props.budget));
        let explicit_scale = Computed::new(super::parts::live(&props.scale));
        let loading = Computed::new(super::parts::live(&props.loading));
        let empty_text = Computed::new(super::parts::live(&props.empty));
        let hide = Computed::new(super::parts::live(&props.hide_summary));
        let active = Computed::new(super::parts::live(&props.active_turn_id));
        let name = Computed::new(super::parts::live(&props.label));
        let callback = props.on_select_turn;
        let totals = Computed::new(move || {
            turns.with(|turns| {
                let mut totals = turns
                    .iter()
                    .filter(|turn| turn.status == LatencyStatus::Complete)
                    .map(TurnLatency::total)
                    .collect::<Vec<_>>();
                totals.sort_unstable();
                totals
            })
        });
        let p50 = Computed::new(move || totals.with(|totals| percentile(totals, 50)));
        let p90 = Computed::new(move || totals.with(|totals| percentile(totals, 90)));
        let scale = Computed::new(move || {
            explicit_scale.get().or_else(|| {
                p50.get()
                    .filter(|ms| *ms > 0)
                    .map(|ms| ms.saturating_mul(5).checked_div(2).unwrap_or(ms))
            })
        });
        let empty = move || turns.with(Vec::is_empty);
        panel("turn-latency-chart")
            .role(Role::Region)
            .aria_label(move || Some(name.get()))
            .aria_busy(move || loading.get())
            .child(gui::component::show(
                move || loading.get(),
                || {
                    crate::observability::parts::row(6.0)
                        .child(shadcn::spinner())
                        .child(status_text(|| "Loading latency".to_owned()))
                },
            ))
            .child(gui::component::show(
                move || !loading.get() && empty(),
                move || hint(move || empty_text.get()),
            ))
            .child(gui::component::show(
                move || !loading.get() && !empty(),
                move || {
                    let callback = callback.clone();
                    crate::observability::parts::col(8.0)
                        .child(gui::component::show(
                            move || !hide.get(),
                            move || {
                                hint(move || {
                                    let fm = |v: Option<u64>| v.map_or_else(|| "—".to_owned(), |ms| format!("{ms} ms"));
                                    format!("p50 {} · p90 {}", fm(p50.get()), fm(p90.get()))
                                })
                            },
                        ))
                        .child(windowed(
                            move || turns.with(|turns| turns.iter().map(|t| t.id.clone()).collect()),
                            move |id| {
                                let turn = Computed::new(move || {
                                    turns.with(|turns| turns.iter().find(|t| t.id == id).cloned().unwrap_or_default())
                                });
                                let select = callback.clone().map(|callback| {
                                    gui::Callback::new(move |()| {
                                        callback.call(turn.get());
                                    })
                                });
                                render_bar(
                                    turn,
                                    Computed::new(|| LatencyBarSize::Md),
                                    p50,
                                    p90,
                                    budget,
                                    scale,
                                    Computed::new(move || active.get().as_ref() == Some(&turn.get().id)),
                                    select,
                                )
                            },
                        ))
                },
            ))
    })
    .into_element()
}

/// Inputs for the aggregate turn latency breakdown.
#[derive(Clone)]
#[non_exhaustive]
pub struct TurnLatencyBreakdownProps {
    turns: Value<Vec<TurnLatency>>,
    label: Value<String>,
}

impl Default for TurnLatencyBreakdownProps {
    fn default() -> Self {
        Self {
            turns: Value::Fixed(Vec::new()),
            label: Value::Fixed("Latency by stage".to_owned()),
        }
    }
}
impl TurnLatencyBreakdownProps {
    /// Sets the turns included in the breakdown.
    pub fn turns<M>(mut self, v: impl IntoValue<Vec<TurnLatency>, M>) -> Self {
        self.turns = v.into_value();
        self
    }
    /// Sets the accessible name of the breakdown.
    pub fn label<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.label = v.into_value();
        self
    }
}

/// Shows aggregate timing statistics by latency stage.
#[must_use]
pub fn turn_latency_breakdown(props: TurnLatencyBreakdownProps) -> Element {
    gui::once::component(move || {
        let turns = Computed::new(super::parts::live(&props.turns));
        let name = Computed::new(super::parts::live(&props.label));
        let stages = Computed::new(move || {
            turns.with(|turns| {
                STAGES.map(|stage| {
                    let mut samples = turns
                        .iter()
                        .filter_map(|turn| turn.stages.value(stage))
                        .collect::<Vec<_>>();
                    samples.sort_unstable();
                    (
                        stage,
                        percentile(&samples, 50),
                        percentile(&samples, 90),
                        samples.into_iter().fold(0, u64::saturating_add),
                    )
                })
            })
        });
        let slowest = move || {
            stages.with(|all| {
                all.iter()
                    .filter_map(|(stage, p50, _, _)| p50.map(|p| (*stage, p)))
                    .max_by_key(|(_, p)| *p)
                    .map(|(stage, _)| stage)
            })
        };
        STAGES.into_iter().fold(
            panel("turn-latency-breakdown")
                .role(Role::Table)
                .aria_label(move || Some(name.get())),
            |table, stage| {
                table.child(
                    crate::observability::parts::row(10.0)
                        .role(Role::Row)
                        .child(
                            gui::text_bound(move || {
                                if slowest() == Some(stage) {
                                    format!("{} · slowest", stage.names())
                                } else {
                                    stage.names().to_owned()
                                }
                            })
                            .role(Role::RowHeader),
                        )
                        .child(
                            hint(move || {
                                stages.with(|all| {
                                    let Some((_, p50, p90, part)) = all.iter().find(|(entry, _, _, _)| *entry == stage)
                                    else {
                                        return String::new();
                                    };
                                    let total = all.iter().map(|(_, _, _, sum)| *sum).fold(0, u64::saturating_add);
                                    let share = part
                                        .saturating_mul(100)
                                        .checked_div(total)
                                        .map_or_else(|| "—".to_owned(), |v| format!("{v}%"));
                                    let ms = |v: Option<u64>| v.map_or_else(|| "—".to_owned(), |v| format!("{v} ms"));
                                    format!("p50 {} · p90 {} · {share}", ms(*p50), ms(*p90))
                                })
                            })
                            .role(Role::Cell),
                        ),
                )
            },
        )
    })
    .into_element()
}

/// Inputs and callbacks for turn latency bar.
#[derive(Clone)]
#[non_exhaustive]
pub struct TurnLatencyBarProps {
    turn: Value<TurnLatency>,
    size: Value<LatencyBarSize>,
    p50: Value<Option<u64>>,
    p90: Value<Option<u64>>,
    budget: Value<Option<u64>>,
    scale: Value<Option<u64>>,
    on_select: Option<gui::Callback<()>>,
    selected: Value<bool>,
}

impl Default for TurnLatencyBarProps {
    fn default() -> Self {
        Self {
            turn: Value::Fixed(TurnLatency::default()),
            size: Value::Fixed(LatencyBarSize::Md),
            p50: Value::Fixed(None),
            p90: Value::Fixed(None),
            budget: Value::Fixed(Some(800)),
            scale: Value::Fixed(None),
            on_select: None,
            selected: Value::Fixed(false),
        }
    }
}

impl TurnLatencyBarProps {
    /// Sets turn.
    #[must_use]
    pub fn turn<M>(mut self, value: impl IntoValue<TurnLatency, M>) -> Self {
        self.turn = value.into_value();
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<LatencyBarSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets p50.
    #[must_use]
    pub fn p50<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.p50 = value.into_value();
        self
    }

    /// Sets p90.
    #[must_use]
    pub fn p90<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.p90 = value.into_value();
        self
    }

    /// Sets budget.
    #[must_use]
    pub fn budget<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.budget = value.into_value();
        self
    }

    /// Sets scale.
    #[must_use]
    pub fn scale<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.scale = value.into_value();
        self
    }

    /// Sets on select.
    #[must_use]
    pub fn on_select(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_select = Some(value.into());
        self
    }

    /// Sets selected.
    #[must_use]
    pub fn selected<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.selected = value.into_value();
        self
    }
}

/// Mounts turn latency bar.
#[must_use]
pub fn turn_latency_bar(props: TurnLatencyBarProps) -> Element {
    gui::once::component(move || {
        let turn = gui::Computed::new(super::parts::live(&props.turn));
        let size = gui::Computed::new(super::parts::live(&props.size));
        let p50 = gui::Computed::new(super::parts::live(&props.p50));
        let p90 = gui::Computed::new(super::parts::live(&props.p90));
        let budget = gui::Computed::new(super::parts::live(&props.budget));
        let scale = gui::Computed::new(super::parts::live(&props.scale));
        let on_select = props.on_select;
        let selected = gui::Computed::new(super::parts::live(&props.selected));
        render_bar(turn, size, p50, p90, budget, scale, selected, on_select)
    })
    .into_element()
}
