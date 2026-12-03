//! Computer view: what the agent's browser shows. An address bar with the page and a live status, the screen with
//! a cursor that glides to each action and a label for what it does, take over and hand back, and under it a
//! replay scrubber (a timeline slider and step thumbnails).
//!
//! Each frame is a picture of the screen and the action taken on it, at `x` and `y` from 0 to 1 from the top left.
//! The playhead follows new frames while live and lets go when you scrub back; scrubbing to the last frame (or
//! Back to live) follows again. Replay holds each frame `frame_duration`.
//!
//! Motion: the cursor glides over 450 ms; the label fades in as it nearly arrives; a click ring expands once over
//! 520 ms; frames crossfade over 200 ms over the previous one, so nothing flashes blank. Under reduced motion the
//! cursor jumps, the ring is skipped and only the fades remain. The cursor, label and ring are hidden from a
//! reader: the step line under the screen says the same.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    AriaCurrent, Bind, Calc, Callback, Computed, Div, DragPhase, Element, Icon, ImageSource, Key, KeyEvent, Live,
    Model, NamedKey, Role, Signal, ValueRange, clock, div, icon, image, text, text_bound,
};

use crate::motion;
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the browser session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ComputerViewStatus {
    /// Starting: no frames yet.
    #[default]
    Connecting,
    /// The agent drives.
    Live,
    /// The agent waits for you.
    Paused,
    /// You drive; the agent's cursor hides.
    User,
    /// The run is over: replay.
    Ended,
    /// The connection is lost.
    Error,
}

impl ComputerViewStatus {
    /// What the status next to the address says.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Live => "Live",
            Self::Paused => "Waiting for you",
            Self::User => "You are in control",
            Self::Ended => "Replay",
            Self::Error => "Disconnected",
        }
    }

    /// A session still running, whose playhead follows new frames.
    fn is_live(self) -> bool {
        matches!(self, Self::Live | Self::Paused | Self::User)
    }
}

/// What an action did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ComputerActionKind {
    /// A click (a ring expands where it lands).
    #[default]
    Click,
    /// Typing.
    Type,
    /// A scroll.
    Scroll,
    /// Going to an address.
    Navigate,
    /// A key press.
    Key,
    /// Waiting for the page.
    Wait,
}

impl ComputerActionKind {
    fn glyph(self) -> Icon {
        match self {
            Self::Click => glyphs::mouse_pointer(),
            Self::Type | Self::Key => glyphs::keyboard(),
            Self::Scroll => glyphs::arrow_down_up(),
            Self::Navigate => Icon::Globe,
            Self::Wait => Icon::Clock,
        }
    }
}

/// The action taken on a frame.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ComputerAction {
    /// What it did.
    pub kind: ComputerActionKind,
    /// What it reads: Click Sign in.
    pub label: String,
    /// Where, from 0 (left) to 1 (right).
    pub x: f32,
    /// Where, from 0 (top) to 1 (bottom).
    pub y: f32,
}

impl ComputerAction {
    /// Action `kind` reading `label` at (`x`, `y`), each from 0 to 1.
    #[must_use]
    pub fn new(kind: ComputerActionKind, label: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            kind,
            label: label.into(),
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
        }
    }
}

/// A picture of the screen: an image, or a view drawn at the screen's size.
#[derive(Clone)]
pub enum Screen {
    /// A screenshot, scaled to cover the screen.
    Image(ImageSource),
    /// A view, drawn at the screen's size (and at a thumbnail's, scaled down).
    View(Rc<dyn Fn() -> Element>),
}

impl Screen {
    /// A screenshot.
    #[must_use]
    pub fn image(source: ImageSource) -> Self {
        Self::Image(source)
    }

    /// A view `make` builds.
    #[must_use]
    pub fn view<E: IntoElement>(make: impl Fn() -> E + 'static) -> Self {
        Self::View(Rc::new(move || make().into_element()))
    }

    fn draw(&self) -> Element {
        match self {
            Self::Image(src) => image(src.clone()).width(pct(100.0)).height(pct(100.0)).into_element(),
            Self::View(make) => make(),
        }
    }
}

impl PartialEq for Screen {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Image(a), Self::Image(b)) => a == b,
            (Self::View(a), Self::View(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Image(_) => "Screen::Image",
            Self::View(_) => "Screen::View",
        })
    }
}

/// One frame of the session.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ComputerFrame {
    /// Its id.
    pub id: String,
    /// The page: `preview-482.palletapp.dev/login`.
    pub url: Option<String>,
    /// The screen.
    pub screen: Screen,
    /// A smaller picture for its thumbnail; the screen scaled down by default.
    pub thumbnail: Option<Screen>,
    /// What the agent did on it.
    pub action: Option<ComputerAction>,
    /// When, from the start of the run.
    pub at: Option<Duration>,
}

impl ComputerFrame {
    setters!(
        url: Option<String>,
        thumbnail: Option<Screen>,
        action: Option<ComputerAction>,
        at: Option<Duration>,
    );

