//! Tool registry: every tool an agent can call, as a table with column headers: its name and description, calls in
//! the last day, error rate, median latency and a switch each. Error rates at 1% turn amber beside a warning glyph
//! and at 5% red beside a cross (`thresholds` moves the steps); tools that write or destroy carry the word. A row
//! opens to the tool's input schema in the JSON viewer.
//!
//! The switches are named "Enable search_docs"; without `on_enabled_change` they are read only. Search has a name
//! for readers and, when nothing matches, a way to clear it.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, ComponentElement, Computed, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, input, switch};

use crate::Json;
use crate::agents::parts::{Latest, format_count, prune_by_id};
use crate::content::{JsonViewerProps, json_viewer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What calling a tool can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolRisk {
    /// Reads only.
    #[default]
    Read,
    /// Writes: carries "Writes".
    Writes,
    /// Destroys or spends: carries "Destructive" in red.
    Destructive,
}

/// One tool in the registry.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RegistryTool {
    /// Its name: `search_docs`.
    pub name: String,
    /// What it does.
    pub description: String,
    /// Its input schema, shown when the row opens.
    pub schema: Option<Json>,
    /// Calls in the last day.
    pub calls: u64,
    /// The share of calls that failed, 0 to 1.
    pub error_rate: f64,
    /// Median latency in milliseconds.
    pub p50_ms: Option<u64>,
    /// Whether the agent may call it.
    pub enabled: bool,
    /// What a call can do.
    pub risk: ToolRisk,
}

impl RegistryTool {
    setters!(
        name: String,
        description: String,
        schema: Option<Json>,
        calls: u64,
        error_rate: f64,
        p50_ms: Option<u64>,
        enabled: bool,
        risk: ToolRisk,
    );

    /// A tool `name` that does `description`.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            ..Self::default()
        }
    }
}

// Rates are finite shares, so equality is total.
impl Eq for RegistryTool {}

/// How an error rate reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Health {
    Fine,
    Warn,
    Bad,
}

/// What a tool registry shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolRegistryProps {
    /// The tools.
    pub tools: Vec<RegistryTool>,
    /// A switch flipped: the tool's name and its new state. Without it the switches are read only.
    pub on_enabled_change: Option<Callback<(String, bool)>>,
    /// Amber and red error rates. 1% and 5% by default.
    pub thresholds: (f64, f64),
}

impl Default for ToolRegistryProps {
    fn default() -> Self {
        Self {
            tools: Vec::new(),
            on_enabled_change: None,
            thresholds: (0.01, 0.05),
        }
    }
}

impl ToolRegistryProps {
    setters!(tools: Vec<RegistryTool>, thresholds: (f64, f64));

    /// A registry of `tools`.
    #[must_use]
    pub fn new(tools: Vec<RegistryTool>) -> Self {
        Self {
            tools,
            ..Self::default()
        }
    }

    /// Set [`on_enabled_change`](Self::on_enabled_change): `f(name, enabled)`.
    #[must_use]
    pub fn on_enabled_change(mut self, f: impl Fn(String, bool) + 'static) -> Self {
        self.on_enabled_change = Some(Callback::new(move |(n, on)| f(n, on)));
        self
    }

    fn health(&self, t: &RegistryTool) -> Health {
        if t.calls == 0 || t.error_rate < self.thresholds.0 {
            Health::Fine
        } else if t.error_rate < self.thresholds.1 {
            Health::Warn
        } else {
            Health::Bad
        }
    }
}

/// An error rate as the registry writes it: `0.2%`, `3.1%`, `0%`; "None" without calls.
#[must_use]
pub fn format_error_rate(calls: u64, rate: f64) -> String {
    if calls == 0 {
        return "None".to_owned();
    }
    let tenths = (rate.clamp(0.0, 1.0) * 1_000.0).round();
    if tenths == 0.0 {
        "0%".to_owned()
    } else {
        format!("{:.1}%", tenths / 10.0)
    }
}

/// A latency as the registry writes it: `140 ms`, `1.2 s`; "None" without one.
#[must_use]
pub fn format_latency(ms: Option<u64>) -> String {
    match ms {
        None => "None".to_owned(),
        Some(ms) if ms < 1_000 => format!("{ms} ms"),
        Some(ms) => {
            let tenths = ms.saturating_add(50) / 100;
            format!("{}.{} s", tenths / 10, tenths % 10)
        }
    }
}

/// The column widths, right of the name.
const CALLS_W: f32 = 96.0;
const ERRORS_W: f32 = 96.0;
const P50_W: f32 = 80.0;
const ON_W: f32 = 64.0;

