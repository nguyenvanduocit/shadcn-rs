//! Tool call: an agent's tool call through its whole life, as one card that changes in place. Streaming input
//! (rendered as it parses, with the square caret where the model writes), waiting for approval (allow once,
//! always allow, or deny with a note for the agent), running with its elapsed time, the output and its duration,
//! a failure with its error and Retry, a denial with its reason, and cancellation.
//!
//! The header is a disclosure button (shadcn's collapsible); approval and failure open the details by themselves.
//! The status label is a polite live region, so a reader hears "Needs approval", "Failed" or the duration and
//! not every token. Failure is never told by colour alone: the red cross sits beside "Failed".
//!
//! Feed it from the data contract with [`ToolCallProps::from_part`], or from a stream:
//! `tool_call(move || ToolCallProps::from_part(&stream.tool("call-1").unwrap_or_default()))`.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Live, Model, Role, Signal, TextField, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, CollapsibleOptions, button, collapsible, input, switch};

use crate::Json;
use crate::agents::parts::{format_step_duration, live_seconds};
use crate::contract::{Approval, ApprovalScope, Decision, ToolDisplayState, ToolPart, parse_partial_json};
use crate::hooks::copy::use_copy;
use crate::hooks::elapsed::use_elapsed;
use crate::motion;
use crate::theme::{ChatcnHandle, Radii, use_chatcn};

/// Card or inline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolCallVariant {
    /// A bordered card.
    #[default]
    Card,
    /// The quiet variant for long agent traces inside a message: no border, a smaller header.
    Inline,
}

/// What a tool call shows. Build it by hand or from a part ([`Self::from_part`]); callbacks compare equal, so a
/// closure giving props renders only what changed.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ToolCallProps {
    /// The tool's name; picks the icon and the default title.
    pub name: String,
    /// One of the eight display states.
    pub state: ToolDisplayState,
    /// The title; a readable `name` when `None`.
    pub title: Option<String>,
    /// Mono context beside the title; the input's `path`, `query`, `command` or `url` when `None`.
    pub detail: Option<String>,
    /// The tool's icon; picked from `name` when `None`.
    pub icon: Option<Icon>,
    /// The parsed input.
    pub input: Option<Json>,
    /// The raw input while it streams.
    pub input_text: Option<String>,
    /// The output: a string renders as text, anything else as JSON.
    pub output: Option<Json>,
    /// The error, on `output-error`.
    pub error_text: Option<String>,
    /// The approval asked for, on `approval-requested`.
    pub approval: Option<Approval>,
    /// The user's answer, shown afterwards.
    pub decision: Option<Decision>,
    /// Allowed: the approval id and how long it holds.
    pub on_approve: Option<Callback<(String, ApprovalScope)>>,
    /// Denied: the approval id and the user's note.
    pub on_deny: Option<Callback<(String, Option<String>)>>,
    /// Shows Retry on a failure.
    pub on_retry: Option<Callback<()>>,
    /// How long it ran; measured while it runs when `None`.
    pub duration: Option<Duration>,
    /// When it started on `gui::clock`, for the elapsed time; when it started running when `None`.
    pub started_at: Option<Duration>,
    /// Card or inline.
    pub variant: ToolCallVariant,
    /// The words beside the always-allow switch ("Always allow create_issue on Linear"); "Always allow" when
    /// `None`.
    pub always_label: Option<String>,
}

impl ToolCallProps {
    setters!(
        name: String,
        state: ToolDisplayState,
        title: Option<String>,
        detail: Option<String>,
        icon: Option<Icon>,
        input: Option<Json>,
        input_text: Option<String>,
        output: Option<Json>,
        error_text: Option<String>,
        approval: Option<Approval>,
        decision: Option<Decision>,
        duration: Option<Duration>,
        started_at: Option<Duration>,
        variant: ToolCallVariant,
        always_label: Option<String>,
    );

