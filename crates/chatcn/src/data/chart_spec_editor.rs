//! Edit a chart's field bindings and accept changes from an application agent.

use std::{collections::BTreeMap, rc::Rc};

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Key, NamedKey, Port, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use crate::Json;
use crate::generative_ui::{ChartDatum, ChartProps, ChartSeries, ChartType, chart};

/// The values a field can carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartSpecFieldKind {
    /// Categories.
    #[default]
    Nominal,
    /// Date or time labels.
    Temporal,
    /// Numeric values.
    Quantitative,
}

/// One field available to a chart.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChartSpecField {
    /// Key in the input record.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Field type.
    pub kind: ChartSpecFieldKind,
}

impl ChartSpecField {
    /// Create a field with its key as the initial label.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ChartSpecFieldKind) -> Self {
        let id = id.into();
        Self {
            label: id.clone(),
            id,
            kind,
        }
    }
    setters!(label: String);
}

/// How per-category values are reduced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartSpecAggregate {
    /// Sum numeric values.
    #[default]
    Sum,
    /// Average numeric values.
    Mean,
    /// Count non-null values.
    Count,
}

impl ChartSpecAggregate {
    fn label(self) -> &'static str {
        match self {
            Self::Sum => "Sum",
            Self::Mean => "Average",
            Self::Count => "Count",
        }
    }
}

/// Chart type and encodings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChartSpec {
    /// Mark type.
    pub kind: ChartType,
    /// Plot numeric x and y values as points.
    pub scatter: bool,
    /// Category field.
    pub x: String,
    /// Measure field.
    pub y: String,
    /// Optional series split field.
    pub color: Option<String>,
    /// How to reduce values in each group.
    pub aggregate: ChartSpecAggregate,
    /// Stack series when supported by the chart type.
    pub stacked: bool,
}

impl ChartSpec {
    /// Start with a bar chart over two fields.
    #[must_use]
    pub fn new(x: impl Into<String>, y: impl Into<String>) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
            ..Self::default()
        }
    }
    /// Select scatter rendering, or restore the chart's configured mark type.
    #[must_use]
    pub fn scatter(mut self, enabled: bool) -> Self {
        self.scatter = enabled;
        self
    }

    setters!(kind: ChartType, x: String, y: String, color: Option<String>, aggregate: ChartSpecAggregate, stacked: bool);
}

/// Chart inputs and load state.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartSpecEditorProps {
    /// Input objects.
    pub data: Rc<Vec<Json>>,
    /// Encodable fields.
    pub fields: Vec<ChartSpecField>,
    /// Chart heading.
    pub title: String,
    /// Plot height.
    pub height: f32,
    /// Data is loading.
    pub loading: bool,
    /// Error loading data.
    pub error: Option<String>,
    /// Disable editing.
    pub disabled: bool,
}

impl Default for ChartSpecEditorProps {
    fn default() -> Self {
        Self {
            data: Rc::default(),
            fields: Vec::new(),
            title: "Chart editor".into(),
            height: 200.0,
            loading: false,
            error: None,
            disabled: false,
        }
    }
}

impl ChartSpecEditorProps {
    setters!(fields: Vec<ChartSpecField>, title: String, height: f32, loading: bool, error: Option<String>, disabled: bool);
    /// Set the data snapshot.
    #[must_use]
    pub fn data(mut self, data: impl Into<Rc<Vec<Json>>>) -> Self {
        self.data = data.into();
        self
    }
}

fn field_label(props: &ChartSpecEditorProps, key: &str) -> String {
    props
        .fields
        .iter()
        .find(|field| field.id == key)
        .map_or_else(|| key.to_owned(), |field| field.label.clone())
}

fn kind_name(kind: ChartType) -> &'static str {
    match kind {
        ChartType::Bar => "Bars",
        ChartType::Line => "Line",
        ChartType::Area => "Area",
        ChartType::Proportion => "Proportion",
    }
}

fn category(value: Option<&Json>) -> String {
    value.map_or_else(
        || "Missing".into(),
        |v| v.as_str().map_or_else(|| v.to_string(), str::to_owned),
    )
}

#[derive(Clone, Copy, Default)]
struct Measure {
    count: usize,
    numeric: usize,
    sum: f64,
}

