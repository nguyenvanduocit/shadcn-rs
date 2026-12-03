//! Steer input: the composer for an agent that works in steps. Idle it is [`prompt_input`] (Enter, Shift+Enter,
//! paste, IME). While a run is live it stays open: the run's current step shows above the text, Send becomes Stop,
//! and every message goes one of two named ways, Steer (in at the next step without stopping) or Queue (after the
//! run). Enter does the default mode, Alt/Option+Enter the other; Escape stops the run. Waiting messages sit above
//! in [`queued_messages`](crate::planning::queued_messages), still editable, movable and switchable.
//!
//! The two choices are a named group of buttons; each says its key in its description (gui has no
//! `aria-keyshortcuts` yet). Both wait for a draft and say so by being disabled, never by hiding. A step ending in
//! a file path is cut in the middle so the file name always shows; the full line stays its description.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Element, Icon, Key, KeyEvent, Model, NamedKey, Role, div, icon, text, text_bound};

use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, prompt_input, prompt_input_submit};
use super::send_button::SendStatus;
use crate::motion;
use crate::planning::{QueueMode, QueuedMessage, queued_messages};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a send carries.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SteerSubmit {
    /// The message.
    pub text: String,
    /// How it goes in while a run is live; none when idle (an ordinary send).
    pub mode: Option<QueueMode>,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SteerInputLabels {
    /// Before the step (`Working`).
    pub working: String,
    /// The steer choice.
    pub steer: String,
    /// The queue choice.
    pub queue: String,
    /// The choices' group name.
    pub choices: String,
    /// The placeholder while a run is live.
    pub running_placeholder: String,
    /// The line under the composer while a run is live.
    pub hint: String,
    /// Beside the Escape key in that line.
    pub stop: String,
    /// The default choice's key, said with it.
    pub enter: String,
    /// The other choice's key, said with it.
    pub alt_enter: String,
}

impl Default for SteerInputLabels {
    fn default() -> Self {
        Self {
            working: "Working".to_owned(),
            steer: "Steer".to_owned(),
            queue: "Queue".to_owned(),
            choices: "Send as".to_owned(),
            running_placeholder: "Guide the agent or queue a follow up\u{2026}".to_owned(),
            hint: "Steer goes in at the next step without stopping. Queue waits for this run.".to_owned(),
            stop: "Stop".to_owned(),
            enter: "Enter".to_owned(),
            alt_enter: "Alt+Enter".to_owned(),
        }
    }
}

/// What the steer input shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct SteerInputProps {
    /// The composer: placeholder when idle, status (Sending while the first token is pending), disabled,
    /// `on_stop` and the rest. Its `on_submit` is not used: sends go to [`on_submit`](Self::on_submit).
    pub input: PromptInputProps,
    /// A run is live: the composer stays open and sends take a mode.
    pub running: Value<bool>,
    /// The current step (`Editing app/billing/invoice-table.tsx`).
    pub activity: Value<String>,
    /// The elapsed time, or anything short (`1 m 12 s`); empty for none.
    pub meta: Value<String>,
    /// What Enter does during a run.
    pub default_mode: QueueMode,
    /// The step's length in characters before its middle is cut.
    pub activity_chars: usize,
    /// Every string.
    pub labels: SteerInputLabels,
    /// Called with the text and, during a run, its mode.
    pub on_submit: Option<Callback<SteerSubmit>>,
    /// Shows Retry on a queued message that failed.
    pub on_retry: Option<Callback<String>>,
}

impl Default for SteerInputProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default(),
            running: Value::Fixed(false),
            activity: Value::Fixed(String::new()),
            meta: Value::Fixed(String::new()),
            default_mode: QueueMode::Steer,
            activity_chars: 72,
            labels: SteerInputLabels::default(),
            on_submit: None,
            on_retry: None,
        }
    }
}

impl SteerInputProps {
    setters!(input: PromptInputProps, default_mode: QueueMode, activity_chars: usize, labels: SteerInputLabels);

