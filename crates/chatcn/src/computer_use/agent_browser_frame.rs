//! A small browser the agent drives while you watch: tabs, an address bar that types each new address, a page
//! that holds off your pointer while the agent drives, and take over and hand back.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{each, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Role, Scope, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::Screen;
use super::glyphs;
use super::parts::{announcer, col, glyph, row, site_letter, split_url};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Who has the browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowserMode {
    /// The session is starting.
    Connecting,
    /// The agent drives; you watch.
    #[default]
    Agent,
    /// The agent waits for you.
    Paused,
    /// You drive.
    User,
    /// Nobody drives; the page is yours to use.
    Idle,
    /// The session is over.
    Ended,
    /// The connection broke.
    Error,
}

impl BrowserMode {
    /// What the reader hears when the mode starts.
    #[must_use]
    pub const fn status(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Agent => "Watching",
            Self::Paused => "Waiting for you",
            Self::User => "You are driving",
            Self::Idle => "Idle",
            Self::Ended => "Session ended",
            Self::Error => "Disconnected",
        }
    }

    const fn agent_drives(self) -> bool {
        matches!(self, Self::Agent | Self::Connecting)
    }

    const fn yours(self) -> bool {
        matches!(self, Self::User | Self::Idle)
    }
}

/// One tab of the browser.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserTab {
    /// Stable id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its address.
    pub url: Option<String>,
    /// Whether it is loading.
    pub loading: bool,
}

impl BrowserTab {
    /// A tab `id` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            url: None,
            loading: false,
        }
    }
}

/// How far the page has loaded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PageLoad {
    /// Loaded.
    #[default]
    Done,
    /// Loading, no figure.
    Indeterminate,
    /// Loading, 0 to 1.
    Progress(f32),
}

/// A toolbar button the agent used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavButton {
    /// Back.
    Back,
    /// Forward.
    Forward,
    /// Reload.
    Reload,
}

/// The frame's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentBrowserFrameProps {
    /// Who has the browser.
    pub mode: BrowserMode,
    /// The address; typed out on change while the agent drives.
    pub url: String,
    /// The tabs.
    pub tabs: Vec<BrowserTab>,
    /// The agent's tab, which carries its pointer.
    pub active_tab: Option<String>,
    /// How far the page has loaded.
    pub loading: PageLoad,
    /// Type each new address out.
    pub type_url: bool,
    /// Milliseconds per character, at most 28 and finishing within a second.
    pub type_ms: u32,
    /// The button the agent just used.
    pub pressed: Option<NavButton>,
    /// Why the agent waits.
    pub paused_reason: Option<String>,
    /// What broke.
    pub error_text: Option<String>,
    /// The page: a screenshot, a live view, a cursor or marks over it.
    pub screen: Option<Screen>,
    /// Take the browser.
    pub on_take_over: Option<Callback<()>>,
    /// Give it back.
    pub on_hand_back: Option<Callback<()>>,
    /// Reconnect after an error.
    pub on_reconnect: Option<Callback<()>>,
    /// Back, yours while you drive or idle.
    pub on_back: Option<Callback<()>>,
    /// Forward, yours while you drive or idle.
    pub on_forward: Option<Callback<()>>,
    /// Reload, yours while you drive or idle.
    pub on_reload: Option<Callback<()>>,
}

impl Default for AgentBrowserFrameProps {
    fn default() -> Self {
        Self {
            mode: BrowserMode::Agent,
            url: String::new(),
            tabs: Vec::new(),
            active_tab: None,
            loading: PageLoad::Done,
            type_url: true,
            type_ms: TYPE_MS,
            pressed: None,
            paused_reason: None,
            error_text: None,
            screen: None,
            on_take_over: None,
            on_hand_back: None,
            on_reconnect: None,
            on_back: None,
            on_forward: None,
            on_reload: None,
        }
    }
}

macro_rules! unit_handlers {
    ($($name:ident),+) => {
        $(
            #[doc = concat!("Set [`", stringify!($name), "`](Self::", stringify!($name), ").")]
            #[must_use]
            pub fn $name(mut self, f: impl Fn() + 'static) -> Self {
                self.$name = Some(Callback::new(move |()| f()));
                self
            }
        )+
    };
}