    /// A call to `name` in `state`.
    #[must_use]
    pub fn new(name: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            name: name.into(),
            state,
            ..Self::default()
        }
    }

    /// The props of a tool part: its name, display state, input (whole or streaming), output, error, approval
    /// and decision.
    #[must_use]
    pub fn from_part(part: &ToolPart) -> Self {
        Self {
            name: part.name.clone(),
            state: part.display_state(),
            input: part.input.clone(),
            input_text: part.input_text.clone(),
            output: part.output.clone(),
            error_text: part.error_text.clone(),
            approval: part.approval.clone(),
            decision: part.decision.clone(),
            ..Self::default()
        }
    }

    /// Set [`on_approve`](Self::on_approve): `f(approval_id, scope)`.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn(String, ApprovalScope) + 'static) -> Self {
        self.on_approve = Some(Callback::new(move |(id, scope)| f(id, scope)));
        self
    }

    /// Set [`on_deny`](Self::on_deny): `f(approval_id, note)`.
    #[must_use]
    pub fn on_deny(mut self, f: impl Fn(String, Option<String>) + 'static) -> Self {
        self.on_deny = Some(Callback::new(move |(id, note)| f(id, note)));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The title shown: [`Self::title`], else `name` made readable (`edit_file` is "Edit file").
    #[must_use]
    pub fn shown_title(&self) -> String {
        self.title.clone().unwrap_or_else(|| readable(&self.name))
    }

    /// The detail shown: [`Self::detail`], else the input's `path`, `query`, `command` or `url`.
    #[must_use]
    pub fn shown_detail(&self) -> Option<String> {
        self.detail.clone().or_else(|| {
            let input = self.input_so_far()?;
            ["path", "query", "command", "url"]
                .iter()
                .find_map(|k| input.get(k).and_then(Json::as_str).map(str::to_owned))
        })
    }

    /// The input as far as it is known.
    #[must_use]
    pub fn input_so_far(&self) -> Option<Json> {
        self.input
            .clone()
            .or_else(|| self.input_text.as_deref().and_then(parse_partial_json))
    }

    /// The icon shown when the tool is done: [`Self::icon`], else one picked from the name.
    #[must_use]
    pub fn shown_icon(&self) -> Icon {
        self.icon.unwrap_or_else(|| icon_for(&self.name))
    }
}

/// `edit_file` → "Edit file".
fn readable(name: &str) -> String {
    let words = name.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The icon a tool name suggests.
fn icon_for(name: &str) -> Icon {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["edit", "write", "patch", "replace"]) {
        Icon::FilePen
    } else if has(&["read", "file", "open", "cat"]) {
        Icon::FileText
    } else if has(&["search", "grep", "find", "query", "lookup"]) {
        Icon::Search
    } else if has(&["run", "bash", "exec", "shell", "command", "test", "terminal"]) {
        Icon::SquareTerminal
    } else if has(&["fetch", "web", "browse", "http", "url"]) {
        Icon::Globe
    } else {
        crate::icons::wrench()
    }
}

/// A tool call being built: its open state is the caller's (`open`), or its own (`default_open`).
#[must_use]
pub struct ToolCall {
    props: Value<ToolCallProps>,
    open: Bind<bool>,
    view: Option<Rc<dyn Fn() -> Element>>,
    meta: Option<Rc<dyn Fn() -> Element>>,
    open_while_running: bool,
}

/// A tool call showing `props` (a value, or a closure that reads a stream).
pub fn tool_call<M>(props: impl IntoValue<ToolCallProps, M>) -> ToolCall {
    ToolCall {
        props: props.into_value(),
        open: Bind::default(),
        view: None,
        meta: None,
        open_while_running: false,
    }
}

impl ToolCall {
    /// The tool's own view of its input and output, in place of the input and output wells: a tool renderer's
    /// body (a terminal, a diff, search results). The approval, the decision and the failure stay below it.
    /// Built when the details open.
    pub fn view<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.view = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Words beside the detail in the header (`+5 -3`, `7 results`, `exit 2`), built once.
    pub fn meta<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.meta = Some(Rc::new(move || f().into_element()));
        self
    }

    /// The details open by themselves each time the call starts running (a shell command); closed by the user,
    /// they stay closed while it runs.
    pub fn open_while_running(mut self, on: bool) -> Self {
        self.open_while_running = on;
        self
    }

    /// Whether the details are open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The details start open (or not), kept by the tool call.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// The open state as a renderer was given it.
    pub(crate) fn with_bind(mut self, open: Bind<bool>) -> Self {
        self.open = open;
        self
    }
}

