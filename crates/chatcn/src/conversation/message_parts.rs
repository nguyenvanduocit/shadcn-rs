//! Message parts: a message's parts drawn in order. Text streams with the caret, reasoning is one quiet line
//! ("Thinking", then "Thought for 4 s") that opens to the reasoning, consecutive tool calls are grouped as quiet
//! inline `tool_call`s, consecutive sources are a row of chips, a file is a chip, data parts draw what the caller
//! registered for their name, and a step boundary draws nothing.
//!
//! Each part keeps its own semantics: tool calls and reasoning are disclosures, sources are links. While a reply
//! streams and nothing is arriving (after a tool result, or before the first part), Thinking appears after 300 ms;
//! a quick gap shows nothing. A stopped reply shows its unfinished tool calls as cancelled.
//!
//! The parts are grouped by kind and keyed by their first index, so a token changes the last text alone and a new
//! tool call joins its group without rebuilding what came before.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text_bound};

use crate::agents::{ToolCallProps, ToolCallVariant, tool_call};
use crate::content::{FileCardProps, FileCardVariant, StreamingTextProps, file_card, streaming_text};
use crate::contract::{ChatcnMessage, ChatcnPart, TextState, ToolDisplayState, ToolPart};
use crate::conversation::parts::call;
use crate::conversation::thinking_indicator::{ThinkingIndicatorProps, thinking_indicator};
use crate::hooks::elapsed::{format_duration, use_elapsed};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Draws a text part: its text so far and whether it streams (plug in `content::markdown`).
pub type TextRenderer = Rc<dyn Fn(Computed<String>, Computed<bool>) -> Element>;
/// Adds to the props of a tool call drawn from its part (approval and retry handlers).
pub type ToolPropsFn = Rc<dyn Fn(&ToolPart, ToolCallProps) -> ToolCallProps>;
/// Draws a data part from its payload.
pub type DataRenderer = Rc<dyn Fn(Computed<crate::Json>) -> Element>;

/// What message parts draw and how.
#[derive(Clone)]
#[non_exhaustive]
pub struct MessagePartsProps {
    /// The message (a value or a closure).
    pub message: Value<ChatcnMessage>,
    /// The reply is streaming: Thinking shows in the gaps between parts.
    pub streaming: Value<bool>,
    /// The reply was stopped: unfinished tool calls show as cancelled.
    pub stopped: Value<bool>,
    /// Draws text parts; plain streaming text when `None`.
    pub render_text: Option<TextRenderer>,
    /// Adds to each tool call's props.
    pub tool_props: Option<ToolPropsFn>,
    /// The tool calls' look; inline by default.
    pub tool_variant: ToolCallVariant,
    /// Renderers of data parts by name (`weather` for `data-weather`); others draw nothing.
    pub data: HashMap<String, DataRenderer>,
    /// The thinking label.
    pub thinking_label: String,
    /// Called with a source's address when it is opened (gui opens no addresses).
    pub on_open_url: Option<Callback<String>>,
}

impl Default for MessagePartsProps {
    fn default() -> Self {
        Self {
            message: Value::Fixed(ChatcnMessage::new("", crate::Role::Assistant)),
            streaming: Value::Fixed(false),
            stopped: Value::Fixed(false),
            render_text: None,
            tool_props: None,
            tool_variant: ToolCallVariant::Inline,
            data: HashMap::new(),
            thinking_label: "Thinking".to_owned(),
            on_open_url: None,
        }
    }
}

impl MessagePartsProps {
    setters!(tool_variant: ToolCallVariant, thinking_label: String);

    /// The parts of `message` (a value or a closure).
    #[must_use]
    pub fn new<M>(message: impl IntoValue<ChatcnMessage, M>) -> Self {
        Self {
            message: message.into_value(),
            ..Self::default()
        }
    }

    /// Set [`streaming`](Self::streaming): a value or a closure.
    #[must_use]
    pub fn streaming<M>(mut self, streaming: impl IntoValue<bool, M>) -> Self {
        self.streaming = streaming.into_value();
        self
    }