/// Project records into the chart shared by the editor and its consumers.
#[must_use]
pub fn chart_spec_projection(props: &ChartSpecEditorProps, spec: &ChartSpec) -> ChartProps {
    let mut labels = Vec::new();
    let mut splits = Vec::new();
    let mut labels_by_name = BTreeMap::new();
    let mut splits_by_name = BTreeMap::new();
    let mut values = BTreeMap::<(usize, usize), Measure>::new();
    for record in props.data.iter() {
        let group = category(record.get(&spec.x));
        let split = spec
            .color
            .as_ref()
            .map_or_else(|| field_label(props, &spec.y), |field| category(record.get(field)));
        let group = *labels_by_name.entry(group.clone()).or_insert_with(|| {
            let index = labels.len();
            labels.push(group);
            index
        });
        let split = *splits_by_name.entry(split.clone()).or_insert_with(|| {
            let index = splits.len();
            splits.push(split);
            index
        });
        let measure = values.entry((group, split)).or_default();
        if let Some(value) = record.get(&spec.y).filter(|value| !value.is_null()) {
            measure.count = measure.count.saturating_add(1);
            if let Some(number) = value.as_f64() {
                measure.numeric = measure.numeric.saturating_add(1);
                measure.sum += number;
            }
        }
    }
    let shown = splits.len().min(6);
    let data = labels
        .into_iter()
        .enumerate()
        .map(|(group, label)| {
            let row = (0..shown)
                .map(|split| {
                    let measure = values.get(&(group, split))?;
                    match spec.aggregate {
                        ChartSpecAggregate::Count => Some(super::parts::fl(measure.count)),
                        ChartSpecAggregate::Sum => (measure.numeric > 0).then_some(measure.sum),
                        ChartSpecAggregate::Mean => {
                            (measure.numeric > 0).then(|| measure.sum / super::parts::fl(measure.numeric))
                        }
                    }
                })
                .collect();
            ChartDatum::new(label, row)
        })
        .collect();
    let label = format!(
        "{}: {} by {}{}",
        kind_name(spec.kind),
        field_label(props, &spec.y),
        field_label(props, &spec.x),
        spec.color
            .as_deref()
            .map_or_else(String::new, |field| format!(", split by {}", field_label(props, field)))
    );
    ChartProps::new(spec.kind, data)
        .summary(Some(label))
        .title(Some(props.title.clone()))
        .height(props.height)
        .stacked(spec.stacked)
        .series(splits.into_iter().take(shown).map(ChartSeries::new).collect())
        .loading(props.loading)
        .error(props.error.clone())
}

/// A request to an application's chart agent. Complete it on the UI thread.
#[derive(Clone)]
pub struct ChartSpecRequest {
    /// Plain-language request.
    pub prompt: String,
    /// Spec when the request began.
    pub current: ChartSpec,
    generation: u64,
    answer: Port<SpecAnswer>,
}

type SpecAnswer = (u64, Result<ChartSpec, String>);

impl ChartSpecRequest {
    /// Deliver a spec or a diagnostic. Stale and duplicate answers are ignored.
    pub fn finish(self, result: Result<ChartSpec, String>) {
        self.answer.post((self.generation, result));
    }
}

/// A handle for the editor's external prompt action.
#[derive(Clone, Copy)]
pub struct ChartSpecActions(Port<String>);

impl ChartSpecActions {
    /// Submit a prompt through the same validation as the built-in ask field.
    pub fn ask(self, prompt: impl Into<String>) {
        self.0.post(prompt.into());
    }
}

/// A chart specification editor.
#[must_use]
pub struct ChartSpecEditor {
    props: gui::value::Value<ChartSpecEditorProps>,
    spec: Bind<ChartSpec>,
    ask: Option<Callback<ChartSpecRequest>>,
    actions: Option<Callback<ChartSpecActions>>,
    retry: Option<Callback<()>>,
}

/// Build the editor and its derived chart.
pub fn chart_spec_editor<M>(props: impl IntoValue<ChartSpecEditorProps, M>) -> ChartSpecEditor {
    ChartSpecEditor {
        props: props.into_value(),
        spec: Bind::default(),
        ask: None,
        actions: None,
        retry: None,
    }
}