impl AgentBrowserFrameProps {
    setters!(
        mode: BrowserMode,
        url: String,
        tabs: Vec<BrowserTab>,
        active_tab: Option<String>,
        loading: PageLoad,
        type_url: bool,
        type_ms: u32,
        pressed: Option<NavButton>,
        paused_reason: Option<String>,
        error_text: Option<String>,
        screen: Option<Screen>
    );

    unit_handlers!(on_take_over, on_hand_back, on_reconnect, on_back, on_forward, on_reload);
}

/// The fastest typing, milliseconds per character.
pub const TYPE_MS: u32 = 28;
/// The longest an address takes to type, milliseconds.
pub const TYPE_WITHIN_MS: u32 = 1000;

/// Milliseconds per character for an address of `chars` characters at `type_ms`: at most 28 and at most what
/// finishes within a second (at least one).
#[must_use]
pub fn type_step_ms(chars: usize, type_ms: u32) -> u32 {
    let n = u32::try_from(chars.max(1)).unwrap_or(u32::MAX);
    type_ms
        .min(TYPE_MS)
        .min(TYPE_WITHIN_MS.checked_div(n).unwrap_or(TYPE_WITHIN_MS))
        .max(1)
}

/// A builder for the frame.
#[must_use]
pub struct AgentBrowserFrame {
    props: Value<AgentBrowserFrameProps>,
}

/// The browser the agent drives.
pub fn agent_browser_frame<M>(props: impl IntoValue<AgentBrowserFrameProps, M>) -> AgentBrowserFrame {
    AgentBrowserFrame {
        props: props.into_value(),
    }
}

/// The typing state: how many characters of the address show, and the one timer that adds the next.
#[derive(Clone, Copy)]
struct Typing {
    scope: Scope,
    typed: Signal<Option<usize>>,
    timer: Signal<Option<TimerId>>,
}

impl Typing {
    fn stop(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
        self.typed.set(None);
    }

    fn start(self, chars: usize, step_ms: u32) {
        self.stop();
        self.typed.set(Some(0));
        self.next(chars, step_ms);
    }

    fn next(self, chars: usize, step_ms: u32) {
        if !self.scope.is_alive() {
            return;
        }
        let t = self.scope.run(|| {
            clock::after(Duration::from_millis(u64::from(step_ms)), move || {
                let n = self.typed.get_untracked().unwrap_or(chars).saturating_add(1);
                if n >= chars {
                    self.timer.set(None);
                    self.typed.set(None);
                } else {
                    self.typed.set(Some(n));
                    self.next(chars, step_ms);
                }
            })
        });
        self.timer.set(Some(t));
    }
}

fn call(live: &Value<AgentBrowserFrameProps>, pick: impl Fn(&AgentBrowserFrameProps) -> Option<Callback<()>>) {
    let f = gui::untrack(|| pick(&read(live)));
    if let Some(f) = f {
        f.call(());
    }
}

/// A request that changes who drives (take over, hand back, reconnect): reported once, until the mode changes.
fn ask(
    live: &Value<AgentBrowserFrameProps>,
    asked: Signal<bool>,
    pick: impl Fn(&AgentBrowserFrameProps) -> Option<Callback<()>>,
) {
    if asked.get_untracked() {
        return;
    }
    asked.set(true);
    call(live, pick);
}

impl IntoElement for AgentBrowserFrame {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let mode = Computed::new(move || data.with(|p| p.mode));
            let url = Computed::new(move || data.with(|p| p.url.clone()));
            let typing = Typing {
                scope: Scope::new(),
                typed: Signal::new(None),
                timer: Signal::new(None),
            };
            let _type = gui::watch(
                move || url.get(),
                move |to, _| {
                    let types = data.with_untracked(|p| p.type_url && p.mode == BrowserMode::Agent)
                        && !gui::environment::reduced_motion();
                    let chars = to.chars().count();
                    if types && chars > 0 {
                        typing.start(chars, type_step_ms(chars, data.with_untracked(|p| p.type_ms)));
                    } else {
                        typing.stop();
                    }
                },
            );
            // Taking over ends the typing at once: the address you drive from is the whole one. A mode change also
            // lifts the one-request guard.
            let asked = Signal::new(false);
            let _mode = gui::watch(
                move || mode.get(),
                move |m, _| {
                    asked.set(false);
                    if *m != BrowserMode::Agent {
                        typing.stop();
                    }
                },
            );
            // While typing, the address shows as typed; once whole, as host and muted rest.
            let shown_host = move || match typing.typed.get() {
                Some(n) => url.with(|u| u.chars().take(n).collect::<String>()),
                None => split_url(&url.get()).0,
            };
            let shown_rest = move || match typing.typed.get() {
                Some(_) => String::new(),
                None => split_url(&url.get()).1,
            };

