//! Terminal chat: a chat that reads like a terminal session. Prompts and answers are lines of monospaced text in a
//! log; tool calls print as blocks (a status glyph with words beside it, the tool and its most telling argument, then
//! the output under a rule, folded past [`TERMINAL_FOLD_LINES`] lines, keeping its columns and scrolling sideways).
//! ANSI colours in output fold into the kit's grays plus the one accent: cool hues read as the accent, warm hues as
//! emphasis.
//!
//! The prompt is the kit's [`cli_composer`]: history on Up and Down, slash commands that Tab completes. Commands with
//! a `run` execute here and print under the command; the rest are sent. `/help` is built in, `/clear` comes with
//! `on_clear` (and Ctrl L), `/retry` with `on_retry`. Escape or Ctrl C stops the answer; Ctrl C with no answer on its
//! way clears the line. The finished answer is said once, politely.

use std::rc::Rc;

use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Key, KeyEvent, Model, Role, Signal, div, span, text, text_bound, text_spans};
use shadcn::{MessageScrollerDefaultScrollPosition, MessageScrollerProps, message_scroller, message_scroller_provider};

use super::core::{Chat, Sender, call, chat_setters, error_row};
use crate::composer::{
    CliCommand, CliComposerLabels, CliComposerProps, CliSubmit, PromptInputProps, SendStatus, cli_composer,
};
use crate::contract::{ChatcnMessage, ChatcnPart, Role as From, ToolPart, ToolState};
use crate::theme::{ChatcnTokens, use_chatcn};

/// Output longer than this many lines is folded.
pub const TERMINAL_FOLD_LINES: usize = 8;

/// What a local command prints, from its arguments; `None` prints nothing.
pub type TerminalRun = Rc<dyn Fn(&str) -> Option<String>>;

/// A slash command.
#[derive(Clone)]
#[non_exhaustive]
pub struct TerminalCommand {
    /// Its name, without the slash.
    pub name: String,
    /// What it does.
    pub description: String,
    /// Its arguments' shape (`<name>`).
    pub args: Option<String>,
    /// Runs here instead of being sent.
    pub run: Option<TerminalRun>,
}

impl TerminalCommand {
    /// `/name`, doing `description`; sent as a message.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            args: None,
            run: None,
        }
    }

    /// Its arguments' shape.
    pub fn args(mut self, args: impl Into<String>) -> Self {
        self.args = Some(args.into());
        self
    }

    /// Runs here, printing what `f` returns.
    pub fn run(mut self, f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        self.run = Some(Rc::new(f));
        self
    }
}

/// Every string a terminal chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TerminalChatLabels {
    /// The log's name.
    pub log: String,
    /// `/help`'s description.
    pub help: String,
    /// `/clear`'s description.
    pub clear: String,
    /// `/retry`'s description.
    pub retry: String,
    /// The placeholder.
    pub placeholder: String,
    /// Beside a running tool's glyph.
    pub running: String,
    /// Beside a finished tool's glyph.
    pub done: String,
    /// Beside a failed tool's glyph.
    pub failed: String,
    /// Beside a stopped tool's glyph.
    pub stopped: String,
    /// Unfold: `{n}` is replaced.
    pub more: String,
    /// Fold again.
    pub less: String,
    /// Try again.
    pub try_again: String,
    /// What the help prints first.
    pub commands: String,
}

impl Default for TerminalChatLabels {
    fn default() -> Self {
        Self {
            log: "Terminal".to_owned(),
            help: "List the commands".to_owned(),
            clear: "Clear the screen".to_owned(),
            retry: "Try the last answer again".to_owned(),
            placeholder: "Ask, or type / for commands\u{2026}".to_owned(),
            running: "running".to_owned(),
            done: "done".to_owned(),
            failed: "error".to_owned(),
            stopped: "stopped".to_owned(),
            more: "{n} more lines".to_owned(),
            less: "Fold".to_owned(),
            try_again: "Try again".to_owned(),
            commands: "Commands:".to_owned(),
        }
    }
}