/// The status line's words for a state.
fn status_label(p: &ToolCallProps, seconds: u64, took: Option<Duration>) -> String {
    match p.state {
        ToolDisplayState::InputStreaming => "Preparing".to_owned(),
        ToolDisplayState::InputAvailable => running_label(seconds),
        ToolDisplayState::ApprovalRequested => "Needs approval".to_owned(),
        ToolDisplayState::ApprovalResponded => {
            if p.decision.as_ref().is_some_and(|d| !d.approved) {
                "Denied".to_owned()
            } else {
                running_label(seconds)
            }
        }
        ToolDisplayState::OutputAvailable => p
            .duration
            .or(took)
            .map_or_else(|| "Done".to_owned(), |d| format_step_duration(d, true)),
        ToolDisplayState::OutputError => "Failed".to_owned(),
        ToolDisplayState::OutputDenied => "Denied".to_owned(),
        ToolDisplayState::Cancelled => "Cancelled".to_owned(),
    }
}

/// "Running" for the first second, then the seconds.
fn running_label(seconds: u64) -> String {
    if seconds == 0 {
        "Running".to_owned()
    } else {
        live_seconds(seconds)
    }
}

/// What the status glyph is: one kind per glyph, so the swap animates only when the glyph changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Spinner,
    Hand,
    Tool(Icon),
    Failed,
    Denied,
    Stopped,
}

fn glyph_of(p: &ToolCallProps) -> Glyph {
    match p.state {
        ToolDisplayState::InputStreaming | ToolDisplayState::InputAvailable => Glyph::Spinner,
        ToolDisplayState::ApprovalResponded if p.decision.as_ref().is_some_and(|d| !d.approved) => Glyph::Denied,
        ToolDisplayState::ApprovalResponded => Glyph::Spinner,
        ToolDisplayState::ApprovalRequested => Glyph::Hand,
        ToolDisplayState::OutputAvailable => Glyph::Tool(p.shown_icon()),
        ToolDisplayState::OutputError => Glyph::Failed,
        ToolDisplayState::OutputDenied => Glyph::Denied,
        ToolDisplayState::Cancelled => Glyph::Stopped,
    }
}

/// The props as given (a value or the caller's closure), for the callbacks: a handler is read from here when it is
/// called. The `Computed` over the props never holds the live handler, because `Callback` always compares equal:
/// a props change that only swaps a handler is no change to it.
#[derive(Clone)]
struct Source(Value<ToolCallProps>);

impl Source {
    /// `f` of the props the caller gives now, read untracked (in a handler, not a binding).
    fn now<R>(&self, f: impl FnOnce(&ToolCallProps) -> R) -> R {
        f(&gui::untrack(|| crate::read(&self.0)))
    }
}

impl IntoElement for ToolCall {
    fn into_element(self) -> Element {
        let Self {
            props,
            open,
            view,
            meta,
            open_while_running,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let source = Source(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let state = Computed::new(move || data.with(|p| p.state));
            let open = once::use_model(open);
            // Approval and failure open the details by themselves.
            let _auto = gui::watch(
                move || state.get(),
                move |s, _| {
                    if matches!(s, ToolDisplayState::ApprovalRequested | ToolDisplayState::OutputError) {
                        open.set(true);
                    }
                },
            );
            if matches!(
                gui::untrack(|| state.get()),
                ToolDisplayState::ApprovalRequested | ToolDisplayState::OutputError
            ) && open.get_untracked() != Some(true)
            {
                open.set(true);
            }
            if open_while_running {
                // On each start of running, not on every state while it runs: closed by the user, it stays closed.
                let running = move || state.get().is_running();
                let _start = gui::watch(running, move |on, _| {
                    if *on {
                        open.set(true);
                    }
                });
                // Mounted while it runs counts as a start; a caller's open state is the caller's.
                if gui::untrack(running) && !open.is_controlled() {
                    open.set(true);
                }
            }
            let elapsed = use_elapsed(move || {
                let s = state.get();
                s == ToolDisplayState::InputAvailable
                    || (s == ToolDisplayState::ApprovalResponded
                        && data.with(|p| p.decision.as_ref().is_none_or(|d| d.approved)))
            });
            // Every prop can change while mounted (the props are a closure), so none is read once here: a value
            // is a binding, and a change of structure goes through `show`/`dynamic_view` keyed on that prop.
            // The seconds the work ran before `elapsed` started counting, taken when `started_at` changes.
            let offset = Computed::new(move || {
                data.with(|p| p.started_at).map_or(0, |at| {
                    let since = gui::clock::current_time().saturating_sub(at).as_secs();
                    since.saturating_sub(gui::untrack(|| elapsed.seconds()))
                })
            });
            let inline = Computed::new(move || data.with(|p| p.variant) == ToolCallVariant::Inline);
            let header = header(
                c,
                data,
                elapsed,
                offset,
                inline,
                move || open.get().unwrap_or(false),
                meta,
            );
            let body = body(c, data, source, inline, view);
            let shown = Bind::value(move || open.get().unwrap_or(false)).on_change(move |v| open.set(v));
            let card = collapsible(shown, CollapsibleOptions::default(), move |cx| {
                cx.column([cx.trigger(header), cx.content(body)])
            });
            div()
                .named("tool-call")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .border(move || if inline.get() { 0.0 } else { 1.0 })
                .border_color(move || (!inline.get()).then(|| c.get().border))
                .radius(move || if inline.get() { 0.0 } else { c.get().radius.lg })
                .background(move || (!inline.get()).then(|| c.get().card))
                .overflow(move || {
                    if inline.get() {
                        Overflow::Visible
                    } else {
                        Overflow::Hidden
                    }
                })
                .child(card)
        })
        .into_element()
    }
}