/// A tool registry showing `props` (a value, or a closure).
#[must_use]
pub fn tool_registry<M>(props: impl IntoValue<ToolRegistryProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let query = Signal::new(String::new());
        let open: Signal<Vec<String>> = Signal::new(Vec::new());
        prune_by_id(open, move || {
            data.with(|p| p.tools.iter().map(|t| t.name.clone()).collect())
        });
        let shown = move || {
            let q = query.get().trim().to_lowercase();
            data.with(|p| {
                p.tools
                    .iter()
                    .filter(|t| {
                        q.is_empty() || t.name.to_lowercase().contains(&q) || t.description.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        };
        let any = move || data.with(|p| !p.tools.is_empty());
        let matches = move || !shown().is_empty();
        div()
            .named("tool-registry")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .text_size(13.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(text("Tools").font_weight(600))
                    .child(
                        text_bound(move || data.with(|p| p.tools.len().to_string()))
                            .named("tool-registry-count")
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(div().flex_grow(1.0))
                    .child(
                        div().width(224.0).child(
                            input()
                                .named("tool-registry-search")
                                .model(query)
                                .placeholder("Search tools…".to_owned())
                                .map(|t| t.aria_label("Search tools".to_owned())),
                        ),
                    ),
            )
            .child(show(
                move || !any(),
                move || {
                    empty_note(
                        c,
                        "tool-registry-empty",
                        "No tools yet. Connect an MCP server or register a function to see it here.",
                    )
                },
            ))
            .child(show(
                move || any() && !matches(),
                move || {
                    div()
                        .named("tool-registry-no-match")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .padding(24.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().inset)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || format!("No tools match “{}”.", query.get().trim())))
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("tool-registry-clear")
                                .child("Clear search")
                                .on_click(move |_| query.set(String::new())),
                        )
                },
            ))
            .child(show(matches, move || {
                div()
                    .named("tool-registry-table")
                    .role(Role::Table)
                    .aria_label("Tools".to_owned())
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .overflow(Overflow::Hidden)
                    .child(header_row(c))
                    .child(each(
                        shown,
                        |t| t.name.clone(),
                        move |row| tool_row(c, data, latest, open, row),
                    ))
            }))
    })
}

/// A dashed-free inset note: empty states.
fn empty_note(c: ChatcnHandle, name: &'static str, words: &'static str) -> gui::Div {
    div()
        .named(name)
        .role(Role::Status)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .padding(24.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().inset)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(text(words))
}

fn header_row(c: ChatcnHandle) -> gui::Div {
    let head = |label: &'static str, width: Option<f32>| {
        let d = div()
            .role(Role::ColumnHeader)
            .aria_label(label.to_owned())
            .display(Display::Flex)
            .child(text(label));
        match width {
            Some(w) => d.width(w).flex_shrink(0.0).justify_content(Justify::End),
            None => d.flex_grow(1.0),
        }
    };
    div()
        .role(Role::Row)
        .display(Display::Flex)
        .align_items(Align::Center)
        .padding_x(12.0)
        .height(36.0)
        .background(move || c.get().bg_subtle)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
        .child(head("Tools", None))
        .child(head("Calls, 24 h", Some(CALLS_W)))
        .child(head("Errors", Some(ERRORS_W)))
        .child(head("p50", Some(P50_W)))
        .child(head("On", Some(ON_W)))
}

