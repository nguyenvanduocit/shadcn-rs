//! Web preview: the frame around an app an agent builds: a URL bar with history (back, forward, reload), device
//! sizes, a browser-style loading bar, a crash view and a console drawer.
//!
//! `gui` has no web engine, so the page itself is the caller's: [`web_preview`] takes a function that renders a
//! [`WebPage`] (the address, the device and its logical width) as a `gui` view or a poster, and draws everything
//! around it. A reload builds the page again; the URL bar, history, devices, console, loading and crash states are
//! this element's.
//!
//! Enter in the URL bar navigates and adds a history entry (ignored while an input method composes); Escape puts the
//! current address back; Enter on the address as shown reloads it. A bare host gets a scheme, whoever set it (the
//! caller's model, typing or history): `localhost:3000` and other local addresses `http://`, any other host
//! `https://` (`example.com` is `https://example.com`). Tablet and mobile
//! keep their logical width (768 and 390 px by default) and scale down to fit, the size and scale under the frame.
//!
//! Tab order: back, forward, reload, the URL, the devices (a radio group, Left and Right), open in a new tab, the
//! caller's actions, then the console's toggle. The crash view is an alert with a real Retry; the console is a
//! labelled log whose rows say their level; the console button pairs each count with a glyph and a word heard.
//!
//! Motion: the 2 px loading bar waits 150 ms, trickles toward 90 %, completes, holds until it has shown 400 ms and
//! fades; a device switch settles the frame from scale 0.97 and opacity over 280 ms (never a width tween); the
//! console slides up in 220 ms and down in 160 ms. Reduced motion keeps the fades.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gui::clock::{self, TimerId};
use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, each, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, Element, Icon, KeyEvent, Live, Model, NamedKey, Role, Scope, Signal,
    TextField, Toggled, div, icon, text, text_bound, text_input,
};

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::glyphs;
use crate::workspace::parts::{call, icon_button};

/// The loading bar waits this long before it shows.
const BAR_DELAY: Duration = Duration::from_millis(150);
/// Once shown, the bar stays at least this long.
const BAR_HOLD: Duration = Duration::from_millis(400);
/// The trickle's step.
const TRICKLE: Duration = Duration::from_millis(200);

/// A device size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum WebPreviewDevice {
    /// The frame's whole width.
    #[default]
    Desktop,
    /// A tablet's logical width, scaled to fit.
    Tablet,
    /// A phone's logical width, scaled to fit.
    Mobile,
}

impl WebPreviewDevice {
    const ALL: [Self; 3] = [Self::Desktop, Self::Tablet, Self::Mobile];

    fn name(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Tablet => "Tablet",
            Self::Mobile => "Mobile",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Desktop => glyphs::monitor(),
            Self::Tablet => glyphs::tablet(),
            Self::Mobile => glyphs::smartphone(),
        }
    }
}

/// A console message's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum WebPreviewLogLevel {
    /// A plain log.
    #[default]
    Log,
    /// Information.
    Info,
    /// A warning.
    Warn,
    /// An error.
    Error,
    /// A debug line.
    Debug,
}

impl WebPreviewLogLevel {
    fn word(self) -> &'static str {
        match self {
            Self::Log => "Log",
            Self::Info => "Info",
            Self::Warn => "Warning",
            Self::Error => "Error",
            Self::Debug => "Debug",
        }
    }
}

/// A console message.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct WebPreviewLog {
    /// Its level.
    pub level: WebPreviewLogLevel,
    /// What it says (several lines for a stack).
    pub message: String,
    /// When it came.
    pub timestamp: Option<SystemTime>,
    /// Where from (`lib/billing.ts:8`).
    pub source: Option<String>,
}

impl WebPreviewLog {
    /// A message at `level`.
    pub fn new(level: WebPreviewLogLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
            timestamp: None,
            source: None,
        }
    }

    setters!(timestamp: Option<SystemTime>, source: Option<String>);
}

/// A crash.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct WebPreviewError {
    /// Its title; "This page crashed" by default.
    pub title: Option<String>,
    /// What happened.
    pub message: Option<String>,
}

impl WebPreviewError {
    /// A crash saying `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            title: None,
            message: Some(message.into()),
        }
    }

    setters!(title: Option<String>);
}

/// The page the caller renders: where it is and how wide it lays out.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WebPage {
    /// Its address, with its scheme.
    pub url: String,
    /// The device it shows on.
    pub device: WebPreviewDevice,
    /// Its logical width in px; `None` on the desktop (the frame's width).
    pub width: Option<f32>,
}

