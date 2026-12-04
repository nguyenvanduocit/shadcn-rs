//! Generation stats: how a response was made. Model, time to first token, speed, tokens in and out, cost and why
//! it stopped, as one quiet line under a message (`Inline`), an info button that opens the breakdown
//! (`Popover`), or the breakdown in place for an inspector (`Panel`).
//!
//! The line leaves out what was not reported and the breakdown says Not reported. A token limit and the content
//! filter read in amber with a warning glyph and a hint, an error in red. With `live`, time to first token, speed
//! and output tokens hold their slots from the start at a fixed width in tabular digits, so nothing in the line
//! moves as figures arrive; the status reads Streaming.
//!
//! Both layouts are description lists: a short label (TTFT) is hidden from the reader, who hears the full term.
//! The popover opens after 300 ms of mouse hover, or on press; a press while hover-opened pins it; Escape closes it
//! and returns focus to the button. Figures change in place with no transition.

use std::rc::Rc;
use std::time::Duration;

use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Div, Element, Icon, Role, Signal, clock, div, icon, text_bound};

use super::parts::{format_cost, format_speed, format_time, group_digits, time_parts};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How the stats are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GenerationStatsVariant {
    /// One quiet line of figures.
    #[default]
    Inline,
    /// An info button that opens the breakdown.
    Popover,
    /// The breakdown in place.
    Panel,
}

/// A figure of the inline line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GenerationStatField {
    /// The model id, in mono.
    Model,
    /// Time to first token.
    Ttft,
    /// Output speed.
    Speed,
    /// Input and output tokens.
    Tokens,
    /// What it cost.
    Cost,
    /// Why it stopped.
    Finish,
    /// Total time.
    Duration,
}

/// The inline fields by default, in order.
pub const GENERATION_STAT_FIELDS: [GenerationStatField; 6] = [
    GenerationStatField::Model,
    GenerationStatField::Ttft,
    GenerationStatField::Speed,
    GenerationStatField::Tokens,
    GenerationStatField::Cost,
    GenerationStatField::Finish,
];

/// Why a generation stopped, by the AI SDK's names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FinishReason {
    /// It finished (`stop`).
    Stop,
    /// It hit the token limit (`length`).
    Length,
    /// It stopped to call tools (`tool-calls`).
    ToolCalls,
    /// The content filter stopped it (`content-filter`).
    ContentFilter,
    /// The provider failed (`error`).
    Error,
    /// Anything else, by its name.
    Other(String),
}

impl FinishReason {
    /// The reason an AI SDK name gives: `stop`, `length`, `tool-calls`, `content-filter`, `error`, else other.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "stop" => Self::Stop,
            "length" => Self::Length,
            "tool-calls" => Self::ToolCalls,
            "content-filter" => Self::ContentFilter,
            "error" => Self::Error,
            other => Self::Other(other.to_owned()),
        }
    }

    /// Its AI SDK name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Stop => "stop",
            Self::Length => "length",
            Self::ToolCalls => "tool-calls",
            Self::ContentFilter => "content-filter",
            Self::Error => "error",
            Self::Other(n) => n,
        }
    }

    /// What a reader sees: Complete, Max tokens, Tool calls, Filtered, Error, Other.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Stop => "Complete",
            Self::Length => "Max tokens",
            Self::ToolCalls => "Tool calls",
            Self::ContentFilter => "Filtered",
            Self::Error => "Error",
            Self::Other(_) => "Other",
        }
    }

    /// How to fix it, for the reasons that need fixing.
    #[must_use]
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::Length => Some("The answer was cut short. Raise the output limit or ask it to continue."),
            Self::ContentFilter => Some("The provider's filter stopped the answer. Rephrase the request."),
            Self::Error => Some("The provider failed mid-answer. Try again."),
            _ => None,
        }
    }

    /// Whether it reads as a warning (amber) or a failure (red).
    fn tone(&self) -> Tone {
        match self {
            Self::Length | Self::ContentFilter => Tone::Warn,
            Self::Error => Tone::Fail,
            _ => Tone::Plain,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Plain,
    Warn,
    Fail,
}

/// What a generation reported.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GenerationStatsProps {
    /// The layout.
    pub variant: GenerationStatsVariant,
    /// The model id.
    pub model: Option<String>,
    /// Time to first token, ms.
    pub ttft_ms: Option<f64>,
    /// Total time, ms.
    pub duration_ms: Option<f64>,
    /// Output speed, tokens per second.
    pub tokens_per_second: Option<f64>,
    /// Input tokens.
    pub input_tokens: Option<u64>,
    /// Of the input, how many came from the cache.
    pub cached_input_tokens: Option<u64>,
    /// Output tokens.
    pub output_tokens: Option<u64>,
    /// Of the output, how many were reasoning.
    pub reasoning_tokens: Option<u64>,
    /// What it cost.
    pub cost: Option<f64>,
    /// The cost's currency, an ISO code (`USD`).
    pub currency: String,
    /// Why it stopped.
    pub finish_reason: Option<FinishReason>,
    /// Still generating: fixed-width figures and a Streaming status.
    pub live: bool,
    /// The inline fields, in order.
    pub fields: Vec<GenerationStatField>,
    /// The popover button's name.
    pub label: String,
    /// The popover is open at mount.
    pub default_open: bool,
}