/// One tool: the disclosure and the name, the numbers, the switch; the schema below when open.
fn tool_row(
    c: ChatcnHandle,
    data: Computed<ToolRegistryProps>,
    latest: Latest<ToolRegistryProps>,
    open: Signal<Vec<String>>,
    row: gui::component::Row<RegistryTool, String>,
) -> gui::Div {
    let name = move || row.with_item(|t| t.name.clone());
    let is_open = move || open.with(|o| o.contains(&row.key()));
    let toggle = move || {
        let key = row.key();
        open.update(|o| {
            if let Some(i) = o.iter().position(|k| *k == key) {
                o.remove(i);
            } else {
                o.push(key);
            }
        });
    };
    let health = move || row.with_item(|t| data.with(|p| p.health(t)));
    let read_only = move || data.with(|p| p.on_enabled_change.is_none());
    let i = Interaction::new();
    let tint = move || match health() {
        Health::Fine => c.get().fg_muted,
        Health::Warn => c.get().status.amber.fg,
        Health::Bad => c.get().status.red.fg,
    };
    let cell = |w: f32| {
        div()
            .role(Role::Cell)
            .width(w)
            .flex_shrink(0.0)
            .display(Display::Flex)
            .justify_content(Justify::End)
    };
    div()
        .named("tool-registry-row")
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .opacity(move || if row.with_item(|t| t.enabled) { 1.0 } else { 0.75 })
        .child(
            div()
                .role(Role::Row)
                .display(Display::Flex)
                .align_items(Align::Center)
                .padding_x(12.0)
                .padding_y(10.0)
                .child(
                    div()
                        .role(Role::Cell)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .display(Display::Flex)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .child(
                            div()
                                .named("tool-registry-disclosure")
                                .role(Role::Button)
                                .focusable()
                                .interaction(i)
                                .aria_label(move || Some(format!("Schema of {}", name())))
                                .aria_expanded(move || Some(is_open()))
                                .size(20.0)
                                .flex_shrink(0.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .radius(move || c.get().radius.sm)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_subtle)
                                .cursor(Cursor::Pointer)
                                .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
                                .rotate(move || if is_open() { 90.0 } else { 0.0 })
                                .on_click(move |_| toggle())
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                        toggle();
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(icon(Icon::ChevronRight)),
                        )
                        .child(
                            div()
                                .min_width(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(8.0)
                                        .child(
                                            text_bound(name)
                                                .named("tool-registry-name")
                                                .font_family(move || c.mono())
                                                .text_color(move || c.get().fg),
                                        )
                                        .child(show(
                                            move || row.with_item(|t| t.risk != ToolRisk::Read),
                                            move || risk_badge(c, move || row.with_item(|t| t.risk)),
                                        )),
                                )
                                .child(
                                    text_bound(move || row.with_item(|t| t.description.clone()))
                                        .text_size(12.0)
                                        .truncate(true)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                        ),
                )
                .child(
                    cell(CALLS_W).child(
                        text_bound(move || row.with_item(|t| format_count(t.calls)))
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    ),
                )
                .child(
                    cell(ERRORS_W)
                        .named("tool-registry-errors")
                        .align_items(Align::Center)
                        .gap(4.0)
                        .icon_size(13.0)
                        .text_color(tint)
                        .child(show(
                            move || health() != Health::Fine,
                            move || {
                                gui::component::dynamic_view(
                                    move || health() == Health::Bad,
                                    |bad: &bool| {
                                        icon(if *bad { Icon::CircleX } else { Icon::TriangleAlert }).aria_hidden(true)
                                    },
                                )
                            },
                        ))
                        .child(
                            text_bound(move || row.with_item(|t| format_error_rate(t.calls, t.error_rate)))
                                .named("tool-registry-rate")
                                .tabular_nums(true),
                        ),
                )
                .child(
                    cell(P50_W).child(
                        text_bound(move || row.with_item(|t| format_latency(t.p50_ms)))
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                    ),
                )
                .child(
                    cell(ON_W).child(
                        switch()
                            .checked(move || row.with_item(|t| t.enabled))
                            .disabled(read_only)
                            .on_change(move |on: bool| {
                                if let Some(f) = latest.now(|p| p.on_enabled_change.clone()) {
                                    let _ = f.call((row.key(), on));
                                }
                            })
                            .class(move |d| {
                                d.named("tool-registry-switch")
                                    .aria_label(move || Some(format!("Enable {}", name())))
                            }),
                    ),
                ),
        )
        .child(show(is_open, move || {
            div()
                .named("tool-registry-schema")
                .padding_x(40.0)
                .padding_bottom(12.0)
                .child(show(
                    move || row.with_item(|t| t.schema.is_none()),
                    move || {
                        text("No input schema.")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(show(
                    move || row.with_item(|t| t.schema.is_some()),
                    move || {
                        json_viewer(
                            JsonViewerProps::default()
                                .data(move || row.with_item(|t| t.schema.clone().unwrap_or(Json::Null)))
                                .toolbar(false)
                                .label(move || format!("Input schema of {}", name())),
                        )
                    },
                ))
        }))
}

/// "Writes" or a red "Destructive".
fn risk_badge(c: ChatcnHandle, risk: impl Fn() -> ToolRisk + Copy + 'static) -> gui::Div {
    let bad = move || risk() == ToolRisk::Destructive;
    div()
        .named("tool-registry-risk")
        .padding_x(6.0)
        .height(18.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .radius(move || c.get().radius.xs)
        .background(move || if bad() { c.get().status.red.bg } else { c.get().fill })
        .text_size(11.0)
        .font_weight(500)
        .text_color(move || if bad() { c.get().status.red.fg } else { c.get().fg_muted })
        .child(text_bound(move || {
            if bad() { "Destructive" } else { "Writes" }.to_owned()
        }))
}
