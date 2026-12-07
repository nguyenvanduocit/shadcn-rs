//! The Generative UI renderer: a model's spec (whole, streaming, broken or A2UI) drawn as the kit's widgets. Every
//! widget type is a [`ToolRenderers`] entry (a widget is a tool call whose name is the type and whose input is the
//! props), so one registry picks renderers for tool calls and for widgets alike, with the same loose name
//! matching, and an app adds or replaces types the way it adds tool renderers. A type nobody renders is a short
//! error listing the supported ones, never a blank gap.
//!
//! Complete props are validated: a widget draws what did validate and an inline note names the first failing path
//! (`props.data.3.value: Expected number`); an invalid chart keeps its frame and offers its data as a table.
//! Interactive widgets report through one `on_action`.

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Role, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::calculator_widget::{CalculatorInput, CalculatorOutput, CalculatorWidgetProps, calculator_widget};
use super::card_carousel::{CardCarouselProps, CarouselItem, card_carousel};
use super::chart::{ChartDatum, ChartProps, ChartSeries, ChartType, chart};
use super::comparison_table::{
    AttributeType, Better, ComparisonAttribute, ComparisonOption, ComparisonTableProps, ComparisonValue,
    comparison_table,
};
use super::confirmation_card::{ConfirmationCardProps, ConfirmationDetail, ConfirmationLine, confirmation_card};
use super::form_widget::{FieldOption, FieldType, FormField, FormWidgetProps, form_widget};
use super::gen_ui_spec::{GenUiInput, GenUiNode, StackDirection, resolve_gen_ui};
use super::map_placeholder::{MapDirections, MapPlaceholderProps, map_placeholder};
use super::parts::{ActionReply, GoodDirection, NumberFormat, fcount, narrow, whole};
use super::stat_card::{StatCardProps, StatDelta, StatTarget, StatValue, stat_card, stat_card_group};
use super::timeline_widget::{TimelineItem, TimelineStatus, TimelineVariant, TimelineWidgetProps, timeline_widget};
use super::weather_card::{TempUnit, WeatherCardProps, WeatherCondition, WeatherDay, WeatherHour, weather_card};
use crate::Json;
use crate::agents::{ToolCallProps, ToolRenderers, ToolSource};
use crate::contract::{ChatcnPart, ToolDisplayState};
use crate::theme::use_chatcn;

/// The widget types the renderer draws, as a spec names them.
pub const GEN_UI_TYPES: &[&str] = &[
    "chart",
    "stat",
    "stats",
    "comparison",
    "form",
    "calculator",
    "carousel",
    "map",
    "weather",
    "timeline",
    "confirmation",
    "text",
    "button",
];

/// What a widget sent back.
#[derive(Clone, Debug)]
pub struct GenUiAction {
    /// `form.submit`, `form.cancel`, `confirm`, `cancel`, `select`, `calculator.submit` or `button`.
    pub name: String,
    /// The widget type that sent it.
    pub widget: String,
    /// The widget's id, when the spec gave one.
    pub id: Option<String>,
    /// A form's or calculator's values; the picked option's id for `select`.
    pub values: Option<Json>,
    /// A calculator's results.
    pub results: Option<Json>,
    /// A button's `{ action, payload }`.
    pub payload: Option<Json>,
    /// For `form.submit` and `confirm`: answer it to finish the widget's progress (or show its error).
    pub reply: Option<ActionReply>,
}

/// The spec and whether it is still streaming.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GenUiProps {
    /// The spec.
    pub spec: GenUiInput,
    /// Still arriving.
    pub streaming: bool,
}

impl GenUiProps {
    /// `spec`, complete.
    #[must_use]
    pub fn new(spec: impl Into<GenUiInput>) -> Self {
        Self {
            spec: spec.into(),
            streaming: false,
        }
    }

    setters!(spec: GenUiInput, streaming: bool);
}

/// A rendered spec; set [`Self::on_action`] and [`Self::renderers`], then use it as an element.
#[must_use]
pub struct GenUi {
    props: Value<GenUiProps>,
    on_action: Option<Callback<GenUiAction>>,
    renderers: ToolRenderers,
}

/// `props` (a value, or a closure) drawn as widgets.
pub fn gen_ui<M>(props: impl IntoValue<GenUiProps, M>) -> GenUi {
    GenUi {
        props: props.into_value(),
        on_action: None,
        renderers: ToolRenderers::new(),
    }
}

impl GenUi {
    /// Widgets report through `f`.
    pub fn on_action(mut self, f: impl Fn(GenUiAction) + 'static) -> Self {
        self.on_action = Some(Callback::new(f));
        self
    }

    /// Widget types `renderers` draws are drawn by them (added, or replacing the kit's).
    pub fn renderers(mut self, renderers: ToolRenderers) -> Self {
        self.renderers = renderers;
        self
    }
}

