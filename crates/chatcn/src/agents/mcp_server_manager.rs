//! MCP server manager: the MCP servers an agent is connected to, one row each: name, transport and endpoint, the
//! connection state in words beside its glyph, the tool count and latency, and the one action that state needs. A
//! server that needs signing in offers Sign in; one that failed offers Retry and says, under the row, how to fix
//! it. Turning a server off and removing it live in the row's menu, named for the server ("More for Calendar").
//! A row opens to the server's tools. State changes are heard politely.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, ComponentElement, Computed, Element, Icon, Live, NamedKey, Role, Signal, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, MenuItemVariant, button};

use crate::agents::glyphs;
use crate::agents::parts::{Latest, prune_by_id};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// How the agent reaches a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum McpTransport {
    /// Streamable HTTP.
    #[default]
    Http,
    /// Server-sent events.
    Sse,
    /// A local process.
    Stdio,
}

impl McpTransport {
    /// Its word: `http`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Sse => "sse",
            Self::Stdio => "stdio",
        }
    }
}

/// Where a server's connection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum McpServerStatus {
    /// Connected.
    #[default]
    Connected,
    /// Connecting.
    Connecting,
    /// It needs signing in.
    NeedsAuth,
    /// It failed.
    Error,
    /// Turned off.
    Disabled,
}

impl McpServerStatus {
    /// Its words: "Sign in needed".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::Connecting => "Connecting",
            Self::NeedsAuth => "Sign in needed",
            Self::Error => "Error",
            Self::Disabled => "Off",
        }
    }
}

/// One MCP server.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct McpServer {
    /// Its id, sent back by the actions.
    pub id: String,
    /// Its name: "Calendar".
    pub name: String,
    /// How it is reached.
    pub transport: McpTransport,
    /// Its address or command.
    pub endpoint: String,
    /// Where its connection is.
    pub status: McpServerStatus,
    /// The tools it offers.
    pub tools: Vec<String>,
    /// Its round trip, in milliseconds.
    pub latency_ms: Option<u64>,
    /// What went wrong and how to fix it, on an error.
    pub error: Option<String>,
}

impl McpServer {
    setters!(
        name: String,
        transport: McpTransport,
        endpoint: String,
        status: McpServerStatus,
        tools: Vec<String>,
        latency_ms: Option<u64>,
        error: Option<String>,
    );

    /// A server `id` named `name` at `endpoint`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, endpoint: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            endpoint: endpoint.into(),
            ..Self::default()
        }
    }

    /// "4 tools · 84 ms".
    #[must_use]
    pub fn summary(&self) -> String {
        let tools = match self.tools.len() {
            1 => "1 tool".to_owned(),
            n => format!("{n} tools"),
        };
        match self.latency_ms.filter(|_| self.status == McpServerStatus::Connected) {
            Some(ms) => format!("{tools} · {ms} ms"),
            None => tools,
        }
    }
}

/// What an MCP server manager shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct McpServerManagerProps {
    /// The servers.
    pub servers: Vec<McpServer>,
    /// Adds "Add server".
    pub on_add: Option<Callback<()>>,
    /// Adds Sign in to a server that needs it: its id.
    pub on_authenticate: Option<Callback<String>>,
    /// Adds Retry to a server that failed: its id.
    pub on_reconnect: Option<Callback<String>>,
    /// Adds "Turn off" / "Turn on" to the row menu: its id and the new state.
    pub on_enabled_change: Option<Callback<(String, bool)>>,
    /// Adds "Remove" to the row menu: its id.
    pub on_remove: Option<Callback<String>>,
}

impl McpServerManagerProps {
    setters!(servers: Vec<McpServer>);

    /// A manager of `servers`.
    #[must_use]
    pub fn new(servers: Vec<McpServer>) -> Self {
        Self {
            servers,
            ..Self::default()
        }
    }

