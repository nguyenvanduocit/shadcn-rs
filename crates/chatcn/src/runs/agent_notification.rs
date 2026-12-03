//! Agent notifications: toasts for a run that needs your input, finished or failed (and plain info), that stack,
//! fan out on hover and swipe away. [`agent_notification`] is one card; [`AgentNotifier`] holds the stack (made
//! once near the root, `Copy`, given to descendants), shows its viewport and raises notices from anywhere with
//! [`AgentNotifier::notify`]. A notice with an id already shown updates in place.
//!
//! Needs input stays until handled; done leaves after 6 s, failed after 8 s, info after 6 s. Every timer pauses
//! while the stack is hovered or holds focus, and while the window is not focused. Alt+T moves focus to the stack;
//! Tab reaches each action and Dismiss, and Escape on a card dismisses it. An action dismisses its card.
//!
//! Needs input is an `alert`; the others are `status`. Cards enter with a rise and fade over 400 ms, stack 14 px
//! apart at 5 % less scale each, and fan out on hover; under reduced motion only opacity changes. A swipe is
//! the toaster's (`primitives::toast`): it tracks the pointer and dismisses past its threshold.

use std::time::Duration;

use gui::component::{each, once};
use gui::events::{Key, Modifiers};
use gui::layout::engine::{Anchor, Edge, Offset};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::{Animation, Callback, Div, Element, Icon, Positioning, Role, Signal, deferred, div, icon, text};
use primitives::toast::{
    Announcement, Hotkey, Lifetime, Sensitivity, ShowOptions, Spoken, ToastId, Toaster, ToasterOptions,
};

use crate::motion;
use crate::runs::parts::{Tone, act};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a notice is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentNoticeKind {
    /// A run waits for you: it stays until handled.
    NeedsInput,
    /// A run finished.
    Done,
    /// A run failed.
    Failed,
    /// Anything else worth knowing.
    #[default]
    Info,
}

impl AgentNoticeKind {
    /// How long a notice of this kind stays when it says nothing else: needs input until handled.
    #[must_use]
    pub const fn lifetime(self) -> Option<Duration> {
        match self {
            Self::NeedsInput => None,
            Self::Done | Self::Info => Some(Duration::from_secs(6)),
            Self::Failed => Some(Duration::from_secs(8)),
        }
    }
}

/// How long a notice stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum NoticeLifetime {
    /// Its kind's ([`AgentNoticeKind::lifetime`]).
    #[default]
    Kind,
    /// This long.
    For(Duration),
    /// Until dismissed.
    Stays,
}

/// A button on a notice: clicking it runs `on_click` and dismisses the notice.
#[derive(Clone, Debug, PartialEq)]
pub struct NoticeAction {
    /// Its words: Review.
    pub label: String,
    /// What it does.
    pub on_click: Callback<()>,
}

impl NoticeAction {
    /// `label`, doing `f`.
    #[must_use]
    pub fn new(label: impl Into<String>, f: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            on_click: Callback::new(move |()| f()),
        }
    }
}

/// One notice.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AgentNotice {
    /// Its id: a notice shown again with the same id updates in place.
    pub id: Option<String>,
    /// What it is about.
    pub kind: AgentNoticeKind,
    /// Its title: Needs your input.
    pub title: String,
    /// One or two lines under it (clamped to two).
    pub description: Option<String>,
    /// The run it is about, set small in mono.
    pub run: Option<String>,
    /// Its main action.
    pub action: Option<NoticeAction>,
    /// A quieter second action.
    pub secondary_action: Option<NoticeAction>,
    /// How long it stays.
    pub lifetime: NoticeLifetime,
}

impl AgentNotice {
    setters!(
        id: Option<String>,
        description: Option<String>,
        run: Option<String>,
        action: Option<NoticeAction>,
        secondary_action: Option<NoticeAction>,
        lifetime: NoticeLifetime,
    );