impl gui::IntoElement for GenUi {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_action,
            renderers,
        } = self;
        once::component(move || {
            let act: Act = Rc::new(move |a: GenUiAction| match &on_action {
                Some(cb) => {
                    let _ = cb.call(a);
                }
                // Nobody listens: a reply is answered so the widget does not wait for ever.
                None => {
                    if let Some(r) = a.reply {
                        r.done(None);
                    }
                }
            });
            let registry = Rc::new(widget_renderers(act).extend(renderers.clone()));
            let streaming = {
                let props = props.clone();
                Computed::new(move || crate::read(&props).streaming)
            };
            let tree = Computed::new(move || {
                let p = crate::read(&props);
                resolve_gen_ui(&p.spec, p.streaming)
            });
            div()
                .named("gen-ui")
                // The spec still streaming in (`aria-busy`).
                .aria_busy(move || streaming.get())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .child(node_view(tree, Rc::new(Vec::new), registry, streaming))
        })
        .into_element()
    }
}

type Act = Rc<dyn Fn(GenUiAction)>;

/// A node's shape: what decides whether its view is rebuilt.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    Widget(String, Option<String>),
    Stack(StackDirection, u32, Option<u32>),
    Empty,
    Invalid,
}

fn at<'a>(root: &'a GenUiNode, path: &[usize]) -> Option<&'a GenUiNode> {
    path.iter().try_fold(root, |n, i| match n {
        GenUiNode::Stack { children, .. } => children.get(*i),
        _ => None,
    })
}

/// Where a node is in the tree now (tracked): a keyed child that siblings moved follows its new index.
type PathOf = Rc<dyn Fn() -> Vec<usize>>;

/// The key of each child of a stack: its id when it has one (a sibling inserted before it does not remount it,
/// so a form keeps its pending reply), else its type and index. A repeated key gets its occurrence.
fn child_keys(children: &[GenUiNode]) -> Vec<(usize, String)> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    children
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let base = match c {
                GenUiNode::Widget { id: Some(id), .. } => format!("#{id}"),
                GenUiNode::Widget { kind, .. } => format!("{i}/{kind}"),
                GenUiNode::Stack { .. } => format!("{i}/stack"),
                GenUiNode::Invalid(_) => format!("{i}/invalid"),
                GenUiNode::Empty => format!("{i}/empty"),
            };
            let n = seen.entry(base.clone()).or_insert(0);
            let key = if *n == 0 { base } else { format!("{base}~{n}") };
            *n = n.saturating_add(1);
            (i, key)
        })
        .collect()
}

fn node_view(
    tree: Computed<GenUiNode>,
    path: PathOf,
    registry: Rc<ToolRenderers>,
    streaming: Computed<bool>,
) -> Element {
    let shape = {
        let path = path.clone();
        move || {
            tree.with(|t| match at(t, &path()) {
                Some(GenUiNode::Widget { kind, id, .. }) => Shape::Widget(kind.clone(), id.clone()),
                Some(GenUiNode::Stack {
                    direction,
                    gap,
                    columns,
                    ..
                }) => Shape::Stack(*direction, *gap, *columns),
                Some(GenUiNode::Invalid(_)) => Shape::Invalid,
                Some(GenUiNode::Empty) | None => Shape::Empty,
            })
        }
    };
    dynamic_view(shape, move |s: &Shape| match s {
        Shape::Widget(kind, _) => {
            let path = path.clone();
            let kind_now = kind.clone();
            let source = ToolSource::new(move || {
                let here = path();
                let input = tree.with(|t| match at(t, &here) {
                    Some(GenUiNode::Widget { props, .. }) => props.clone(),
                    _ => Json::Null,
                });
                let id = tree.with(|t| match at(t, &here) {
                    Some(GenUiNode::Widget { id, .. }) => id.clone(),
                    _ => None,
                });
                ToolCallProps {
                    name: kind_now.clone(),
                    title: id,
                    state: if streaming.get() {
                        ToolDisplayState::InputStreaming
                    } else {
                        ToolDisplayState::InputAvailable
                    },
                    input: Some(input),
                    ..ToolCallProps::default()
                }
            });
            div()
                .named("gen-ui-widget")
                .child(registry.render(kind, source))
                .into_element()
        }
        Shape::Stack(direction, gap, columns) => {
            let path = path.clone();
            let keys = {
                let path = path.clone();
                move || {
                    tree.with(|t| match at(t, &path()) {
                        Some(GenUiNode::Stack { children, .. }) => child_keys(children),
                        _ => Vec::new(),
                    })
                }
            };
            let registry = registry.clone();
            let mut d = div()
                .named("gen-ui-stack")
                .gap(fcount(usize::try_from(*gap).unwrap_or(12)))
                .min_width(0.0);
            d = match (direction, columns) {
                (_, Some(n)) => d.display(Display::Grid).grid_columns(gui::Tracks::repeat(
                    usize::try_from(*n).unwrap_or(1),
                    gui::Track::Fr(1.0),
                )),
                (StackDirection::Horizontal, None) => d
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Row)
                    .flex_wrap(true),
                (StackDirection::Vertical, None) => d.display(Display::Flex).flex_direction(FlexDirection::Column),
            };
            d.child(each(
                keys,
                |(_, k): &(usize, String)| k.clone(),
                move |row| {
                    let parent = path.clone();
                    let child: PathOf = Rc::new(move || {
                        let mut p = parent();
                        p.push(row.with_item(|(i, _)| *i));
                        p
                    });
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(node_view(tree, child, registry.clone(), streaming))
                },
            ))
            .into_element()
        }
        Shape::Invalid => {
            let path = path.clone();
            note_box(move || {
                tree.with(|t| match at(t, &path()) {
                    Some(GenUiNode::Invalid(why)) => why.clone(),
                    _ => String::new(),
                })
            })
            .named("gen-ui-invalid")
            .into_element()
        }
        Shape::Empty => Element::Empty,
    })
    .into_element()
}