/// The disclosure button: glyph, title, detail, the live status label and the chevron.
fn header(
    c: ChatcnHandle,
    data: Computed<ToolCallProps>,
    elapsed: crate::hooks::Elapsed,
    offset: Computed<u64>,
    inline: Computed<bool>,
    is_open: impl Fn() -> bool + 'static,
    meta: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let i = Interaction::new();
    let red = move || c.get().status.red.fg;
    div()
        .named("tool-call-header")
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(move || if inline.get() { 4.0 } else { 12.0 })
        .height(move || if inline.get() { 28.0 } else { 40.0 })
        .radius(move || {
            if inline.get() {
                c.get().radius.sm
            } else {
                c.get().radius.lg
            }
        })
        .background(move || i.hovered().then(|| c.get().fill))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .child(
            div()
                .named("tool-call-glyph")
                .size(16.0)
                .flex_shrink(0.0)
                .position(Position::Relative)
                .icon_size(16.0)
                .text_color(move || {
                    let t = c.get();
                    match data.with(glyph_of) {
                        Glyph::Failed => t.status.red.fg,
                        Glyph::Tool(_) => t.fg_muted,
                        _ => t.fg_subtle,
                    }
                })
                .child(dynamic_view(move || data.with(glyph_of), |g| glyph(*g))),
        )
        .child(
            text_bound(move || data.with(ToolCallProps::shown_title))
                .named("tool-call-title")
                .font_weight(500)
                .nowrap(true),
        )
        .child(
            text_bound(move || data.with(ToolCallProps::shown_detail).unwrap_or_default())
                .named("tool-call-detail")
                .font_family(move || c.mono())
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .truncate(true)
                .flex_shrink(1.0)
                .min_width(0.0),
        )
        .when_some(meta, |d, meta| {
            d.child(
                div()
                    .named("tool-call-meta")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .flex_shrink(0.0)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .nowrap(true)
                    .text_color(move || c.get().fg_subtle)
                    .child(meta()),
            )
        })
        .child(div().flex_grow(1.0))
        .child(
            div()
                .named("tool-call-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .text_size(12.0)
                .tabular_nums(true)
                .nowrap(true)
                .text_color(move || {
                    let t = c.get();
                    if data.with(|p| p.state) == ToolDisplayState::OutputError {
                        red()
                    } else {
                        t.fg_muted
                    }
                })
                .child(text_bound(move || {
                    let (seconds, took) = (elapsed.seconds().saturating_add(offset.get()), elapsed.took());
                    data.with(|p| status_label(p, seconds, took))
                })),
        )
        .child(
            icon(Icon::ChevronRight)
                .named("tool-call-chevron")
                .size(14.0)
                .text_color(move || c.get().fg_subtle)
                .rotate(move || if is_open() { 90.0 } else { 0.0 })
                .transition(Properties::TRANSFORM)
                .duration_ms(motion::DISCLOSE * 1000.0)
                .ease(motion::EASE_OUT),
        )
}

/// The status glyph, a layer over the glyph box so the swap crossfades in place.
fn glyph(g: Glyph) -> Div {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .animation(motion::swap_in(0.9))
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)));
    let (name, child): (&'static str, Element) = match g {
        Glyph::Spinner => ("tool-call-spinner", shadcn::spinner().size(14.0).into_element()),
        Glyph::Hand => ("tool-call-hand", icon(crate::icons::hand()).into_element()),
        Glyph::Tool(i) => ("tool-call-icon", icon(i).into_element()),
        Glyph::Failed => ("tool-call-failed", icon(Icon::CircleX).into_element()),
        Glyph::Denied => ("tool-call-denied", icon(crate::icons::ban()).into_element()),
        Glyph::Stopped => ("tool-call-stopped", icon(Icon::Square).into_element()),
    };
    layer.named(name).child(child)
}