    /// Set [`stopped`](Self::stopped): a value or a closure.
    #[must_use]
    pub fn stopped<M>(mut self, stopped: impl IntoValue<bool, M>) -> Self {
        self.stopped = stopped.into_value();
        self
    }

    /// Draw text parts with `f(text, streaming)`.
    #[must_use]
    pub fn render_text<E: IntoElement>(mut self, f: impl Fn(Computed<String>, Computed<bool>) -> E + 'static) -> Self {
        self.render_text = Some(Rc::new(move |t, s| f(t, s).into_element()));
        self
    }

    /// Add to each tool call's props: `f(part, props)`.
    #[must_use]
    pub fn tool_props(mut self, f: impl Fn(&ToolPart, ToolCallProps) -> ToolCallProps + 'static) -> Self {
        self.tool_props = Some(Rc::new(f));
        self
    }

    /// Draw data parts named `name` with `f`.
    #[must_use]
    pub fn data<E: IntoElement>(
        mut self,
        name: impl Into<String>,
        f: impl Fn(Computed<crate::Json>) -> E + 'static,
    ) -> Self {
        self.data.insert(name.into(), Rc::new(move |d| f(d).into_element()));
        self
    }

    /// Set [`on_open_url`](Self::on_open_url).
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }
}

/// What a run of parts is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Text,
    Reasoning,
    Tools,
    Sources,
    File,
    Data,
}

/// A run of parts drawn together: its kind and where it starts (its key) and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Group {
    kind: Kind,
    start: usize,
    end: usize,
}

fn kind_of(p: &ChatcnPart) -> Option<Kind> {
    match p {
        ChatcnPart::Text { .. } => Some(Kind::Text),
        ChatcnPart::Reasoning { .. } => Some(Kind::Reasoning),
        ChatcnPart::Tool(_) => Some(Kind::Tools),
        ChatcnPart::SourceUrl { .. } | ChatcnPart::SourceDocument { .. } => Some(Kind::Sources),
        ChatcnPart::File { .. } => Some(Kind::File),
        ChatcnPart::Data { .. } => Some(Kind::Data),
        ChatcnPart::StepStart => None,
    }
}

/// The parts grouped: consecutive tool calls together, consecutive sources together, the rest one each.
fn groups(parts: &[ChatcnPart]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let Some(kind) = kind_of(p) else { continue };
        let end = i.saturating_add(1);
        match out.last_mut() {
            Some(g) if g.kind == kind && g.end == i && matches!(kind, Kind::Tools | Kind::Sources) => g.end = end,
            _ => out.push(Group { kind, start: i, end }),
        }
    }
    out
}

/// Message parts: an instance over the message.
#[must_use]
pub fn message_parts(props: MessagePartsProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let MessagePartsProps {
            message,
            streaming,
            stopped,
            render_text,
            tool_props,
            tool_variant,
            data,
            thinking_label,
            on_open_url,
        } = props;
        let msg = Computed::new(move || crate::read(&message));
        let streaming = Computed::new(move || crate::read(&streaming));
        let stopped = Computed::new(move || crate::read(&stopped));
        let shared = Rc::new(Shared {
            render_text,
            tool_props,
            tool_variant,
            data,
            on_open_url,
        });
        // A gap: streaming, and nothing is arriving (no part yet, or the last is a finished tool call or a source).
        let gap = move || {
            streaming.get()
                && msg.with(|m| match m.parts.last() {
                    None | Some(ChatcnPart::StepStart) => true,
                    Some(ChatcnPart::Tool(t)) => t.display_state().is_final(),
                    Some(
                        ChatcnPart::SourceUrl { .. } | ChatcnPart::SourceDocument { .. } | ChatcnPart::File { .. },
                    ) => true,
                    Some(_) => false,
                })
        };
        div()
            .named("message-parts")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .min_width(0.0)
            .child(each(
                move || msg.with(|m| groups(&m.parts)),
                |g: &Group| (g.kind, g.start),
                move |row| {
                    let g = row.key();
                    let span = Computed::new(move || row.with_item(|g| (g.start, g.end)));
                    group_view(c, g.0, g.1, span, msg, streaming, stopped, shared.clone())
                },
            ))
            .child(thinking_indicator(
                ThinkingIndicatorProps::default().active(gap).label(thinking_label),
            ))
    })
    .into_element()
}