/// A short inline note in the danger tone.
fn note_box(words: impl Fn() -> String + 'static) -> gui::Div {
    let c = use_chatcn();
    div()
        .role(Role::Note)
        .display(Display::Flex)
        .gap(8.0)
        .align_items(Align::Center)
        .padding(8.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().status.red.border)
        .background(move || c.get().status.red.bg)
        .text_size(12.0)
        .text_color(move || c.get().status.red.fg)
        .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
        .child(text_bound(words))
}

/// The kit's widget types as renderers, reporting through `act`; the fallback is the unknown-type error.
fn widget_renderers(act: Act) -> ToolRenderers {
    let a = act.clone();
    let b = act.clone();
    let c2 = act.clone();
    let d = act.clone();
    let f = act.clone();
    let e = act;
    ToolRenderers::new()
        .with("chart", |s| {
            typed(s, read_chart, |p, _| chart(move || p()).into_element())
        })
        .with("stat", |s| typed(s, read_stat, |p, _| stat_card(move || p())))
        .with("stats", |s| typed(s, read_stats, |p, _| stats_view(p)))
        .with("comparison", move |s| {
            let act = a.clone();
            typed(s, read_comparison, move |p, who| {
                comparison_table(move || {
                    let (act, who) = (act.clone(), who.clone());
                    p().on_select(move |id| {
                        act(action("select", &who(), Some(Json::String(id)), None, None, None));
                    })
                })
            })
        })
        .with("form", move |s| {
            let act = b.clone();
            typed(s, read_form, move |p, who| {
                form_widget(move || {
                    let (a1, w1, a2, w2) = (act.clone(), who.clone(), act.clone(), who.clone());
                    p().on_submit(move |values, reply| {
                        let values = Json::Object(values.into_iter().collect());
                        a1(action("form.submit", &w1(), Some(values), None, None, Some(reply)));
                    })
                    .on_cancel(move || a2(action("form.cancel", &w2(), None, None, None, None)))
                })
            })
        })
        .with("calculator", move |s| {
            let act = c2.clone();
            typed(s, read_calculator, move |p, who| {
                calculator_widget(move || {
                    let (act, who) = (act.clone(), who.clone());
                    p().on_submit(move |values, results| {
                        act(action(
                            "calculator.submit",
                            &who(),
                            Some(numbers(values)),
                            Some(numbers(results)),
                            None,
                            None,
                        ));
                    })
                })
                .into_element()
            })
        })
        .with("carousel", move |s| {
            let act = f.clone();
            typed(s, read_carousel, move |p, who| {
                card_carousel(move || {
                    let (act, who) = (act.clone(), who.clone());
                    p().on_select(move |item, _| {
                        act(action("select", &who(), Some(Json::String(item.id)), None, None, None));
                    })
                })
            })
        })
        .with("map", |s| typed(s, read_map, |p, _| map_placeholder(move || p())))
        .with("weather", |s| typed(s, read_weather, |p, _| weather_card(move || p())))
        .with("timeline", |s| {
            typed(s, read_timeline, |p, _| timeline_widget(move || p()))
        })
        .with("confirmation", move |s| {
            let act = d.clone();
            typed(s, read_confirmation, move |p, who| {
                confirmation_card(move || {
                    let (a1, w1, a2, w2) = (act.clone(), who.clone(), act.clone(), who.clone());
                    p().on_confirm(move |reply| a1(action("confirm", &w1(), None, None, None, Some(reply))))
                        .on_cancel(move || a2(action("cancel", &w2(), None, None, None, None)))
                })
            })
        })
        .with("text", |s| typed(s, read_text, |p, _| text_view(p)))
        .with("button", move |s| {
            let act = e.clone();
            typed(s, read_button, move |p, who| button_view(p, act.clone(), who))
        })
        .fallback(unknown)
}

fn action(
    name: &str,
    who: &(String, Option<String>),
    values: Option<Json>,
    results: Option<Json>,
    payload: Option<Json>,
    reply: Option<ActionReply>,
) -> GenUiAction {
    GenUiAction {
        name: name.to_owned(),
        widget: who.0.clone(),
        id: who.1.clone(),
        values,
        results,
        payload,
        reply,
    }
}

fn numbers(m: BTreeMap<String, f64>) -> Json {
    Json::Object(
        m.into_iter()
            .map(|(k, v)| (k, serde_json::Number::from_f64(v).map_or(Json::Null, Json::Number)))
            .collect(),
    )
}