/// How a run of output text reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Tone {
    /// The normal ink.
    #[default]
    Plain,
    /// A cool hue (green, blue, cyan): the one accent.
    Accent,
    /// A warm hue (red, yellow, magenta), or bold: emphasis.
    Emphasis,
    /// Dim or a gray: the faint ink.
    Faint,
}

/// `text` with its ANSI SGR escapes folded into tones; other escapes are dropped.
#[must_use]
pub fn ansi_runs(text: &str) -> Vec<(String, Tone)> {
    let mut out: Vec<(String, Tone)> = Vec::new();
    let mut tone = Tone::Plain;
    let mut rest = text;
    let push = |s: &str, t: Tone, out: &mut Vec<(String, Tone)>| {
        if s.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((w, last)) if *last == t => w.push_str(s),
            _ => out.push((s.to_owned(), t)),
        }
    };
    while let Some(at) = rest.find('\u{1b}') {
        let (before, from) = rest.split_at(at);
        push(before, tone, &mut out);
        let seq = from.get(1..).unwrap_or_default();
        if let Some(body) = seq.strip_prefix('[') {
            // CSI has parameter bytes, optional intermediates and a final byte.
            // Preserve the tail if a stream ends mid-sequence or emits invalid bytes.
            let Some((end, final_byte)) = body
                .bytes()
                .enumerate()
                .find(|(_, byte)| !(0x20..=0x3f).contains(byte))
                .filter(|(_, byte)| (0x40..=0x7e).contains(byte))
            else {
                rest = seq;
                continue;
            };
            let (params, tail) = body.split_at(end);
            if final_byte == b'm' {
                for p in params.split(';') {
                    tone = match p.parse::<u16>().ok() {
                        None if p.is_empty() => Tone::Plain,
                        Some(0 | 22 | 39) => Tone::Plain,
                        Some(1 | 31 | 33 | 35 | 91 | 93 | 95) => Tone::Emphasis,
                        Some(2 | 30 | 37 | 90 | 97) => Tone::Faint,
                        Some(32 | 34 | 36 | 92 | 94 | 96) => Tone::Accent,
                        _ => tone,
                    };
                }
            }
            rest = tail.get(1..).unwrap_or_default();
        } else {
            rest = seq;
        }
    }
    push(rest, tone, &mut out);
    out
}

/// A tool call's most telling argument: a command, a path, a query, a url, or its first string.
#[must_use]
pub fn telling_arg(tool: &ToolPart) -> Option<String> {
    let input = tool.input.as_ref()?;
    if let Some(s) = input.as_str() {
        return Some(s.to_owned());
    }
    let obj = input.as_object()?;
    ["command", "cmd", "path", "file", "query", "url", "pattern"]
        .iter()
        .find_map(|k| obj.get(*k).and_then(|v| v.as_str()))
        .or_else(|| obj.values().find_map(|v| v.as_str()))
        .map(str::to_owned)
}

/// A tool call's output as text: a string as it is, anything else as indented JSON.
#[must_use]
pub fn output_text(tool: &ToolPart) -> Option<String> {
    if let Some(e) = &tool.error_text {
        return Some(e.clone());
    }
    let out = tool.output.as_ref()?;
    Some(match out.as_str() {
        Some(s) => s.to_owned(),
        None => serde_json::to_string_pretty(out).unwrap_or_default(),
    })
}

/// One line of the transcript.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    /// A message of the chat.
    Said(ChatcnMessage),
    /// What a local command printed: its line and its output.
    Printed {
        /// The row's key: a NUL-led `p:<n>`, which no message id takes.
        key: String,
        line: String,
        output: Option<String>,
    },
}

impl Entry {
    /// The row's key in the windowed transcript: a message's id, or a print's own key.
    fn key(&self) -> &str {
        match self {
            Self::Said(m) => &m.id,
            Self::Printed { key, .. } => key,
        }
    }
}