    /// Frame `id` showing `screen`.
    #[must_use]
    pub fn new(id: impl Into<String>, screen: Screen) -> Self {
        Self {
            id: id.into(),
            url: None,
            screen,
            thumbnail: None,
            action: None,
            at: None,
        }
    }

    fn step_label(&self) -> String {
        self.action.as_ref().map(|a| a.label.clone()).unwrap_or_default()
    }
}

/// What the computer view shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ComputerViewProps {
    /// The frames so far.
    pub frames: Vec<ComputerFrame>,
    /// Where the session is.
    pub status: ComputerViewStatus,
    /// Why the agent waits, while paused.
    pub paused_reason: Option<String>,
    /// What went wrong and how to fix it, on error.
    pub error_text: Option<String>,
    /// How long replay holds a frame: 1.4 s.
    pub frame_duration: Duration,
    /// The timeline and its controls.
    pub show_scrubber: bool,
    /// The step thumbnails.
    pub show_thumbnails: bool,
    /// The screen's width over its height: 16 / 10.
    pub aspect_ratio: f32,
}

impl Default for ComputerViewProps {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            status: ComputerViewStatus::Connecting,
            paused_reason: None,
            error_text: None,
            frame_duration: Duration::from_millis(1400),
            show_scrubber: true,
            show_thumbnails: true,
            aspect_ratio: 1.6,
        }
    }
}

impl ComputerViewProps {
    setters!(
        frames: Vec<ComputerFrame>,
        status: ComputerViewStatus,
        paused_reason: Option<String>,
        error_text: Option<String>,
        frame_duration: Duration,
        show_scrubber: bool,
        show_thumbnails: bool,
        aspect_ratio: f32,
    );

    /// A view of `frames` at `status`.
    #[must_use]
    pub fn new(frames: Vec<ComputerFrame>, status: ComputerViewStatus) -> Self {
        Self {
            frames,
            status,
            ..Self::default()
        }
    }
}

/// The index no one set: follow the last frame.
const FOLLOW: usize = usize::MAX;

/// A computer view being built.
#[must_use]
pub struct ComputerView {
    props: gui::value::Value<ComputerViewProps>,
    index: Bind<usize>,
    on_take_over: Option<Callback<()>>,
    on_hand_back: Option<Callback<()>>,
    on_reconnect: Option<Callback<()>>,
    live: Option<Rc<dyn Fn() -> Element>>,
}

/// A computer view on `props` (a value, or a closure that reads them).
pub fn computer_view<M>(props: impl IntoValue<ComputerViewProps, M>) -> ComputerView {
    ComputerView {
        props: props.into_value(),
        index: Bind::default_value(FOLLOW),
        on_take_over: None,
        on_hand_back: None,
        on_reconnect: None,
        live: None,
    }
}

impl ComputerView {
    /// Keep the playhead (a frame's index) in `model`.
    pub fn index_model(mut self, model: impl Into<Model<usize>>) -> Self {
        self.index = self.index.with_model(model);
        self
    }

    /// Show frame `index` (the caller keeps it through `on_index_change`).
    pub fn index<M>(mut self, index: impl IntoValue<usize, M>) -> Self {
        self.index = self.index.with_value(index);
        self
    }

    /// Start at frame `index`, kept here; the last frame, following, by default.
    pub fn default_index(mut self, index: usize) -> Self {
        self.index = self.index.with_default(index);
        self
    }

    /// Hears the playhead move.
    pub fn on_index_change(mut self, f: impl Into<Callback<usize>>) -> Self {
        self.index = self.index.on_change(f);
        self
    }