    /// Set [`running`](Self::running): a value or a closure.
    #[must_use]
    pub fn running<M>(mut self, running: impl IntoValue<bool, M>) -> Self {
        self.running = running.into_value();
        self
    }

    /// Set [`activity`](Self::activity): a value or a closure.
    #[must_use]
    pub fn activity<M>(mut self, activity: impl IntoValue<String, M>) -> Self {
        self.activity = activity.into_value();
        self
    }

    /// Set [`meta`](Self::meta): a value or a closure.
    #[must_use]
    pub fn meta<M>(mut self, meta: impl IntoValue<String, M>) -> Self {
        self.meta = meta.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(SteerSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
}

type Part = Rc<dyn Fn() -> Element>;

/// A steer input being built.
#[must_use]
pub struct SteerInput {
    props: SteerInputProps,
    text: Option<Model<String>>,
    default_text: String,
    queue: Option<Model<Vec<QueuedMessage>>>,
    default_queue: Vec<QueuedMessage>,
    tools: Option<Part>,
    actions: Option<Part>,
}

/// The composer for an agent that works in steps.
pub fn steer_input(props: SteerInputProps) -> SteerInput {
    SteerInput {
        props,
        text: None,
        default_text: String::new(),
        queue: None,
        default_queue: Vec::new(),
        tools: None,
        actions: None,
    }
}

impl SteerInput {
    /// The draft is the caller's, both ways.
    pub fn model(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The draft starts as `text`.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = text.into();
        self
    }

    /// The waiting messages are the caller's, both ways.
    pub fn queue(mut self, queue: impl Into<Model<Vec<QueuedMessage>>>) -> Self {
        self.queue = Some(queue.into());
        self
    }

    /// The waiting messages start as `queue`, kept by the element.
    pub fn default_queue(mut self, queue: Vec<QueuedMessage>) -> Self {
        self.default_queue = queue;
        self
    }

    /// The toolbar's start.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Before Send (or Stop).
    pub fn actions<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || part().into_element()));
        self
    }
}

/// `line` cut in the middle to `max` characters, keeping its last path segment whole when it ends in one.
#[must_use]
pub fn middle_cut(line: &str, max: usize) -> String {
    let n = line.chars().count();
    if n <= max || max < 2 {
        return line.to_owned();
    }
    let tail_from = line.rfind('/').map(|i| line.get(i..).unwrap_or_default());
    let keep_tail = tail_from
        .map_or(max / 2, |t| t.chars().count())
        .min(max.saturating_sub(2));
    let head = max.saturating_sub(keep_tail).saturating_sub(1);
    let start: String = line.chars().take(head).collect();
    let end: String = line.chars().skip(n.saturating_sub(keep_tail)).collect();
    format!("{start}\u{2026}{end}")
}

/// What the parts share.
#[derive(Clone)]
struct Steer {
    c: ChatcnHandle,
    props: Rc<SteerInputProps>,
    /// Whether the draft is the caller's (then it is not cleared here).
    controlled: bool,
}

impl Steer {
    fn running(&self) -> bool {
        crate::read(&self.props.running)
    }

    /// Send the draft as `mode`, if there is one. Whether it went.
    fn send(&self, h: &PromptInputHandle, mode: QueueMode) -> bool {
        let (text, empty, off) = gui::untrack(|| (h.text(), h.is_empty(), h.disabled()));
        if empty || off {
            return false;
        }
        if let Some(f) = &self.props.on_submit {
            let _ = f.call(SteerSubmit { text, mode: Some(mode) });
        }
        if self.props.input.clear_on_submit && !self.controlled {
            h.set_text("");
        }
        true
    }