impl Default for GenerationStatsProps {
    fn default() -> Self {
        Self {
            variant: GenerationStatsVariant::Inline,
            model: None,
            ttft_ms: None,
            duration_ms: None,
            tokens_per_second: None,
            input_tokens: None,
            cached_input_tokens: None,
            output_tokens: None,
            reasoning_tokens: None,
            cost: None,
            currency: "USD".to_owned(),
            finish_reason: None,
            live: false,
            fields: GENERATION_STAT_FIELDS.to_vec(),
            label: "Generation stats".to_owned(),
            default_open: false,
        }
    }
}

impl GenerationStatsProps {
    setters!(
        variant: GenerationStatsVariant,
        model: Option<String>,
        ttft_ms: Option<f64>,
        duration_ms: Option<f64>,
        tokens_per_second: Option<f64>,
        input_tokens: Option<u64>,
        cached_input_tokens: Option<u64>,
        output_tokens: Option<u64>,
        reasoning_tokens: Option<u64>,
        cost: Option<f64>,
        currency: String,
        finish_reason: Option<FinishReason>,
        live: bool,
        fields: Vec<GenerationStatField>,
        label: String,
        default_open: bool,
    );

    /// Whether nothing at all was reported.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.model.is_none()
            && self.ttft_ms.is_none()
            && self.duration_ms.is_none()
            && self.tokens_per_second.is_none()
            && self.input_tokens.is_none()
            && self.output_tokens.is_none()
            && self.cost.is_none()
            && self.finish_reason.is_none()
            && !self.live
    }

    /// The inline fields shown: those reported, and while live the slots that fill in.
    #[must_use]
    pub fn shown_fields(&self) -> Vec<GenerationStatField> {
        self.fields
            .iter()
            .copied()
            .filter(|f| match f {
                GenerationStatField::Model => self.model.is_some(),
                GenerationStatField::Ttft => self.ttft_ms.is_some() || self.live,
                GenerationStatField::Speed => self.tokens_per_second.is_some() || self.live,
                GenerationStatField::Tokens => self.input_tokens.is_some() || self.output_tokens.is_some() || self.live,
                GenerationStatField::Cost => self.cost.is_some(),
                GenerationStatField::Finish => self.finish_reason.is_some() || self.live,
                GenerationStatField::Duration => self.duration_ms.is_some(),
            })
            .fold(Vec::new(), |mut out, f| {
                if !out.contains(&f) {
                    out.push(f);
                }
                out
            })
    }
}

/// "Waiting": a live slot with no figure yet.
const WAITING: &str = "Waiting";
/// A live figure's fixed width, px: room for Waiting or five tabular digits at 12 px.
const LIVE_SLOT: f32 = 46.0;
/// A live unit's fixed width, px: room for `tok/s`.
const UNIT_SLOT: f32 = 30.0;

