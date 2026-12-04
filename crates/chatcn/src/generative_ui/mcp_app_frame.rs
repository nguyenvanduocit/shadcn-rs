//! MCP app frame: the host chrome around an MCP App. gui cannot host web content (no iframe, issue 490), so the
//! frame takes the app's view as a typed input (an element the app drew natively, [`McpAppView`]) and draws the
//! rest: the attribution header, loading that says Starting after 300 ms, a read error or an app that never
//! started (each with Reload app), and the display modes inline, full screen and picture in picture. The view
//! moves between them without being rebuilt (a deferred layer), and Escape brings it back, focus returning to the
//! button that sent it away.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Positioning, Role, Signal, Toggled, deferred_at,
    div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{Timer, block};
use crate::agents::parts::{Latest, announcer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The picture-in-picture window's width.
const PIP_WIDTH: f32 = 336.0;
/// Its height.
const PIP_HEIGHT: f32 = 240.0;
/// Its gap from the window's corner.
const PIP_GAP: f32 = 16.0;

/// Where the app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum McpAppDisplayMode {
    /// In the answer.
    #[default]
    Inline,
    /// Over the whole window, as a modal dialog.
    Fullscreen,
    /// Floating in the window's corner.
    Pip,
}

/// The app's view, drawn natively by its host: what the frame shows in place of the web page it cannot host.
#[derive(Clone)]
pub struct McpAppView(Rc<dyn Fn() -> Element>);

impl McpAppView {
    /// A view `f` draws.
    #[must_use]
    pub fn new(f: impl Fn() -> Element + 'static) -> Self {
        Self(Rc::new(f))
    }
}

impl PartialEq for McpAppView {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for McpAppView {}

impl std::fmt::Debug for McpAppView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("McpAppView")
    }
}

/// Every string the frame writes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct McpAppFrameLabels {
    /// "app" (United app).
    pub app: String,
    /// "Starting".
    pub starting: String,
    /// "Reload app".
    pub reload: String,
    /// "Couldn't load the app".
    pub failed: String,
    /// "The app didn't start".
    pub never_started: String,
    /// "It did not answer in time. Reload it, or ask again without the app."
    pub never_started_detail: String,
    /// "Full screen".
    pub fullscreen: String,
    /// "Picture in picture".
    pub pip: String,
    /// "Exit full screen".
    pub exit: String,
    /// "Showing in full screen".
    pub shown_full: String,
    /// "Showing in picture in picture".
    pub shown_pip: String,
    /// "Show it here".
    pub show_here: String,
}

impl Default for McpAppFrameLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            app: s("app"),
            starting: s("Starting"),
            reload: s("Reload app"),
            failed: s("Couldn't load the app"),
            never_started: s("The app didn't start"),
            never_started_detail: s("It did not answer in time. Reload it, or ask again without the app."),
            fullscreen: s("Full screen"),
            pip: s("Picture in picture"),
            exit: s("Exit full screen"),
            shown_full: s("Showing in full screen"),
            shown_pip: s("Showing in picture in picture"),
            show_here: s("Show it here"),
        }
    }
}

/// An MCP app to host.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct McpAppFrameProps {
    /// The app's name: United. The view is labelled by it.
    pub app_name: String,
    /// Your server's mark.
    pub icon: Option<Icon>,
    /// The tool that opened it: choose_seat.
    pub tool_name: Option<String>,
    /// The view; none while the resource is read.
    pub view: Option<McpAppView>,
    /// Where it shows, controlled.
    pub display_mode: Option<McpAppDisplayMode>,
    /// Where it shows to start with.
    pub default_display_mode: McpAppDisplayMode,
    /// The mode changed.
    pub on_display_mode_change: Option<Callback<McpAppDisplayMode>>,
    /// The modes offered besides inline. Default full screen and picture in picture.
    pub display_modes: Vec<McpAppDisplayMode>,
    /// The height before the view is there. Default 320.
    pub initial_height: f32,
    /// The inline cap. Default 560.
    pub max_height: f32,
    /// The resource failed: what happened.
    pub error: Option<String>,
    /// Reload app.
    pub on_retry: Option<Callback<()>>,
    /// How long the view may take to arrive before the frame says it didn't start, in ms. Default 10000.
    pub timeout_ms: u32,
    /// Every string.
    pub labels: McpAppFrameLabels,
}

impl Default for McpAppFrameProps {
    fn default() -> Self {
        Self {
            app_name: String::new(),
            icon: None,
            tool_name: None,
            view: None,
            display_mode: None,
            default_display_mode: McpAppDisplayMode::Inline,
            on_display_mode_change: None,
            display_modes: vec![McpAppDisplayMode::Fullscreen, McpAppDisplayMode::Pip],
            initial_height: 320.0,
            max_height: 560.0,
            error: None,
            on_retry: None,
            timeout_ms: 10_000,
            labels: McpAppFrameLabels::default(),
        }
    }
}