impl ChartSpecEditor {
    /// Bind the current spec.
    pub fn spec(mut self, model: impl Into<gui::Model<ChartSpec>>) -> Self {
        self.spec = self.spec.with_model(model);
        self
    }
    /// Set an initial spec.
    pub fn default_spec(mut self, spec: ChartSpec) -> Self {
        self.spec = self.spec.with_default(spec);
        self
    }
    /// Hear each accepted spec edit.
    pub fn on_spec_change(mut self, f: impl Fn(ChartSpec) + 'static) -> Self {
        self.spec = self.spec.on_change(f);
        self
    }
    /// Send a prompt and current spec to the caller.
    pub fn on_ask(mut self, f: impl Fn(ChartSpecRequest) + 'static) -> Self {
        self.ask = Some(f.into());
        self
    }
    /// Receive the external ask handle.
    pub fn on_actions(mut self, f: impl Fn(ChartSpecActions) + 'static) -> Self {
        self.actions = Some(f.into());
        self
    }
    /// Request fresh chart data.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }
}

#[derive(Clone, Copy)]
enum Control {
    Type,
    X,
    Y,
    Color,
    Aggregate,
}

impl Control {
    fn label(self, props: &ChartSpecEditorProps, spec: &ChartSpec) -> String {
        match self {
            Self::Type => format!("Type · {}", if spec.scatter { "Scatter" } else { kind_name(spec.kind) }),
            Self::X => format!("X · {}", field_label(props, &spec.x)),
            Self::Y => format!("Y · {}", field_label(props, &spec.y)),
            Self::Color => spec.color.as_deref().map_or_else(
                || "Color · None".into(),
                |field| format!("Color · {}", field_label(props, field)),
            ),
            Self::Aggregate => format!("Aggregate · {}", spec.aggregate.label()),
        }
    }

    fn advance(self, props: &ChartSpecEditorProps, mut spec: ChartSpec) -> ChartSpec {
        let next = |current: &str, numeric_only: bool| {
            let candidates: Vec<_> = props
                .fields
                .iter()
                .filter(|field| !numeric_only || field.kind == ChartSpecFieldKind::Quantitative)
                .collect();
            let index = candidates.iter().position(|field| field.id == current);
            index
                .and_then(|i| candidates.get(i.saturating_add(1)))
                .or_else(|| candidates.first())
                .map_or_else(|| current.to_owned(), |field| field.id.clone())
        };
        match self {
            Self::Type => {
                if spec.scatter {
                    spec.scatter = false;
                    spec.kind = ChartType::Bar;
                } else {
                    match spec.kind {
                        ChartType::Bar => spec.kind = ChartType::Line,
                        ChartType::Line => spec.kind = ChartType::Area,
                        ChartType::Area => spec.scatter = true,
                        ChartType::Proportion => spec.kind = ChartType::Bar,
                    }
                }
            }
            Self::X => spec.x = next(&spec.x, spec.scatter),
            Self::Y => spec.y = next(&spec.y, true),
            Self::Color => {
                let at = spec
                    .color
                    .as_ref()
                    .and_then(|key| props.fields.iter().position(|field| &field.id == key));
                spec.color = props
                    .fields
                    .get(at.map_or(0, |i| i.saturating_add(1)))
                    .map(|field| field.id.clone());
            }
            Self::Aggregate => {
                spec.aggregate = match spec.aggregate {
                    ChartSpecAggregate::Sum => ChartSpecAggregate::Mean,
                    ChartSpecAggregate::Mean => ChartSpecAggregate::Count,
                    ChartSpecAggregate::Count => ChartSpecAggregate::Sum,
                }
            }
        }
        spec
    }
}

fn valid(props: &ChartSpecEditorProps, value: &ChartSpec) -> bool {
    let has = |key: &str| props.fields.iter().any(|field| field.id == key);
    has(&value.x) && has(&value.y) && value.color.as_deref().is_none_or(has)
}

fn changes(old: &ChartSpec, next: &ChartSpec) -> String {
    [
        ("type", old.kind != next.kind || old.scatter != next.scatter),
        ("x", old.x != next.x),
        ("y", old.y != next.y),
        ("color", old.color != next.color),
        ("aggregate", old.aggregate != next.aggregate),
        ("stacking", old.stacked != next.stacked),
    ]
    .into_iter()
    .filter_map(|(label, changed)| changed.then_some(label))
    .collect::<Vec<_>>()
    .join(", ")
}

#[derive(Clone, Debug, PartialEq)]
struct ScatterPoint {
    x: f64,
    y: f64,
    label: String,
    series: usize,
}