            let live_take = live.clone();
            let live_back = live.clone();
            let live_reconnect = live.clone();
            let live_nav = live.clone();
            col(0.0)
                .named("agent-browser-frame")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || Some(c.get().border))
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(announcer("agent-browser-frame-status", move || {
                    mode.get().status().to_owned()
                }))
                .child(show(move || data.with(|p| !p.tabs.is_empty()), move || tabs(c, data)))
                .child(
                    row(8.0)
                        .named("agent-browser-frame-toolbar")
                        .padding_x(10.0)
                        .height(44.0)
                        .child(nav_button(c, data, NavButton::Back, live_nav.clone()))
                        .child(nav_button(c, data, NavButton::Forward, live_nav.clone()))
                        .child(nav_button(c, data, NavButton::Reload, live_nav))
                        .child(
                            row(8.0)
                                .named("agent-browser-frame-address")
                                .role(Role::Group)
                                .aria_label(move || format!("Address: {}", url.get()))
                                .flex_grow(1.0)
                                .height(30.0)
                                .padding_x(10.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || Some(c.get().inset))
                                .text_color(move || c.get().fg_muted)
                                .child(glyph(crate::composer::glyphs::lock(), 13.0))
                                .child(
                                    row(0.0)
                                        .min_width(0.0)
                                        .overflow(Overflow::Hidden)
                                        .child(text_bound(shown_host).nowrap(true).text_color(move || c.get().fg))
                                        .child(text_bound(shown_rest).nowrap(true).truncate(true)),
                                )
                                .child(show(
                                    move || typing.typed.get().is_some(),
                                    move || {
                                        div()
                                            .named("agent-browser-frame-caret")
                                            .width(1.0)
                                            .height(14.0)
                                            .background(move || Some(c.get().fg))
                                    },
                                )),
                        )
                        .child(show(
                            move || mode.get().agent_drives(),
                            move || {
                                row(4.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(glyph(Icon::Eye, 13.0))
                                    .child(text("Watching").text_size(12.0))
                            },
                        ))
                        .child(show(
                            move || matches!(mode.get(), BrowserMode::Agent | BrowserMode::Paused),
                            move || {
                                let live = live_take.clone();
                                button(
                                    move || {
                                        if mode.get() == BrowserMode::Paused {
                                            ButtonVariant::Default
                                        } else {
                                            ButtonVariant::Outline
                                        }
                                    },
                                    ButtonSize::Sm,
                                )
                                .child(glyph(crate::icons::hand(), 14.0))
                                .child(text("Take over"))
                                .into_div()
                                .named("agent-browser-frame-take-over")
                                .on_click(move |_| ask(&live, asked, |p| p.on_take_over.clone()))
                            },
                        ))
                        .child(show(
                            move || mode.get() == BrowserMode::User,
                            move || {
                                let live = live_back.clone();
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .child(glyph(glyphs::monitor_play(), 14.0))
                                    .child(text("Hand back"))
                                    .into_div()
                                    .named("agent-browser-frame-hand-back")
                                    .on_click(move |_| ask(&live, asked, |p| p.on_hand_back.clone()))
                            },
                        )),
                )
                .child(load_bar(c, data))
                .child(
                    div()
                        .named("agent-browser-frame-page")
                        .position(Position::Relative)
                        .aspect_ratio(1.6)
                        .overflow(Overflow::Hidden)
                        .child(gui::component::dynamic_view(
                            move || data.with(|p| p.screen.clone()),
                            |screen| match screen {
                                Some(s) => div().size(pct(100.0)).child(s.render()),
                                None => div().size(pct(100.0)),
                            },
                        ))
                        // The inner edge: the accent while the agent drives, ink while you do.
                        .child(
                            div()
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .inset(Edges::all(Length::Px(0.0)))
                                .pass_through_all(true)
                                .border(2.0)
                                .radius(Corners::all(0.0))
                                .border_color(move || match mode.get() {
                                    BrowserMode::Agent | BrowserMode::Paused => Some(c.get().primary),
                                    BrowserMode::User => Some(c.get().fg),
                                    _ => None,
                                })
                                .transition(Properties::BORDER_COLOR)
                                .duration_ms(motion::DISCLOSE * 1000.0),
                        )
                        // The shield holds off your pointer while the agent drives.
                        .child(show(move || mode.get().agent_drives(), move || shield(c)))
                        .child(show(
                            move || !mode.get().yours() && mode.get() != BrowserMode::Agent,
                            move || overlay(c, data, live_reconnect.clone(), live.clone(), asked),
                        )),
                )
        })
        .into_element()
    }
}