/// The stats of a generation.
pub fn generation_stats<M>(props: impl IntoValue<GenerationStatsProps, M>) -> Element {
    let props: Value<GenerationStatsProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let src = Rc::new(props);
        let data = {
            let src = src.clone();
            Computed::new(move || crate::read(&src))
        };
        let which = {
            let src = src.clone();
            move || crate::read(&src).variant
        };
        let src2 = src;
        dynamic_view(which, move |v: &GenerationStatsVariant| match v {
            GenerationStatsVariant::Inline => inline(c, src2.clone(), data).into_element(),
            GenerationStatsVariant::Panel => breakdown(c, src2.clone(), data, "panel").into_element(),
            GenerationStatsVariant::Popover => info_popover(c, src2.clone(), data),
        })
    })
    .into_element()
}

/// `width` px while live (0 for no slot), else as wide as it is.
fn slot(data: Computed<GenerationStatsProps>, width: f32) -> impl Fn() -> Length + 'static {
    move || {
        if width > 0.0 && data.with(|p| p.live) {
            Length::Px(width)
        } else {
            Length::Auto
        }
    }
}

/// A value at a fixed width while live, tabular, in muted ink.
fn figure(
    c: ChatcnHandle,
    data: Computed<GenerationStatsProps>,
    width: f32,
    value: impl Fn() -> String + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .justify_content(Justify::End)
        .flex_shrink(0.0)
        .width(slot(data, width))
        .text_color(move || c.get().fg_muted)
        .tabular_nums(true)
        .child(text_bound(value).nowrap(true))
}

/// A figure and its unit: `412 ms`. While live both hold their widths, so a unit that comes or changes (ms to s)
/// moves nothing.
fn with_unit(
    c: ChatcnHandle,
    data: Computed<GenerationStatsProps>,
    width: f32,
    value: impl Fn() -> String + 'static,
    unit: impl Fn() -> String + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .gap(4.0)
        .child(figure(c, data, width, value))
        .child(
            div()
                .flex_shrink(0.0)
                .width(slot(data, if width > 0.0 { UNIT_SLOT } else { 0.0 }))
                .child(text_bound(unit).nowrap(true)),
        )
}

/// The term a reader hears for a field.
fn term(f: GenerationStatField) -> &'static str {
    match f {
        GenerationStatField::Model => "Model",
        GenerationStatField::Ttft => "Time to first token",
        GenerationStatField::Speed => "Speed",
        GenerationStatField::Tokens => "Tokens",
        GenerationStatField::Cost => "Cost",
        GenerationStatField::Finish => "Finish reason",
        GenerationStatField::Duration => "Total time",
    }
}

/// A term heard and not seen.
fn heard_term(words: &'static str) -> Div {
    div()
        .role(Role::Term)
        .aria_label(words)
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .pass_through()
}

/// The finish status: Streaming while live, else the reason's label in its tone.
fn finish_label(p: &GenerationStatsProps) -> String {
    if p.live {
        "Streaming".to_owned()
    } else {
        p.finish_reason.as_ref().map_or("", FinishReason::label).to_owned()
    }
}

fn tone_of(p: &GenerationStatsProps) -> Tone {
    if p.live {
        Tone::Plain
    } else {
        p.finish_reason.as_ref().map_or(Tone::Plain, FinishReason::tone)
    }
}

fn tone_color(c: ChatcnHandle, tone: Tone, plain: gui::Color) -> gui::Color {
    match tone {
        Tone::Plain => plain,
        Tone::Warn => c.get().status.amber.fg,
        Tone::Fail => c.get().status.red.fg,
    }
}

/// The finish reason with its glyph when it warns.
fn finish(c: ChatcnHandle, src: Rc<Value<GenerationStatsProps>>, data: Computed<GenerationStatsProps>) -> Div {
    let warns = move || {
        crate::read(&src)
            .finish_reason
            .as_ref()
            .is_some_and(|r| r.tone() != Tone::Plain)
    };
    div()
        .named("generation-stats-finish")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .icon_size(12.0)
        .text_color(move || tone_color(c, data.with(tone_of), c.get().fg_subtle))
        .child(show(warns, || icon(Icon::TriangleAlert).aria_hidden(true)))
        .child(text_bound(move || data.with(finish_label)))
}