    /// A notice of `kind` titled `title`.
    #[must_use]
    pub fn new(kind: AgentNoticeKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            ..Self::default()
        }
    }
}

/// The glyph and its colour for a kind.
fn glyph(c: ChatcnHandle, kind: AgentNoticeKind) -> Div {
    let (g, tint): (Icon, fn(&crate::theme::ChatcnTokens) -> gui::Color) = match kind {
        AgentNoticeKind::NeedsInput => (crate::icons::hand(), |t| t.status.amber.fg),
        AgentNoticeKind::Done => (Icon::Check, |t| t.status.green.fg),
        AgentNoticeKind::Failed => (Icon::CircleX, |t| t.status.red.fg),
        AgentNoticeKind::Info => (Icon::Info, |t| t.status.blue.fg),
    };
    div()
        .named("agent-notification-glyph")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .margin_top(2.0)
        .icon_size(14.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_color(move || tint(&c.get()))
        .child(icon(g))
}

/// The card's text and buttons; `wire` makes an action button act (and dismiss, in a stack).
fn body(c: ChatcnHandle, notice: &AgentNotice, wire: impl Fn(Div, &NoticeAction) -> Div) -> Div {
    let actions = [
        notice
            .action
            .as_ref()
            .map(|a| (a, Tone::Solid, "agent-notification-action")),
        notice
            .secondary_action
            .as_ref()
            .map(|a| (a, Tone::Quiet, "agent-notification-secondary")),
    ];
    let has_actions = actions.iter().any(Option::is_some);
    let buttons = actions.into_iter().flatten().fold(
        div().display(Display::Flex).gap(6.0).padding_top(4.0),
        |row, (a, tone, name)| {
            let b = act(c, name, tone, || false)
                .height(24.0)
                .padding_x(8.0)
                .text_size(12.0)
                .aria_label(a.label.clone())
                .child(text(a.label.clone()));
            row.child(wire(b, a))
        },
    );
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .child(
            text(notice.title.clone())
                .named("agent-notification-title")
                .text_size(13.0)
                .font_weight(500),
        )
        .when_some(notice.description.clone(), |d, t| {
            d.child(
                text(t)
                    .named("agent-notification-description")
                    .text_size(13.0)
                    .line_height(LineHeight::Px(20.0))
                    .line_clamp(2)
                    .text_color(move || c.get().fg_muted),
            )
        })
        .when_some(notice.run.clone(), |d, r| {
            d.child(
                text(r)
                    .named("agent-notification-run")
                    .text_size(12.0)
                    .font_family(move || c.mono())
                    .nowrap(true)
                    .truncate(true)
                    .text_color(move || c.get().fg_subtle),
            )
        })
        .when(has_actions, |d| d.child(buttons))
}

/// The card's surface.
fn surface(c: ChatcnHandle) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(12.0)
        .padding(16.0)
        .padding_right(12.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .text_color(move || c.get().fg)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
}

/// One notice as a static card (no timer, no stack): an `alert` for needs input, a `status` otherwise.
#[must_use]
pub fn agent_notification(notice: AgentNotice) -> Div {
    let c = use_chatcn();
    let kind = notice.kind;
    surface(c)
        .named("agent-notification")
        .role(if kind == AgentNoticeKind::NeedsInput {
            Role::Alert
        } else {
            Role::Status
        })
        .aria_label(notice.title.clone())
        .child(glyph(c, kind))
        .child(body(c, &notice, |b, a| {
            let f = a.on_click.clone();
            b.on_click(move |_| {
                let _ = f.call(());
            })
        }))
}

/// Where the stack sits in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum NoticePosition {
    /// The bottom right corner.
    #[default]
    BottomRight,
    /// The bottom left corner.
    BottomLeft,
    /// The bottom, centred.
    BottomCenter,
    /// The top right corner.
    TopRight,
    /// The top left corner.
    TopLeft,
    /// The top, centred.
    TopCenter,
}