    /// Enter and Alt+Enter during a run.
    fn key(&self, h: &PromptInputHandle, ev: &KeyEvent) -> bool {
        if !matches!(ev.key, Key::Named(NamedKey::Enter)) || ev.modifiers.shift || ev.modifiers.primary() {
            return false;
        }
        if !gui::untrack(|| self.running()) {
            return false;
        }
        let mode = if ev.modifiers.alt {
            self.props.default_mode.toggled()
        } else {
            self.props.default_mode
        };
        self.send(h, mode);
        true
    }

    fn name_of(&self, mode: QueueMode) -> String {
        match mode {
            QueueMode::Steer => self.props.labels.steer.clone(),
            QueueMode::AfterRun => self.props.labels.queue.clone(),
        }
    }
}

impl IntoElement for SteerInput {
    fn into_element(self) -> Element {
        let Self {
            props,
            text: text_model,
            default_text,
            queue,
            default_queue,
            tools,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let s = Steer {
                c,
                props: Rc::new(props.clone()),
                controlled: text_model.is_some(),
            };
            let draft = text_model.clone().unwrap_or_else(|| Model::local(default_text.clone()));
            let (run_status, run_place, run_head, keys_s, act_s) =
                (s.clone(), s.clone(), s.clone(), s.clone(), s.clone());
            let status = props.input.status.clone();
            let placeholder = props.input.placeholder.clone();
            let actions = actions.clone();
            let mut input = prompt_input(
                props
                    .input
                    .clone()
                    // A live run puts Stop in Send's place; Escape stops it.
                    .status(move || {
                        let st = crate::read(&status);
                        if st == SendStatus::Idle && run_status.running() {
                            SendStatus::Streaming
                        } else {
                            st
                        }
                    })
                    .placeholder(move || {
                        if run_place.running() {
                            run_place.props.labels.running_placeholder.clone()
                        } else {
                            crate::read(&placeholder)
                        }
                    })
                    .on_submit({
                        let s = s.clone();
                        move |p| {
                            if let Some(f) = &s.props.on_submit {
                                let _ = f.call(SteerSubmit {
                                    text: p.text,
                                    mode: None,
                                });
                            }
                        }
                    }),
            )
            .model(draft)
            .editor(PromptEditor::default().keys(move |h, ev| keys_s.key(h, ev)))
            .header(move || run_head.running(), {
                let s = s.clone();
                move || run_row(&s)
            })
            .actions(move || {
                let a = act_s.clone();
                let extra = actions.clone();
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .when_some(extra, |d, p| d.child(p()))
                    .child(show(
                        {
                            let a = a.clone();
                            move || a.running()
                        },
                        move || choices(&a),
                    ))
                    .child(prompt_input_submit())
            });
            if let Some(t) = tools.clone() {
                input = input.tools(move || t());
            }
            let items = match queue.clone() {
                Some(m) => queued_messages().items(m),
                None => queued_messages().default_items(default_queue.clone()),
            };
            let items = match props.on_retry.clone() {
                Some(f) => items.on_retry(f),
                None => items,
            };
            let foot_s = s.clone();
            div()
                .named("steer-input")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .width(pct(100.0))
                .child(items)
                .child(input)
                .child(show(move || s.running(), move || hint(&foot_s)))
        })
        .into_element()
    }
}

/// The run's row above the text: a spinner, the step (cut in the middle), the elapsed time.
fn run_row(s: &Steer) -> Div {
    let c = s.c;
    let (activity, full, meta) = (s.props.activity.clone(), s.props.activity.clone(), s.props.meta.clone());
    let max = s.props.activity_chars;
    div()
        .named("steer-input-run")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .width(pct(100.0))
        .min_width(0.0)
        .padding_x(8.0)
        .text_size(13.0)
        .child(shadcn::spinner().size(14.0))
        .child(
            text(s.props.labels.working.clone())
                .font_weight(600)
                .text_color(move || c.get().fg)
                .flex_shrink(0.0),
        )
        .child(
            text_bound(move || middle_cut(&crate::read(&activity), max))
                .named("steer-input-activity")
                .aria_description(move || crate::read(&full))
                .text_color(move || c.get().fg_muted)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .truncate(true)
                .nowrap(true),
        )
        .child(
            text_bound(move || crate::read(&meta))
                .named("steer-input-meta")
                .text_color(move || c.get().fg_subtle)
                .flex_shrink(0.0)
                .nowrap(true),
        )
}

