//! Tool fallback: the renderer for a tool no renderer names. The input and the output read as a short list of
//! fields first (`project  tallyline-web`, `notify  2 items`), and "Show JSON" swaps them for the raw JSON with a
//! copy button. A value too long or too deep to read as fields shows as JSON from the start.
//!
//! [`crate::agents::ToolRenderers::render`] draws every call no renderer names with it.

use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::{Computed, Element, Icon, Signal, Toggled, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::Json;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, tool_builder, tool_setters};
use crate::agents::tool_call::{ToolCallProps, section_label, shown_json, well};
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The longest text a field shows in the summary; a longer one shows the value as JSON.
const FIELD_CHARS: usize = 60;
/// The most fields the summary lists.
const FIELDS: usize = 12;

/// What a call to a tool with no renderer shows: the tool call's props as they are.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ToolFallbackProps {
    /// The tool call: name (the title, made readable), title and icon overrides, input, output and lifecycle.
    pub call: ToolCallProps,
}

impl ToolFallbackProps {
    tool_setters!();

    /// A call to `name` in `state`.
    #[must_use]
    pub fn new(name: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            call: ToolCallProps::new(name, state),
        }
    }

    /// The fallback of a tool call as it is.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        Self { call: call.clone() }
    }

    /// Set the title in place of the name made readable.
    #[must_use]
    pub fn title(mut self, title: Option<String>) -> Self {
        self.call.title = title;
        self
    }

    /// Set the icon shown once it is done (a wrench when `None` and the name suggests none).
    #[must_use]
    pub fn icon(mut self, icon: Option<Icon>) -> Self {
        self.call.icon = icon;
        self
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

    /// Set the output.
    #[must_use]
    pub fn output(mut self, output: Option<Json>) -> Self {
        self.call.output = output;
        self
    }
}

/// A value as one summary field's words: text as itself, a number or a bool written out, a list as "2 items",
/// an object as "2 fields".
#[must_use]
pub fn tool_fallback_word(v: &Json) -> String {
    let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    match v {
        Json::Null => "null".to_owned(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => n.to_string(),
        Json::String(s) => s.clone(),
        Json::Array(a) => count(a.len(), "item", "items"),
        Json::Object(o) => count(o.len(), "field", "fields"),
    }
}

/// The fields a value reads as: an object of at most twelve fields whose text is short and on one line.
/// `None` when it reads better as JSON.
#[must_use]
pub fn tool_fallback_summary(v: &Json) -> Option<Vec<(String, String)>> {
    let Json::Object(o) = v else {
        return None;
    };
    if o.is_empty() || o.len() > FIELDS {
        return None;
    }
    let fits = |s: &str| s.chars().count() <= FIELD_CHARS && !s.contains('\n');
    o.iter()
        .map(|(k, v)| {
            let word = tool_fallback_word(v);
            fits(&word).then(|| (k.clone(), word))
        })
        .collect()
}

/// Which of the call's values a section shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Input,
    Output,
}

impl Side {
    fn value(self, p: &ToolFallbackProps) -> Option<Json> {
        match self {
            Self::Input => p.call.input_so_far(),
            Self::Output => p
                .call
                .output
                .clone()
                .filter(|_| p.call.state == ToolDisplayState::OutputAvailable),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Output => "Output",
        }
    }

    fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Input => (
                "tool-fallback-input",
                "tool-fallback-input-fields",
                "tool-fallback-input-json",
            ),
            Self::Output => (
                "tool-fallback-output",
                "tool-fallback-output-fields",
                "tool-fallback-output-json",
            ),
        }
    }
}

/// One section: its label, then its fields or its JSON.
fn section(c: ChatcnHandle, data: Computed<ToolFallbackProps>, raw: Signal<bool>, side: Side) -> Element {
    let (name, fields_name, json_name) = side.names();
    show(
        move || data.with(|p| side.value(p).is_some()),
        move || {
            let fields = move || data.with(|p| side.value(p).as_ref().and_then(tool_fallback_summary));
            let as_json =
                move || raw.get() || data.with(|p| side.value(p).as_ref().and_then(tool_fallback_summary).is_none());
            div()
                .named(name)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(section_label(c, side.label()))
                .child(dynamic_view(as_json, move |json: &bool| {
                    if *json {
                        let streaming = move || data.with(|p| p.call.state == ToolDisplayState::InputStreaming);
                        let content = move || data.with(|p| side.value(p).as_ref().map(shown_json).unwrap_or_default());
                        well(c, json_name, content, move || side == Side::Input && streaming()).into_element()
                    } else {
                        div()
                            .named(fields_name)
                            .role(gui::Role::List)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .text_size(12.0)
                            .line_height(LineHeight::Px(16.0))
                            .child(each(
                                move || fields().unwrap_or_default(),
                                |(k, _)| k.clone(),
                                move |row| field_row(c, row),
                            ))
                            .into_element()
                    }
                }))
        },
    )
    .into_element()
}

/// One field: its name, then its words in mono.
fn field_row(c: ChatcnHandle, row: gui::component::Row<(String, String), String>) -> gui::Div {
    div()
        .named("tool-fallback-field")
        .role(gui::Role::ListItem)
        .aria_label(move || Some(row.with_item(|(k, v)| format!("{k}: {v}"))))
        .display(Display::Flex)
        .gap(16.0)
        .child(
            text_bound(move || row.with_item(|(k, _)| k.clone()))
                .min_width(64.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || row.with_item(|(_, v)| v.clone()))
                .font_family(move || c.mono())
                .truncate(true)
                .text_color(move || c.get().fg),
        )
}

impl ToolKind for ToolFallbackProps {
    fn call(&self) -> ToolCallProps {
        self.call.clone()
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        // The view is the open details' own: closing them forgets "Show JSON", as a fresh look starts summarized.
        let raw = Signal::new(false);
        let summarized = move || {
            data.with(|p| {
                [Side::Input, Side::Output]
                    .iter()
                    .any(|s| s.value(p).as_ref().and_then(tool_fallback_summary).is_some())
            })
        };
        div()
            .named("tool-fallback")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(section(c, data, raw, Side::Input))
            .child(section(c, data, raw, Side::Output))
            .child(show(summarized, move || {
                div().child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("tool-fallback-json")
                        .on_click(move |_| raw.update(|r| *r = !*r))
                        .child(icon(Icon::Braces).size(14.0))
                        .child(text_bound(move || {
                            if raw.get() { "Hide JSON" } else { "Show JSON" }.to_owned()
                        }))
                        .into_div()
                        .aria_pressed(move || Some(Toggled::from(raw.get())))
                        .text_color(move || c.get().fg_muted),
                )
            }))
            .into_element()
    }
}

tool_builder!(
    ToolFallback,
    ToolFallbackProps,
    tool_fallback,
    tool_fallback_part,
    "call to a tool with no renderer"
);

/// The fallback as a renderer map's fallback: every name no renderer takes draws with it.
#[must_use]
pub fn tool_fallback_renderers() -> ToolRenderers {
    ToolRenderers::new().fallback(|s| tool_fallback_part(move || s.get()))
}