/// What a type nobody renders draws: the error and the supported types.
fn unknown(s: ToolSource) -> gui::Div {
    note_box(move || {
        format!(
            "Unknown widget \u{201c}{}\u{201d}. Supported: {}.",
            s.get().name,
            GEN_UI_TYPES.join(", ")
        )
    })
    .named("gen-ui-unknown")
    .role(Role::Alert)
}

/// Reads a widget's props from a spec; pushes what fails, with its path.
type Reader<P> = fn(&Json, bool, &mut Vec<String>) -> P;
/// The widget's type and id, read when it acts.
type Who = Rc<dyn Fn() -> (String, Option<String>)>;

/// A widget whose props `read` takes from the call's input, drawn by `draw`, with the first failing path as a note
/// once the spec is complete.
fn typed<P: Clone + PartialEq + 'static>(
    s: ToolSource,
    read: Reader<P>,
    draw: impl FnOnce(Rc<dyn Fn() -> P>, Who) -> Element + Clone + 'static,
) -> Element {
    once::component(move || {
        let parsed = {
            let s = s.clone();
            Computed::new(move || {
                let call = s.get();
                let streaming = call.state == ToolDisplayState::InputStreaming;
                let mut errs = Vec::new();
                let p = read(call.input.as_ref().unwrap_or(&Json::Null), streaming, &mut errs);
                (p, if streaming { None } else { errs.into_iter().next() })
            })
        };
        let who: Who = Rc::new(move || {
            let call = s.get();
            (call.name, call.title)
        });
        let view = draw(Rc::new(move || parsed.with(|x| x.0.clone())), who);
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(view)
            .child(show(
                move || parsed.with(|x| x.1.is_some()),
                move || note_box(move || parsed.with(|x| x.1.clone().unwrap_or_default())).named("gen-ui-note"),
            ))
    })
    .into_element()
}

// ---------------------------------------------------------------- reading props

/// The first of `keys` in `v`, not null.
fn get<'a>(v: &'a Json, keys: &[&str]) -> Option<&'a Json> {
    keys.iter().find_map(|k| v.get(k).filter(|x| !x.is_null()))
}

fn text(v: &Json, keys: &[&str]) -> Option<String> {
    crate::agents::renderers::text_field(Some(v), keys)
}

/// A number; anything else there is an error at `path.key`.
fn num(v: &Json, keys: &[&str], path: &str, errs: &mut Vec<String>) -> Option<f64> {
    let x = get(v, keys)?;
    match x.as_f64().filter(|f| f.is_finite()) {
        Some(n) => Some(n),
        None => {
            errs.push(format!(
                "{path}.{}: Expected number",
                keys.first().copied().unwrap_or("")
            ));
            None
        }
    }
}

/// A count (a whole number from 0); anything else there is an error at `path.key`.
fn count(v: &Json, keys: &[&str], path: &str, errs: &mut Vec<String>) -> Option<usize> {
    let x = get(v, keys)?;
    match x.as_u64().and_then(|n| usize::try_from(n).ok()) {
        Some(n) => Some(n),
        None => {
            errs.push(format!(
                "{path}.{}: Expected a whole number from 0",
                keys.first().copied().unwrap_or("")
            ));
            None
        }
    }
}

/// Every validation key a field spec may carry, read in one place: `required`, `minLength`, `maxLength`,
/// `pattern` (and its `patternMessage`), `min` and `max`.
fn validation(field: FormField, f: &Json, path: &str, errs: &mut Vec<String>) -> FormField {
    field
        .required(flag(f, &["required"]))
        .min_length(count(f, &["minLength"], path, errs))
        .max_length(count(f, &["maxLength"], path, errs))
        .pattern(text(f, &["pattern"]))
        .pattern_message(text(f, &["patternMessage"]))
        .min(num(f, &["min"], path, errs))
        .max(num(f, &["max"], path, errs))
}

fn flag(v: &Json, keys: &[&str]) -> bool {
    get(v, keys).and_then(Json::as_bool).unwrap_or(false)
}

fn list<'a>(v: &'a Json, keys: &[&str]) -> &'a [Json] {
    get(v, keys).and_then(Json::as_array).map_or(&[][..], Vec::as_slice)
}

fn required(v: &Json, key: &str, path: &str, errs: &mut Vec<String>) -> String {
    text(v, &[key]).unwrap_or_else(|| {
        errs.push(format!("{path}.{key}: Required"));
        String::new()
    })
}

fn format_of(v: &Json) -> NumberFormat {
    text(v, &["format"])
        .and_then(|f| NumberFormat::from_name(&f))
        .unwrap_or_default()
}