/// The two choices: the default first, each with its key.
fn choices(s: &Steer) -> Div {
    let first = s.props.default_mode;
    div()
        .named("steer-input-choices")
        .role(Role::Group)
        .aria_label(s.props.labels.choices.clone())
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .child(choice(s, first, true))
        .child(choice(s, first.toggled(), false))
}

/// One choice: its glyph, its name and its key.
fn choice(s: &Steer, mode: QueueMode, default: bool) -> Div {
    let c = s.c;
    let i = Interaction::new();
    let name = s.name_of(mode);
    let keys = if default {
        s.props.labels.enter.clone()
    } else {
        s.props.labels.alt_enter.clone()
    };
    let h = super::prompt_input::use_prompt_input();
    let (ready_h, click_h) = (h.clone(), h);
    let ready = move || ready_h.as_ref().is_some_and(|h| !h.is_empty() && !h.disabled());
    let (r1, r2, r3) = (ready.clone(), ready.clone(), ready);
    let send_s = s.clone();
    let glyph = match mode {
        QueueMode::Steer => Icon::Send,
        QueueMode::AfterRun => Icon::Clock,
    };
    let kbd = move |k: &'static str| {
        div()
            .min_width(18.0)
            .height(18.0)
            .padding_x(3.0)
            .radius(4.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .background(move || c.get().fill)
            .text_size(11.0)
            .text_color(move || c.get().fg_subtle)
            .child(text(k))
    };
    div()
        .named(match mode {
            QueueMode::Steer => "steer-input-steer",
            QueueMode::AfterRun => "steer-input-queue",
        })
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(name.clone())
        .aria_description(keys)
        .disabled(move || !r1())
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .flex_shrink(0.0)
        .height(32.0)
        .padding_left(10.0)
        .padding_right(6.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || {
            if default {
                c.get().border
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .icon_size(14.0)
        .text_size(13.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            let t = c.get();
            if !r2() {
                t.fg_faint
            } else if default || i.hovered() {
                t.fg
            } else {
                t.fg_muted
            }
        })
        .background(move || {
            if i.hovered() && r3() {
                Some(c.get().fill_hover)
            } else {
                None
            }
        })
        .scale(move || if i.pressed() && !motion::reduced() { 0.97 } else { 1.0 })
        .transition(Properties::COLORS | Properties::TRANSFORM)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if let Some(h) = &click_h {
                send_s.send(h, mode);
            }
        })
        .child(icon(glyph))
        .child(text(name))
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .gap(2.0)
                .when(!default, |d| d.child(kbd("\u{2325}")))
                .child(kbd("\u{21b5}")),
        )
}

/// The line under the composer while a run is live.
fn hint(s: &Steer) -> Div {
    let c = s.c;
    div()
        .named("steer-input-hint")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(4.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(text(s.props.labels.hint.clone()).flex_grow(1.0).min_width(0.0))
        .child(
            div()
                .aria_hidden(true)
                .padding_x(4.0)
                .radius(4.0)
                .background(move || c.get().fill)
                .child(text("esc")),
        )
        .child(text(s.props.labels.stop.clone()))
}

#[cfg(test)]
mod tests {
    use super::middle_cut;

    #[test]
    fn a_long_path_keeps_its_file_name() {
        let line = "Editing app/(dashboard)/settings/billing/components/subscription/invoice-history-table.tsx";
        let cut = middle_cut(line, 48);
        assert!(cut.ends_with("/invoice-history-table.tsx"), "{cut}");
        assert!(cut.starts_with("Editing app/"), "{cut}");
        assert_eq!(cut.chars().count(), 48);
        assert_eq!(middle_cut("Running pnpm test", 48), "Running pnpm test");
    }
}