impl McpAppFrameProps {
    /// The app `app_name`.
    #[must_use]
    pub fn new(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            ..Self::default()
        }
    }

    setters!(
        app_name: String,
        icon: Option<Icon>,
        tool_name: Option<String>,
        view: Option<McpAppView>,
        display_mode: Option<McpAppDisplayMode>,
        default_display_mode: McpAppDisplayMode,
        display_modes: Vec<McpAppDisplayMode>,
        initial_height: f32,
        max_height: f32,
        error: Option<String>,
        timeout_ms: u32,
        labels: McpAppFrameLabels,
    );

    /// The view `f` draws.
    #[must_use]
    pub fn view_with(mut self, f: impl Fn() -> Element + 'static) -> Self {
        self.view = Some(McpAppView::new(f));
        self
    }

    /// A mode change calls `f`.
    #[must_use]
    pub fn on_display_mode_change(mut self, f: impl Fn(McpAppDisplayMode) + 'static) -> Self {
        self.on_display_mode_change = Some(Callback::new(f));
        self
    }

    /// Reload app calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The view's name: "United app".
    #[must_use]
    pub fn title(&self) -> String {
        format!("{} {}", self.app_name, self.labels.app)
    }

    fn offers(&self, mode: McpAppDisplayMode) -> bool {
        self.display_modes.contains(&mode)
    }
}

/// What the body shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Body {
    Loading,
    Failed,
    NeverStarted,
    Ready(McpAppView),
}

#[derive(Clone, Copy)]
struct Frame {
    c: ChatcnHandle,
    data: Computed<McpAppFrameProps>,
    latest: Latest<McpAppFrameProps>,
    local: Signal<McpAppDisplayMode>,
    /// Loading has lasted 300 ms: say Starting.
    slow: Signal<bool>,
    /// Loading outlasted the timeout.
    timed_out: Signal<bool>,
    /// The buttons that send the view away, to return focus to.
    to_full: FocusHandle,
    to_pip: FocusHandle,
    /// The view's box: focus goes in when it leaves its place.
    host: FocusHandle,
}

impl Frame {
    fn mode(self) -> McpAppDisplayMode {
        self.data.with(|p| p.display_mode).unwrap_or_else(|| self.local.get())
    }

    fn set_mode(self, mode: McpAppDisplayMode) {
        let was = gui::untrack(|| self.mode());
        if was == mode {
            return;
        }
        if self.latest.now(|p| p.display_mode.is_none()) {
            self.local.set(mode);
        }
        if let Some(cb) = self.latest.now(|p| p.on_display_mode_change.clone()) {
            let _ = cb.call(mode);
        }
        // Away, focus goes into the view; back in place, it returns to the button that sent the view away.
        match (mode, was) {
            (McpAppDisplayMode::Inline, McpAppDisplayMode::Fullscreen) => self.to_full.focus(),
            (McpAppDisplayMode::Inline, McpAppDisplayMode::Pip) => self.to_pip.focus(),
            (McpAppDisplayMode::Inline, McpAppDisplayMode::Inline) => {}
            _ => self.host.focus(),
        }
    }

    fn body(self) -> Body {
        if self.data.with(|p| p.error.is_some()) {
            return Body::Failed;
        }
        match self.data.with(|p| p.view.clone()) {
            Some(v) => Body::Ready(v),
            None if self.timed_out.get() => Body::NeverStarted,
            None => Body::Loading,
        }
    }

    fn retry(self) {
        if let Some(cb) = self.latest.now(|p| p.on_retry.clone()) {
            let _ = cb.call(());
        }
    }
}