fn read_chart(v: &Json, streaming: bool, errs: &mut Vec<String>) -> ChartProps {
    let series: Vec<ChartSeries> = list(v, &["series"])
        .iter()
        .filter_map(|s| {
            let key = text(s, &["key", "dataKey"])?;
            Some(ChartSeries::new(key).label(text(s, &["label", "name"])))
        })
        .collect();
    let keys: Vec<String> = if series.is_empty() {
        vec!["value".to_owned()]
    } else {
        series.iter().map(|s| s.key.clone()).collect()
    };
    let data = list(v, &["data"])
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let path = format!("props.data.{i}");
            let label = text(d, &["label", "name", "x"]).unwrap_or_default();
            let values = keys.iter().map(|k| num(d, &[k.as_str()], &path, errs)).collect();
            ChartDatum::new(label, values)
        })
        .collect();
    let kind = text(v, &["type", "chartType", "kind"])
        .and_then(|t| ChartType::from_name(&t))
        .unwrap_or_default();
    let p = ChartProps::new(kind, data)
        .series(series)
        .title(text(v, &["title"]))
        .description(text(v, &["description"]))
        .footer(text(v, &["footer"]))
        .unit(text(v, &["unit"]))
        .format(format_of(v))
        .currency(text(v, &["currency"]).unwrap_or_default())
        .stacked(flag(v, &["stacked"]))
        .expected_count(
            get(v, &["expectedCount"])
                .and_then(Json::as_u64)
                .and_then(|n| usize::try_from(n.min(500)).ok()),
        )
        .streaming(streaming);
    // An invalid chart keeps its frame and offers what did read as a table.
    match errs.first() {
        Some(e) if !streaming => p.error(Some(format!("Some values could not be drawn ({e})."))),
        _ => p,
    }
}

fn stat_from(v: &Json, path: &str, streaming: bool, errs: &mut Vec<String>) -> StatCardProps {
    let label = required(v, "label", path, errs);
    let value = match get(v, &["value"]) {
        Some(Json::String(s)) => Some(StatValue::from(s.as_str())),
        Some(_) => num(v, &["value"], path, errs).map(StatValue::from),
        None => None,
    };
    let delta = match get(v, &["delta", "change"]) {
        Some(Json::Object(_)) => {
            let d = get(v, &["delta", "change"]).unwrap_or(&Json::Null);
            num(d, &["value"], &format!("{path}.delta"), errs).map(|n| StatDelta::new(n).label(text(d, &["label"])))
        }
        Some(_) => num(v, &["delta", "change"], path, errs).map(StatDelta::new),
        None => None,
    };
    let target = get(v, &["target"]).and_then(|t| match t {
        Json::Object(_) => {
            num(t, &["value"], &format!("{path}.target"), errs).map(|n| StatTarget::new(n).label(text(t, &["label"])))
        }
        _ => num(v, &["target"], path, errs).map(StatTarget::new),
    });
    let trend = list(v, &["trend", "sparkline"])
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let n = x.as_f64().filter(|f| f.is_finite());
            if n.is_none() {
                errs.push(format!("{path}.trend.{i}: Expected number"));
            }
            n
        })
        .collect();
    StatCardProps::new(label, 0.0)
        .value(value)
        .format(format_of(v))
        .unit(text(v, &["unit"]))
        .currency(text(v, &["currency"]).unwrap_or_default())
        .delta(delta)
        .good_direction(
            text(v, &["goodDirection", "good"])
                .and_then(|g| GoodDirection::from_name(&g))
                .unwrap_or_default(),
        )
        .trend(trend)
        .target(target)
        .hint(text(v, &["hint"]))
        .streaming(streaming)
}

fn read_stat(v: &Json, streaming: bool, errs: &mut Vec<String>) -> StatCardProps {
    stat_from(v, "props", streaming, errs)
}

fn read_stats(v: &Json, streaming: bool, errs: &mut Vec<String>) -> Vec<StatCardProps> {
    list(v, &["items", "stats", "cards"])
        .iter()
        .enumerate()
        .map(|(i, s)| stat_from(s, &format!("props.items.{i}"), streaming, errs))
        .collect()
}

fn stats_view(p: Rc<dyn Fn() -> Vec<StatCardProps>>) -> Element {
    let n = {
        let p = p.clone();
        move || p().len()
    };
    dynamic_view(n, move |count: &usize| {
        let cards = (0..*count).map(|i| {
            let p = p.clone();
            stat_card(move || p().get(i).cloned().unwrap_or_default())
        });
        stat_card_group(cards).into_element()
    })
    .into_element()
}