/// The props every group reads.
struct Shared {
    render_text: Option<TextRenderer>,
    tool_props: Option<ToolPropsFn>,
    tool_variant: ToolCallVariant,
    data: HashMap<String, DataRenderer>,
    on_open_url: Option<Callback<String>>,
}

#[expect(clippy::too_many_arguments, reason = "one group's view of the shared message")]
fn group_view(
    c: ChatcnHandle,
    kind: Kind,
    start: usize,
    span: Computed<(usize, usize)>,
    msg: Computed<ChatcnMessage>,
    streaming: Computed<bool>,
    stopped: Computed<bool>,
    shared: Rc<Shared>,
) -> Element {
    let part = move || msg.with(|m| m.parts.get(start).cloned());
    match kind {
        Kind::Text => {
            let text = Computed::new(move || match part() {
                Some(ChatcnPart::Text { text, .. }) => text,
                _ => String::new(),
            });
            let live = Computed::new(move || {
                streaming.get()
                    && matches!(
                        part(),
                        Some(ChatcnPart::Text {
                            state: TextState::Streaming,
                            ..
                        })
                    )
                    || streaming.get() && msg.with(|m| m.parts.len().saturating_sub(1) == start)
            });
            match &shared.render_text {
                Some(f) => div().named("message-text").child(f(text, live)).into_element(),
                None => div()
                    .named("message-text")
                    .child(streaming_text(
                        StreamingTextProps::default()
                            .text(move || text.get())
                            .streaming(move || live.get())
                            .announce(false),
                    ))
                    .into_element(),
            }
        }
        Kind::Reasoning => reasoning(c, move || match part() {
            Some(ChatcnPart::Reasoning { text, state }) => (text, state == TextState::Streaming),
            _ => (String::new(), false),
        })
        .into_element(),
        Kind::Tools => div()
            .named("message-tool-group")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .child(each(
                move || {
                    let (a, b) = span.get();
                    (a..b).collect::<Vec<usize>>()
                },
                |i: &usize| *i,
                move |row| {
                    let at = row.key();
                    let shared = shared.clone();
                    tool_call(move || {
                        let part = msg.with(|m| m.parts.get(at).and_then(ChatcnPart::as_tool).cloned());
                        let part = part.unwrap_or_default();
                        let mut p = ToolCallProps::from_part(&part).variant(shared.tool_variant);
                        if stopped.get() && !part.display_state().is_final() {
                            p = p.state(ToolDisplayState::Cancelled);
                        }
                        match &shared.tool_props {
                            Some(f) => f(&part, p),
                            None => p,
                        }
                    })
                },
            ))
            .into_element(),
        Kind::Sources => {
            let open = shared.on_open_url.clone();
            div()
                .named("message-sources")
                .role(Role::List)
                .aria_label("Sources".to_owned())
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(6.0)
                .child(each(
                    move || {
                        let (a, b) = span.get();
                        msg.with(|m| {
                            m.parts
                                .get(a..b)
                                .unwrap_or_default()
                                .iter()
                                .filter_map(source_of)
                                .collect::<Vec<Source>>()
                        })
                    },
                    |s: &Source| s.id.clone(),
                    move |row| source_chip(c, row, open.clone()),
                ))
                .into_element()
        }
        Kind::File => match part() {
            Some(ChatcnPart::File {
                media_type, filename, ..
            }) => div()
                .named("message-file")
                .child(file_card(
                    FileCardProps::default()
                        .name(filename.unwrap_or_else(|| "File".to_owned()))
                        .media_type(Some(media_type))
                        .variant(FileCardVariant::Compact),
                ))
                .into_element(),
            _ => Element::Empty,
        },
        Kind::Data => {
            let name = msg.with(|m| match m.parts.get(start) {
                Some(ChatcnPart::Data { name, .. }) => name.clone(),
                _ => String::new(),
            });
            match shared.data.get(&name) {
                Some(f) => {
                    let payload = Computed::new(move || match part() {
                        Some(ChatcnPart::Data { data, .. }) => data,
                        _ => crate::Json::Null,
                    });
                    div().named("message-data").child(f(payload)).into_element()
                }
                None => Element::Empty,
            }
        }
    }
}