/// Whether the host `url` starts with is this machine or the local network: `localhost` (and `*.localhost`,
/// `*.local`), an IPv4 address or a bracketed IPv6 one. Such a dev server speaks `http`.
fn is_local_host(url: &str) -> bool {
    let authority = url.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if authority.starts_with('[') {
        return true;
    }
    let host = authority
        .split_once(':')
        .map_or(authority, |(h, _)| h)
        .to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.parse::<std::net::Ipv4Addr>().is_ok()
}

/// `url` with a scheme: a bare local host (`localhost:3000`, `127.0.0.1`, `[::1]`) gets `http://`, any other bare
/// host `https://`; an empty one stays empty.
#[must_use]
pub fn normalize_url(url: &str) -> String {
    let u = url.trim();
    if u.is_empty() {
        return String::new();
    }
    let lower = u.to_ascii_lowercase();
    let has_scheme = lower.split_once(':').is_some_and(|(s, rest)| {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && rest.starts_with("//")
    }) || lower.starts_with("about:")
        || lower.starts_with("data:");
    if has_scheme {
        u.to_owned()
    } else if is_local_host(u) {
        format!("http://{u}")
    } else {
        format!("https://{u}")
    }
}

/// `url` as the bar shows it: without `http://` or `https://`.
#[must_use]
pub fn display_url(url: &str) -> String {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
        .to_owned()
}

/// Every string the preview says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WebPreviewLabels {
    /// "Back".
    pub back: String,
    /// "Forward".
    pub forward: String,
    /// "Reload".
    pub reload: String,
    /// "Address".
    pub address: String,
    /// "Device size".
    pub devices: String,
    /// "Open in new tab".
    pub open: String,
    /// "Console".
    pub console: String,
    /// "This page crashed".
    pub crashed: String,
    /// "Retry".
    pub retry: String,
    /// "Failed to load".
    pub failed: String,
    /// "Loading…".
    pub loading: String,
    /// "Enter a URL to preview".
    pub empty: String,
    /// "All".
    pub all: String,
    /// "Errors".
    pub errors: String,
    /// "Warnings".
    pub warnings: String,
    /// "Clear".
    pub clear: String,
    /// "No messages".
    pub no_logs: String,
}

impl Default for WebPreviewLabels {
    fn default() -> Self {
        Self {
            back: "Back".to_owned(),
            forward: "Forward".to_owned(),
            reload: "Reload".to_owned(),
            address: "Address".to_owned(),
            devices: "Device size".to_owned(),
            open: "Open in new tab".to_owned(),
            console: "Console".to_owned(),
            crashed: "This page crashed".to_owned(),
            retry: "Retry".to_owned(),
            failed: "Failed to load".to_owned(),
            loading: "Loading\u{2026}".to_owned(),
            empty: "Enter a URL to preview".to_owned(),
            all: "All".to_owned(),
            errors: "Errors".to_owned(),
            warnings: "Warnings".to_owned(),
            clear: "Clear".to_owned(),
            no_logs: "No messages".to_owned(),
        }
    }
}

impl WebPreviewLabels {
    setters!(
        back: String,
        forward: String,
        reload: String,
        address: String,
        devices: String,
        open: String,
        console: String,
        crashed: String,
        retry: String,
        failed: String,
        loading: String,
        empty: String,
        all: String,
        errors: String,
        warnings: String,
        clear: String,
        no_logs: String,
    );
}

type PageRender = Rc<dyn Fn(WebPage) -> Element>;

/// A web preview being built.
#[must_use = "a web preview does nothing until it is placed"]
pub struct WebPreview {
    page: PageRender,
    url: Bind<String>,
    loading: Value<Option<bool>>,
    progress: Value<Option<f32>>,
    error: Value<Option<WebPreviewError>>,
    on_retry: Option<Callback<()>>,
    device: Bind<WebPreviewDevice>,
    widths: (f32, f32),
    logs: Value<Vec<WebPreviewLog>>,
    console_open: Bind<bool>,
    on_clear_logs: Option<Callback<()>>,
    on_open: Option<Callback<String>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
    empty_state: Option<Rc<dyn Fn() -> Element>>,
    labels: WebPreviewLabels,
}

/// A preview whose page `page` renders (the app's view of that address, or a poster).
pub fn web_preview<E: IntoElement>(page: impl Fn(WebPage) -> E + 'static) -> WebPreview {
    WebPreview {
        page: Rc::new(move |p| page(p).into_element()),
        url: Bind::default_value(String::new()),
        loading: Value::Fixed(None),
        progress: Value::Fixed(None),
        error: Value::Fixed(None),
        on_retry: None,
        device: Bind::default_value(WebPreviewDevice::Desktop),
        widths: (768.0, 390.0),
        logs: Value::Fixed(Vec::new()),
        console_open: Bind::default_value(false),
        on_clear_logs: None,
        on_open: None,
        actions: None,
        empty_state: None,
        labels: WebPreviewLabels::default(),
    }
}