fn tabs(c: ChatcnHandle, data: Computed<AgentBrowserFrameProps>) -> gui::Div {
    row(6.0)
        .named("agent-browser-frame-tabs")
        .role(Role::TabList)
        .padding_x(8.0)
        .padding_top(8.0)
        .child(each(
            move || data.with(|p| p.tabs.clone()),
            |t: &BrowserTab| t.id.clone(),
            move |item| {
                let id = item.key();
                let active = Computed::new(move || data.with(|p| p.active_tab.as_deref() == Some(id.as_str())));
                let title = move || item.with_item(|t| t.title.clone());
                row(8.0)
                    .named("agent-browser-frame-tab")
                    .role(Role::Tab)
                    .aria_selected(move || Some(active.get()))
                    .aria_label(title)
                    .height(32.0)
                    .padding_x(8.0)
                    .max_width(Length::Px(220.0))
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || active.get().then(|| c.get().border))
                    .background(move || active.get().then(|| c.get().surface))
                    .text_color(move || if active.get() { c.get().fg } else { c.get().fg_muted })
                    .child(site_letter(c, title))
                    .child(text_bound(title).truncate(true).nowrap(true).text_size(12.0))
                    .child(show(
                        move || item.with_item(|t| t.loading),
                        || glyph(Icon::LoaderCircle, 12.0),
                    ))
                    .child(show(
                        move || active.get() && data.with(|p| p.mode == BrowserMode::Agent),
                        || glyph(glyphs::mouse_pointer(), 12.0).named("agent-browser-frame-tab-pointer"),
                    ))
            },
        ))
}

fn nav_button(
    c: ChatcnHandle,
    data: Computed<AgentBrowserFrameProps>,
    which: NavButton,
    live: Value<AgentBrowserFrameProps>,
) -> gui::Div {
    let (glyph_of, name, label) = match which {
        NavButton::Back => (Icon::ArrowLeft, "agent-browser-frame-back", "Back"),
        NavButton::Forward => (Icon::ArrowRight, "agent-browser-frame-forward", "Forward"),
        NavButton::Reload => (Icon::RotateCw, "agent-browser-frame-reload", "Reload"),
    };
    let yours = move || data.with(|p| p.mode.yours());
    let pressed = move || data.with(|p| p.pressed == Some(which) && p.mode == BrowserMode::Agent);
    div()
        .named(name)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .disabled(move || !yours())
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(26.0)
        .radius(move || c.get().radius.md)
        .icon_size(14.0)
        .text_color(move || {
            if yours() || pressed() {
                c.get().fg
            } else {
                c.get().fg_faint
            }
        })
        .ring(move || pressed().then(|| gui::style::Ring::new(1.5, c.get().primary)))
        .transition(Properties::SHADOW)
        .duration_ms(motion::DISCLOSE * 1000.0)
        .on_click(move |_| match which {
            NavButton::Back => call(&live, |p| p.on_back.clone()),
            NavButton::Forward => call(&live, |p| p.on_forward.clone()),
            NavButton::Reload => call(&live, |p| p.on_reload.clone()),
        })
        .child(icon(glyph_of))
}

