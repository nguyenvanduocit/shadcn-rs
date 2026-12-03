//! Shell tool: a shell command as a tool call. Its output streams into a monochrome terminal (escape codes
//! stripped) that follows the bottom, with the command on top, Stop while it runs, and the exit code: a non-zero
//! one in red in the header and in the footer beside Run again. Open by default while it runs; closed by the
//! user, it stays closed.

use gui::component::show;
use gui::prelude::*;
use gui::{Callback, Computed, Element, Icon, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, int_field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::content::{AnsiOutputProps, ansi_output, strip_ansi};
use crate::contract::ToolDisplayState;
use crate::hooks::copy::use_copy;
use crate::theme::ChatcnHandle;

/// The tool names the shell renderer draws.
pub const TOOL_BASH_NAMES: &[&str] = &[
    "bash",
    "shell",
    "run_command",
    "execute_command",
    "run_terminal_cmd",
    "terminal",
    "exec",
];

/// What a shell call shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ToolBashProps {
    /// The command.
    pub command: String,
    /// Standard output so far.
    pub output: String,
    /// Standard error, in full ink after the output.
    pub stderr: Option<String>,
    /// How it exited; non-zero shows in red.
    pub exit_code: Option<i32>,
    /// The working directory, shown quietly before the command.
    pub cwd: Option<String>,
    /// Shows Stop while it runs.
    pub on_stop: Option<Callback<()>>,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl ToolBashProps {
    setters!(
        command: String,
        output: String,
        stderr: Option<String>,
        exit_code: Option<i32>,
        cwd: Option<String>,
    );
    tool_setters!();

    /// `command` in `state`.
    #[must_use]
    pub fn new(command: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            command: command.into(),
            call: ToolCallProps::new("bash", state),
            ..Self::default()
        }
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// A shell call from its tool call props: `command` (or `cmd`) and `cwd` from the input; the output a string,
    /// or `{ stdout, stderr, exit_code }`.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let out = call.output.as_ref();
        let (output, stderr, exit_code) = match out {
            Some(crate::Json::String(s)) => (s.clone(), None, None),
            Some(_) => (
                text_field(out, &["stdout", "output"]).unwrap_or_default(),
                text_field(out, &["stderr"]),
                int_field(out, &["exit_code", "exitCode", "code"]).and_then(|c| i32::try_from(c).ok()),
            ),
            None => (String::new(), None, None),
        };
        Self {
            command: text_field(input.as_ref(), &["command", "cmd", "script"]).unwrap_or_default(),
            output,
            stderr,
            exit_code,
            cwd: text_field(input.as_ref(), &["cwd", "workdir", "directory"]),
            on_stop: None,
            call: call.clone(),
        }
    }

    fn failed(&self) -> bool {
        self.exit_code.is_some_and(|c| c != 0)
    }
}

impl ToolKind for ToolBashProps {
    const OPEN_WHILE_RUNNING: bool = true;

    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "bash".to_owned();
        }
        p.title = Some(
            match p.state {
                ToolDisplayState::InputStreaming | ToolDisplayState::InputAvailable => "Running",
                ToolDisplayState::ApprovalResponded if p.decision.as_ref().is_none_or(|d| d.approved) => "Running",
                ToolDisplayState::OutputAvailable => "Ran",
                _ => "Run",
            }
            .to_owned(),
        );
        p.detail = Some(self.command.clone());
        p.icon = Some(Icon::SquareTerminal);
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || {
                data.with(|p| {
                    p.exit_code
                        .filter(|c| *c != 0)
                        .map(|c| format!("exit {c}"))
                        .unwrap_or_default()
                })
            })
            .named("tool-bash-exit")
            .text_color(move || c.get().status.red.fg)
            .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element {
        let running = move || data.with(|p| p.call.state.is_running());
        let copier = use_copy();
        let text_of = move || {
            data.with(|p| {
                let mut t = strip_ansi(&p.output);
                if let Some(e) = p.stderr.as_deref().filter(|e| !e.is_empty()) {
                    if !t.is_empty() && !t.ends_with('\n') {
                        t.push('\n');
                    }
                    t.push_str(&strip_ansi(e));
                }
                t
            })
        };
        let stop = move || {
            if let Some(f) = latest.now(|p| p.on_stop.clone()) {
                let _ = f.call(());
            }
        };
        let retry = move || {
            if let Some(f) = latest.now(|p| p.call.on_retry.clone()) {
                let _ = f.call(());
            }
        };
        let top = div()
            .named("tool-bash-command")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .padding_left(12.0)
            .padding_right(6.0)
            .height(34.0)
            .font_family(move || c.mono())
            .text_size(12.5)
            .child(show(
                move || data.with(|p| p.cwd.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.cwd.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_subtle)
                        .nowrap(true)
                },
            ))
            .child(text("$").text_color(move || c.get().fg_subtle))
            .child(
                text_bound(move || data.with(|p| p.command.clone()))
                    .text_color(move || c.get().fg)
                    .truncate(true)
                    .min_width(0.0)
                    .flex_shrink(1.0),
            )
            .child(div().flex_grow(1.0))
            .child(
                show(
                    move || running() && data.with(|p| p.on_stop.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("tool-bash-stop")
                            .icon_start(icon(crate::agents::glyphs::circle_stop()))
                            .child("Stop")
                            .on_click(move |_| stop())
                    },
                )
                .or_else(move || {
                    div()
                        .named("tool-bash-copy")
                        .role(gui::Role::Button)
                        .focusable()
                        .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy" }.to_owned()))
                        .size(24.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .radius(move || c.get().radius.sm)
                        .icon_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .cursor(Cursor::Pointer)
                        .on_click(move |_| copier.copy(text_of()))
                        .child(icon(Icon::Copy))
                }),
            );
        let terminal = ansi_output(
            AnsiOutputProps::default()
                .text(text_of)
                .streaming(running)
                .hide_header(true)
                .max_height(320.0),
        );
        let footer = show(
            move || data.with(ToolBashProps::failed),
            move || {
                div()
                    .named("tool-bash-footer")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::End)
                    .gap(12.0)
                    .height(34.0)
                    .padding_x(8.0)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .text_size(12.0)
                    .child(
                        text_bound(move || data.with(|p| format!("Exit code {}", p.exit_code.unwrap_or_default())))
                            .named("tool-bash-exit-code")
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(show(
                        move || data.with(|p| p.call.on_retry.is_some()),
                        move || {
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("tool-bash-retry")
                                .icon_start(icon(Icon::RotateCcw))
                                .child("Run again")
                                .on_click(move |_| retry())
                        },
                    ))
            },
        );
        div()
            .named("tool-bash")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .radius(move || c.get().radius.md)
            .background(move || c.get().inset)
            .overflow(Overflow::Hidden)
            .child(top)
            .child(terminal)
            .child(footer)
            .into_element()
    }
}

tool_builder!(ToolBash, ToolBashProps, tool_bash, tool_bash_part, "shell call");

/// The shell renderer under every name in [`TOOL_BASH_NAMES`].
#[must_use]
pub fn tool_bash_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_BASH_NAMES, |s| tool_bash_part(move || s.get()))
}
