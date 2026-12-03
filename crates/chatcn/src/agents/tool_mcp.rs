//! MCP tool: a call to a tool on an MCP server or connector. The server's mark and name head the call with the
//! tool's name in mono beside them; the input and the output sit in wells, and an MCP result's text content reads
//! as text. Approval offers to always allow that tool on that server.
//!
//! The kit ships no provider marks: the caller passes the connector's mark as `icon` (a plug when `None`).
//! [`crate::agents::ToolRenderers`] sends every `mcp__server__tool` name to the `mcp` entry, which
//! [`tool_mcp_renderers`] fills.

use gui::component::show;
use gui::prelude::*;
use gui::{Computed, Element, Icon, div};

use crate::Json;
use crate::agents::glyphs;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, tool_builder, tool_setters};
use crate::agents::tool_call::{ToolCallProps, section_label, shown_json, well};
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the MCP renderer draws: `mcp` (every `mcp__server__tool` name falls back to it).
pub const TOOL_MCP_NAMES: &[&str] = &["mcp"];

/// What an MCP tool call shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ToolMcpProps {
    /// The connector or server: "Linear".
    pub server: String,
    /// The tool on that server: `create_issue`.
    pub tool: String,
    /// The connector's mark; a plug when `None`.
    pub icon: Option<Icon>,
    /// The lifecycle it shares with a tool call: input, output, state, approval, decision, error, timing, variant,
    /// handlers.
    pub call: ToolCallProps,
}

impl ToolMcpProps {
    setters!(server: String, tool: String, icon: Option<Icon>);
    tool_setters!();

    /// A call to `tool` on `server` in `state`.
    #[must_use]
    pub fn new(server: impl Into<String>, tool: impl Into<String>, state: ToolDisplayState) -> Self {
        let (server, tool) = (server.into(), tool.into());
        Self {
            call: ToolCallProps::new(format!("mcp__{}__{tool}", server.to_lowercase()), state),
            server,
            tool,
            icon: None,
        }
    }

    /// Set the parsed input.
    #[must_use]
    pub fn input(mut self, input: Option<Json>) -> Self {
        self.call.input = input;
        self
    }

    /// Set the raw input while it streams.
    #[must_use]
    pub fn input_text(mut self, text: Option<String>) -> Self {
        self.call.input_text = text;
        self
    }

    /// Set the output: an MCP result's text content reads as text, anything else as JSON.
    #[must_use]
    pub fn output(mut self, output: Option<Json>) -> Self {
        self.call.output = output;
        self
    }

    /// An MCP call from its tool call props: `mcp__linear__create_issue` is `create_issue` on "Linear"; a name
    /// without the prefix is the tool, on a server named by the input's `server` when it has one.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let (server, tool) = split_mcp_name(&call.name).unwrap_or_else(|| {
            let server = call
                .input_so_far()
                .and_then(|i| i.get("server").and_then(Json::as_str).map(str::to_owned))
                .unwrap_or_else(|| "MCP".to_owned());
            (server, call.name.clone())
        });
        Self {
            server,
            tool,
            icon: call.icon,
            call: call.clone(),
        }
    }
}

/// `mcp__linear__create_issue` as ("Linear", "create_issue"); `None` for a name that is not an MCP tool's.
#[must_use]
pub fn split_mcp_name(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    let mut chars = server.chars();
    let first = chars.next()?;
    Some((first.to_uppercase().chain(chars).collect(), tool.to_owned()))
}

/// An MCP result as the output well shows it: the text of its `content` items joined, when it has text content;
/// otherwise the value itself.
#[must_use]
pub fn mcp_output_text(v: &Json) -> String {
    let texts: Vec<&str> = v
        .get("content")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter(|i| i.get("type").and_then(Json::as_str) == Some("text"))
                .filter_map(|i| i.get("text").and_then(Json::as_str))
                .collect()
        })
        .unwrap_or_default();
    if texts.is_empty() {
        shown_json(v)
    } else {
        texts.join("\n")
    }
}

impl ToolKind for ToolMcpProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = format!("mcp__{}__{}", self.server.to_lowercase(), self.tool);
        }
        p.title = Some(self.server.clone());
        p.detail = Some(self.tool.clone());
        p.icon = Some(self.icon.unwrap_or_else(glyphs::plug));
        if p.always_label.is_none() {
            p.always_label = Some(format!("Always allow {} on {}", self.tool, self.server));
        }
        p
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        let state = move || data.with(|p| p.call.state);
        let input = move || data.with(|p| p.call.input_so_far().as_ref().map(shown_json).unwrap_or_default());
        let output = move || data.with(|p| p.call.output.as_ref().map(mcp_output_text).unwrap_or_default());
        let column = || {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
        };
        div()
            .named("tool-mcp")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(show(
                move || data.with(|p| p.call.input_so_far().is_some()),
                move || {
                    column()
                        .child(section_label(c, "Input"))
                        .child(well(c, "tool-mcp-input", input, move || {
                            state() == ToolDisplayState::InputStreaming
                        }))
                },
            ))
            .child(show(
                move || data.with(|p| p.call.output.is_some()) && state() == ToolDisplayState::OutputAvailable,
                move || {
                    column()
                        .child(section_label(c, "Output"))
                        .child(well(c, "tool-mcp-output", output, || false))
                },
            ))
            .into_element()
    }
}

tool_builder!(ToolMcp, ToolMcpProps, tool_mcp, tool_mcp_part, "MCP tool call");

/// The MCP renderer under `mcp`, where every `mcp__server__tool` name lands.
#[must_use]
pub fn tool_mcp_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_MCP_NAMES, |s| tool_mcp_part(move || s.get()))
}