    /// Set [`on_add`](Self::on_add).
    #[must_use]
    pub fn on_add(mut self, f: impl Fn() + 'static) -> Self {
        self.on_add = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_authenticate`](Self::on_authenticate): `f(id)`.
    #[must_use]
    pub fn on_authenticate(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_authenticate = Some(Callback::new(f));
        self
    }

    /// Set [`on_reconnect`](Self::on_reconnect): `f(id)`.
    #[must_use]
    pub fn on_reconnect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reconnect = Some(Callback::new(f));
        self
    }

    /// Set [`on_enabled_change`](Self::on_enabled_change): `f(id, enabled)`.
    #[must_use]
    pub fn on_enabled_change(mut self, f: impl Fn(String, bool) + 'static) -> Self {
        self.on_enabled_change = Some(Callback::new(move |(id, on)| f(id, on)));
        self
    }

    /// Set [`on_remove`](Self::on_remove): `f(id)`.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }
}

/// An MCP server manager showing `props` (a value, or a closure).
#[must_use]
pub fn mcp_server_manager<M>(props: impl IntoValue<McpServerManagerProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let open: Signal<Vec<String>> = Signal::new(Vec::new());
        prune_by_id(open, move || {
            data.with(|p| p.servers.iter().map(|s| s.id.clone()).collect())
        });
        let servers = move || data.with(|p| p.servers.clone());
        let any = move || data.with(|p| !p.servers.is_empty());
        let add = move || {
            if let Some(f) = latest.now(|p| p.on_add.clone()) {
                let _ = f.call(());
            }
        };
        div()
            .named("mcp-server-manager")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .text_size(13.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(text("MCP servers").font_weight(600))
                    .child(
                        text_bound(move || data.with(|p| p.servers.len().to_string()))
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(div().flex_grow(1.0))
                    .child(show(
                        move || data.with(|p| p.on_add.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("mcp-server-add")
                                .icon_start(icon(Icon::Plus))
                                .child("Add server")
                                .on_click(move |_| add())
                        },
                    )),
            )
            .child(show(
                move || !any(),
                move || {
                    div()
                        .named("mcp-server-empty")
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .padding(24.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().inset)
                        .text_color(move || c.get().fg_muted)
                        .child(text("No MCP servers yet. Add one to give the agent its tools."))
                },
            ))
            .child(show(any, move || {
                div()
                    .named("mcp-server-list")
                    .role(Role::List)
                    .aria_label("MCP servers".to_owned())
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .overflow(Overflow::Hidden)
                    .child(each(
                        servers,
                        |s| s.id.clone(),
                        move |row| server_row(c, data, latest, open, row),
                    ))
            }))
    })
}

fn status_tint(c: ChatcnHandle, s: McpServerStatus) -> gui::Color {
    let t = c.get();
    match s {
        McpServerStatus::Connected => t.status.green.fg,
        McpServerStatus::Connecting => t.status.blue.fg,
        McpServerStatus::NeedsAuth => t.status.amber.fg,
        McpServerStatus::Error => t.status.red.fg,
        McpServerStatus::Disabled => t.fg_subtle,
    }
}

fn status_glyph(s: McpServerStatus) -> Element {
    match s {
        McpServerStatus::Connected => icon(Icon::Check).into_element(),
        McpServerStatus::Connecting => shadcn::spinner().size(12.0).into_element(),
        McpServerStatus::NeedsAuth => icon(glyphs::key_round()).into_element(),
        McpServerStatus::Error => icon(Icon::CircleX).into_element(),
        McpServerStatus::Disabled => icon(glyphs::power()).into_element(),
    }
}

/// One server.
fn server_row(
    c: ChatcnHandle,
    data: Computed<McpServerManagerProps>,
    latest: Latest<McpServerManagerProps>,
    open: Signal<Vec<String>>,
    row: gui::component::Row<McpServer, String>,
) -> gui::Div {
    let status = move || row.with_item(|s| s.status);
    let name = move || row.with_item(|s| s.name.clone());
    let is_open = move || open.with(|o| o.contains(&row.key()));
    let toggle = move || {
        let key = row.key();
        open.update(|o| match o.iter().position(|k| *k == key) {
            Some(i) => {
                o.remove(i);
            }
            None => o.push(key),
        });
    };
    let call_id = move |pick: fn(&McpServerManagerProps) -> Option<Callback<String>>| {
        if let Some(f) = latest.now(pick) {
            let _ = f.call(row.key());
        }
    };
    let i = Interaction::new();
    div()
        .named("mcp-server-row")
        .role(Role::ListItem)
        .aria_label(move || Some(name()))
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .padding_x(12.0)
                .padding_y(10.0)
                .child(
                    div()
                        .named("mcp-server-disclosure")
                        .role(Role::Button)
                        .focusable()
                        .interaction(i)
                        .aria_label(move || Some(format!("Tools of {}", name())))
                        .aria_expanded(move || Some(is_open()))
                        .size(20.0)
                        .flex_shrink(0.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_subtle)
                        .cursor(Cursor::Pointer)
                        .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
                        .rotate(move || if is_open() { 90.0 } else { 0.0 })
                        .on_click(move |_| toggle())
                        .on_key_down(move |ev| {
                            let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                            if hit {
                                toggle();
                            }
                            hit
                        })
                        .child(icon(Icon::ChevronRight)),
                )
                .child(
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .opacity(move || {
                            if status() == McpServerStatus::Disabled {
                                0.6
                            } else {
                                1.0
                            }
                        })
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(text_bound(name).named("mcp-server-name").font_weight(500))
                                .child(
                                    text_bound(move || row.with_item(|s| s.transport.label().to_owned()))
                                        .padding_x(5.0)
                                        .radius(move || c.get().radius.xs)
                                        .background(move || c.get().fill)
                                        .font_family(move || c.mono())
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(
                            text_bound(move || row.with_item(|s| s.endpoint.clone()))
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .truncate(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::End)
                        .gap(2.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .child(
                                    div()
                                        .aria_hidden(true)
                                        .icon_size(13.0)
                                        .text_color(move || status_tint(c, status()))
                                        .child(dynamic_view(status, |s: &McpServerStatus| status_glyph(*s))),
                                )
                                .child(
                                    text_bound(move || status().label().to_owned())
                                        .named("mcp-server-status")
                                        .role(Role::Status)
                                        .aria_live(Live::Polite)
                                        .font_weight(500)
                                        .text_size(12.0)
                                        .text_color(move || {
                                            if status() == McpServerStatus::Error {
                                                c.get().status.red.fg
                                            } else {
                                                c.get().fg
                                            }
                                        }),
                                ),
                        )
                        .child(
                            text_bound(move || row.with_item(McpServer::summary))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(show(
                    move || status() == McpServerStatus::NeedsAuth && data.with(|p| p.on_authenticate.is_some()),
                    move || {
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("mcp-server-sign-in")
                            .child("Sign in")
                            .on_click(move |_| call_id(|p| p.on_authenticate.clone()))
                    },
                ))
                .child(show(
                    move || status() == McpServerStatus::Error && data.with(|p| p.on_reconnect.is_some()),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("mcp-server-retry")
                            .icon_start(icon(Icon::RefreshCw))
                            .child("Retry")
                            .on_click(move |_| call_id(|p| p.on_reconnect.clone()))
                    },
                ))
                // The menu's entries are structure: keyed on which handlers there are.
                .child(dynamic_view(
                    move || data.with(|p| (p.on_enabled_change.is_some(), p.on_remove.is_some())),
                    move |(toggle, remove): &(bool, bool)| row_menu(c, latest, row, *toggle, *remove),
                )),
        )
        .child(show(
            move || status() == McpServerStatus::Error && row.with_item(|s| s.error.is_some()),
            move || {
                text_bound(move || row.with_item(|s| s.error.clone().unwrap_or_default()))
                    .named("mcp-server-error")
                    .padding_left(44.0)
                    .padding_right(12.0)
                    .padding_bottom(12.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(is_open, move || {
            div()
                .named("mcp-server-tools")
                .role(Role::List)
                .aria_label(move || Some(format!("Tools of {}", name())))
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(6.0)
                .padding_left(44.0)
                .padding_right(12.0)
                .padding_bottom(12.0)
                .child(show(
                    move || row.with_item(|s| s.tools.is_empty()),
                    move || {
                        text("No tools yet.")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(each(
                    move || row.with_item(|s| s.tools.clone()),
                    String::clone,
                    move |t| {
                        text_bound(move || t.item())
                            .role(Role::ListItem)
                            .padding_x(6.0)
                            .padding_y(2.0)
                            .radius(move || c.get().radius.xs)
                            .background(move || c.get().fill)
                            .font_family(move || c.mono())
                            .text_size(11.0)
                    },
                ))
        }))
}

/// The row menu: turn off or on, and remove, as the handlers given allow.
fn row_menu(
    c: ChatcnHandle,
    latest: Latest<McpServerManagerProps>,
    row: gui::component::Row<McpServer, String>,
    toggle: bool,
    remove: bool,
) -> Element {
    if !toggle && !remove {
        return div().into_element();
    }
    let off = move || row.with_item(|s| s.status == McpServerStatus::Disabled);
    let mut content = menu_content();
    if toggle {
        content = content.child(
            menu_item("toggle", MenuItem::default())
                .on_select(move |_| {
                    if let Some(f) = latest.now(|p| p.on_enabled_change.clone()) {
                        let _ = f.call((row.key(), gui::untrack(off)));
                    }
                })
                .child(text_bound(move || {
                    if off() { "Turn on" } else { "Turn off" }.to_owned()
                })),
        );
    }
    if remove {
        content = content.child(
            menu_item("remove", MenuItem::default().variant(MenuItemVariant::Destructive))
                .on_select(move |_| {
                    if let Some(f) = latest.now(|p| p.on_remove.clone()) {
                        let _ = f.call(row.key());
                    }
                })
                .child("Remove"),
        );
    }
    menu()
        .child(menu_trigger(
            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                .named("mcp-server-more")
                .into_div()
                .aria_label(move || Some(format!("More for {}", row.with_item(|s| s.name.clone()))))
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::Ellipsis)),
        ))
        .child(content)
        .into_element()
}
