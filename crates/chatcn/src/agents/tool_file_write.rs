//! File write tool: a new (or rewritten) file as a tool call. The path in the header, then the file's card (its
//! name, folder, line count and size) and its first lines, numbered.

use gui::component::show;
use gui::prelude::*;
use gui::{Computed, Element, div};

use crate::Json;
use crate::agents::glyphs;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::agents::tool_file_read::{ToolCodePreviewProps, tool_code_preview};
use crate::content::{FileCardProps, file_card, format_size, language_of, truncate_middle};
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the file write renderer draws.
pub const TOOL_FILE_WRITE_NAMES: &[&str] = &["write_file", "file_write", "write", "create_file", "write_to_file"];

/// What a file write shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolFileWriteProps {
    /// The file's path.
    pub path: String,
    /// The written file.
    pub content: Option<String>,
    /// It replaced a file: the title says Wrote, not Created.
    pub overwrite: bool,
    /// Lines in the preview. 12 by default.
    pub preview_lines: usize,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl Default for ToolFileWriteProps {
    fn default() -> Self {
        Self {
            path: String::new(),
            content: None,
            overwrite: false,
            preview_lines: 12,
            call: ToolCallProps::new("write_file", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolFileWriteProps {
    setters!(path: String, content: Option<String>, overwrite: bool, preview_lines: usize);
    tool_setters!();

    /// A write of `path` in `state`.
    #[must_use]
    pub fn new(path: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            path: path.into(),
            call: ToolCallProps::new("write_file", state),
            ..Self::default()
        }
    }

    /// A write from its tool call props: `path` (or `file_path`) and `content` (or `text`) from the input, and
    /// `overwrite` from the input or the output (`{ overwrote: true }`).
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let i = input.as_ref();
        let flag = |v: Option<&Json>| field(v, &["overwrite", "overwrote", "existed"]).and_then(Json::as_bool);
        Self {
            path: text_field(i, &["path", "file_path", "filePath", "filename", "file"]).unwrap_or_default(),
            content: text_field(i, &["content", "text", "contents"]),
            overwrite: flag(i).or_else(|| flag(call.output.as_ref())).unwrap_or(false),
            call: call.clone(),
            ..Self::default()
        }
    }

    /// The file's name, after the last `/`.
    #[must_use]
    pub fn file_name(&self) -> String {
        self.path.rsplit('/').next().unwrap_or_default().to_owned()
    }

    /// The folder, up to and with the last `/`.
    #[must_use]
    pub fn folder(&self) -> String {
        self.path
            .rfind('/')
            .and_then(|i| self.path.get(..=i))
            .unwrap_or_default()
            .to_owned()
    }
}

impl ToolKind for ToolFileWriteProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "write_file".to_owned();
        }
        p.title = Some(
            match (p.state, self.overwrite) {
                (s, _) if s.is_running() => "Writing",
                (ToolDisplayState::OutputAvailable, true) => "Wrote",
                (ToolDisplayState::OutputAvailable, false) => "Created",
                _ => "Write",
            }
            .to_owned(),
        );
        p.detail = Some(truncate_middle(&self.path, 48));
        p.icon = Some(glyphs::file_plus_2());
        p
    }

    fn view(_c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        let lines = move || data.with(|p| p.content.as_deref().map_or(0, |c| c.lines().count()));
        let size = move || data.with(|p| p.content.as_ref().map(|c| u64::try_from(c.len()).unwrap_or(u64::MAX)));
        div()
            .named("tool-file-write")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(file_card(
                FileCardProps::default()
                    .name(move || data.with(ToolFileWriteProps::file_name))
                    .detail(move || {
                        let n = lines();
                        let size = size().map(format_size).unwrap_or_default();
                        let folder = data.with(ToolFileWriteProps::folder);
                        let count = if n == 1 {
                            "1 line".to_owned()
                        } else {
                            format!("{n} lines")
                        };
                        Some(
                            [folder, count, size]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        )
                    }),
            ))
            .child(show(
                move || data.with(|p| p.content.as_deref().is_some_and(|c| !c.is_empty())),
                move || {
                    tool_code_preview(
                        ToolCodePreviewProps::default()
                            .code(move || data.with(|p| p.content.clone().unwrap_or_default()))
                            .language(move || data.with(|p| language_of(&p.path)))
                            .max_lines(move || data.with(|p| Some(p.preview_lines))),
                    )
                },
            ))
            .into_element()
    }
}

tool_builder!(
    ToolFileWrite,
    ToolFileWriteProps,
    tool_file_write,
    tool_file_write_part,
    "file write call"
);

/// The file write renderer under every name in [`TOOL_FILE_WRITE_NAMES`].
#[must_use]
pub fn tool_file_write_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_FILE_WRITE_NAMES, |s| tool_file_write_part(move || s.get()))
}