/// An MCP app frame showing `props` (a value, or a closure).
pub fn mcp_app_frame<M>(props: impl IntoValue<McpAppFrameProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Frame {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_display_mode))),
            slow: Signal::new(false),
            timed_out: Signal::new(false),
            to_full: FocusHandle::new(),
            to_pip: FocusHandle::new(),
            host: FocusHandle::new(),
        };
        // While there is no view and no error: Starting after 300 ms, and the timeout after `timeout_ms`.
        let (starting, giving_up) = (Timer::scoped(), Timer::scoped());
        let (slow, timed_out) = (k.slow, k.timed_out);
        let wait_for = move |waiting: bool| {
            slow.set(false);
            timed_out.set(false);
            if waiting {
                starting.start(Duration::from_millis(300), move || slow.set(true));
                let wait = Duration::from_millis(u64::from(k.latest.now(|p| p.timeout_ms)));
                giving_up.start(wait, move || timed_out.set(true));
            } else {
                starting.stop();
                giving_up.stop();
            }
        };
        let waiting = move || data.with(|p| p.view.is_none() && p.error.is_none());
        // A watch is not called for the first value.
        wait_for(gui::untrack(waiting));
        gui::watch(waiting, move |w: &bool, _| wait_for(*w));
        div()
            .named("mcp-app-frame")
            .role(Role::Region)
            .aria_label(move || Some(data.with(McpAppFrameProps::title)))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(600.0)
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("mcp-app-frame-status", move || {
                (k.slow.get() && k.body() == Body::Loading).then(|| data.with(|p| p.labels.starting.clone()))
            }))
            .child(header(k))
            .child(dynamic_view(
                move || k.body(),
                move |b: &Body| match b {
                    Body::Loading => loading(k).into_element(),
                    Body::Failed => failed(k, false).into_element(),
                    Body::NeverStarted => failed(k, true).into_element(),
                    Body::Ready(view) => ready(k, view.clone()).into_element(),
                },
            ))
    })
    .into_element()
}

/// A mode button: pressed while the view is in that mode.
fn mode_button(k: Frame, mode: McpAppDisplayMode) -> Div {
    let Frame { c, data, .. } = k;
    let (name, focus, glyph) = match mode {
        McpAppDisplayMode::Pip => ("mcp-app-frame-pip", k.to_pip, glyphs::pip()),
        _ => ("mcp-app-frame-fullscreen", k.to_full, glyphs::maximize()),
    };
    let on = move || k.mode() == mode;
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named(name)
        .aria_label(move || {
            Some(data.with(|p| match mode {
                McpAppDisplayMode::Pip => p.labels.pip.clone(),
                _ => p.labels.fullscreen.clone(),
            }))
        })
        .on_click(move |_| {
            let next = if gui::untrack(on) {
                McpAppDisplayMode::Inline
            } else {
                mode
            };
            k.set_mode(next);
        })
        .child(icon(glyph).size(13.0))
        .into_div()
        .track_focus(focus)
        .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
        .text_color(move || c.get().fg_muted)
}

fn header(k: Frame) -> Div {
    let Frame { c, data, .. } = k;
    let ready = move || matches!(k.body(), Body::Ready(_));
    div()
        .named("mcp-app-frame-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(12.0)
        .height(40.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(dynamic_view(
            move || data.with(|p| p.icon),
            move |i: &Option<Icon>| {
                icon(i.unwrap_or_else(glyphs::app_window))
                    .size(13.0)
                    .aria_hidden(true)
                    .text_color(move || c.get().fg_subtle)
                    .into_element()
            },
        ))
        .child(
            text_bound(move || data.with(|p| p.app_name.clone()))
                .named("mcp-app-frame-name")
                .font_weight(500),
        )
        .child(show(
            move || data.with(|p| p.tool_name.is_some()),
            move || {
                text_bound(move || data.with(|p| p.tool_name.clone().unwrap_or_default()))
                    .named("mcp-app-frame-tool")
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(div().flex_grow(1.0))
        .child(show(
            move || ready() && data.with(|p| p.offers(McpAppDisplayMode::Pip)),
            move || mode_button(k, McpAppDisplayMode::Pip),
        ))
        .child(show(
            move || ready() && data.with(|p| p.offers(McpAppDisplayMode::Fullscreen)),
            move || mode_button(k, McpAppDisplayMode::Fullscreen),
        ))
}

/// The resource is being read: the frame holds its height; Starting shows after 300 ms.
fn loading(k: Frame) -> Div {
    let Frame { c, data, slow, .. } = k;
    div()
        .named("mcp-app-frame-loading")
        .aria_label("Loading")
        .position(Position::Relative)
        .height(move || data.with(|p| p.initial_height))
        .padding(16.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(block(c, Some(140.0), 14.0))
        .child(block(c, Some(220.0), 10.0))
        .child(div().flex_grow(1.0).child(block(c, None, 120.0)))
        .child(show(
            move || slow.get(),
            move || {
                div()
                    .named("mcp-app-frame-starting")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(shadcn::spinner().size(12.0))
                    .child(text_bound(move || {
                        data.with(|p| format!("{}\u{2026}", p.labels.starting))
                    }))
            },
        ))
}

/// A failed read, or an app that never started: what went wrong, and Reload app.
fn failed(k: Frame, never_started: bool) -> Div {
    let Frame { c, data, .. } = k;
    div()
        .named("mcp-app-frame-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(Icon::CircleAlert)
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().status.red.fg),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if never_started {
                                p.labels.never_started.clone()
                            } else {
                                p.labels.failed.clone()
                            }
                        })
                    })
                    .font_weight(500),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if never_started {
                                p.labels.never_started_detail.clone()
                            } else {
                                p.error.clone().unwrap_or_default()
                            }
                        })
                    })
                    .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || data.with(|p| p.on_retry.is_some()),
                    move || {
                        div().display(Display::Flex).child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("mcp-app-frame-reload")
                                .on_click(move |_| k.retry())
                                .child(icon(Icon::RotateCcw).size(13.0))
                                .child(text_bound(move || data.with(|p| p.labels.reload.clone())))
                                .into_div(),
                        )
                    },
                )),
        )
}