fn read_comparison(v: &Json, streaming: bool, errs: &mut Vec<String>) -> ComparisonTableProps {
    let attributes: Vec<ComparisonAttribute> = list(v, &["attributes", "rows"])
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let path = format!("props.attributes.{i}");
            let key = required(a, "key", &path, errs);
            let label = text(a, &["label"]).unwrap_or_else(|| key.clone());
            let better = match text(a, &["better"]).as_deref() {
                Some("lower" | "low" | "min") => Some(Better::Lower),
                Some("higher" | "high" | "max") => Some(Better::Higher),
                _ => None,
            };
            ComparisonAttribute::new(key, label)
                .kind(
                    text(a, &["type", "kind"])
                        .and_then(|t| AttributeType::from_name(&t))
                        .unwrap_or_default(),
                )
                .better(better)
                .unit(text(a, &["unit"]))
        })
        .collect();
    let options = list(v, &["options", "columns"])
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let path = format!("props.options.{i}");
            let id = text(o, &["id"]).unwrap_or_else(|| i.to_string());
            let name = required(o, "name", &path, errs);
            let values = get(o, &["values"]).unwrap_or(o);
            attributes.iter().fold(
                ComparisonOption::new(id, name)
                    .description(text(o, &["description"]))
                    .recommended(flag(o, &["recommended"])),
                |opt, a| {
                    let v = match get(values, &[a.key.as_str()]) {
                        Some(Json::Bool(b)) => ComparisonValue::Bool(*b),
                        Some(Json::Number(n)) => n.as_f64().map_or(ComparisonValue::Missing, ComparisonValue::Number),
                        Some(Json::String(s)) => ComparisonValue::Text(s.clone()),
                        _ => ComparisonValue::Missing,
                    };
                    opt.value(a.key.clone(), v)
                },
            )
        })
        .collect();
    let selectable = flag(v, &["selectable"]) || get(v, &["selectLabel"]).is_some();
    ComparisonTableProps::new(options, attributes)
        .title(text(v, &["title"]))
        .footer(text(v, &["footer"]))
        .currency(text(v, &["currency"]).unwrap_or_default())
        .select_label(selectable.then(|| text(v, &["selectLabel"]).unwrap_or_else(|| "Choose".to_owned())))
        .selected_id(text(v, &["selectedId"]))
        .streaming(streaming)
}

fn read_form(v: &Json, streaming: bool, errs: &mut Vec<String>) -> FormWidgetProps {
    let fields = list(v, &["fields"])
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let path = format!("props.fields.{i}");
            let name = required(f, "name", &path, errs);
            let label = text(f, &["label"]).unwrap_or_else(|| name.clone());
            let kind = text(f, &["type"])
                .and_then(|t| FieldType::from_name(&t))
                .unwrap_or_default();
            let options = list(f, &["options"])
                .iter()
                .filter_map(|o| match o {
                    Json::String(s) => Some(FieldOption::new(s.clone(), s.clone())),
                    _ => {
                        let value = text(o, &["value"])?;
                        let label = text(o, &["label"]).unwrap_or_else(|| value.clone());
                        Some(FieldOption::new(value, label).description(text(o, &["description"])))
                    }
                })
                .collect();
            let field = FormField::new(name, label, kind)
                .description(text(f, &["description", "hint"]))
                .placeholder(text(f, &["placeholder"]))
                .default_value(text(f, &["defaultValue", "default"]))
                .step(num(f, &["step"], &path, errs))
                .half(flag(f, &["half"]))
                .options(options);
            validation(field, f, &path, errs)
        })
        .collect();
    FormWidgetProps::new(fields)
        .title(text(v, &["title"]))
        .description(text(v, &["description"]))
        .submit_label(text(v, &["submitLabel"]))
        .cancel_label(text(v, &["cancelLabel"]))
        .streaming(streaming)
        .expected_fields(
            get(v, &["expectedFields"])
                .and_then(Json::as_u64)
                .and_then(|n| usize::try_from(n.min(50)).ok()),
        )
}

fn read_calculator(v: &Json, _streaming: bool, errs: &mut Vec<String>) -> CalculatorWidgetProps {
    let inputs = list(v, &["inputs"])
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let path = format!("props.inputs.{i}");
            let name = required(x, "name", &path, errs);
            let label = text(x, &["label"]).unwrap_or_else(|| name.clone());
            let min = num(x, &["min"], &path, errs).unwrap_or(0.0);
            let max = num(x, &["max"], &path, errs).unwrap_or(100.0);
            CalculatorInput::new(name, label, min, max)
                .step(num(x, &["step"], &path, errs))
                .default_value(num(x, &["defaultValue", "default", "value"], &path, errs))
                .format(format_of(x))
                .unit(text(x, &["unit"]))
        })
        .collect();
    let outputs = list(v, &["outputs"])
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let path = format!("props.outputs.{i}");
            let name = required(x, "name", &path, errs);
            let label = text(x, &["label"]).unwrap_or_else(|| name.clone());
            CalculatorOutput::new(name, label, required(x, "formula", &path, errs))
                .format(format_of(x))
                .primary(flag(x, &["primary"]))
                .hint(text(x, &["hint"]))
        })
        .collect();
    CalculatorWidgetProps::new(inputs, outputs)
        .title(text(v, &["title"]))
        .currency(text(v, &["currency"]).unwrap_or_default())
        .submit_label(text(v, &["submitLabel"]))
}

fn condition(v: &Json) -> Option<WeatherCondition> {
    text(v, &["condition"]).and_then(|c| WeatherCondition::from_name(&c))
}