impl NoticePosition {
    const fn top(self) -> bool {
        matches!(self, Self::TopRight | Self::TopLeft | Self::TopCenter)
    }
}

/// The stack's viewport.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentNotificationsProps {
    /// Where it sits.
    pub position: NoticePosition,
    /// How many cards show at once: 3.
    pub visible: usize,
    /// The space between fanned-out cards and how far each one behind peeks: 14 px.
    pub gap: f32,
    /// Always fanned out.
    pub expand: bool,
    /// From the window's edges: 24 px.
    pub offset: f32,
    /// What moves focus to the stack: Alt+T.
    pub hotkey: Hotkey,
    /// Its width: 384 px.
    pub width: f32,
}

impl Default for AgentNotificationsProps {
    fn default() -> Self {
        Self {
            position: NoticePosition::BottomRight,
            visible: 3,
            gap: 14.0,
            expand: false,
            offset: 24.0,
            hotkey: Hotkey::default()
                .key(Key::Character("t".into()))
                .modifiers(Modifiers::default().alt(true)),
            width: 384.0,
        }
    }
}

impl AgentNotificationsProps {
    setters!(
        position: NoticePosition,
        visible: usize,
        gap: f32,
        expand: bool,
        offset: f32,
        hotkey: Hotkey,
        width: f32,
    );
}

/// The notices of one stack. Make it once in a setup near the root ([`AgentNotifier::new`]); descendants of that
/// setup find it with [`use_agent_notifier`]. `Copy`.
pub struct AgentNotifier {
    toaster: Toaster<AgentNotice>,
    ids: Signal<Vec<(String, ToastId)>>,
    props: Signal<AgentNotificationsProps>,
}

impl Clone for AgentNotifier {
    fn clone(&self) -> Self {
        *self
    }
}

impl Copy for AgentNotifier {}

impl std::fmt::Debug for AgentNotifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentNotifier").finish_non_exhaustive()
    }
}

/// The notifier a setup above this one made.
#[must_use]
pub fn use_agent_notifier() -> Option<AgentNotifier> {
    gui::use_context::<AgentNotifier>()
}

impl AgentNotifier {
    /// A stack as `props` say, given to this setup's descendants. Call in a setup: it owns the timers.
    #[must_use]
    pub fn new(props: AgentNotificationsProps) -> Self {
        let toaster = Toaster::new(
            ToasterOptions::default()
                .duration(None)
                .hotkey(props.hotkey.clone())
                .label(Spoken::new("Agent notification").unwrap_or_else(|| ToasterOptions::default().label)),
        );
        let n = Self {
            toaster,
            ids: Signal::new(Vec::new()),
            props: Signal::new(props),
        };
        // A key names its notice only while that notice shows: once it is dismissed or expires the key is
        // forgotten, so the map holds no more than the stack, and the key notifies a fresh notice next time.
        let _forget = gui::watch(
            move || toaster.with(|all| all.iter().map(|s| s.id).collect::<Vec<_>>()),
            move |shown, _| {
                if n.ids.with_untracked(|m| m.iter().any(|(_, t)| !shown.contains(t))) {
                    n.ids.update(|m| m.retain(|(_, t)| shown.contains(t)));
                }
            },
        );
        gui::provide(n);
        n
    }

