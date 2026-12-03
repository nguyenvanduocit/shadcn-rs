//! Code execution tool: code run in a sandbox as a tool call. "Ran Python" and the code's first line in the
//! header, then the code with line numbers and Copy, the output, the errors (with Run again when the caller can
//! retry) and the result of the last expression, each only when present, and what the run produced (charts,
//! files) below.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::{Computed, Element, Icon, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::Json;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, section, text_field, tool_builder, tool_setters, well};
use crate::agents::tool_call::ToolCallProps;
use crate::content::{CodeBlockProps, code_block, language_name};
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the code execution renderer draws.
pub const TOOL_CODE_EXEC_NAMES: &[&str] = &[
    "code_execution",
    "execute_code",
    "run_code",
    "code_interpreter",
    "python",
    "run_python",
    "javascript",
    "run_javascript",
];

/// What a code run shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ToolCodeExecProps {
    /// The language; it names the title: Ran Python.
    pub language: String,
    /// The code.
    pub code: String,
    /// Standard output, shown when present.
    pub stdout: Option<String>,
    /// Standard error, shown when present.
    pub stderr: Option<String>,
    /// The last expression, formatted.
    pub result: Option<String>,
    /// What the run produced (charts, files), built under the result.
    pub attachments: Option<Rc<dyn Fn() -> Element>>,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl PartialEq for ToolCodeExecProps {
    /// Attachments compare by identity: the same builder is no change.
    fn eq(&self, other: &Self) -> bool {
        self.language == other.language
            && self.code == other.code
            && self.stdout == other.stdout
            && self.stderr == other.stderr
            && self.result == other.result
            && match (&self.attachments, &other.attachments) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.call == other.call
    }
}

impl std::fmt::Debug for ToolCodeExecProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolCodeExecProps")
            .field("language", &self.language)
            .field("code", &self.code)
            .field("call", &self.call)
            .finish_non_exhaustive()
    }
}

impl Default for ToolCodeExecProps {
    fn default() -> Self {
        Self {
            language: "python".to_owned(),
            code: String::new(),
            stdout: None,
            stderr: None,
            result: None,
            attachments: None,
            call: ToolCallProps::new("code_execution", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolCodeExecProps {
    setters!(
        language: String,
        code: String,
        stdout: Option<String>,
        stderr: Option<String>,
        result: Option<String>,
    );
    tool_setters!();

    /// `code` in `language`, in `state`.
    #[must_use]
    pub fn new(language: impl Into<String>, code: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            language: language.into(),
            code: code.into(),
            call: ToolCallProps::new("code_execution", state),
            ..Self::default()
        }
    }

    /// Set [`attachments`](Self::attachments).
    #[must_use]
    pub fn attachments<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.attachments = Some(Rc::new(move || f().into_element()));
        self
    }

    /// A run from its tool call props: `code` and `language` from the input; the output a string (stdout) or
    /// `{ stdout, stderr, result }`.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let i = input.as_ref();
        let out = call.output.as_ref();
        let (stdout, stderr, result) = match out {
            Some(Json::String(s)) => (Some(s.clone()), None, None),
            Some(_) => (
                text_field(out, &["stdout", "output", "logs"]),
                text_field(out, &["stderr", "error", "traceback"]),
                text_field(out, &["result", "value", "return_value"]),
            ),
            None => (None, None, None),
        };
        let language = text_field(i, &["language", "lang"]).unwrap_or_else(|| {
            if call.name.contains("javascript") {
                "javascript"
            } else {
                "python"
            }
            .to_owned()
        });
        Self {
            language,
            code: text_field(i, &["code", "source", "script"]).unwrap_or_default(),
            stdout,
            stderr,
            result,
            attachments: None,
            call: call.clone(),
        }
    }
}

impl ToolKind for ToolCodeExecProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "code_execution".to_owned();
        }
        let lang = language_name(&self.language);
        p.title = Some(match p.state {
            s if s.is_running() => format!("Running {lang}"),
            ToolDisplayState::OutputAvailable => format!("Ran {lang}"),
            _ => format!("Run {lang}"),
        });
        p.detail = Some(
            self.code
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or_default()
                .trim()
                .to_owned(),
        );
        p.icon = Some(Icon::Code2);
        p
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element {
        let retry = move || {
            if let Some(f) = latest.now(|p| p.call.on_retry.clone()) {
                let _ = f.call(());
            }
        };
        let mut code = CodeBlockProps::default()
            .show_line_numbers(true)
            .collapse_after(Some(40));
        code.code = gui::value::Value::Bound(Rc::new(move || data.with(|p| p.code.clone())));
        code.language = gui::value::Value::Bound(Rc::new(move || data.with(|p| p.language.clone())));
        let has = move |f: fn(&ToolCodeExecProps) -> &Option<String>| {
            move || data.with(|p| f(p).as_deref().is_some_and(|s| !s.is_empty()))
        };
        let text_of =
            move |f: fn(&ToolCodeExecProps) -> &Option<String>| move || data.with(|p| f(p).clone().unwrap_or_default());
        div()
            .named("tool-code-exec")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(section(c, "Code", code_block(code)))
            .child(show(has(|p| &p.stdout), move || {
                section(
                    c,
                    "Output",
                    well(c)
                        .named("tool-code-exec-stdout")
                        .child(text_bound(text_of(|p| &p.stdout))),
                )
            }))
            .child(show(has(|p| &p.stderr), move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .child(
                                gui::text("Errors")
                                    .text_size(12.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(div().flex_grow(1.0))
                            .child(show(
                                move || data.with(|p| p.call.on_retry.is_some()),
                                move || {
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("tool-code-exec-retry")
                                        .icon_start(icon(Icon::RotateCcw))
                                        .child("Run again")
                                        .on_click(move |_| retry())
                                },
                            )),
                    )
                    .child(
                        well(c)
                            .named("tool-code-exec-stderr")
                            .child(text_bound(text_of(|p| &p.stderr))),
                    )
            }))
            .child(show(has(|p| &p.result), move || {
                section(
                    c,
                    "Result",
                    well(c)
                        .named("tool-code-exec-result")
                        .child(text_bound(text_of(|p| &p.result))),
                )
            }))
            .child(dynamic_view(
                move || Attach(data.with(|p| p.attachments.clone())),
                |a: &Attach| match &a.0 {
                    Some(f) => {
                        let f = f.clone();
                        div()
                            .named("tool-code-exec-attachments")
                            .child(once::component(move || f()))
                            .into_element()
                    }
                    None => div().into_element(),
                },
            ))
            .into_element()
    }
}

tool_builder!(
    ToolCodeExec,
    ToolCodeExecProps,
    tool_code_exec,
    tool_code_exec_part,
    "code run"
);

/// The code execution renderer under every name in [`TOOL_CODE_EXEC_NAMES`].
#[must_use]
pub fn tool_code_exec_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_CODE_EXEC_NAMES, |s| tool_code_exec_part(move || s.get()))
}

/// The attachments builder as a key: the same builder is the same subtree.
#[derive(Clone)]
struct Attach(Option<Rc<dyn Fn() -> Element>>);

impl PartialEq for Attach {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for Attach {}

impl std::fmt::Debug for Attach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Attach(Some)"
        } else {
            "Attach(None)"
        })
    }
}