fn print_key(id: u64) -> String {
    format!("\u{0}p:{id}")
}

/// A local print and how many messages were above it then.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Print {
    id: u64,
    after: usize,
    line: String,
    output: Option<String>,
}

/// A terminal chat being built.
#[must_use]
pub struct TerminalChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    on_clear: Option<Callback<()>>,
    commands: Vec<TerminalCommand>,
    history: Vec<String>,
    prompt: String,
    title: Value<String>,
    meta: Value<String>,
    banner: Value<Option<String>>,
    auto_focus: bool,
    labels: TerminalChatLabels,
}

/// A terminal chat.
pub fn terminal_chat() -> TerminalChat {
    TerminalChat {
        chat: Chat::default(),
        on_send: None,
        on_clear: None,
        commands: Vec::new(),
        history: Vec::new(),
        prompt: "\u{276f}".to_owned(),
        title: Value::Fixed(String::new()),
        meta: Value::Fixed(String::new()),
        banner: Value::Fixed(None),
        auto_focus: false,
        labels: TerminalChatLabels::default(),
    }
}

impl TerminalChat {
    chat_setters!();

    /// Hears what is sent.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Clears the thread: adds `/clear` and Ctrl L.
    pub fn on_clear(mut self, f: impl Fn() + 'static) -> Self {
        self.on_clear = Some(Callback::new(move |()| f()));
        self
    }

    /// The slash commands, in order (after `/help`, `/clear`, `/retry`).
    pub fn commands(mut self, commands: Vec<TerminalCommand>) -> Self {
        self.commands = commands;
        self
    }

    /// Earlier prompts for Up, oldest first.
    pub fn history(mut self, history: Vec<String>) -> Self {
        self.history = history;
        self
    }

    /// The prompt glyph.
    pub fn prompt(mut self, glyph: impl Into<String>) -> Self {
        self.prompt = glyph.into();
        self
    }