/// A source chip's data.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Source {
    id: String,
    title: String,
    url: Option<String>,
}

fn source_of(p: &ChatcnPart) -> Option<Source> {
    match p {
        ChatcnPart::SourceUrl { source_id, url, title } => Some(Source {
            id: source_id.clone(),
            title: title.clone().unwrap_or_else(|| crate::content::domain_of(url)),
            url: Some(url.clone()),
        }),
        ChatcnPart::SourceDocument { source_id, title, .. } => Some(Source {
            id: source_id.clone(),
            title: title.clone(),
            url: None,
        }),
        _ => None,
    }
}

/// A quiet source chip: a link named by its title.
///
/// The row is keyed by source id; its title and address are read through the row at bind and call time, so a
/// later version of the same source (a new address) is the one shown and opened.
fn source_chip(c: ChatcnHandle, row: Row<Source, String>, open: Option<Callback<String>>) -> Div {
    let i = Interaction::new();
    let has_url = move || row.with_item(|s| s.url.is_some());
    div()
        .named("message-source")
        .interaction(i)
        .role(Role::Link)
        .focusable()
        .aria_label(move || Some(row.with_item(|s| s.title.clone())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(24.0)
        .max_width(224.0)
        .hit_slop(10.0)
        .padding_x(8.0)
        .radius(12.0)
        .text_size(12.0)
        .icon_size(12.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if let Some(u) = gui::untrack(|| row.with_item(|s| s.url.clone())) {
                call(open.as_ref(), u);
            }
        })
        .child(show(has_url, || icon(Icon::Globe).flex_shrink(0.0)).or_else(|| icon(Icon::FileText).flex_shrink(0.0)))
        .child(
            text_bound(move || row.with_item(|s| s.title.clone()))
                .truncate(true)
                .min_width(0.0),
        )
}

/// The reasoning line: "Thinking" shimmering while it streams, then "Thought for 4 s"; a disclosure to the text.
fn reasoning(c: ChatcnHandle, read: impl Fn() -> (String, bool) + Clone + 'static) -> Div {
    let open = Signal::new(false);
    let live = {
        let read = read.clone();
        Computed::new(move || read().1)
    };
    let body = Computed::new(move || read().0);
    let elapsed = use_elapsed(move || live.get());
    let i = Interaction::new();
    let label = move || {
        if live.get() {
            "Thinking".to_owned()
        } else {
            match elapsed.took() {
                Some(d) if d >= Duration::from_secs(1) => format!("Thought for {}", format_duration(d)),
                _ => "Thought".to_owned(),
            }
        }
    };
    div()
        .named("message-reasoning")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .named("message-reasoning-toggle")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .height(28.0)
                .padding_x(4.0)
                .margin_left(-4.0)
                .radius(move || c.get().radius.sm)
                .text_size(14.0)
                .icon_size(14.0)
                .cursor(Cursor::Pointer)
                .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| open.update(|o| *o = !*o))
                .child(
                    show(
                        move || live.get(),
                        || {
                            use shadcn::ShimmerExt;
                            gui::text("Thinking").shimmer(motion::shimmer())
                        },
                    )
                    .or_else(move || text_bound(label)),
                )
                .child(
                    icon(Icon::ChevronRight)
                        .rotate(move || if open.get() { 90.0 } else { 0.0 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::DISCLOSE * 1000.0),
                ),
        )
        .child(show(
            move || open.get(),
            move || {
                div()
                    .named("message-reasoning-text")
                    .margin_top(4.0)
                    .padding_left(12.0)
                    .border_left(2.0)
                    .border_color(move || c.get().border)
                    .text_size(14.0)
                    .line_height(LineHeight::Px(22.0))
                    .text_color(move || c.get().fg_muted)
                    .animation(motion::fade_in(motion::DISCLOSE))
                    .child(text_bound(move || body.get()))
            },
        ))
}