/// One inline field.
fn item(
    c: ChatcnHandle,
    src: Rc<Value<GenerationStatsProps>>,
    data: Computed<GenerationStatsProps>,
    f: GenerationStatField,
) -> Div {
    let opt_time = move |v: Option<f64>| {
        v.map_or_else(
            || (WAITING.to_owned(), ""),
            |ms| {
                let (v, u) = time_parts(ms);
                (v, u)
            },
        )
    };
    let dd = div()
        .role(Role::Definition)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .min_width(0.0)
        .direction(gui::Direction::Ltr);
    let dd = match f {
        GenerationStatField::Model => dd.child(
            text_bound(move || data.with(|p| p.model.clone().unwrap_or_default()))
                .named("generation-stats-model")
                .font_family(move || c.mono())
                .text_color(move || c.get().fg_muted)
                .truncate(true),
        ),
        GenerationStatField::Ttft => dd.child(gui::text("TTFT").aria_hidden(true)).child(with_unit(
            c,
            data,
            LIVE_SLOT,
            move || data.with(|p| opt_time(p.ttft_ms).0),
            move || data.with(|p| opt_time(p.ttft_ms).1.to_owned()),
        )),
        GenerationStatField::Duration => dd.child(with_unit(
            c,
            data,
            LIVE_SLOT,
            move || data.with(|p| opt_time(p.duration_ms).0),
            move || data.with(|p| opt_time(p.duration_ms).1.to_owned()),
        )),
        GenerationStatField::Speed => dd.child(with_unit(
            c,
            data,
            LIVE_SLOT,
            move || data.with(|p| p.tokens_per_second.map_or_else(|| WAITING.to_owned(), format_speed)),
            || "tok/s".to_owned(),
        )),
        GenerationStatField::Tokens => {
            let has_in = {
                let src = src.clone();
                move || crate::read(&src).input_tokens.is_some()
            };
            let has_out = {
                move || {
                    let p = crate::read(&src);
                    p.output_tokens.is_some() || p.live
                }
            };
            dd.child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(show(has_in, move || {
                        with_unit(
                            c,
                            data,
                            0.0,
                            move || data.with(|p| p.input_tokens.map(group_digits).unwrap_or_default()),
                            || "in".to_owned(),
                        )
                    }))
                    .child(show(has_out, move || {
                        with_unit(
                            c,
                            data,
                            LIVE_SLOT,
                            move || data.with(|p| p.output_tokens.map_or_else(|| WAITING.to_owned(), group_digits)),
                            || "out".to_owned(),
                        )
                        .named("generation-stats-output")
                    })),
            )
        }
        GenerationStatField::Cost => dd.child(figure(c, data, 0.0, move || {
            data.with(|p| p.cost.map(|v| format_cost(v, &p.currency)).unwrap_or_default())
        })),
        GenerationStatField::Finish => dd.child(finish(c, src, data)),
    };
    div()
        .named("generation-stats-item")
        .display(Display::Flex)
        .align_items(Align::Center)
        .min_width(0.0)
        .child(heard_term(if f == GenerationStatField::Finish {
            "Finish reason"
        } else {
            term(f)
        }))
        .child(dd)
}