    /// The header's start: the working directory (a value or a closure).
    pub fn title<M>(mut self, title: impl IntoValue<String, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// The header's end: the branch (a value or a closure).
    pub fn meta<M>(mut self, meta: impl IntoValue<String, M>) -> Self {
        self.meta = meta.into_value();
        self
    }

    /// The line above the first prompt (a value or a closure).
    pub fn banner<M>(mut self, banner: impl IntoValue<Option<String>, M>) -> Self {
        self.banner = banner.into_value();
        self
    }

    /// Focus the editor when the terminal mounts.
    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: TerminalChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

fn tone_color(t: &ChatcnTokens, tone: Tone) -> gui::Color {
    match tone {
        Tone::Plain => t.fg_muted,
        Tone::Accent => t.status.blue.fg,
        Tone::Emphasis => t.fg,
        Tone::Faint => t.fg_subtle,
    }
}

/// Monospaced output: its columns kept, scrolling sideways, folded past [`TERMINAL_FOLD_LINES`].
fn output(c: crate::theme::ChatcnHandle, body: Computed<String>, labels: Rc<TerminalChatLabels>) -> gui::Div {
    let open = Signal::new(false);
    let lines = Computed::new(move || body.with(|b| b.lines().count()));
    let shown = move || {
        body.with(|b| {
            if open.get() || lines.get() <= TERMINAL_FOLD_LINES {
                b.clone()
            } else {
                b.lines().take(TERMINAL_FOLD_LINES).collect::<Vec<_>>().join("\n")
            }
        })
    };
    div()
        .named("terminal-chat-output")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .overflow_x(Overflow::Scroll)
        .child(
            text_spans(move || {
                let t = c.get();
                ansi_runs(&shown())
                    .into_iter()
                    .map(|(w, tone)| span(w).text_color(tone_color(&t, tone)))
                    .collect::<Vec<_>>()
            })
            .nowrap(true),
        )
        .child(show(
            move || lines.get() > TERMINAL_FOLD_LINES,
            move || {
                let labels = labels.clone();
                text_bound(move || {
                    if open.get() {
                        labels.less.clone()
                    } else {
                        labels
                            .more
                            .replace("{n}", &lines.get().saturating_sub(TERMINAL_FOLD_LINES).to_string())
                    }
                })
                .named("terminal-chat-fold")
                .role(Role::Button)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .cursor(Cursor::Pointer)
                .text_color(move || c.get().status.blue.fg)
                .on_click(move |_| open.set(!open.get_untracked()))
            },
        ))
}

/// A tool call: its status glyph with words, the tool and its argument, then its output under a rule.
fn tool_block(
    c: crate::theme::ChatcnHandle,
    tool: Computed<Option<ToolPart>>,
    labels: Rc<TerminalChatLabels>,
) -> gui::Div {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Run {
        Running,
        Done,
        Failed,
        Stopped,
    }
    let run = Computed::new(move || {
        tool.with(|t| match t {
            None => Run::Running,
            Some(t) if t.cancelled => Run::Stopped,
            Some(t) => match t.state {
                ToolState::OutputAvailable => Run::Done,
                ToolState::OutputError => Run::Failed,
                _ => Run::Running,
            },
        })
    });
    let words = labels.clone();
    let body = Computed::new(move || tool.with(|t| t.as_ref().and_then(output_text).unwrap_or_default()));
    div()
        .named("terminal-chat-tool")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .padding_left(12.0)
        .border_left(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .child(
                    text_bound(move || {
                        match run.get() {
                            Run::Running if crate::motion::reduced() => "\u{2026}",
                            Run::Running => "\u{280b}",
                            Run::Done => "\u{2713}",
                            Run::Failed => "\u{2717}",
                            Run::Stopped => "\u{25a0}",
                        }
                        .to_owned()
                    })
                    .aria_hidden(true)
                    .text_color(move || match run.get() {
                        Run::Failed => c.get().status.red.fg,
                        Run::Done => c.get().status.blue.fg,
                        _ => c.get().fg_subtle,
                    })
                    .when(!crate::motion::reduced(), |t| t.animation(crate::motion::blink())),
                )
                .child(
                    text_bound(move || {
                        tool.with(|t| {
                            t.as_ref().map_or_else(String::new, |t| match telling_arg(t) {
                                Some(a) => format!("{} {a}", t.name),
                                None => t.name.clone(),
                            })
                        })
                    })
                    .named("terminal-chat-tool-name")
                    .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || match run.get() {
                        Run::Running => words.running.clone(),
                        Run::Done => words.done.clone(),
                        Run::Failed => words.failed.clone(),
                        Run::Stopped => words.stopped.clone(),
                    })
                    .named("terminal-chat-tool-state")
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || body.with(|b| !b.is_empty()),
            move || {
                div()
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .padding_top(4.0)
                    .child(output(c, body, labels.clone()))
            },
        ))
}

impl IntoElement for TerminalChat {
    #[expect(clippy::too_many_lines, reason = "one layout, read top to bottom")]
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            on_clear,
            commands,
            history,
            prompt,
            title,
            meta,
            banner,
            auto_focus,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let labels = Rc::new(labels);
            let send = on_send.clone();
            let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
            let printed: Signal<Vec<Print>> = Signal::new(Vec::new());
            let next_id = Signal::new(0_u64);
            let messages = chat.messages.clone();
            let count = {
                let messages = messages.clone();
                move || gui::untrack(|| crate::read(&messages).len())
            };
            let print = {
                move |line: String, output: Option<String>| {
                    let id = next_id.get_untracked();
                    next_id.set(id.saturating_add(1));
                    let after = count();
                    printed.update(|p| {
                        p.push(Print {
                            id,
                            after,
                            line,
                            output,
                        })
                    });
                }
            };
            let clear = {
                let on_clear = on_clear.clone();
                move || {
                    printed.set(Vec::new());
                    call(on_clear.as_ref(), ());
                }
            };