/// Escape brings the view back in place.
fn escape(k: Frame, ev: &gui::KeyEvent) -> bool {
    if ev.is(NamedKey::Escape) && gui::untrack(|| k.mode()) != McpAppDisplayMode::Inline {
        k.set_mode(McpAppDisplayMode::Inline);
        true
    } else {
        false
    }
}

/// The view, on a layer that follows the mode: in place, over the window, or in its corner. It is built once and
/// only moves. In its place while away: what it is doing, and Show it here.
fn ready(k: Frame, view: McpAppView) -> Div {
    let Frame { c, data, .. } = k;
    let positioning = move || match k.mode() {
        McpAppDisplayMode::Inline => Positioning::InFlow,
        McpAppDisplayMode::Fullscreen => Positioning::Fill,
        McpAppDisplayMode::Pip => {
            let (w, h) = gui::environment::window_size().unwrap_or((1024.0, 768.0));
            Positioning::At {
                x: (w - PIP_WIDTH - PIP_GAP).max(0.0),
                y: (h - PIP_HEIGHT - PIP_GAP).max(0.0),
            }
        }
    };
    let full = move || k.mode() == McpAppDisplayMode::Fullscreen;
    let pip = move || k.mode() == McpAppDisplayMode::Pip;
    let host = div()
        .named("mcp-app-frame-view")
        .role(move || if full() { Role::Dialog } else { Role::Region })
        .aria_label(move || Some(data.with(McpAppFrameProps::title)))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .overflow(Overflow::Hidden)
        .background(move || c.get().card)
        .width(move || if pip() { gui::Length::Px(PIP_WIDTH) } else { pct(100.0) })
        .height(move || match k.mode() {
            McpAppDisplayMode::Fullscreen => pct(100.0),
            McpAppDisplayMode::Pip => gui::Length::Px(PIP_HEIGHT),
            McpAppDisplayMode::Inline => gui::Length::Auto,
        })
        .max_height(move || {
            if full() || pip() {
                f32::INFINITY
            } else {
                data.with(|p| p.max_height)
            }
        })
        .radius(move || if pip() { c.get().radius.lg } else { 0.0 })
        .border(move || if pip() { 1.0 } else { 0.0 })
        .border_color(move || c.get().border)
        .shadow(move || {
            if pip() {
                c.shadcn().shadow(shadcn::theme::ShadowStep::Lg)
            } else {
                gui::style::Shadows::new()
            }
        })
        .focusable()
        .track_focus(k.host)
        .on_key_down(move |ev| escape(k, ev))
        .on_window_key(move |ev| escape(k, ev))
        .child(show(
            move || full() || pip(),
            move || {
                div()
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .padding(6.0)
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                            .named("mcp-app-frame-exit")
                            .on_click(move |_| k.set_mode(McpAppDisplayMode::Inline))
                            .child(icon(glyphs::minimize()).size(12.0))
                            .child(text_bound(move || {
                                data.with(|p| {
                                    if full() {
                                        p.labels.exit.clone()
                                    } else {
                                        p.labels.show_here.clone()
                                    }
                                })
                            }))
                            .into_div(),
                    )
            },
        ))
        .child(
            div()
                .flex_grow(1.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .child((view.0)()),
        );
    div()
        .named("mcp-app-frame-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(show(
            move || k.mode() != McpAppDisplayMode::Inline,
            move || {
                div()
                    .named("mcp-app-frame-away")
                    .role(Role::Status)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .gap(8.0)
                    .padding(16.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || {
                        data.with(|p| {
                            if full() {
                                p.labels.shown_full.clone()
                            } else {
                                p.labels.shown_pip.clone()
                            }
                        })
                    }))
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("mcp-app-frame-show-here")
                            .on_click(move |_| k.set_mode(McpAppDisplayMode::Inline))
                            .child(text_bound(move || data.with(|p| p.labels.show_here.clone())))
                            .into_div(),
                    )
            },
        ))
        .child(deferred_at(positioning, host))
}