fn read_weather(v: &Json, streaming: bool, errs: &mut Vec<String>) -> WeatherCardProps {
    let p = "props";
    let hourly = list(v, &["hourly"])
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let path = format!("props.hourly.{i}");
            WeatherHour::new(
                text(h, &["time"]).unwrap_or_default(),
                num(h, &["temp"], &path, errs).unwrap_or(0.0),
            )
            .condition(condition(h))
            .precip(num(h, &["precip"], &path, errs))
        })
        .collect();
    let daily = list(v, &["daily"])
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let path = format!("props.daily.{i}");
            let low = num(d, &["low"], &path, errs).unwrap_or(0.0);
            let high = num(d, &["high"], &path, errs).unwrap_or(low);
            WeatherDay::new(text(d, &["day"]).unwrap_or_default(), low, high)
                .condition(condition(d))
                .precip(num(d, &["precip"], &path, errs))
        })
        .collect();
    WeatherCardProps::new(text(v, &["location"]).unwrap_or_default())
        .updated(text(v, &["updated"]))
        .temp(num(v, &["temp"], p, errs))
        .high(num(v, &["high"], p, errs))
        .low(num(v, &["low"], p, errs))
        .feels_like(num(v, &["feelsLike"], p, errs))
        .unit(if text(v, &["unit"]).as_deref() == Some("F") {
            TempUnit::F
        } else {
            TempUnit::C
        })
        .condition(condition(v))
        .humidity(num(v, &["humidity"], p, errs))
        .wind(text(v, &["wind"]))
        .hourly(hourly)
        .daily(daily)
        .streaming(streaming)
}

fn read_carousel(v: &Json, streaming: bool, errs: &mut Vec<String>) -> CardCarouselProps {
    let items = list(v, &["items"])
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let path = format!("props.items.{i}");
            let id = text(it, &["id"]).unwrap_or_else(|| format!("item-{i}"));
            CarouselItem::new(id, required(it, "title", &path, errs))
                .subtitle(text(it, &["subtitle"]))
                .price(text(it, &["price"]))
                .rating(num(it, &["rating"], &path, errs))
                .reviews(num(it, &["reviews"], &path, errs).and_then(|n| u64::try_from(whole(n)).ok()))
                .meta(
                    list(it, &["meta"])
                        .iter()
                        .filter_map(|m| m.as_str().map(str::to_owned))
                        .collect(),
                )
                .badge(text(it, &["badge"]))
                .href(text(it, &["href"]))
        })
        .collect();
    let mut p = CardCarouselProps::new(items)
        .title(text(v, &["title"]))
        .description(text(v, &["description", "subtitle"]))
        .loading(flag(v, &["loading"]))
        .streaming(streaming)
        .empty(text(v, &["empty"]));
    if let Some(n) = num(v, &["expectedCount"], "props", errs) {
        p = p.expected_count(usize::try_from(whole(n)).unwrap_or(0));
    }
    if let Some(w) = num(v, &["itemWidth"], "props", errs) {
        p = p.item_width(narrow(w));
    }
    p
}

fn read_map(v: &Json, _streaming: bool, errs: &mut Vec<String>) -> MapPlaceholderProps {
    let p = "props";
    let mut m = MapPlaceholderProps::new(required(v, "name", p, errs))
        .address(text(v, &["address"]))
        .lat(num(v, &["lat", "latitude"], p, errs))
        .lng(num(v, &["lng", "lon", "longitude"], p, errs))
        .meta(
            list(v, &["meta"])
                .iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect(),
        )
        .loading(flag(v, &["loading"]));
    match get(v, &["directionsHref"]) {
        Some(Json::Bool(false)) => m = m.directions(MapDirections::Off),
        Some(Json::String(h)) => m = m.directions(MapDirections::Href(h.clone())),
        _ => {}
    }
    if let Some(h) = num(v, &["height"], p, errs) {
        m = m.height(narrow(h));
    }
    m
}

fn read_timeline(v: &Json, streaming: bool, errs: &mut Vec<String>) -> TimelineWidgetProps {
    let items = list(v, &["items", "events", "steps"])
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let title = required(x, "title", &format!("props.items.{i}"), errs);
            TimelineItem::new(text(x, &["id"]).unwrap_or_else(|| i.to_string()), title)
                .time(text(x, &["time"]))
                .description(text(x, &["description"]))
                .meta(text(x, &["meta"]))
                .status(text(x, &["status"]).and_then(|s| TimelineStatus::from_name(&s)))
                .group(text(x, &["group"]))
        })
        .collect();
    let variant = if text(v, &["variant"]).as_deref() == Some("steps") {
        TimelineVariant::Steps
    } else {
        TimelineVariant::Events
    };
    TimelineWidgetProps::new(items)
        .title(text(v, &["title"]))
        .variant(variant)
        .streaming(streaming)
}

fn read_confirmation(v: &Json, streaming: bool, errs: &mut Vec<String>) -> ConfirmationCardProps {
    let details = list(v, &["details"])
        .iter()
        .map(|d| {
            ConfirmationDetail::new(
                text(d, &["label"]).unwrap_or_default(),
                text(d, &["value"]).unwrap_or_default(),
            )
            .detail(text(d, &["detail"]))
        })
        .collect();
    let lines = list(v, &["lineItems"])
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let amount = num(l, &["amount"], &format!("props.lineItems.{i}"), errs).unwrap_or(0.0);
            ConfirmationLine::new(text(l, &["label"]).unwrap_or_default(), amount)
        })
        .collect();
    let total = match get(v, &["total"]) {
        Some(t @ Json::Object(_)) => num(t, &["amount"], "props.total", errs),
        Some(_) => num(v, &["total"], "props", errs),
        None => None,
    };
    let mut p = ConfirmationCardProps::new(required(v, "title", "props", errs))
        .description(text(v, &["description"]))
        .source(text(v, &["source"]))
        .details(details)
        .line_items(lines)
        .total(total)
        .currency(text(v, &["currency"]).unwrap_or_default())
        .note(text(v, &["note"]))
        .streaming(streaming);
    if let Some(l) = text(v, &["confirmLabel"]) {
        p = p.confirm_label(l);
    }
    if let Some(l) = text(v, &["cancelLabel"]) {
        p = p.cancel_label(l);
    }
    p
}