            // The commands: the built in ones first, then the caller's.
            let mut listed = vec![TerminalCommand::new("help", labels.help.clone())];
            if on_clear.is_some() {
                listed.push(TerminalCommand::new("clear", labels.clear.clone()));
            }
            if chat.on_retry.is_some() {
                listed.push(TerminalCommand::new("retry", labels.retry.clone()));
            }
            listed.extend(commands.iter().cloned());
            let listed = Rc::new(listed);
            let cli_commands: Vec<CliCommand> = listed
                .iter()
                .map(|k| CliCommand::new(k.name.clone(), k.description.clone()).args(k.args.clone()))
                .collect();

            // The draft: the caller's model, or the terminal's own.
            let draft = chat.draft.model.clone().unwrap_or_else(|| {
                Model::local(chat.draft.value.as_ref().map_or_else(
                    || chat.draft.default.clone(),
                    |value| gui::untrack(|| crate::read(value)),
                ))
            });
            let own = chat.draft.model.is_none() && chat.draft.value.is_none();
            if let Some(v) = chat.draft.value.clone() {
                let to = draft.clone();
                let _follow = gui::watch(move || crate::read(&v), move |now, _| to.signal().set(now.clone()));
            }
            if let Some(f) = chat.draft.on_change.clone() {
                let from = draft.clone();
                let _heard = gui::watch(
                    move || from.get(),
                    move |now, _| {
                        let _ = f.call(now.clone());
                    },
                );
            }

            let has_clear = on_clear.is_some();
            let submit = {
                let draft = draft.clone();
                let labels = labels.clone();
                let retry = chat.on_retry.clone();
                let clear = clear.clone();
                let disabled = chat.disabled.clone();
                move |s: CliSubmit| {
                    if gui::untrack(|| crate::read(&disabled)) {
                        return;
                    }
                    let accepted = match &s.command {
                        Some(cmd) if cmd.name == "help" => {
                            let width = listed.iter().map(|k| k.name.len()).max().unwrap_or(0);
                            let mut out = vec![labels.commands.clone()];
                            out.extend(
                                listed
                                    .iter()
                                    .map(|k| format!("  /{:<width$}  {}", k.name, k.description, width = width)),
                            );
                            print(s.text.clone(), Some(out.join("\n")));
                            true
                        }
                        Some(cmd) if cmd.name == "clear" && has_clear => {
                            clear();
                            true
                        }
                        Some(cmd) if cmd.name == "retry" && retry.is_some() => {
                            call(retry.as_ref(), ());
                            true
                        }
                        Some(cmd) => match listed.iter().find(|k| k.name == cmd.name).and_then(|k| k.run.clone()) {
                            Some(run) => {
                                print(s.text.clone(), run(&cmd.args));
                                true
                            }
                            None => sender.send(s.text.clone()),
                        },
                        None => sender.send(s.text.clone()),
                    };
                    if accepted && own {
                        draft.set(String::new());
                    }
                }
            };

            let status = chat.status();
            let disabled = chat.disabled.clone();
            let stop = chat.on_stop.clone();
            let input = PromptInputProps::default()
                .status(move || SendStatus::from(status()))
                .disabled(move || crate::read(&disabled))
                .label(labels.log.clone())
                .clear_on_submit(false)
                .on_stop(move || call(stop.as_ref(), ()));
            let mut cli_labels = CliComposerLabels::default();
            cli_labels.placeholder.clone_from(&labels.placeholder);
            let composer = cli_composer(
                CliComposerProps::default()
                    .input(input)
                    .commands(cli_commands)
                    .glyph(prompt.clone())
                    .hide_hints(true)
                    .labels(cli_labels)
                    .on_submit(submit),
            )
            .default_history(history.clone())
            .auto_focus(auto_focus)
            .model(draft.clone());