    /// Show `notice`, or update the one shown with its id in place; returns its toast id.
    pub fn notify(self, notice: AgentNotice) -> ToastId {
        let id = match &notice.id {
            Some(key) => match self
                .ids
                .with_untracked(|m| m.iter().find(|(k, _)| k == key).map(|(_, t)| *t))
            {
                Some(t) => t,
                None => {
                    let t = self.toaster.next_id();
                    self.ids.update(|m| m.push((key.clone(), t)));
                    t
                }
            },
            None => self.toaster.next_id(),
        };
        let lifetime = match notice.lifetime {
            NoticeLifetime::Kind => notice.kind.lifetime().map_or(Lifetime::Stays, Lifetime::For),
            NoticeLifetime::For(d) => Lifetime::For(d),
            NoticeLifetime::Stays => Lifetime::Stays,
        };
        let mut said = Announcement::new().text(notice.title.clone());
        if let Some(d) = &notice.description {
            said = said.text(d.clone());
        }
        if let Some(a) = notice.action.as_ref().and_then(|a| Spoken::new(a.label.clone())) {
            said = said.action(&a);
        }
        let sensitivity = if notice.kind == AgentNoticeKind::NeedsInput {
            Sensitivity::Foreground
        } else {
            Sensitivity::Background
        };
        self.toaster.show(
            id,
            notice,
            ShowOptions::default()
                .lifetime(lifetime)
                .sensitivity(sensitivity)
                .announcement(said),
        );
        id
    }

    /// Take notice `id` away.
    pub fn dismiss(self, id: ToastId) {
        self.toaster.dismiss(id);
    }

    /// Take the notice shown with `key` as its id away.
    pub fn dismiss_key(self, key: &str) {
        if let Some(t) = self
            .ids
            .with_untracked(|m| m.iter().find(|(k, _)| k == key).map(|(_, t)| *t))
        {
            self.toaster.dismiss(t);
        }
    }

    /// How many notices show (tracked).
    #[must_use]
    pub fn count(self) -> usize {
        self.toaster.with(<[_]>::len)
    }

    /// The viewport: the stack in its corner of the window, over everything.
    #[must_use]
    pub fn viewport(self) -> Element {
        let n = self;
        once::component(move || {
            let c = use_chatcn();
            let p = n.props.get_untracked();
            let (x, y) = {
                let o = Offset::px(p.offset);
                let x = match p.position {
                    NoticePosition::BottomLeft | NoticePosition::TopLeft => Edge::Start(o),
                    NoticePosition::BottomCenter | NoticePosition::TopCenter => Edge::Center(Offset::px(0.0)),
                    NoticePosition::BottomRight | NoticePosition::TopRight => Edge::End(o),
                };
                (x, if p.position.top() { Edge::Start(o) } else { Edge::End(o) })
            };
            let stack = n.stack(c, p);
            let corner = gui::stack(|slots| {
                slots.overlay(Anchor { x, y }, stack);
            })
            .named("agent-notifications-viewport")
            .size(gui::pct(100.0))
            .pass_through();
            deferred(Positioning::Fill, corner)
        })
        .into_element()
    }