/// A section label inside the details.
pub(crate) fn section_label(c: ChatcnHandle, label: &'static str) -> gui::Text {
    text(label)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
}

/// A mono well: JSON or text, with a copy button.
pub(crate) fn well(
    c: ChatcnHandle,
    name: &'static str,
    content: impl Fn() -> String + Clone + 'static,
    caret: impl Fn() -> bool + 'static,
) -> Div {
    let copier = use_copy();
    let copy_text = content.clone();
    div()
        .named(name)
        .position(Position::Relative)
        .padding(10.0)
        .padding_right(36.0)
        .radius(move || Radii::concentric(c.get().radius.lg, 4.0))
        .background(move || c.get().inset)
        .font_family(move || c.mono())
        .text_size(12.0)
        .line_height(LineHeight::Px(18.0))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::End)
                .flex_wrap(true)
                .child(text_bound(content))
                .child(show(caret, move || {
                    div()
                        .named("tool-call-caret")
                        .size(7.0)
                        .margin_left(2.0)
                        .margin_bottom(4.0)
                        .radius(1.0)
                        .background(move || c.get().fg)
                        .animation(motion::blink())
                })),
        )
        .child(
            div()
                .named("tool-call-copy")
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy" }.to_owned()))
                .position(Position::Absolute)
                .top(6.0)
                .right(6.0)
                .size(24.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .icon_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .on_click(move |_| copier.copy(copy_text()))
                .child(dynamic_view(
                    move || copier.copied(),
                    |copied| icon(if *copied { Icon::Check } else { Icon::Copy }).animation(motion::swap_in(0.9)),
                )),
        )
}

/// `v` as the details show it: a string as itself, anything else as indented JSON.
pub(crate) fn shown_json(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}

/// The details: input, approval, decision, output, error.
fn body(
    c: ChatcnHandle,
    data: Computed<ToolCallProps>,
    source: Source,
    inline: Computed<bool>,
    view: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let retry_source = source.clone();
    let state = move || data.with(|p| p.state);
    let body = div()
        .named("tool-call-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(move || if inline.get() { 4.0 } else { 12.0 })
        .padding_top(move || if inline.get() { 4.0 } else { 0.0 })
        .padding_left(move || if inline.get() { 28.0 } else { 12.0 })
        .animation(motion::fade_in(motion::DISCLOSE));
    let body = match view {
        Some(view) => body.child(once::component(move || view())),
        None => wells(c, data, body),
    };
    body.child(show(
        move || state() == ToolDisplayState::ApprovalRequested,
        move || approval(c, data, source.clone()),
    ))
    .child(show(
        move || data.with(|p| p.decision.is_some() && p.state != ToolDisplayState::ApprovalRequested),
        move || {
            text_bound(move || data.with(|p| decision_line(p.decision.as_ref())))
                .named("tool-call-decision")
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
        },
    ))
    .child(show(
        move || state() == ToolDisplayState::OutputError,
        move || failure(c, data, retry_source.clone()),
    ))
}

/// The generic input and output wells.
fn wells(c: ChatcnHandle, data: Computed<ToolCallProps>, body: Div) -> Div {
    let state = move || data.with(|p| p.state);
    let streaming = move || state() == ToolDisplayState::InputStreaming;
    let input_text = move || data.with(|p| p.input_so_far().as_ref().map(shown_json).unwrap_or_default());
    let output_text = move || data.with(|p| p.output.as_ref().map(shown_json).unwrap_or_default());
    body.child(show(
        move || data.with(|p| p.input.is_some() || p.input_text.as_deref().is_some_and(|t| !t.is_empty())),
        move || {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(section_label(c, "Input"))
                .child(well(c, "tool-call-input", input_text, streaming))
        },
    ))
    .child(show(
        move || data.with(|p| p.output.is_some()) && state() == ToolDisplayState::OutputAvailable,
        move || {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(section_label(c, "Output"))
                .child(well(c, "tool-call-output", output_text, || false))
        },
    ))
}

/// How the user answered, in words.
fn decision_line(d: Option<&Decision>) -> String {
    match d {
        Some(Decision {
            approved: true,
            scope: Some(ApprovalScope::Always),
            ..
        }) => "Always allowed".to_owned(),
        Some(Decision { approved: true, .. }) => "Allowed once".to_owned(),
        Some(Decision {
            approved: false,
            reason: Some(r),
            ..
        }) => format!("Denied: {r}"),
        Some(Decision { approved: false, .. }) => "Denied".to_owned(),
        None => String::new(),
    }
}

/// The failure: the red cross beside "Failed", the error, and Retry when the caller gave one.
fn failure(c: ChatcnHandle, data: Computed<ToolCallProps>, source: Source) -> Div {
    // Retry is there while the props give a callback (structure, keyed on that alone); a press calls the one the
    // props source gives then.
    let retry = move || {
        if let Some(f) = source.now(|p| p.on_retry.clone()) {
            let _ = f.call(());
        }
    };
    div()
        .named("tool-call-error")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(14.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleX))
                .child(text("Failed").font_weight(500)),
        )
        .child(
            text_bound(move || data.with(|p| p.error_text.clone().unwrap_or_default()))
                .font_family(move || c.mono())
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                let retry = retry.clone();
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("tool-call-retry")
                        .icon_start(icon(Icon::RotateCcw))
                        .child("Retry")
                        .on_click(move |_| retry()),
                )
            },
        ))
}