impl WebPreview {
    /// The address is the caller's, both ways.
    pub fn url(mut self, url: impl Into<Model<String>>) -> Self {
        self.url = self.url.with_model(url);
        self
    }

    /// The first address, kept by the preview.
    pub fn default_url(mut self, url: impl Into<String>) -> Self {
        self.url = self.url.with_default(normalize_url(&url.into()));
        self
    }

    /// Hears each navigation.
    pub fn on_url_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.url = self.url.on_change(f);
        self
    }

    /// Whether the page is loading (the app knows; nothing loads by itself here).
    pub fn loading<M>(mut self, loading: impl IntoValue<Option<bool>, M>) -> Self {
        self.loading = loading.into_value();
        self
    }

    /// A determinate load, 0 to 1.
    pub fn progress<M>(mut self, progress: impl IntoValue<Option<f32>, M>) -> Self {
        self.progress = progress.into_value();
        self
    }

    /// A crash: the crash view shows instead of the page.
    pub fn error<M>(mut self, error: impl IntoValue<Option<WebPreviewError>, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// What Retry does; a reload by default.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The device is the caller's, both ways.
    pub fn device(mut self, device: impl Into<Model<WebPreviewDevice>>) -> Self {
        self.device = self.device.with_model(device);
        self
    }

    /// The first device, kept by the preview.
    pub fn default_device(mut self, device: WebPreviewDevice) -> Self {
        self.device = self.device.with_default(device);
        self
    }

    /// Hears each device change.
    pub fn on_device_change(mut self, f: impl Into<Callback<WebPreviewDevice>>) -> Self {
        self.device = self.device.on_change(f);
        self
    }

    /// The tablet's and the phone's logical widths (768 and 390).
    pub fn device_widths(mut self, tablet: f32, mobile: f32) -> Self {
        self.widths = (tablet, mobile);
        self
    }

    /// The console's messages.
    pub fn logs<M>(mut self, logs: impl IntoValue<Vec<WebPreviewLog>, M>) -> Self {
        self.logs = logs.into_value();
        self
    }

    /// Whether the console is open is the caller's, both ways.
    pub fn console_open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.console_open = self.console_open.with_model(open);
        self
    }

    /// Whether the console starts open, kept by the preview.
    pub fn default_console_open(mut self, open: bool) -> Self {
        self.console_open = self.console_open.with_default(open);
        self
    }

    /// Hears the console open and close.
    pub fn on_console_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.console_open = self.console_open.on_change(f);
        self
    }

    /// Shows Clear in the console.
    pub fn on_clear_logs(mut self, f: impl Fn() + 'static) -> Self {
        self.on_clear_logs = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Open in new tab; hears the address.
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// Extra toolbar buttons.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }

    /// What shows with no address.
    pub fn empty_state<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.empty_state = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: WebPreviewLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The loading bar's state: shown or not, how far, fading.
#[derive(Clone, Copy, Debug)]
struct Bar {
    shown: Signal<bool>,
    at: Signal<f32>,
    fading: Signal<bool>,
    since: Signal<Duration>,
    timer: Signal<Option<TimerId>>,
    scope: Scope,
}

impl Bar {
    fn new() -> Self {
        let scope = Scope::new();
        scope.run(|| Self {
            shown: Signal::new(false),
            at: Signal::new(0.0),
            fading: Signal::new(false),
            since: Signal::new(Duration::ZERO),
            timer: Signal::new(None),
            scope,
        })
    }

    fn alive(self) -> bool {
        self.scope.is_alive() && self.shown.is_alive()
    }

    fn cancel(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    fn after(self, delay: Duration, f: impl Fn() + 'static) {
        self.cancel();
        let t = self.scope.run(|| {
            clock::after(delay, move || {
                if self.alive() {
                    f();
                }
            })
        });
        self.timer.set(Some(t));
    }

    /// Loading began: show after the delay, then trickle.
    fn start(self) {
        gui::batch(|| {
            self.fading.set(false);
            if !self.shown.get_untracked() {
                self.at.set(0.0);
            }
        });
        if self.shown.get_untracked() {
            self.trickle();
            return;
        }
        self.after(BAR_DELAY, move || {
            gui::batch(|| {
                self.shown.set(true);
                self.at.set(0.08);
                self.since.set(clock::current_time());
            });
            self.trickle();
        });
    }

    fn trickle(self) {
        self.after(TRICKLE, move || {
            let at = self.at.get_untracked();
            self.at.set(at + (0.9 - at) * 0.15);
            self.trickle();
        });
    }

    /// Loading ended: complete, hold for the minimum, fade, hide.
    fn finish(self) {
        if !self.shown.get_untracked() {
            self.cancel();
            return;
        }
        self.at.set(1.0);
        let shown_for = clock::current_time().saturating_sub(self.since.get_untracked());
        let hold = BAR_HOLD.saturating_sub(shown_for).max(Duration::from_millis(80));
        self.after(hold, move || {
            self.fading.set(true);
            self.after(Duration::from_millis(200), move || {
                gui::batch(|| {
                    self.shown.set(false);
                    self.fading.set(false);
                    self.at.set(0.0);
                });
            });
        });
    }
}

/// The browser history: entries and where it is.
#[derive(Clone, Debug, PartialEq, Default)]
struct History {
    entries: Vec<String>,
    at: usize,
}

impl History {
    fn current(&self) -> Option<&str> {
        self.entries.get(self.at).map(String::as_str)
    }

    fn push(&mut self, url: String) {
        if self.current() == Some(url.as_str()) {
            return;
        }
        if !self.entries.is_empty() {
            self.entries.truncate(self.at.saturating_add(1));
        }
        self.entries.push(url);
        self.at = self.entries.len().saturating_sub(1);
    }
}

/// A quiet 28 px toolbar button that can be unavailable.
fn tool(
    c: ChatcnHandle,
    name: &'static str,
    label: String,
    glyph: Icon,
    can: impl Fn() -> bool + Clone + 'static,
) -> Div {
    let (a, b) = (can.clone(), can);
    icon_button(c, name, 28.0, move || label.clone())
        .unavailable(move || !a())
        .opacity(move || if b() { 1.0 } else { 0.4 })
        .child(icon(glyph))
}

/// The frame's settle as a device changes: from scale 0.97 and part opacity (the fade alone under reduced motion).
fn settle() -> Animation {
    let from = Pose::default().opacity(Some(0.4));
    let from = if motion::reduced() {
        from
    } else {
        from.scale(Some(0.97))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::PANEL, motion::EASE_OUT)
}

fn console_in() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::Calc::px(12.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], 0.22, motion::EASE_OUT)
}