    fn stack(self, c: ChatcnHandle, p: AgentNotificationsProps) -> Div {
        let n = self;
        let region = n.toaster.region_interaction();
        let expand = p.expand;
        let fanned = move || expand || region.hovered() || region.focus_within();
        let (visible, gap, top) = (p.visible, p.gap, p.position.top());
        let rows = each(
            move || {
                n.toaster.with(|all| {
                    // Oldest first, so the newest paints on top; the front card sits nearest the edge.
                    let mut v: Vec<Card> = all
                        .iter()
                        .take(visible)
                        .enumerate()
                        .map(|(depth, s)| Card {
                            id: s.id,
                            depth,
                            updates: s.updates,
                            notice: s.content.clone(),
                        })
                        .collect();
                    if !top {
                        v.reverse();
                    }
                    v
                })
            },
            |card: &Card| card.id,
            move |row| {
                let id = row.key();
                let depth = move || row.with_item(|r| r.depth);
                let behind = move || !fanned() && depth() > 0;
                let shift = move || {
                    let d = row.with_item(|r| r.depth);
                    if fanned() || d == 0 {
                        0.0
                    } else {
                        let k = f32::from(u16::try_from(d).unwrap_or(u16::MAX));
                        if top { gap * k } else { -gap * k }
                    }
                };
                let scale = move || {
                    let d = row.with_item(|r| r.depth);
                    if fanned() || d == 0 || motion::reduced() {
                        1.0
                    } else {
                        1.0 - 0.05 * f32::from(u16::try_from(d).unwrap_or(u16::MAX))
                    }
                };
                let swipe = move || n.toaster.swipe_offset(id).map_or(0.0, |o| o.0);
                let card = n
                    .toaster
                    .toast(surface(c), id)
                    .named("agent-notification")
                    .role(move || {
                        if row.with_item(|r| r.notice.kind) == AgentNoticeKind::NeedsInput {
                            Role::Alert
                        } else {
                            Role::Status
                        }
                    })
                    .aria_label(move || Some(row.with_item(|r| r.notice.title.clone())))
                    .position(move || {
                        if behind() {
                            Position::Absolute
                        } else {
                            Position::Relative
                        }
                    })
                    .left(0.0)
                    .right(0.0)
                    .bottom(move || {
                        if behind() && !top {
                            Length::Px(0.0)
                        } else {
                            Length::Auto
                        }
                    })
                    .top(move || if behind() && top { Length::Px(0.0) } else { Length::Auto })
                    .translate_y(move || Calc::px(shift()))
                    .translate_x(move || Calc::px(swipe()))
                    .scale(scale)
                    .transition(Properties::TRANSFORM | Properties::OPACITY)
                    .duration_ms(move || {
                        if n.toaster.swipe_offset(id).is_some() {
                            0.0
                        } else {
                            motion::TOAST * 1000.0
                        }
                    })
                    .ease(gui::Easing::EASE)
                    .animation(enter(top))
                    .exit_animation(motion::exit(motion::exit_of(motion::TOAST)))
                    // An update in place redraws what the card says.
                    .child(gui::component::dynamic_view(
                        move || row.with_item(|r| r.updates),
                        move |_| {
                            let notice = row.item_untracked().notice;
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(glyph(c, notice.kind))
                                .child(body(c, &notice, |b, a| {
                                    let alt =
                                        Spoken::new(a.label.clone()).unwrap_or_else(|| ToasterOptions::default().label);
                                    n.toaster.action(b, id, &alt, a.on_click.clone())
                                }))
                        },
                    ))
                    .child(
                        n.toaster.closer(
                            act(c, "agent-notification-dismiss", Tone::Quiet, || false)
                                .size(24.0)
                                .padding_x(0.0)
                                .aria_label("Dismiss")
                                .child(icon(Icon::X)),
                            id,
                        ),
                    );
                card.into_element()
            },
        );
        n.toaster
            .region(
                div()
                    .named("agent-notifications")
                    .position(Position::Relative)
                    .width(p.width)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .row_gap(move || if fanned() { gap } else { 0.0 }),
                &format!("Notifications ({})", hotkey_label(&p.hotkey)),
            )
            .child(rows)
    }
}

/// `hotkey` as the region's name says it: its modifiers, then its key (Alt+T, F8).
fn hotkey_label(hotkey: &Hotkey) -> String {
    let m = hotkey.modifiers;
    let mut parts: Vec<String> = [
        (m.control, "Ctrl"),
        (m.alt, "Alt"),
        (m.shift, "Shift"),
        (m.command, "Cmd"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| name.to_owned())
    .collect();
    parts.push(match &hotkey.key {
        Key::Character(ch) => ch.to_uppercase(),
        Key::Named(named) => format!("{named:?}"),
        other => format!("{other:?}"),
    });
    parts.join("+")
}

/// A card as the stack lists it.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    id: ToastId,
    depth: usize,
    updates: u64,
    notice: AgentNotice,
}

impl Eq for Card {}

/// A card rising (or dropping, at the top) into place as it fades in, 400 ms; under reduced motion the fade only.
fn enter(top: bool) -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(Calc::fraction(if top { -1.0 } else { 1.0 })))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::TOAST, gui::Easing::EASE)
}