            // The transcript: messages in order, with local prints after the message they followed.
            let entries = {
                let messages = messages.clone();
                move || {
                    let all = crate::read(&messages);
                    let prints = printed.get();
                    let mut out = Vec::with_capacity(all.len().saturating_add(prints.len()));
                    let mut p = prints.iter().peekable();
                    for (i, m) in all.into_iter().enumerate() {
                        while let Some(x) = p.next_if(|x| x.after <= i) {
                            out.push(Entry::Printed {
                                key: print_key(x.id),
                                line: x.line.clone(),
                                output: x.output.clone(),
                            });
                        }
                        out.push(Entry::Said(m));
                    }
                    out.extend(p.map(|x| Entry::Printed {
                        key: print_key(x.id),
                        line: x.line.clone(),
                        output: x.output.clone(),
                    }));
                    out
                }
            };
            let (last, busy) = super::core::thread_state(&chat);
            let row_labels = labels.clone();
            let glyph = prompt.clone();
            // Each row is built only while it is near the window (the transcript can run to thousands of lines).
            let row = move |_: gui::list::ListRow, row: Computed<Entry>| {
                let labels = row_labels.clone();
                let glyph = glyph.clone();
                let prompt_line = move |words: Computed<String>| {
                    let glyph = glyph.clone();
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(text(glyph).aria_hidden(true).text_color(move || c.get().status.blue.fg))
                        .child(
                            text_bound(move || words.get())
                                .named("terminal-chat-prompt")
                                .text_color(move || c.get().fg),
                        )
                };
                div().child(dynamic_view(
                    move || {
                        row.with(|entry| match entry {
                            Entry::Printed { .. } => None,
                            Entry::Said(message) => Some(message.role),
                        })
                    },
                    move |role| match role {
                        None => {
                            let line = Computed::new(move || match row.get() {
                                Entry::Printed { line, .. } => line,
                                Entry::Said(_) => String::new(),
                            });
                            let out = Computed::new(move || match row.get() {
                                Entry::Printed { output, .. } => output.unwrap_or_default(),
                                Entry::Said(_) => String::new(),
                            });
                            let labels = labels.clone();
                            div()
                                .named("terminal-chat-printed")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .child(prompt_line(line))
                                .child(show(
                                    move || out.with(|o| !o.is_empty()),
                                    move || output(c, out, labels.clone()),
                                ))
                                .into_element()
                        }
                        Some(From::User) => {
                            let words = Computed::new(move || match row.get() {
                                Entry::Said(m) => m.text(),
                                Entry::Printed { .. } => String::new(),
                            });
                            prompt_line(words).into_element()
                        }
                        Some(_) => {
                            let m = Computed::new(move || match row.get() {
                                Entry::Said(m) => m,
                                Entry::Printed { .. } => ChatcnMessage::new("", From::Assistant),
                            });
                            let streaming = Computed::new(move || {
                                busy.get() && m.with(|m| last.get().as_deref() == Some(m.id.as_str()))
                            });
                            let parts = Computed::new(move || m.with(|m| m.parts.len()));
                            let tools = labels.clone();
                            div()
                                .named("terminal-chat-answer")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(4.0)
                                .child(each(
                                    move || (0..parts.get()).collect::<Vec<_>>(),
                                    |i| *i,
                                    move |part| {
                                        let at = part.key();
                                        let kind = move || {
                                            m.with(|m| match m.parts.get(at) {
                                                Some(ChatcnPart::Text { .. }) => 1,
                                                Some(ChatcnPart::Tool(_)) => 2,
                                                _ => 0,
                                            })
                                        };
                                        let tools = tools.clone();
                                        dynamic_view(kind, move |kind| match kind {
                                            1 => {
                                                let words = Computed::new(move || {
                                                    m.with(|m| match m.parts.get(at) {
                                                        Some(ChatcnPart::Text { text, .. }) => text.clone(),
                                                        _ => String::new(),
                                                    })
                                                });
                                                let last_part = move || parts.get() == at.saturating_add(1);
                                                text_spans(move || {
                                                    let t = c.get();
                                                    let mut s: Vec<_> = ansi_runs(&words.get())
                                                        .into_iter()
                                                        .map(|(w, tone)| {
                                                            span(w).text_color(if tone == Tone::Plain {
                                                                t.fg
                                                            } else {
                                                                tone_color(&t, tone)
                                                            })
                                                        })
                                                        .collect();
                                                    if streaming.get() && last_part() {
                                                        s.push(span("\u{258d}").text_color(t.fg_subtle));
                                                    }
                                                    s
                                                })
                                                .named("terminal-chat-text")
                                                .into_element()
                                            }
                                            2 => {
                                                let tool = Computed::new(move || {
                                                    m.with(|m| match m.parts.get(at) {
                                                        Some(ChatcnPart::Tool(t)) => Some((**t).clone()),
                                                        _ => None,
                                                    })
                                                });
                                                tool_block(c, tool, tools.clone()).into_element()
                                            }
                                            _ => div().into_element(),
                                        })
                                    },
                                ))
                                .into_element()
                        }
                    },
                ))
            };