fn console_out() -> Animation {
    let to = Pose::default().opacity(Some(0.0));
    let to = if motion::reduced() {
        to
    } else {
        to.translate_y(Some(gui::Calc::px(12.0)))
    };
    Animation::new(vec![Keyframe::new(1.0, to)], 0.16, motion::EASE_OUT)
}

/// `HH:MM:SS` of `t` (UTC).
fn clock_time(t: SystemTime) -> String {
    let s = t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86_400;
    format!("{:02}:{:02}:{:02}", s / 3_600, (s / 60) % 60, s % 60)
}

/// Which console rows show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
enum Filter {
    #[default]
    All,
    Errors,
    Warnings,
}

impl IntoElement for WebPreview {
    #[expect(
        clippy::too_many_lines,
        reason = "one preview's setup: its state, toolbar, frame and console in order"
    )]
    fn into_element(self) -> Element {
        let Self {
            page,
            url,
            loading,
            progress,
            error,
            on_retry,
            device,
            widths,
            logs,
            console_open,
            on_clear_logs,
            on_open,
            actions,
            empty_state,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let address: UseModel<String> = once::use_model(url.clone());
            // The one entry point: whatever sets the address (the caller's model, typing, history), the page, the
            // history and the bar see it with its scheme.
            let current = Computed::new(move || normalize_url(&address.get().unwrap_or_default()));
            let history = Signal::new(History::default());
            let first = gui::untrack(|| current.get());
            if !first.is_empty() {
                history.update(|h| h.push(first.clone()));
            }
            // A change from outside is a navigation too.
            let _outside = gui::watch(
                move || current.get(),
                move |now, _| {
                    if !now.is_empty() && history.with_untracked(|h| h.current() != Some(now.as_str())) {
                        history.update(|h| h.push(now.clone()));
                    }
                },
            );
            let reloads = Signal::new(0_u64);
            let field = TextField::new(display_url(&first));
            let _bar_text = gui::watch(
                move || current.get(),
                move |now, _| {
                    if !field.focus.is_focused() {
                        field.set_text(display_url(now));
                    }
                },
            );
            let navigate = move |typed: String| {
                let now = current.get_untracked();
                // The bar shows the address without its scheme: the text it shows means the address itself (an
                // `https` page stays `https`), anything else is normalized as typed.
                let to = if typed.trim() == display_url(&now) {
                    now.clone()
                } else {
                    normalize_url(&typed)
                };
                if to.is_empty() {
                    return;
                }
                if to == now {
                    reloads.update(|r| *r = r.wrapping_add(1));
                } else {
                    history.update(|h| h.push(to.clone()));
                    address.set(to);
                }
            };
            let go = move |by: isize| {
                let to = history.with_untracked(|h| {
                    let at = h.at.checked_add_signed(by)?;
                    h.entries.get(at).cloned().map(|u| (at, u))
                });
                if let Some((at, u)) = to {
                    history.update(|h| h.at = at);
                    address.set(u.clone());
                    field.set_text(display_url(&u));
                }
            };
            let can_back = move || history.with(|h| h.at > 0);
            let can_forward = move || history.with(|h| h.at.saturating_add(1) < h.entries.len());
            let ld = loading.clone();
            let is_loading = Computed::new(move || crate::read(&ld).unwrap_or(false));
            let pr = progress.clone();
            let determinate = Computed::new(move || crate::read(&pr));
            let er = error.clone();
            let crash = Computed::new(move || crate::read(&er));
            let bar = Bar::new();
            if gui::untrack(|| is_loading.get()) {
                bar.start();
            }
            let _bar = gui::watch(
                move || is_loading.get(),
                move |on, _| if *on { bar.start() } else { bar.finish() },
            );
            let dv: UseModel<WebPreviewDevice> = once::use_model(device.clone());
            let dev = Computed::new(move || dv.get().unwrap_or_default());
            let co: UseModel<bool> = once::use_model(console_open.clone());
            let console_on = Computed::new(move || co.get().unwrap_or(false));
            let lg = logs.clone();
            let all_logs = Computed::new(move || crate::read(&lg));
            let errors = Computed::new(move || {
                all_logs.with(|l| l.iter().filter(|m| m.level == WebPreviewLogLevel::Error).count())
            });
            let warnings = Computed::new(move || {
                all_logs.with(|l| l.iter().filter(|m| m.level == WebPreviewLogLevel::Warn).count())
            });
            let l = labels.clone();
            // The toolbar.
            let back = tool(c, "web-preview-back", l.back.clone(), Icon::ArrowLeft, can_back).on_click(move |_| go(-1));
            let forward = tool(
                c,
                "web-preview-forward",
                l.forward.clone(),
                Icon::ArrowRight,
                can_forward,
            )
            .on_click(move |_| go(1));
            let reload = tool(c, "web-preview-reload", l.reload.clone(), Icon::RotateCw, move || {
                !current.get().is_empty()
            })
            .on_click(move |_| reloads.update(|r| *r = r.wrapping_add(1)));
            let secure = Computed::new(move || current.with(|u| u.starts_with("https://")));
            let url_box = div()
                .named("web-preview-address")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .height(32.0)
                .padding_x(10.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().inset)
                .icon_size(14.0)
                .text_color(move || c.get().fg_subtle)
                .child(dynamic_view(
                    move || secure.get(),
                    |s| {
                        div()
                            .display(Display::Flex)
                            .child(icon(if *s { glyphs::lock() } else { Icon::Globe }))
                    },
                ))
                .child(
                    text_input(&field)
                        .named("web-preview-url")
                        .aria_label(l.address.clone())
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg)
                        .on_key_down(move |ev: &KeyEvent| {
                            if ev.is(NamedKey::Enter) {
                                if field.edit.with_untracked(|e| e.preedit().is_some()) {
                                    return false;
                                }
                                navigate(field.text());
                                true
                            } else if ev.is(NamedKey::Escape) {
                                field.set_text(display_url(&current.get_untracked()));
                                true
                            } else {
                                false
                            }
                        }),
                );
            let pick_device = move |d: WebPreviewDevice| {
                if dev.get_untracked() != d {
                    dv.set(d);
                }
            };
            let devices = div()
                .named("web-preview-devices")
                .role(Role::RadioGroup)
                .aria_label(l.devices.clone())
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .on_key_down(move |ev: &KeyEvent| {
                    let by: isize = if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowDown) {
                        1
                    } else if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowUp) {
                        -1
                    } else {
                        return false;
                    };
                    let at = WebPreviewDevice::ALL
                        .iter()
                        .position(|d| *d == dev.get_untracked())
                        .unwrap_or(0);
                    let to = at
                        .saturating_add_signed(by)
                        .min(WebPreviewDevice::ALL.len().saturating_sub(1));
                    if let Some(d) = WebPreviewDevice::ALL.get(to) {
                        pick_device(*d);
                    }
                    true
                })
                .children(WebPreviewDevice::ALL.iter().map(|&d| {
                    let name = match d {
                        WebPreviewDevice::Desktop => "web-preview-desktop",
                        WebPreviewDevice::Tablet => "web-preview-tablet",
                        WebPreviewDevice::Mobile => "web-preview-mobile",
                    };
                    icon_button(c, name, 28.0, move || d.name().to_owned())
                        .role(Role::RadioButton)
                        .aria_checked(move || Some(if dev.get() == d { Toggled::True } else { Toggled::False }))
                        .background(move || (dev.get() == d).then(|| c.get().fill_hover))
                        .text_color(move || if dev.get() == d { c.get().fg } else { c.get().fg_subtle })
                        .on_click(move |_| pick_device(d))
                        .child(icon(d.glyph()))
                }));
            let open_f = on_open.clone();
            let has_open = on_open.is_some();
            let open_words = l.open.clone();
            let open = show(
                move || has_open,
                move || {
                    let f = open_f.clone();
                    tool(
                        c,
                        "web-preview-open",
                        open_words.clone(),
                        Icon::ExternalLink,
                        move || !current.get().is_empty(),
                    )
                    .on_click(move |_| call(f.as_ref(), current.get_untracked()))
                },
            );
            let extra = actions.clone();
            let toolbar = div()
                .named("web-preview-toolbar")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .padding(6.0)
                .flex_shrink(0.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(back)
                .child(forward)
                .child(reload)
                .child(url_box)
                .child(devices)
                .child(open)
                .child(show(
                    {
                        let has = extra.is_some();
                        move || has
                    },
                    move || extra.as_ref().map_or_else(|| div().into_element(), |f| f()),
                ));
            let loading_bar = show(
                move || bar.shown.get(),
                move || {
                    div()
                        .named("web-preview-loading")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .height(2.0)
                        .width(move || pct(100.0 * determinate.get().unwrap_or_else(|| bar.at.get()).clamp(0.0, 1.0)))
                        .background(move || c.get().fg)
                        .opacity(move || if bar.fading.get() { 0.0 } else { 1.0 })
                        .transition(Properties::WIDTH | Properties::OPACITY)
                        .duration_ms(200.0)
                },
            );
            // The frame: the page at its device's width, scaled to fit.
            let avail = Signal::new((0.0_f32, 0.0_f32));
            let logical = move |d: WebPreviewDevice| match d {
                WebPreviewDevice::Desktop => None,
                WebPreviewDevice::Tablet => Some(widths.0),
                WebPreviewDevice::Mobile => Some(widths.1),
            };
            let fit = Computed::new(move || {
                let (w, _) = avail.get();
                match logical(dev.get()) {
                    Some(lw) if w > 0.0 => ((w - 32.0) / lw).min(1.0),
                    _ => 1.0,
                }
            });
            let page_fn = Rc::clone(&page);
            let page_view = dynamic_view(
                move || (current.get(), reloads.get(), dev.get()),
                move |(u, _, d)| {
                    let p = WebPage {
                        url: u.clone(),
                        device: *d,
                        width: logical(*d),
                    };
                    let width = p.width;
                    let framed = width.is_some();
                    div()
                        .named("web-preview-page")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(move || width.map_or(pct(100.0), gui::px))
                        .height(move || {
                            let (_, h) = avail.get();
                            if framed {
                                gui::px(((h - 40.0) / fit.get()).max(0.0))
                            } else {
                                pct(100.0)
                            }
                        })
                        .flex_shrink(0.0)
                        .overflow(Overflow::Hidden)
                        .radius(move || if framed { c.get().radius.xl } else { 0.0 })
                        .border(if framed { 1.0 } else { 0.0 })
                        .border_color(move || c.get().border)
                        .background(move || c.get().bg)
                        .scale(move || fit.get())
                        .animation(settle())
                        .child(page_fn(p))
                        .into_element()
                },
            )
            .into_element();
            let crash_l = l.clone();
            let retry_f = on_retry.clone();
            let crash_view = move || {
                let l = crash_l.clone();
                let retry_f = retry_f.clone();
                div()
                    .named("web-preview-crash")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .padding(32.0)
                    .max_width(420.0)
                    .text_align(TextAlign::Center)
                    .child(
                        text_bound({
                            let crashed = l.crashed.clone();
                            move || crash.get().and_then(|e| e.title).unwrap_or_else(|| crashed.clone())
                        })
                        .named("web-preview-crash-title")
                        .text_size(14.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(move || crash.get().and_then(|e| e.message).unwrap_or_default())
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("web-preview-retry")
                            .child(icon(Icon::RotateCw))
                            .child(l.retry)
                            .on_click(move |_| match &retry_f {
                                Some(f) => call(Some(f), ()),
                                None => reloads.update(|r| *r = r.wrapping_add(1)),
                            }),
                    )
            };
            let empty_l = l.empty.clone();
            let empty = empty_state.clone();
            let stage = div()
                .named("web-preview-stage")
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .justify_content(move || {
                    if crash.with(Option::is_some) || current.with(String::is_empty) {
                        Justify::Center
                    } else {
                        Justify::Start
                    }
                })
                .flex_grow(1.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .padding_top(move || if logical(dev.get()).is_some() { 16.0 } else { 0.0 })
                .background(move || c.get().bg_subtle)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let now = (b.width, b.height);
                    if avail.get_untracked() != now {
                        avail.set(now);
                    }
                })
                .child(loading_bar)
                .child(dynamic_view(
                    move || {
                        if crash.with(Option::is_some) {
                            2_u8
                        } else if current.with(String::is_empty) {
                            1
                        } else {
                            0
                        }
                    },
                    move |state| match state {
                        2 => crash_view().into_element(),
                        1 => match &empty {
                            Some(f) => f(),
                            None => text(empty_l.clone())
                                .text_size(13.0)
                                .text_color(move || c.get().fg_subtle)
                                .into_element(),
                        },
                        _ => page_view.clone(),
                    },
                ))
                .child(show(
                    move || logical(dev.get()).is_some() && crash.with(Option::is_none),
                    move || {
                        text_bound(move || {
                            let (_, h) = avail.get();
                            let w = logical(dev.get()).unwrap_or(0.0);
                            let hh = ((h - 40.0) / fit.get()).max(0.0);
                            let f = fit.get();
                            let size = format!("{} \u{d7} {}", w.round(), hh.round());
                            if f < 0.995 {
                                format!("{size} \u{b7} {}%", (f * 100.0).round())
                            } else {
                                size
                            }
                        })
                        .named("web-preview-size")
                        .position(Position::Absolute)
                        .bottom(6.0)
                        .text_size(11.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                    },
                ));
            // The console.
            let console_l = l.clone();
            let clear_f = on_clear_logs.clone();
            let console = show(
                move || console_on.get(),
                move || console_drawer(c, all_logs, errors, warnings, &console_l, clear_f.clone()),
            );
            let status_l = l.clone();
            let toggle_l = l.clone();
            let console_button = {
                let i = Interaction::new();
                div()
                    .named("web-preview-console")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_expanded(move || Some(console_on.get()))
                    .aria_label(move || {
                        let (e, w) = (errors.get(), warnings.get());
                        let mut words = vec![toggle_l.console.clone()];
                        if e > 0 {
                            words.push(format!("{e} {}", if e == 1 { "error" } else { "errors" }));
                        }
                        if w > 0 {
                            words.push(format!("{w} {}", if w == 1 { "warning" } else { "warnings" }));
                        }
                        Some(words.join(", "))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .height(26.0)
                    .padding_x(8.0)
                    .radius(move || c.get().radius.sm)
                    .text_size(12.0)
                    .font_weight(500)
                    .icon_size(12.0)
                    .cursor(Cursor::Pointer)
                    .text_color(move || c.get().fg)
                    .background(move || (i.hovered() || console_on.get()).then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| co.set(!console_on.get_untracked()))
                    .child(icon(Icon::SquareTerminal).aria_hidden(true))
                    .child(text(l.console).aria_hidden(true))
                    .child(show(
                        move || errors.get() > 0,
                        move || {
                            div()
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(3.0)
                                .text_color(move || c.get().status.red.fg)
                                .child(icon(Icon::CircleX))
                                .child(text_bound(move || errors.get().to_string()).named("web-preview-errors"))
                        },
                    ))
                    .child(show(
                        move || warnings.get() > 0,
                        move || {
                            div()
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(3.0)
                                .text_color(move || c.get().fg_muted)
                                .child(icon(Icon::TriangleAlert))
                                .child(text_bound(move || warnings.get().to_string()))
                        },
                    ))
                    .child(
                        div()
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle)
                            .child(dynamic_view(
                                move || console_on.get(),
                                |on| icon(if *on { Icon::ChevronDown } else { Icon::ChevronUp }).into_element(),
                            )),
                    )
            };
            let footer = div()
                .named("web-preview-footer")
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .padding_x(6.0)
                .height(32.0)
                .flex_shrink(0.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(console_button)
                .child(
                    text_bound(move || {
                        if crash.with(Option::is_some) {
                            status_l.failed.clone()
                        } else if is_loading.get() {
                            status_l.loading.clone()
                        } else {
                            String::new()
                        }
                    })
                    .named("web-preview-status")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .padding_right(8.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                );
            div()
                .named("web-preview")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .size(pct(100.0))
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg)
                .child(toolbar)
                .child(stage)
                .child(console)
                .child(footer)
                .into_element()
        })
        .into_element()
    }
}

