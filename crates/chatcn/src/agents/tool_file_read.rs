//! File read tool: a file read as a tool call. The path and the line range (`L40-42`, or the line count) in the
//! header, and a numbered preview of what the agent saw, capped with "Show N more lines".
//!
//! [`tool_code_preview`] is the preview on its own (code with a line number gutter, a cap and marked lines),
//! which the file write and code execution renderers use too.

use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Icon, div, text_bound};

use crate::Json;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, int_field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::content::{CodeBlockProps, code_block, language_of};
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the file read renderer draws.
pub const TOOL_FILE_READ_NAMES: &[&str] = &[
    "read_file",
    "file_read",
    "read",
    "view_file",
    "view",
    "cat",
    "open_file",
];

/// What a code preview shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ToolCodePreviewProps {
    /// The code.
    pub code: Value<String>,
    /// Its language (`ts`, `py`, a file name's extension); plain when empty.
    pub language: Value<String>,
    /// The first line's number.
    pub start_line: Value<usize>,
    /// Lines shown before "Show N more lines"; all when `None`.
    pub max_lines: Value<Option<usize>>,
    /// The marked lines, by number.
    pub highlight_lines: Value<Vec<usize>>,
}

impl Default for ToolCodePreviewProps {
    fn default() -> Self {
        Self {
            code: Value::Fixed(String::new()),
            language: Value::Fixed(String::new()),
            start_line: Value::Fixed(1),
            max_lines: Value::Fixed(Some(40)),
            highlight_lines: Value::Fixed(Vec::new()),
        }
    }
}

impl ToolCodePreviewProps {
    /// Set [`code`](Self::code): a value or a closure.
    #[must_use]
    pub fn code<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.code = v.into_value();
        self
    }

    /// Set [`language`](Self::language): a value or a closure.
    #[must_use]
    pub fn language<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.language = v.into_value();
        self
    }

    /// Set [`start_line`](Self::start_line): a value or a closure.
    #[must_use]
    pub fn start_line<M>(mut self, v: impl IntoValue<usize, M>) -> Self {
        self.start_line = v.into_value();
        self
    }

    /// Set [`max_lines`](Self::max_lines): a value or a closure.
    #[must_use]
    pub fn max_lines<M>(mut self, v: impl IntoValue<Option<usize>, M>) -> Self {
        self.max_lines = v.into_value();
        self
    }

    /// Set [`highlight_lines`](Self::highlight_lines): a value or a closure.
    #[must_use]
    pub fn highlight_lines<M>(mut self, v: impl IntoValue<Vec<usize>, M>) -> Self {
        self.highlight_lines = v.into_value();
        self
    }
}

/// Code with a line number gutter, a cap and marked lines, without a header: the content category's code block.
#[must_use]
pub fn tool_code_preview(props: ToolCodePreviewProps) -> Element {
    let mut p = CodeBlockProps::default().show_line_numbers(true).hide_header(true);
    p.code = props.code;
    p.language = props.language;
    p.start_line = props.start_line;
    p.collapse_after = props.max_lines;
    p.highlight_lines = props.highlight_lines;
    code_block(p).into_element()
}

/// What a file read shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolFileReadProps {
    /// The file's path.
    pub path: String,
    /// What was read.
    pub content: Option<String>,
    /// The first line read; shown as `L40-42` with `end_line`.
    pub start_line: Option<usize>,
    /// The last line read.
    pub end_line: Option<usize>,
    /// Lines in the preview before "Show N more lines". 40 by default.
    pub max_lines: usize,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl Default for ToolFileReadProps {
    fn default() -> Self {
        Self {
            path: String::new(),
            content: None,
            start_line: None,
            end_line: None,
            max_lines: 40,
            call: ToolCallProps::new("read_file", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolFileReadProps {
    setters!(
        path: String,
        content: Option<String>,
        start_line: Option<usize>,
        end_line: Option<usize>,
        max_lines: usize,
    );
    tool_setters!();

    /// A read of `path` in `state`.
    #[must_use]
    pub fn new(path: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            path: path.into(),
            call: ToolCallProps::new("read_file", state),
            ..Self::default()
        }
    }

    /// A read from its tool call props: `path` (or `file_path`), `start_line` (or `offset`) and `end_line` (or
    /// `limit` lines) from the input; the content a string output or `{ content }`.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let i = input.as_ref();
        let start = int_field(i, &["start_line", "startLine", "offset", "line"]).and_then(|n| usize::try_from(n).ok());
        let end = int_field(i, &["end_line", "endLine"])
            .and_then(|n| usize::try_from(n).ok())
            .or_else(|| {
                let limit = int_field(i, &["limit"]).and_then(|n| usize::try_from(n).ok())?;
                Some(start.unwrap_or(1).saturating_add(limit).saturating_sub(1))
            });
        let content = match call.output.as_ref() {
            Some(Json::String(s)) => Some(s.clone()),
            out => text_field(out, &["content", "text"]),
        };
        Self {
            path: text_field(i, &["path", "file_path", "filePath", "filename", "file"]).unwrap_or_default(),
            content,
            start_line: start,
            end_line: end,
            call: call.clone(),
            ..Self::default()
        }
    }

    /// The header's words: `L40-42`, `L40`, or the line count.
    #[must_use]
    pub fn range_label(&self) -> String {
        match (self.start_line, self.end_line) {
            (Some(a), Some(b)) if b > a => format!("L{a}-{b}"),
            (Some(a), _) => format!("L{a}"),
            _ => self
                .content
                .as_deref()
                .map(|c| match c.lines().count() {
                    1 => "1 line".to_owned(),
                    n => format!("{n} lines"),
                })
                .unwrap_or_default(),
        }
    }
}

impl ToolKind for ToolFileReadProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "read_file".to_owned();
        }
        p.title = Some(if p.state.is_running() { "Reading" } else { "Read" }.to_owned());
        p.detail = Some(self.path.clone());
        p.icon = Some(Icon::FileText);
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || data.with(ToolFileReadProps::range_label))
                .named("tool-file-read-range")
                .text_color(move || c.get().fg_subtle)
                .into_element(),
        )
    }

    fn view(_c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        div()
            .named("tool-file-read")
            .child(show(
                move || data.with(|p| p.content.is_some()),
                move || {
                    tool_code_preview(
                        ToolCodePreviewProps::default()
                            .code(move || data.with(|p| p.content.clone().unwrap_or_default()))
                            .language(move || data.with(|p| language_of(&p.path)))
                            .start_line(move || data.with(|p| p.start_line.unwrap_or(1)))
                            .max_lines(move || data.with(|p| Some(p.max_lines))),
                    )
                },
            ))
            .into_element()
    }
}

tool_builder!(
    ToolFileRead,
    ToolFileReadProps,
    tool_file_read,
    tool_file_read_part,
    "file read call"
);

/// The file read renderer under every name in [`TOOL_FILE_READ_NAMES`].
#[must_use]
pub fn tool_file_read_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_FILE_READ_NAMES, |s| tool_file_read_part(move || s.get()))
}