    /// Hears Take over, which shows while this is set.
    pub fn on_take_over(mut self, f: impl Fn() + 'static) -> Self {
        self.on_take_over = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears Hand back, which shows while this is set.
    pub fn on_hand_back(mut self, f: impl Fn() + 'static) -> Self {
        self.on_hand_back = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears Reconnect, which shows while this is set.
    pub fn on_reconnect(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reconnect = Some(Callback::new(move |()| f()));
        self
    }

    /// Draw `make` in place of the frames while the session runs and the playhead follows it: a live view, under
    /// the same cursor, labels and timeline.
    pub fn live_view<E: IntoElement>(mut self, make: impl Fn() -> E + 'static) -> Self {
        self.live = Some(Rc::new(move || make().into_element()));
        self
    }
}

/// The view's state. `Copy`.
#[derive(Clone, Copy)]
struct View {
    c: ChatcnHandle,
    data: Computed<ComputerViewProps>,
    /// The playhead as the caller sees it: a frame's index. Controlled, it is the playhead; the view only asks to
    /// move it.
    index: once::UseModel<usize>,
    /// Uncontrolled, the playhead itself: the frame held (its id, and its index when held, for when it goes), or
    /// none while it follows the last frame. Frames added or removed before it don't move it.
    pin: Signal<Option<(String, usize)>>,
    /// The id of the frame shown before the current one, kept under it while the new one fades in.
    under: Signal<Option<String>>,
    playing: Signal<bool>,
    /// The replay's one pending timer, cancelled on pause.
    timer: Signal<Option<clock::TimerId>>,
    take_over: Signal<Option<Callback<()>>>,
    hand_back: Signal<Option<Callback<()>>>,
    reconnect: Signal<Option<Callback<()>>>,
    scope: gui::Scope,
}

impl View {
    fn len(self) -> usize {
        self.data.with(|p| p.frames.len())
    }

    fn status(self) -> ComputerViewStatus {
        self.data.with(|p| p.status)
    }

    /// The index of the frame shown (tracked), within the frames: controlled, the caller's index; else the frame
    /// held (where it was, clamped, once it is gone), or the last while following.
    fn at(self) -> Option<usize> {
        let last = self.len().checked_sub(1)?;
        if self.index.is_controlled() {
            return Some(self.index.get().unwrap_or(FOLLOW).min(last));
        }
        Some(self.pin.with(|pin| {
            match pin {
                None => last,
                Some((id, was)) => self
                    .data
                    .with(|p| p.frames.iter().position(|f| f.id == *id))
                    .unwrap_or_else(|| (*was).min(last)),
            }
        }))
    }

    /// The playhead follows new frames: uncontrolled, while it holds none; controlled, while it is on the last.
    fn following(self) -> bool {
        if self.index.is_controlled() {
            self.at().is_some_and(|i| i.saturating_add(1) >= self.len())
        } else {
            self.pin.with(Option::is_none)
        }
    }

    fn frame(self) -> Option<ComputerFrame> {
        let at = self.at()?;
        self.data.with(|p| p.frames.get(at).cloned())
    }

    /// The id of the frame shown (tracked).
    fn frame_id(self) -> Option<String> {
        let at = self.at()?;
        self.data.with(|p| p.frames.get(at).map(|f| f.id.clone()))
    }

    /// Move the playhead to `to`. Uncontrolled, the last frame of a running session follows again and any other
    /// is held by its id; controlled, the caller hears the request and decides.
    fn seek(self, to: usize) {
        let n = gui::untrack(|| self.len());
        let Some(last) = n.checked_sub(1) else { return };
        let to = to.min(last);
        // The frame left shows under the new one while it fades in.
        let before = gui::untrack(|| self.frame_id());
        if gui::untrack(|| self.at()) != Some(to) {
            self.under.set(before);
        }
        if !self.index.is_controlled() {
            let follow = to == last && gui::untrack(|| self.status().is_live());
            let pin = if follow {
                None
            } else {
                self.data
                    .with_untracked(|p| p.frames.get(to).map(|f| (f.id.clone(), to)))
            };
            self.pin.set(pin);
        }
        self.index.set(to);
    }

    fn step_by(self, delta: isize) {
        let Some(at) = gui::untrack(|| self.at()) else { return };
        self.seek(at.saturating_add_signed(delta));
    }

    fn call(cb: Signal<Option<Callback<()>>>) {
        if let Some(f) = cb.get_untracked() {
            let _ = f.call(());
        }
    }

    /// Play or pause the replay; playing from the last frame starts over.
    fn toggle_play(self) {
        if self.playing.get_untracked() {
            self.stop();
            return;
        }
        let n = gui::untrack(|| self.len());
        if n < 2 {
            return;
        }
        if gui::untrack(|| self.at()) == Some(n.saturating_sub(1)) {
            self.seek(0);
        }
        self.playing.set(true);
        self.tick();
    }

    /// After a frame's hold, the next frame, until the last.
    fn tick(self) {
        if !self.scope.is_alive() {
            return;
        }
        self.cancel_timer();
        let hold = gui::untrack(|| self.data.with(|p| p.frame_duration));
        let id = self.scope.run(|| {
            clock::after(hold, move || {
                self.timer.set(None);
                if !self.playing.get_untracked() {
                    return;
                }
                let (at, n) = gui::untrack(|| (self.at(), self.len()));
                match at {
                    Some(i) if i.saturating_add(1) < n => {
                        self.seek(i.saturating_add(1));
                        if i.saturating_add(2) < n {
                            self.tick();
                        } else {
                            self.playing.set(false);
                        }
                    }
                    _ => self.playing.set(false),
                }
            })
        });
        self.timer.set(Some(id));
    }

    /// Pause the replay: its pending timer goes with it, so a later Play starts a full hold.
    fn stop(self) {
        self.cancel_timer();
        self.playing.set(false);
    }

    fn cancel_timer(self) {
        if let Some(id) = self.timer.get_untracked() {
            clock::cancel(id);
            self.timer.set(None);
        }
    }
}

impl IntoElement for ComputerView {
    fn into_element(self) -> Element {
        let Self {
            props,
            index,
            on_take_over,
            on_hand_back,
            on_reconnect,
            live,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let index = once::use_model(index);
            let v = View {
                c,
                data,
                index,
                // The default index names a frame by where it starts; from then on it is held by its id.
                pin: Signal::new(match index.get_untracked() {
                    Some(i) if i != FOLLOW && !index.is_controlled() => data.with_untracked(|p| {
                        let last = p.frames.len().saturating_sub(1);
                        p.frames.get(i.min(last)).map(|f| (f.id.clone(), i.min(last)))
                    }),
                    _ => None,
                }),
                under: Signal::new(None),
                playing: Signal::new(false),
                timer: Signal::new(None),
                take_over: Signal::new(on_take_over),
                hand_back: Signal::new(on_hand_back),
                reconnect: Signal::new(on_reconnect),
                scope: gui::Scope::new(),
            };
            // Uncontrolled, the caller hears where the held frame is as frames come and go.
            let _told = gui::watch(
                move || v.at(),
                move |at, _| {
                    if let Some(at) = *at
                        && !v.index.is_controlled()
                    {
                        v.index.set(at);
                    }
                },
            );
            // Controlled, a playhead on the last frame of a running session asks to stay on the last as frames
            // arrive; the caller decides.
            let _follow = gui::watch(
                move || v.len(),
                move |n, was| {
                    let on_last = gui::untrack(|| v.index.get()).is_some_and(|i| i.saturating_add(1) >= *was);
                    if v.index.is_controlled() && *n > *was && on_last && gui::untrack(|| v.status().is_live()) {
                        v.index.set(n.saturating_sub(1));
                    }
                },
            );
            let frames = move || v.len() > 0 && v.status() != ComputerViewStatus::Connecting;
            div()
                .named("computer-view")
                .role(Role::Region)
                .aria_label("Agent's browser")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(address_bar(v))
                .child(screen(v, live.clone()))
                .child(show(
                    move || frames() && data.with(|p| p.show_scrubber),
                    move || scrubber(v),
                ))
                .child(show(
                    move || frames() && data.with(|p| p.show_thumbnails),
                    move || thumbnails(v),
                ))
        })
        .into_element()
    }
}

/// The address (host, then path), the live status and Take over, Hand back or Back to live.
fn address_bar(v: View) -> Div {
    let c = v.c;
    let url = move || v.frame().and_then(|f| f.url);
    let connecting = move || v.status() == ComputerViewStatus::Connecting;
    let said = move || v.status().label().to_owned();
    div()
        .named("computer-view-address-bar")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .height(48.0)
        .padding_x(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .height(32.0)
                .padding_x(10.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().inset)
                .font_family(move || c.mono())
                .text_size(13.0)
                .nowrap(true)
                .child(
                    div()
                        .aria_hidden(true)
                        .icon_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(glyphs::lock())),
                )
                .child(
                    div()
                        .named("computer-view-url")
                        .display(Display::Flex)
                        .min_width(0.0)
                        .overflow(Overflow::Hidden)
                        .child(
                            text_bound(move || {
                                if connecting() {
                                    "Starting the browser\u{2026}".to_owned()
                                } else {
                                    url().map(|u| split(&u).0).unwrap_or_default()
                                }
                            })
                            .flex_shrink(0.0)
                            .text_color(move || if connecting() { c.get().fg_muted } else { c.get().fg }),
                        )
                        .child(
                            text_bound(move || url().map(|u| split(&u).1).unwrap_or_default())
                                .truncate(true)
                                .min_width(0.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                ),
        )
        .child(
            div()
                .named("computer-view-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(move || Some(said()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .flex_shrink(0.0)
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || v.status(),
                    move |s: &ComputerViewStatus| status_mark(c, *s),
                ))
                .child(text_bound(said)),
        )
        .child(show(
            move || v.status().is_live() && !v.following() && v.len() > 0,
            move || {
                act(c, "computer-view-back-to-live", Tone::Quiet, || false)
                    .child(text("Back to live"))
                    .on_click(move |_| v.seek(usize::MAX))
            },
        ))
        .child(show(
            move || {
                matches!(v.status(), ComputerViewStatus::Live | ComputerViewStatus::Paused)
                    && v.take_over.with(Option::is_some)
            },
            move || take_over_button(v, "computer-view-take-over"),
        ))
        .child(show(
            move || v.status() == ComputerViewStatus::User && v.hand_back.with(Option::is_some),
            move || {
                act(c, "computer-view-hand-back", Tone::Solid, || false)
                    .child(icon(glyphs::monitor_play()))
                    .child(text("Hand back"))
                    .on_click(move |_| View::call(v.hand_back))
            },
        ))
}

fn take_over_button(v: View, name: &'static str) -> Div {
    let paused = move || v.status() == ComputerViewStatus::Paused;
    act(v.c, name, Tone::Outline, || false)
        .background(move || paused().then(|| v.c.get().fg))
        .text_color(move || if paused() { v.c.get().bg } else { v.c.get().fg })
        .child(icon(crate::icons::hand()))
        .child(text("Take over"))
        .on_click(move |_| View::call(v.take_over))
}

/// Frame `id`, untracked (a view keyed by the id reads it once).
fn by_id(v: View, id: &str) -> Option<ComputerFrame> {
    v.data.with_untracked(|p| p.frames.iter().find(|f| f.id == id).cloned())
}

/// The host and the path of `url`.
fn split(url: &str) -> (String, String) {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    let (host, path) = bare.split_at(bare.find('/').unwrap_or(bare.len()));
    (host.to_owned(), path.to_owned())
}

/// The mark before the status word: a spinner while connecting, a static dot while live.
fn status_mark(c: ChatcnHandle, s: ComputerViewStatus) -> Div {
    let mark = div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .icon_size(14.0);
    match s {
        ComputerViewStatus::Connecting => mark.child(shadcn::spinner().size(14.0)),
        ComputerViewStatus::Live => mark.child(div().size(6.0).radius(3.0).background(move || c.get().fg)),
        _ => mark,
    }
}

/// The screen: the frame (over the one before while it fades in) or the live view, the cursor, and the state's
/// overlay.
fn screen(v: View, live: Option<Rc<dyn Fn() -> Element>>) -> Div {
    let c = v.c;
    let connecting = move || v.status() == ComputerViewStatus::Connecting;
    let has_live = live.is_some();
    let live_now = move || has_live && v.status().is_live() && v.following();
    div()
        .named("computer-view-screen")
        .position(Position::Relative)
        .width(pct(100.0))
        .aspect_ratio(move || v.data.with(|p| p.aspect_ratio))
        .overflow(Overflow::Hidden)
        .background(move || c.get().bg)
        .child(show(connecting, move || connecting_state(c)))
        .child(show(
            move || !connecting() && !live_now(),
            move || {
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .child(dynamic_view(
                        move || v.under.get().filter(|u| Some(u) != v.frame_id().as_ref()),
                        move |u: &Option<String>| {
                            let shot = u.as_ref().and_then(|u| by_id(v, u));
                            layer().when_some(shot, |d, f| d.child(f.screen.draw()))
                        },
                    ))
                    .child(dynamic_view(
                        move || v.frame_id(),
                        move |id: &Option<String>| {
                            let shot = id.as_ref().and_then(|i| by_id(v, i));
                            let fade = gui::untrack(|| v.under.get()).is_some();
                            layer()
                                .named("computer-view-frame")
                                .when(fade, |d| d.animation(motion::fade_in(motion::DISCLOSE)))
                                .when_some(shot, |d, f| d.child(f.screen.draw()))
                        },
                    ))
            },
        ))
        .when_some(live, |d, make| d.child(show(live_now, move || layer().child(make()))))
        .child(show(
            move || {
                matches!(
                    v.status(),
                    ComputerViewStatus::Live | ComputerViewStatus::Paused | ComputerViewStatus::Ended
                ) && v.frame().is_some_and(|f| f.action.is_some())
            },
            move || cursor(v),
        ))
        .child(show(
            move || v.status() == ComputerViewStatus::Paused,
            move || paused_state(v),
        ))
        .child(show(
            move || v.status() == ComputerViewStatus::User,
            move || user_state(c),
        ))
        .child(show(
            move || v.status() == ComputerViewStatus::Error,
            move || error_state(v),
        ))
}

fn layer() -> Div {
    div().position(Position::Absolute).inset(0.0).overflow(Overflow::Hidden)
}

fn connecting_state(c: ChatcnHandle) -> Div {
    layer()
        .named("computer-view-connecting")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(12.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(div().aria_hidden(true).child(shadcn::spinner().size(16.0)))
        .child(text("Connecting to the browser\u{2026}"))
}

/// The agent's cursor gliding to the action, its label fading in on arrival, and a click's ring.
fn cursor(v: View) -> Div {
    let c = v.c;
    let action = move || v.frame().and_then(|f| f.action).unwrap_or_default();
    let (a1, a2) = (action, action);
    let reduced = motion::reduced();
    layer()
        .named("computer-view-cursor")
        .aria_hidden(true)
        .pass_through()
        .overflow(Overflow::Visible)
        .translate_x(move || Calc::fraction(a1().x))
        .translate_y(move || Calc::fraction(a2().y))
        .when(!reduced, |d| {
            d.transition(Properties::TRANSFORM)
                .duration_ms(450.0)
                .ease(motion::EASE_IN_OUT)
        })
        .child(
            div()
                .position(Position::Absolute)
                .left(-2.0)
                .top(-2.0)
                .icon_size(18.0)
                .text_color(move || c.get().fg)
                .child(icon(glyphs::mouse_pointer())),
        )
        .child(dynamic_view(
            move || v.frame().map(|f| f.id).unwrap_or_default(),
            move |_: &String| {
                let a = gui::untrack(action);
                let ring = a.kind == ComputerActionKind::Click && !motion::reduced();
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .when(ring, |d| d.child(click_ring(c)))
                    .child(
                        div()
                            .named("computer-view-action")
                            .position(Position::Absolute)
                            .left(14.0)
                            .top(14.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .height(26.0)
                            .padding_x(8.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().fg)
                            .text_color(move || c.get().bg)
                            .text_size(13.0)
                            .font_weight(500)
                            .icon_size(12.0)
                            .nowrap(true)
                            .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                            .animation(arrive())
                            .child(icon(a.kind.glyph()))
                            .child(text(a.label)),
                    )
            },
        ))
}

/// The label waits until the cursor has nearly arrived, then fades in.
fn arrive() -> gui::Animation {
    let hidden = Pose::default().opacity(Some(0.0));
    if motion::reduced() {
        return motion::fade_in(motion::FAST);
    }
    gui::Animation::new(
        vec![Keyframe::new(0.0, hidden), Keyframe::new(0.6, hidden)],
        0.55,
        motion::EASE_OUT,
    )
}

/// A ring that expands once where a click lands, 520 ms.
fn click_ring(c: ChatcnHandle) -> Div {
    let to = Pose::default().opacity(Some(0.0)).scale(Some(2.4));
    let from = Pose::default().opacity(Some(0.0)).scale(Some(0.4));
    div()
        .named("computer-view-click-ring")
        .position(Position::Absolute)
        .left(-12.0)
        .top(-12.0)
        .size(24.0)
        .radius(12.0)
        .border(2.0)
        .border_color(move || c.get().fg)
        .opacity(0.0)
        .animation(gui::Animation::new(
            vec![
                Keyframe::new(0.0, from),
                Keyframe::new(0.15, Pose::default().opacity(Some(0.8)).scale(Some(0.6))),
                Keyframe::new(1.0, to),
            ],
            0.52,
            motion::EASE_OUT,
        ))
}

/// Paused: the screen dims and a card says why, with Take over.
fn paused_state(v: View) -> Div {
    let c = v.c;
    layer()
        .named("computer-view-paused")
        .display(Display::Flex)
        .align_items(Align::End)
        .justify_content(Justify::Center)
        .padding(24.0)
        .background(move || c.get().bg.opacity(0.55))
        .animation(motion::fade_in(motion::DISCLOSE))
        .child(
            div()
                .role(Role::Note)
                .aria_label("The agent needs you")
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(12.0)
                .width(pct(100.0))
                .max_width(400.0)
                .padding(16.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().surface)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                .child(
                    div()
                        .aria_hidden(true)
                        .padding_top(2.0)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_muted)
                        .child(icon(glyphs::pause())),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(text("The agent needs you").text_size(14.0).font_weight(500))
                        .child(show(
                            move || v.data.with(|p| p.paused_reason.is_some()),
                            move || {
                                text_bound(move || v.data.with(|p| p.paused_reason.clone().unwrap_or_default()))
                                    .named("computer-view-paused-reason")
                                    .text_size(13.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(show(
                            move || v.take_over.with(Option::is_some),
                            move || take_over_button(v, "computer-view-paused-take-over"),
                        )),
                ),
        )
}

/// You drive: an inset ink ring (on the screen) and a pill saying screenshots wait.
fn user_state(c: ChatcnHandle) -> Div {
    layer()
        .named("computer-view-user")
        .pass_through()
        .border(2.0)
        .border_color(move || c.get().fg)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .padding_top(12.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(30.0)
                .padding_x(12.0)
                .radius(999.0)
                .background(move || c.get().fg)
                .text_color(move || c.get().bg)
                .text_size(13.0)
                .font_weight(500)
                .icon_size(12.0)
                .animation(motion::enter(motion::DISCLOSE))
                .child(div().aria_hidden(true).child(icon(glyphs::mouse_pointer())))
                .child(text("You are in control. Screenshots are paused.")),
        )
}

/// The connection is lost: what to do, and Reconnect.
fn error_state(v: View) -> Div {
    let c = v.c;
    layer()
        .named("computer-view-error")
        .role(Role::Alert)
        .aria_label("Lost the connection to the browser")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(8.0)
        .padding(24.0)
        .background(move || c.get().bg.opacity(0.82))
        .child(
            div()
                .aria_hidden(true)
                .icon_size(16.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleX)),
        )
        .child(
            text("Lost the connection to the browser")
                .text_size(14.0)
                .font_weight(500),
        )
        .child(show(
            move || v.data.with(|p| p.error_text.is_some()),
            move || {
                text_bound(move || v.data.with(|p| p.error_text.clone().unwrap_or_default()))
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || v.reconnect.with(Option::is_some),
            move || {
                act(c, "computer-view-reconnect", Tone::Outline, || false)
                    .margin_top(4.0)
                    .child(text("Reconnect"))
                    .on_click(move |_| View::call(v.reconnect))
            },
        ))
}

/// `x` as a float for a position (counts past 65 535 stay at it).
fn small(x: usize) -> f32 {
    f32::from(u16::try_from(x).unwrap_or(u16::MAX))
}

/// `x` as a value a reader is told.
fn exact(x: usize) -> f64 {
    f64::from(u32::try_from(x).unwrap_or(u32::MAX))
}

/// Where step `at` of `n` sits along the timeline, from 0 to 1.
fn ratio(at: usize, n: usize) -> f32 {
    let span = n.saturating_sub(1);
    if span == 0 { 0.0 } else { small(at) / small(span) }
}

/// "m:ss".
fn clock_text(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// Play, step back and on, the step line and time, and the timeline.
fn scrubber(v: View) -> Div {
    let c = v.c;
    let step = move || v.at().map_or(0, |i| i.saturating_add(1));
    let label = move || v.frame().map(|f| f.step_label()).unwrap_or_default();
    let times = move || {
        v.data.with(|p| {
            let first = p.frames.first().and_then(|f| f.at)?;
            let last = p.frames.last().and_then(|f| f.at)?;
            let now = v.at().and_then(|i| p.frames.get(i)).and_then(|f| f.at)?;
            Some(format!(
                "{} / {}",
                clock_text(now.saturating_sub(first)),
                clock_text(last.saturating_sub(first))
            ))
        })
    };
    let control = move |name: &'static str, glyph: Icon, said: &'static str, off: Rc<dyn Fn() -> bool>| {
        let dim = off.clone();
        act(c, name, Tone::Quiet, || false)
            .size(28.0)
            .padding_x(0.0)
            .icon_size(14.0)
            .aria_label(said)
            .disabled(move || off())
            .opacity(move || if dim() { 0.4 } else { 1.0 })
            .child(icon(glyph))
    };
    let first = Rc::new(move || v.at().is_none_or(|i| i == 0));
    let last = Rc::new(move || v.at().is_none_or(|i| i.saturating_add(1) >= v.len()));
    div()
        .named("computer-view-scrubber")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_x(12.0)
        .padding_top(8.0)
        .padding_bottom(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .text_size(13.0)
                .child(
                    act(c, "computer-view-play", Tone::Quiet, || false)
                        .size(28.0)
                        .padding_x(0.0)
                        .icon_size(14.0)
                        .aria_label(move || Some(if v.playing.get() { "Pause" } else { "Play" }.to_owned()))
                        .child(dynamic_view(
                            move || v.playing.get(),
                            |on: &bool| icon(if *on { glyphs::pause() } else { glyphs::play() }),
                        ))
                        .on_click(move |_| v.toggle_play()),
                )
                .child(
                    control("computer-view-previous", glyphs::skip_back(), "Previous step", first)
                        .on_click(move |_| v.step_by(-1)),
                )
                .child(
                    control("computer-view-next", glyphs::skip_forward(), "Next step", last)
                        .on_click(move |_| v.step_by(1)),
                )
                .child(
                    div()
                        .named("computer-view-step")
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(4.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .margin_left(6.0)
                        .nowrap(true)
                        .child(text_bound(move || format!("Step {}", step())).font_weight(500))
                        .child(text_bound(move || format!("of {}", v.len())).text_color(move || c.get().fg_muted))
                        .child(
                            text_bound(label)
                                .truncate(true)
                                .min_width(0.0)
                                .margin_left(6.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(
                    text_bound(move || times().unwrap_or_default())
                        .named("computer-view-time")
                        .flex_shrink(0.0)
                        .tabular_nums(true)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(timeline(v))
}

/// The timeline: a slider over the steps, its value read as "Step 4 of 12: Click Sign in".
fn timeline(v: View) -> Div {
    let c = v.c;
    let i = Interaction::new();
    let fraction = move || v.at().map_or(0.0, |at| ratio(at, v.len()));
    let key = move |ev: &KeyEvent| {
        if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowDown) {
            v.step_by(-1);
        } else if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowUp) {
            v.step_by(1);
        } else if ev.is(NamedKey::Home) {
            v.seek(0);
        } else if ev.is(NamedKey::End) {
            v.seek(usize::MAX);
        } else if ev.is(NamedKey::PageUp) {
            v.step_by(-5);
        } else if ev.is(NamedKey::PageDown) {
            v.step_by(5);
        } else if ev.is(NamedKey::Space) || matches!(&ev.key, Key::Character(k) if k.eq_ignore_ascii_case("k")) {
            v.toggle_play();
        } else {
            return false;
        }
        true
    };
    div()
        .named("computer-view-timeline")
        .role(Role::Slider)
        .interaction(i)
        .focusable()
        .aria_label("Replay timeline")
        .aria_value_range(move || {
            let n = v.len();
            let at = v.at().map_or(0, |i| i.saturating_add(1));
            let label = v.frame().map(|f| f.step_label()).unwrap_or_default();
            let words = if label.is_empty() {
                format!("Step {at} of {n}")
            } else {
                format!("Step {at} of {n}: {label}")
            };
            ValueRange::default()
                .min(1.0)
                .max(exact(n.max(1)))
                .now(Some(exact(at)))
                .text(Some(words))
        })
        .position(Position::Relative)
        .height(20.0)
        .margin_x(4.0)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_key_down(key)
        .on_drag(move |ev| {
            if ev.phase == DragPhase::Cancel {
                return;
            }
            let n = gui::untrack(|| v.len());
            let b = ev.bounds;
            if n == 0 || b.width <= 0.0 {
                return;
            }
            let f = ((ev.x - b.x) / b.width).clamp(0.0, 1.0);
            // The step whose tick is nearest the pointer.
            let to = (0..n)
                .min_by(|a, b| (ratio(*a, n) - f).abs().total_cmp(&(ratio(*b, n) - f).abs()))
                .unwrap_or(0);
            v.stop();
            v.seek(to);
        })
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .top(9.0)
                .height(2.0)
                .radius(1.0)
                .background(move || c.get().border_strong)
                .child(
                    div()
                        .named("computer-view-timeline-fill")
                        .height(pct(100.0))
                        .width(move || pct(fraction() * 100.0))
                        .radius(1.0)
                        .background(move || c.get().fg),
                ),
        )
        .child(dynamic_view(
            move || v.len(),
            move |n: &usize| {
                (0..*n).fold(layer().pass_through().overflow(Overflow::Visible), move |d, k| {
                    let at = ratio(k, *n) * 100.0;
                    d.child(
                        div()
                            .position(Position::Absolute)
                            .left(pct(at))
                            .top(6.0)
                            .width(1.0)
                            .height(8.0)
                            .background(move || c.get().fg_subtle),
                    )
                })
            },
        ))
        .child(
            div()
                .named("computer-view-playhead")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(move || pct(fraction() * 100.0))
                .top(3.0)
                .margin_left(-1.0)
                .width(2.0)
                .height(14.0)
                .radius(1.0)
                .background(move || c.get().fg)
                .pass_through(),
        )
}

/// A frame as a thumbnail holds it. Two are the same row value when their id, address, action and time match: a
/// screen is a picture whose identity is its frame's id (a props closure that builds its frames again makes new
/// views for the same pictures), so the thumbnail draws the screen its frame first had.
#[derive(Clone, Debug)]
struct Listed(ComputerFrame);

impl PartialEq for Listed {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&self.0, &other.0);
        a.id == b.id && a.url == b.url && a.action == b.action && a.at == b.at
    }
}

impl Eq for Listed {}

/// The width a view screen is drawn at for a thumbnail, before it is scaled down.
const THUMB_SOURCE: f32 = 768.0;
/// A thumbnail's width.
const THUMB: f32 = 108.0;

/// One button per step, the current one marked.
fn thumbnails(v: View) -> Div {
    div()
        .named("computer-view-thumbnails")
        .display(Display::Flex)
        .gap(8.0)
        .padding_x(12.0)
        .padding_bottom(12.0)
        .overflow_x(Overflow::Scroll)
        .child(each(
            move || {
                v.data
                    .with(|p| p.frames.iter().cloned().map(Listed).collect::<Vec<_>>())
            },
            |f: &Listed| f.0.id.clone(),
            move |row| once::component(move || thumbnail(v, row)).into_element(),
        ))
}

fn thumbnail(v: View, row: Row<Listed, String>) -> Div {
    let c = v.c;
    let id = Signal::new(row.key());
    let place = move || id.with(|k| v.data.with(|p| p.frames.iter().position(|f| f.id == *k)));
    let here = move || place().is_some_and(|k| v.at() == Some(k));
    let label = move || row.with_item(|f| f.0.step_label());
    let i = Interaction::new();
    let ratio = gui::untrack(|| v.data.with(|p| p.aspect_ratio)).max(0.1);
    let shot = row.item_untracked().0;
    let picture = match (shot.thumbnail, shot.screen) {
        (Some(t), _) => layer().child(t.draw()),
        (None, Screen::Image(src)) => layer().child(Screen::Image(src).draw()),
        (None, view @ Screen::View(_)) => layer().child(
            div()
                .width(THUMB_SOURCE)
                .height(THUMB_SOURCE / ratio)
                .origin(gui::Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                .scale(THUMB / THUMB_SOURCE)
                .pass_through()
                .child(view.draw()),
        ),
    };
    div()
        .named("computer-view-thumb")
        .role(Role::Button)
        .interaction(i)
        .focusable()
        .aria_label(move || {
            Some(format!(
                "Step {}: {}",
                place().map_or(0, |k| k.saturating_add(1)),
                label()
            ))
        })
        .aria_current(move || here().then_some(AriaCurrent::Step))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .flex_shrink(0.0)
        .width(THUMB)
        .cursor(Cursor::Pointer)
        .on_click(move |_| {
            if let Some(k) = gui::untrack(place) {
                v.stop();
                v.seek(k);
            }
        })
        .child(
            div()
                .position(Position::Relative)
                .width(THUMB)
                .height(THUMB / ratio)
                .radius(move || c.get().radius.sm)
                .overflow(Overflow::Hidden)
                .border(1.0)
                .border_color(move || if here() { c.get().fg_subtle } else { c.get().border })
                .background(move || c.get().bg)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .child(picture.aria_hidden(true).pass_through()),
        )
        .child(
            div()
                .display(Display::Flex)
                .gap(6.0)
                .min_width(0.0)
                .text_size(12.0)
                .nowrap(true)
                .text_color(move || if here() { c.get().fg } else { c.get().fg_muted })
                .child(
                    text_bound(move || place().map_or(0, |k| k.saturating_add(1)).to_string())
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(text_bound(label).truncate(true).min_width(0.0)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_splits_into_host_and_path() {
        assert_eq!(
            split("https://preview-482.palletapp.dev/login"),
            ("preview-482.palletapp.dev".to_owned(), "/login".to_owned())
        );
        assert_eq!(split("linear.app"), ("linear.app".to_owned(), String::new()));
        assert_eq!(clock_text(Duration::from_secs(63)), "1:03");
    }
}