/// The console drawer: filters, the log, Clear.
fn console_drawer(
    c: ChatcnHandle,
    logs: Computed<Vec<WebPreviewLog>>,
    errors: Computed<usize>,
    warnings: Computed<usize>,
    l: &WebPreviewLabels,
    clear: Option<Callback<()>>,
) -> Div {
    let filter = Signal::new(Filter::All);
    let shown = Computed::new(move || {
        let f = filter.get();
        logs.with(|all| {
            all.iter()
                .enumerate()
                .filter(|(_, m)| match f {
                    Filter::All => true,
                    Filter::Errors => m.level == WebPreviewLogLevel::Error,
                    Filter::Warnings => m.level == WebPreviewLogLevel::Warn,
                })
                .map(|(i, _)| i)
                .collect::<Vec<usize>>()
        })
    });
    let chip = |f: Filter, name: &'static str, word: String, count: Option<Computed<usize>>| {
        let i = Interaction::new();
        div()
            .named(name)
            .interaction(i)
            .role(Role::Tab)
            .focusable()
            .aria_selected(move || Some(filter.get() == f))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(24.0)
            .padding_x(8.0)
            .radius(move || c.get().radius.sm)
            .text_size(12.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .text_color(move || {
                if filter.get() == f {
                    c.get().fg
                } else {
                    c.get().fg_muted
                }
            })
            .background(move || (filter.get() == f || i.hovered()).then(|| c.get().fill_hover))
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| filter.set(f))
            .child(text(word))
            .child(show(
                move || count.is_some(),
                move || {
                    text_bound(move || count.map_or(0, |n| n.get()).to_string())
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                },
            ))
    };
    let has_clear = clear.is_some();
    let clear_words = l.clear.clone();
    let empty_words = l.no_logs.clone();
    div()
        .named("web-preview-console-drawer")
        .role(Role::Region)
        .aria_label(l.console.clone())
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_shrink(0.0)
        .max_height(240.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg)
        .animation(console_in())
        .exit_animation(console_out())
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .padding(6.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    div()
                        .role(Role::TabList)
                        .display(Display::Flex)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .child(chip(Filter::All, "web-preview-filter-all", l.all.clone(), None))
                        .child(chip(
                            Filter::Errors,
                            "web-preview-filter-errors",
                            l.errors.clone(),
                            Some(errors),
                        ))
                        .child(chip(
                            Filter::Warnings,
                            "web-preview-filter-warnings",
                            l.warnings.clone(),
                            Some(warnings),
                        )),
                )
                .child(show(
                    move || has_clear,
                    move || {
                        let f = clear.clone();
                        let words = clear_words.clone();
                        icon_button(c, "web-preview-clear", 24.0, move || words.clone())
                            .on_click(move |_| call(f.as_ref(), ()))
                            .child(icon(Icon::Trash2))
                    },
                )),
        )
        .child(
            div()
                .named("web-preview-log")
                .role(Role::Log)
                .aria_label(l.console.clone())
                .aria_live(Live::Polite)
                .focusable()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .overflow(Overflow::Scroll)
                .min_height(0.0)
                .child(show(
                    move || shown.with(Vec::is_empty),
                    move || {
                        text(empty_words.clone())
                            .padding(12.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(each(
                    move || shown.get(),
                    |i| *i,
                    move |row| {
                        let i = row.key();
                        let item = move || logs.with(|l| l.get(i).cloned().unwrap_or_default());
                        log_row(c, item)
                    },
                )),
        )
}

/// One console row: the level's glyph and word (heard), the message, the time and the source.
fn log_row(c: ChatcnHandle, item: impl Fn() -> WebPreviewLog + Clone + 'static) -> Div {
    let (a, b, d, e, f) = (item.clone(), item.clone(), item.clone(), item.clone(), item);
    let level = Computed::new(move || a().level);
    div()
        .named("web-preview-log-row")
        .role(Role::ListItem)
        .aria_label(move || {
            let m = b();
            Some(format!("{}: {}", m.level.word(), m.message))
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_x(12.0)
        .padding_y(8.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .background(move || match level.get() {
            WebPreviewLogLevel::Error => Some(c.get().status.red.bg),
            _ => None,
        })
        .font_family(move || c.mono())
        .text_size(12.0)
        .icon_size(12.0)
        .child(
            div()
                .aria_hidden(true)
                .flex_shrink(0.0)
                .margin_top(2.0)
                .text_color(move || match level.get() {
                    WebPreviewLogLevel::Error => c.get().status.red.fg,
                    WebPreviewLogLevel::Warn => c.get().status.amber.fg,
                    _ => c.get().fg_subtle,
                })
                .child(dynamic_view(
                    move || level.get(),
                    |l| {
                        icon(match l {
                            WebPreviewLogLevel::Error => Icon::CircleX,
                            WebPreviewLogLevel::Warn => Icon::TriangleAlert,
                            WebPreviewLogLevel::Info => Icon::Info,
                            WebPreviewLogLevel::Log | WebPreviewLogLevel::Debug => Icon::ChevronRight,
                        })
                        .into_element()
                    },
                )),
        )
        .child(
            text_bound(move || d().message)
                .aria_hidden(true)
                .flex_grow(1.0)
                .min_width(0.0)
                .text_color(move || c.get().fg),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .flex_shrink(0.0)
                .text_size(11.5)
                .text_color(move || c.get().fg_subtle)
                .child(text_bound(move || e().timestamp.map(clock_time).unwrap_or_default()))
                .child(text_bound(move || f().source.unwrap_or_default())),
        )
}