            // The finished answer, said once.
            let said = {
                let status = chat.status();
                Computed::new(move || {
                    if status().is_busy() {
                        return String::new();
                    }
                    crate::read(&messages)
                        .last()
                        .filter(|m| m.role == From::Assistant)
                        .map(ChatcnMessage::text)
                        .unwrap_or_default()
                })
            };

            let stop_keys = chat.clone();
            let clear_keys = clear;
            div()
                .named("terminal-chat")
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .height(pct(100.0))
                .font_family(c.mono())
                .text_size(13.0)
                .line_height(LineHeight::Px(20.0))
                .background(move || Some(c.get().bg))
                .text_color(move || c.get().fg)
                .on_key_down(move |e: &KeyEvent| {
                    if !e.modifiers.control {
                        return false;
                    }
                    match &e.key {
                        Key::Character(ch) if ch.eq_ignore_ascii_case("c") => {
                            if !stop_keys.stop() {
                                draft.set(String::new());
                            }
                            true
                        }
                        Key::Character(ch) if ch.eq_ignore_ascii_case("l") && has_clear => {
                            clear_keys();
                            true
                        }
                        _ => false,
                    }
                })
                .child(
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::Between)
                        .padding_x(12.0)
                        .height(32.0)
                        .align_items(Align::Center)
                        .flex_shrink(0.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || crate::read(&title)).named("terminal-chat-title"))
                        .child(text_bound(move || crate::read(&meta)).named("terminal-chat-meta")),
                )
                .child(show(
                    {
                        let banner = banner.clone();
                        move || crate::read(&banner).is_some()
                    },
                    move || {
                        let banner = banner.clone();
                        text_bound(move || crate::read(&banner).unwrap_or_default())
                            .named("terminal-chat-banner")
                            .padding_x(12.0)
                            .padding_top(12.0)
                            .flex_shrink(0.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child({
                    let log_label = labels.log.clone();
                    message_scroller_provider(
                        MessageScrollerProps::default()
                            .auto_scroll(true)
                            .default_scroll_position(MessageScrollerDefaultScrollPosition::End),
                        move |scroller| {
                            let entries = entries.clone();
                            let row = row.clone();
                            let label = log_label;
                            message_scroller().flex_grow(1.0).min_height(0.0).child(
                                scroller
                                    .viewport(entries, |e: &Entry| (e.key(), false), row)
                                    .gap(10.0)
                                    .viewport(move |v| {
                                        v.named("terminal-chat-log")
                                            .role(Role::Log)
                                            .aria_label(Some(label.clone()))
                                            .padding(12.0)
                                    }),
                            )
                        },
                    )
                })
                .child(error_row(
                    c,
                    &chat,
                    ["terminal-chat-error", "terminal-chat-retry"],
                    labels.try_again.clone(),
                ))
                .child(div().padding(8.0).flex_shrink(0.0).child(composer))
                .child(crate::conversation::parts::announcer("terminal-chat-said", move || {
                    said.get()
                }))
        })
        .into_element()
    }
}