/// The quiet line.
fn inline(c: ChatcnHandle, src: Rc<Value<GenerationStatsProps>>, data: Computed<GenerationStatsProps>) -> Div {
    let items = {
        let src = src.clone();
        move || crate::read(&src).shown_fields()
    };
    div()
        .named("generation-stats")
        .role(Role::DescriptionList)
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .column_gap(8.0)
        .row_gap(4.0)
        .min_width(0.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(each(
            items,
            |f: &GenerationStatField| *f,
            move |row| {
                let f = row.key();
                let dot = div()
                    .aria_hidden(true)
                    .size(3.0)
                    .flex_shrink(0.0)
                    .margin_right(8.0)
                    .radius(2.0)
                    .background(move || c.get().border_strong)
                    .display(move || {
                        if row.index() == 0 {
                            Display::None
                        } else {
                            Display::Block
                        }
                    });
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .min_width(0.0)
                    .child(dot)
                    .child(item(c, src.clone(), data, f))
            },
        ))
}

/// A breakdown row: the term, the value (Not reported when missing) and a quiet second figure.
fn row(
    c: ChatcnHandle,
    name: &'static str,
    words: &'static str,
    value: impl Fn() -> Option<String> + 'static,
    sub: impl Fn() -> Option<String> + 'static,
) -> Div {
    let value = Rc::new(value);
    let v2 = value.clone();
    div()
        .named(name)
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .align_items(Align::Baseline)
        .gap(16.0)
        .min_height(24.0)
        .child(gui::text(words).role(Role::Term).text_color(move || c.get().fg_muted))
        .child(
            div()
                .role(Role::Definition)
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(6.0)
                .tabular_nums(true)
                .direction(gui::Direction::Ltr)
                .child(
                    text_bound(move || sub().unwrap_or_default())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    text_bound(move || value().unwrap_or_else(|| "Not reported".to_owned()))
                        .text_color(move || if v2().is_some() { c.get().fg } else { c.get().fg_subtle }),
                ),
        )
}

fn divider(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .height(1.0)
        .margin_y(6.0)
        .background(move || c.get().border)
}

/// The full breakdown, for the panel and the popover.
fn breakdown(
    c: ChatcnHandle,
    src: Rc<Value<GenerationStatsProps>>,
    data: Computed<GenerationStatsProps>,
    variant: &'static str,
) -> Div {
    let d = data;
    let empty = {
        let src = src.clone();
        move || crate::read(&src).is_empty()
    };
    let rows = move || {
        let group = |rows: Vec<Div>| {
            rows.into_iter().fold(
                div()
                    .role(Role::DescriptionList)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column),
                Div::child,
            )
        };
        let time = |f: fn(&GenerationStatsProps) -> Option<f64>| move || d.with(|p| f(p).map(format_time));
        let live_time = |f: fn(&GenerationStatsProps) -> Option<f64>| {
            move || d.with(|p| f(p).map(format_time).or_else(|| p.live.then(|| WAITING.to_owned())))
        };
        let tokens = |f: fn(&GenerationStatsProps) -> Option<u64>| move || d.with(|p| f(p).map(group_digits));
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(group(vec![
                row(
                    c,
                    "generation-stats-row-model",
                    "Model",
                    move || d.with(|p| p.model.clone()),
                    || None,
                )
                .font_family(move || c.mono()),
                row(
                    c,
                    "generation-stats-row-ttft",
                    "Time to first token",
                    live_time(|p| p.ttft_ms),
                    || None,
                ),
                row(
                    c,
                    "generation-stats-row-duration",
                    "Total time",
                    time(|p| p.duration_ms),
                    || None,
                ),
                row(
                    c,
                    "generation-stats-row-speed",
                    "Speed",
                    move || {
                        d.with(|p| {
                            p.tokens_per_second
                                .map(|v| format!("{}\u{a0}tok/s", format_speed(v)))
                                .or_else(|| p.live.then(|| WAITING.to_owned()))
                        })
                    },
                    || None,
                ),
            ]))
            .child(divider(c))
            .child(group(vec![
                row(
                    c,
                    "generation-stats-row-input",
                    "Input tokens",
                    tokens(|p| p.input_tokens),
                    move || d.with(|p| p.cached_input_tokens.map(|n| format!("{} cached", group_digits(n)))),
                ),
                row(
                    c,
                    "generation-stats-row-output",
                    "Output tokens",
                    tokens(|p| p.output_tokens),
                    move || d.with(|p| p.reasoning_tokens.map(|n| format!("{} reasoning", group_digits(n)))),
                ),
                row(
                    c,
                    "generation-stats-row-cost",
                    "Cost",
                    move || d.with(|p| p.cost.map(|v| format_cost(v, &p.currency))),
                    || None,
                ),
            ]))
            .child(divider(c))
            .child(group(vec![
                row(
                    c,
                    "generation-stats-row-finish",
                    "Finish reason",
                    move || d.with(|p| (p.live || p.finish_reason.is_some()).then(|| finish_label(p))),
                    move || {
                        d.with(|p| {
                            if p.live {
                                None
                            } else {
                                p.finish_reason.as_ref().map(|r| r.name().to_owned())
                            }
                        })
                    },
                )
                .text_color(move || tone_color(c, d.with(tone_of), c.get().fg)),
            ]))
            .child(show(
                {
                    let src = src.clone();
                    move || {
                        let p = crate::read(&src);
                        !p.live && p.finish_reason.as_ref().and_then(FinishReason::hint).is_some()
                    }
                },
                move || {
                    div()
                        .named("generation-stats-hint")
                        .display(Display::Flex)
                        .gap(6.0)
                        .margin_top(6.0)
                        .icon_size(12.0)
                        .text_size(12.0)
                        .text_color(move || tone_color(c, d.with(tone_of), c.get().fg_muted))
                        .child(icon(Icon::TriangleAlert).aria_hidden(true).margin_top(2.0))
                        .child(text_bound(move || {
                            d.with(|p| {
                                p.finish_reason
                                    .as_ref()
                                    .and_then(FinishReason::hint)
                                    .unwrap_or("")
                                    .to_owned()
                            })
                        }))
                },
            ))
    };
    div()
        .named("generation-stats-breakdown")
        .aria_role_description(variant)
        .min_width(240.0)
        .text_size(13.0)
        .child(
            show(empty, move || {
                div()
                    .named("generation-stats-empty")
                    .text_color(move || c.get().fg_subtle)
                    .child(gui::text("No stats reported"))
            })
            .or_else(rows),
        )
}