/// The words beside the always-allow switch (tracked).
fn always_words(data: Computed<ToolCallProps>) -> String {
    data.with(|p| p.always_label.clone().unwrap_or_else(|| "Always allow".to_owned()))
}

/// The approval: the reason, Deny and Allow, the Always allow switch, and the deny note once Deny is pressed.
fn approval(c: ChatcnHandle, data: Computed<ToolCallProps>, source: Source) -> Div {
    let always = Signal::new(false);
    let noting = Signal::new(false);
    let note = TextField::new("");
    let id = move || data.with(|p| p.approval.as_ref().map(|a| a.id.clone()).unwrap_or_default());
    let deny_source = source.clone();
    let approve = move || {
        if let Some(f) = source.now(|p| p.on_approve.clone()) {
            let scope = if always.get_untracked() {
                ApprovalScope::Always
            } else {
                ApprovalScope::Once
            };
            let _ = f.call((gui::untrack(id), scope));
        }
    };
    let deny = move || {
        if let Some(f) = deny_source.now(|p| p.on_deny.clone()) {
            let text = note.text();
            let reason = (!text.trim().is_empty()).then_some(text);
            let _ = f.call((gui::untrack(id), reason));
        }
    };
    let leave_note = move || {
        noting.set(false);
    };
    div()
        .named("tool-call-approval")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(show(
            move || data.with(|p| p.approval.as_ref().is_some_and(|a| a.reason.is_some())),
            move || {
                text_bound(move || {
                    data.with(|p| p.approval.as_ref().and_then(|a| a.reason.clone()).unwrap_or_default())
                })
                .named("tool-call-reason")
                .text_color(move || c.get().fg_muted)
            },
        ))
        .child(
            show(
                move || !noting.get(),
                move || {
                    let approve = approve.clone();
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                                .child(switch().model(always).class(move |d| {
                                    d.named("tool-call-always").aria_label(move || Some(always_words(data)))
                                }))
                                .child(text_bound(move || always_words(data)).named("tool-call-always-label")),
                        )
                        .child(div().flex_grow(1.0))
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("tool-call-deny")
                                .child("Deny")
                                .on_click(move |_| {
                                    noting.set(true);
                                    note.focus.focus();
                                }),
                        )
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("tool-call-allow")
                                .child("Allow")
                                .on_click(move |_| approve()),
                        )
                },
            )
            .or_else(move || {
                let (deny, deny_on_key) = (deny.clone(), deny.clone());
                div()
                    .named("tool-call-deny-note")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .on_key_down(move |ev| {
                        if ev.is(gui::NamedKey::Escape) {
                            leave_note();
                            true
                        } else if ev.is(gui::NamedKey::Enter) {
                            deny_on_key();
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        input()
                            .field(note)
                            .placeholder("Tell the agent what to do instead")
                            .named("tool-call-note")
                            .flex_grow(1.0),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("tool-call-deny-confirm")
                            .child("Deny")
                            .on_click(move |_| deny()),
                    )
            }),
        )
}