fn load_bar(c: ChatcnHandle, data: Computed<AgentBrowserFrameProps>) -> gui::Div {
    let load = Computed::new(move || data.with(|p| p.loading));
    div()
        .named("agent-browser-frame-loading")
        .role(Role::ProgressIndicator)
        .aria_hidden(move || load.get() == PageLoad::Done)
        .aria_label("Page loading")
        .height(2.0)
        .width(pct(100.0))
        .child(
            div()
                .height(pct(100.0))
                .width(move || match load.get() {
                    PageLoad::Done => pct(0.0),
                    PageLoad::Indeterminate => pct(35.0),
                    PageLoad::Progress(v) => pct(if v.is_finite() { v.clamp(0.0, 1.0) * 100.0 } else { 0.0 }),
                })
                .transition(Properties::WIDTH)
                .duration_ms(300.0)
                .background(move || Some(c.get().primary)),
        )
}

fn shield(c: ChatcnHandle) -> gui::Div {
    let hint = Signal::new(false);
    div()
        .named("agent-browser-frame-shield")
        .aria_hidden(true)
        .position(Position::Absolute)
        .inset(Edges::all(Length::Px(0.0)))
        .display(Display::Flex)
        .align_items(Align::End)
        .justify_content(Justify::Center)
        .padding_bottom(14.0)
        .cursor(Some(Cursor::NotAllowed))
        .on_hover(move |on| hint.set(on))
        .on_click(move |_| hint.set(true))
        .child(show(
            move || hint.get(),
            move || {
                text("The agent is driving. Take over to use the page.")
                    .named("agent-browser-frame-hint")
                    .padding_x(12.0)
                    .padding_y(6.0)
                    .radius(999.0)
                    .text_size(12.0)
                    .background(move || Some(c.get().fg))
                    .text_color(move || c.get().bg)
                    .animation(motion::fade_in(motion::DISCLOSE))
            },
        ))
}

fn overlay(
    c: ChatcnHandle,
    data: Computed<AgentBrowserFrameProps>,
    live_reconnect: Value<AgentBrowserFrameProps>,
    live_take: Value<AgentBrowserFrameProps>,
    asked: Signal<bool>,
) -> gui::Div {
    let mode = move || data.with(|p| p.mode);
    col(10.0)
        .named("agent-browser-frame-overlay")
        .position(Position::Absolute)
        .inset(Edges::all(Length::Px(0.0)))
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .padding(24.0)
        .background(move || Some(c.get().scrim))
        .animation(motion::fade_in(motion::DISCLOSE))
        .child(
            text_bound(move || match mode() {
                BrowserMode::Connecting => "Connecting to the browser…".to_owned(),
                BrowserMode::Paused => "Waiting for you".to_owned(),
                BrowserMode::Ended => "The session ended".to_owned(),
                BrowserMode::Error => "The browser disconnected".to_owned(),
                _ => String::new(),
            })
            .font_weight(600)
            .text_size(15.0),
        )
        .child(
            text_bound(move || {
                data.with(|p| match p.mode {
                    BrowserMode::Paused => p.paused_reason.clone().unwrap_or_default(),
                    BrowserMode::Error => p.error_text.clone().unwrap_or_default(),
                    _ => String::new(),
                })
            })
            .text_align(TextAlign::Center)
            .max_width(Length::Px(420.0))
            .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || mode() == BrowserMode::Error,
            move || {
                let live = live_reconnect.clone();
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .child(glyph(Icon::RefreshCw, 14.0))
                    .child(text("Reconnect"))
                    .into_div()
                    .named("agent-browser-frame-reconnect")
                    .on_click(move |_| ask(&live, asked, |p| p.on_reconnect.clone()))
            },
        ))
        .child(show(
            move || mode() == BrowserMode::Paused,
            move || {
                let live = live_take.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .child(text("Take over"))
                    .into_div()
                    .named("agent-browser-frame-overlay-take-over")
                    .on_click(move |_| ask(&live, asked, |p| p.on_take_over.clone()))
            },
        ))
}