/// The info button and its breakdown.
fn info_popover(
    c: ChatcnHandle,
    src: Rc<Value<GenerationStatsProps>>,
    data: Computed<GenerationStatsProps>,
) -> Element {
    let open = Signal::new(data.with_untracked(|p| p.default_open));
    // Hover opened and not pressed since: leaving closes it.
    let hovering = Signal::new(false);
    let pinned = Signal::new(false);
    let timer = Signal::new(None::<clock::TimerId>);
    let cancel = move || {
        if let Some(t) = timer.get_untracked() {
            clock::cancel(t);
            timer.set(None);
        }
    };
    let i = Interaction::new();
    let label = move || data.with(|p| p.label.clone());
    let trigger = div()
        .named("generation-stats-trigger")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .aria_expanded(move || Some(open.get()))
        .size(24.0)
        .hit_slop(10.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            if i.hovered() || open.get() {
                c.get().fg
            } else {
                c.get().fg_subtle
            }
        })
        .background(move || {
            if open.get() {
                Some(c.get().fill)
            } else {
                i.hovered().then(|| c.get().fill_hover)
            }
        })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_hover(move |inside| {
            cancel();
            if inside {
                if !open.get_untracked() {
                    let t = clock::after(Duration::from_millis(300), move || {
                        timer.set(None);
                        hovering.set(true);
                        pinned.set(false);
                        open.set(true);
                    });
                    timer.set(Some(t));
                }
            } else if hovering.get_untracked() && !pinned.get_untracked() {
                hovering.set(false);
                open.set(false);
            }
        })
        // The popover's own press handler runs after this one and flips `open`: a press on a hover-opened popover
        // pins it, so it hands the popover a closed state to flip back open; any other press is a plain toggle.
        .on_click(move |_| {
            cancel();
            let was_open = open.get_untracked();
            if was_open && hovering.get_untracked() && !pinned.get_untracked() {
                pinned.set(true);
                hovering.set(false);
                open.set(false);
            } else {
                hovering.set(false);
                pinned.set(!was_open);
            }
        })
        .child(icon(Icon::Info).aria_hidden(true));
    let trigger = motion::pressable(trigger, i, 0.95);
    crate::primitives::popover::popover(trigger, move |p| {
        p.padding(12.0)
            .child(breakdown(c, src, data, "popover").aria_label(move || Some(label())))
    })
    .open(open)
    .into_element()
}