fn scatter(data: Computed<ChartSpecEditorProps>, spec: once::UseModel<ChartSpec>) -> gui::Div {
    use super::parts::{Swatch, Walk, canvas, chart_color, fill, fl, legend, on_focus, plot_box, px32};
    let points = Computed::new(move || {
        data.with(|props| {
            let spec = spec.get().unwrap_or_default();
            let mut categories = BTreeMap::new();
            let mut series = Vec::new();
            let points = props
                .data
                .iter()
                .filter_map(|record| {
                    let y = record.get(&spec.y)?.as_f64()?;
                    let x = record.get(&spec.x)?;
                    let name = category(Some(x));
                    let next_index = categories.len();
                    let x = x
                        .as_f64()
                        .unwrap_or_else(|| fl(*categories.entry(name.clone()).or_insert(next_index)));
                    let group = spec
                        .color
                        .as_deref()
                        .map_or_else(|| spec.y.clone(), |field| category(record.get(field)));
                    let index = series.iter().position(|label| label == &group).unwrap_or_else(|| {
                        let next = series.len();
                        series.push(group.clone());
                        next
                    });
                    Some(ScatterPoint {
                        x,
                        y,
                        label: format!("{name} · {group} · {y}"),
                        series: index,
                    })
                })
                .collect::<Vec<_>>();
            (points, series)
        })
    });
    let c = crate::theme::use_chatcn();
    let size = Signal::new((0.0_f32, 0.0_f32));
    let interaction = Interaction::new();
    let walk = Walk::new();
    on_focus(interaction, move || {
        if points.with_untracked(|(p, _)| !p.is_empty()) {
            walk.active.set(Some(0));
        }
    });
    let figures = canvas(move || {
        points.with(|(points, _)| {
            let (w, h) = size.get();
            let extent = |f: fn(&ScatterPoint) -> f64| {
                points
                    .iter()
                    .map(f)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
            };
            let (x0, x1) = extent(|p| p.x);
            let (y0, y1) = extent(|p| p.y);
            let project = |v: f64, lo: f64, hi: f64, length: f32| {
                8.0 + (length - 16.0).max(0.0) * px32(if hi > lo { (v - lo) / (hi - lo) } else { 0.5 })
            };
            let active = walk.active.get();
            let tokens = c.get();
            points
                .iter()
                .enumerate()
                .map(|(index, p)| {
                    let x = project(p.x, x0, x1, w);
                    let y = h - project(p.y, y0, y1, h);
                    let radius = if active == Some(index) { 5.0 } else { 3.0 };
                    fill(
                        gui::Path::circle(x, y, radius),
                        chart_color(&tokens, p.series.saturating_add(1)),
                    )
                })
                .collect()
        })
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
        .child(
            plot_box(
                "chart-spec-editor-scatter",
                c,
                size,
                move || {
                    let spec = spec.get().unwrap_or_default();
                    format!("Scatter: {} by {}", spec.y, spec.x)
                },
                interaction,
            )
            .height(move || data.with(|p| p.height))
            .on_key_down(move |event| walk.key(event, points.with_untracked(|(p, _)| p.len()), 0))
            .child(figures.position(Position::Absolute).size(pct(100.0)).pass_through()),
        )
        .child(legend(
            c,
            move || {
                points.with(|(_, series)| {
                    series
                        .iter()
                        .enumerate()
                        .map(|(i, name)| (name.clone(), Swatch::Palette(i.saturating_add(1))))
                        .collect()
                })
            },
            "",
        ))
        .child(
            text_bound(move || {
                points.with(|(points, _)| {
                    walk.active
                        .get()
                        .and_then(|i| points.get(i))
                        .map_or_else(String::new, |point| point.label.clone())
                })
            })
            .role(Role::Status),
        )
}

impl IntoElement for ChartSpecEditor {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let spec = once::use_model(self.spec.clone());
            let enabled = move || data.with(|p| !p.disabled && !p.loading && p.error.is_none());
            let pending = Signal::new(None::<(u64, ChartSpec, String)>);
            let generation = Signal::new(0_u64);
            let previous = Signal::new(None::<(ChartSpec, ChartSpec)>);
            let message = Signal::new(String::new());
            let draft = Signal::new(String::new());
            let _reset = gui::watch(
                move || spec.get().unwrap_or_default(),
                move |current, _| {
                    if pending.with_untracked(|value| value.as_ref().is_some_and(|(_, was, _)| was != current)) {
                        pending.set(None);
                    }
                },
            );
            let answer = gui::port(move |(id, result): SpecAnswer| {
                let Some((waiting, old, question)) = pending.get_untracked() else {
                    return;
                };
                if waiting != id {
                    return;
                }
                pending.set(None);
                if !gui::untracked(enabled) || spec.get_untracked().unwrap_or_default() != old {
                    return;
                }
                match result {
                    Ok(next) if data.with_untracked(|p| valid(p, &next)) => {
                        let changed = changes(&old, &next);
                        message.set(if changed.is_empty() {
                            format!("{question} · No changes")
                        } else {
                            format!("{question} · Updated {changed}")
                        });
                        if next != old {
                            previous.set(Some((old, next.clone())));
                            spec.set(next);
                        }
                    }
                    Ok(_) => message.set("The suggested spec refers to an unavailable field".into()),
                    Err(error) => message.set(error),
                }
            });
            let ask = self.ask;
            let show_ask = ask.is_some();
            let request = gui::port(move |prompt: String| {
                if prompt.trim().is_empty() || pending.get_untracked().is_some() || !gui::untracked(enabled) {
                    return;
                }
                let Some(ask) = &ask else { return };
                let current = spec.get_untracked().unwrap_or_default();
                let id = generation.get_untracked().saturating_add(1);
                generation.set(id);
                pending.set(Some((id, current.clone(), prompt.clone())));
                if ask
                    .call(ChartSpecRequest {
                        prompt: prompt.clone(),
                        current,
                        generation: id,
                        answer,
                    })
                    .is_some()
                    && draft.with_untracked(|value| value == &prompt)
                {
                    draft.set(String::new());
                }
            });
            if let Some(actions) = &self.actions {
                let _called = actions.call(ChartSpecActions(request));
            }
            let retry = self.retry;
            let can_retry = retry.is_some();
            div()
                .named("chart-spec-editor")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(
                    div().display(Display::Flex).gap(6.0).flex_wrap(true).children(
                        [
                            Control::Type,
                            Control::X,
                            Control::Y,
                            Control::Color,
                            Control::Aggregate,
                        ]
                        .map(|control| {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("chart-spec-editor-control")
                                .disabled(move || !enabled())
                                .child(text_bound(move || {
                                    data.with(|p| control.label(p, &spec.get().unwrap_or_default()))
                                }))
                                .on_click(move |_| {
                                    if gui::untracked(enabled) {
                                        pending.set(None);
                                        previous.set(None);
                                        spec.set(data.with_untracked(|p| {
                                            control.advance(p, spec.get_untracked().unwrap_or_default())
                                        }));
                                    }
                                })
                        }),
                    ),
                )
                .child(show(
                    move || !spec.get().is_some_and(|s| s.scatter) || data.with(|p| p.loading || p.error.is_some()),
                    move || chart(move || data.with(|p| chart_spec_projection(p, &spec.get().unwrap_or_default()))),
                ))
                .child(show(
                    move || spec.get().is_some_and(|s| s.scatter) && data.with(|p| !p.loading && p.error.is_none()),
                    move || scatter(data, spec),
                ))
                .child(show(
                    move || can_retry && data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text("Retry"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    },
                ))
                .child(show(
                    move || show_ask,
                    move || {
                        div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .on_key_down(move |e| {
                                if matches!(e.key, Key::Named(NamedKey::Enter)) {
                                    request.post(draft.get_untracked());
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                input()
                                    .named("chart-spec-editor-prompt")
                                    .placeholder("Ask for a chart change")
                                    .model(draft)
                                    .disabled(move || !enabled()),
                            )
                            .child(
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .named("chart-spec-editor-ask")
                                    .disabled(move || {
                                        !enabled()
                                            || pending.with(Option::is_some)
                                            || draft.with(|v| v.trim().is_empty())
                                    })
                                    .child(text("Ask"))
                                    .on_click(move |_| request.post(draft.get_untracked())),
                            )
                    },
                ))
                .child(
                    text_bound(move || {
                        if pending.with(Option::is_some) {
                            "Waiting for chart update".into()
                        } else {
                            message.get()
                        }
                    })
                    .named("chart-spec-editor-change")
                    .role(Role::Status),
                )
                .child(show(
                    move || {
                        previous.with(|value| {
                            value
                                .as_ref()
                                .is_some_and(|(_, next)| spec.get().as_ref() == Some(next))
                        })
                    },
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("chart-spec-editor-undo")
                            .child(text("Undo"))
                            .disabled(move || !enabled())
                            .on_click(move |_| {
                                if gui::untracked(enabled)
                                    && let Some((old, expected)) = previous.get_untracked()
                                    && spec.get_untracked().as_ref() == Some(&expected)
                                {
                                    previous.set(None);
                                    spec.set(old);
                                    message.set("Chart change undone".into());
                                }
                            })
                    },
                ))
        })
        .into_element()
    }
}