/// A `text` widget's words and how they read.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct TextSpec {
    text: String,
    variant: String,
}

fn read_text(v: &Json, _streaming: bool, errs: &mut Vec<String>) -> TextSpec {
    TextSpec {
        text: required(v, "text", "props", errs),
        variant: text(v, &["variant"]).unwrap_or_default(),
    }
}

fn text_view(p: Rc<dyn Fn() -> TextSpec>) -> Element {
    let c = use_chatcn();
    let variant = {
        let p = p.clone();
        move || p().variant
    };
    dynamic_view(variant, move |v: &String| {
        let p = p.clone();
        let t = text_bound(move || p().text).named("gen-ui-text");
        match v.as_str() {
            "heading" | "h1" | "h2" | "h3" => t.role(Role::Heading).text_size(18.0).font_weight(600).into_element(),
            "title" | "h4" | "h5" => t.role(Role::Heading).text_size(15.0).font_weight(600).into_element(),
            "caption" => t.text_size(12.0).text_color(move || c.get().fg_muted).into_element(),
            _ => t.text_size(14.0).into_element(),
        }
    })
    .into_element()
}

/// A `button` widget.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct ButtonSpec {
    label: String,
    action: Json,
    payload: Json,
    variant: String,
}

fn read_button(v: &Json, _streaming: bool, errs: &mut Vec<String>) -> ButtonSpec {
    ButtonSpec {
        label: required(v, "label", "props", errs),
        action: get(v, &["action"]).cloned().unwrap_or(Json::Null),
        payload: get(v, &["payload"]).cloned().unwrap_or(Json::Null),
        variant: text(v, &["variant"]).unwrap_or_default(),
    }
}

fn button_view(p: Rc<dyn Fn() -> ButtonSpec>, act: Act, who: Who) -> Element {
    let variant = {
        let p = p.clone();
        move || p().variant
    };
    dynamic_view(variant, move |v: &String| {
        let kind = match v.as_str() {
            "outline" | "secondary" => ButtonVariant::Outline,
            "ghost" => ButtonVariant::Ghost,
            _ => ButtonVariant::Default,
        };
        let (p, label, words, act, who) = (p.clone(), p.clone(), p.clone(), act.clone(), who.clone());
        div()
            .display(Display::Flex)
            .child(
                button(kind, ButtonSize::Sm)
                    .named("gen-ui-button")
                    .into_div()
                    .aria_label(move || Some(label().label))
                    .child(text_bound(move || words().label))
                    .on_click(move |_| {
                        let spec = gui::untrack(|| p());
                        let payload = serde_json::json!({ "action": spec.action, "payload": spec.payload });
                        act(action("button", &who(), None, None, Some(payload), None));
                    }),
            )
            .into_element()
    })
    .into_element()
}

// ---------------------------------------------------------------- reading parts

/// The spec a tool call carries, and whether it is still streaming: its input, or while the input streams, the text
/// so far. `None` when it has neither.
#[must_use]
pub fn gen_ui_from_call(call: &ToolCallProps) -> Option<GenUiProps> {
    let streaming = call.state == ToolDisplayState::InputStreaming;
    let spec = match (&call.input, &call.input_text) {
        (_, Some(t)) if streaming => GenUiInput::Text(t.clone()),
        (Some(v), _) => GenUiInput::Json(v.get("spec").cloned().unwrap_or_else(|| v.clone())),
        (None, Some(t)) => GenUiInput::Text(t.clone()),
        (None, None) => return None,
    };
    Some(GenUiProps { spec, streaming })
}

/// The spec a message part carries: a `data-genui` part's payload, or a tool call's input.
#[must_use]
pub fn gen_ui_from_part(part: &ChatcnPart) -> Option<GenUiProps> {
    match part {
        ChatcnPart::Data { name, data, .. } if name == "genui" => Some(GenUiProps::new(data.clone())),
        ChatcnPart::Tool(t) => gen_ui_from_call(&ToolCallProps::from_part(t)),
        _ => None,
    }
}

/// Renderers for tools whose input is a spec (`render_ui`, `show_ui`, `genui`): the call draws as widgets, actions
/// go to `on_action`.
#[must_use]
pub fn gen_ui_renderers(on_action: impl Fn(GenUiAction) + 'static) -> ToolRenderers {
    let on_action: Act = Rc::new(on_action);
    ToolRenderers::new().with_names(&["render_ui", "show_ui", "genui"], move |s: ToolSource| {
        let on_action = on_action.clone();
        gen_ui(move || gen_ui_from_call(&s.get()).unwrap_or_default()).on_action(move |a| on_action(a))
    })
}
