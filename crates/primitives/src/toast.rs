//! Brief notices that leave on their own (reka's `Toast`, the nearest of
//! reka's primitives to the vue-sonner that shadcn's `sonner` draws on).
//!
//! - **The store.** A [`Toaster`] holds the toasts, newest first, each with
//!   its content (any `T`), its status, its countdown and what is read of it
//!   ([`ShowOptions`]). A toast shown with an id already shown is updated in
//!   place, its countdown starts again and it is read again (reka's
//!   `createToastManager` and `updateKey`). Unmounting the toaster's owner
//!   cancels every countdown.
//! - **The countdown.** Each toast leaves after its duration (reka: 5000 ms;
//!   none, or a zero one, stays until dismissed, as a loading toast always
//!   does). Every countdown pauses and resumes together, from the time it
//!   had left: while the pointer is over the toasts, while the window is not
//!   focused (each unless turned off), while focus the keyboard moved is in
//!   them (always, whatever else is turned off), while one is pressed.
//!   Focus a tap or a click gave pauses nothing: a finger has no way to
//!   take it back, and the toast would stay for good. A toast added while
//!   paused waits for the resume.
//! - **A promise** ([`Toaster::promise`], reka's `toastManager.promise`): a
//!   loading toast that the work's result, sent from any thread, turns into
//!   a success or an error toast in place.
//! - **The limit** ([`ToasterOptions::limit`]): toasts past it, the oldest,
//!   stay but are inert (no pointer, no focus, not read) until newer ones
//!   leave.
//! - **Keys.** The hotkey ([`ToasterOptions::hotkey`], reka's F8) focuses
//!   the region from anywhere in the window. Tab visits the newest toast
//!   first, then its controls, then the older ones (the look declares them
//!   oldest first, so the newest paints on top); past either end it goes on
//!   in the page; from before the region it reaches the newest toast, from
//!   after it the oldest toast's last control (reka's `ToastViewport`).
//!   Escape on a toast holding focus closes that toast and goes no further
//!   (no dialog around it closes). reka then leaves focus where it was, on
//!   nothing, as its close carries no event (research §4 item 13); here
//!   focus goes to the toasts' region, as a close by Close or Action from
//!   the keyboard does in reka. Recorded in ADR-0025.
//! - **Swipe** ([`ToastSwipe`], on every toast): toward the swipe way only
//!   (clamped), starting past 2 px (a mouse) or 10 px (a touch); a start the
//!   wrong way gives the press up; let go past 50 px, or past 10 px in a
//!   flick (sonner's 0.11 px/ms over the press), it closes (unless the
//!   caller refuses), else it slides back. The click that ends a swipe
//!   presses nothing.
//! - **A branch.** The region is a branch of every layer (reka's
//!   `DismissableLayerBranch`): pressing or focusing a toast closes no open
//!   popover or dialog that is not modal.
//! - **Anchored** ([`Toaster::positioner`], reka's `ToastPositioner`): a
//!   toast shown with a [`ToastAnchor`] is not in the region but beside the
//!   element its positioner is declared in, on the top side by default
//!   ([`POSITIONER`]); it pauses, is a branch and is read as the region's
//!   toasts are.
//! - **What is read.** The region has an accessible name such as
//!   "Notifications (F8)". Each toast within the limit enters its window's
//!   speech queue (D160). Speech starts with the toaster's nonblank label
//!   ("Notification" by default), then reads the [`Announcement`] chunks
//!   as sentences. It skips Close and uses the action's [`Spoken`]
//!   alternative text. Foreground toasts are assertive and background
//!   toasts are polite. The toaster's scope holds one announcement handle
//!   per announced toast. An update replaces the handle and queues fresh
//!   speech. Dismissing the toast or moving it past the limit drops its
//!   handle and withdraws any pending speech.

use gui::hash::Map;
use std::time::Duration;

use gui::access::{self, Live};
use gui::clock::{self, TimerId};
use gui::events::{Key, KeyEvent, Modifiers};
use gui::{
    Callback, Deferred, Dismiss, DismissPolicy, Div, DragEvent, DragPhase, FocusHandle, Interaction, Layer, NamedKey,
    PointerKind, Role, Scope, Sender, Side, Signal, deferred,
};

use crate::popper::Popper;

/// reka's `ToastProvider` `duration`.
pub const DURATION: Duration = Duration::from_millis(5000);
/// reka's `swipeThreshold`.
pub const SWIPE_THRESHOLD: f32 = 50.0;
/// How far a mouse moves before a swipe starts.
pub const SWIPE_START_MOUSE: f32 = 2.0;
/// How far a touch moves before a swipe starts.
pub const SWIPE_START_TOUCH: f32 = 10.0;
/// How fast a swipe is, over the whole press in px/ms, to close the toast
/// short of [`SWIPE_THRESHOLD`] (sonner's `velocity > 0.11`).
pub const SWIPE_VELOCITY: f32 = 0.11;
/// How far a flick goes at least, so a click whose pointer slipped is none.
pub const FLICK_DISTANCE: f32 = 10.0;
/// Where an anchored toast goes (reka's `ToastPositioner` defaults): above
/// its anchor, its arrow kept 5 px from its corners. reka's collision
/// padding (5 px) has no counterpart: layout keeps the toast on screen.
pub const POSITIONER: Popper = Popper {
    side: Side::Top,
    arrow_padding: 5.0,
    ..Popper::DEFAULT
};

/// A toast's name, to update or dismiss it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

impl ToastId {
    /// Identifies a notification by an application-provided number.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns the numeric identifier.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// How a toast is announced (reka's `type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Sensitivity {
    /// Read at once: the user's own action caused it.
    #[default]
    Foreground,
    /// Read when the reader is idle.
    Background,
}

/// What a toast is about (reka's `status`, `data-status` for the look).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToastStatus {
    /// Presents a notification without a result status.
    #[default]
    Plain,
    /// Waiting for a result: it stays until updated or dismissed.
    Loading,
    /// Reports that an operation succeeded.
    Success,
    /// Reports that an operation failed.
    Error,
}

/// How long a toast stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Lifetime {
    /// The toaster's duration ([`ToasterOptions::duration`]).
    #[default]
    Toaster,
    /// This long; a zero one stays.
    For(Duration),
    /// Until dismissed (reka's `Infinity`).
    Stays,
}

/// Text read to a screen reader: never blank (reka's provider `label` and
/// an action's `altText`, which reka requires).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spoken(String);

impl Spoken {
    /// `text`, unless it has nothing but spaces.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        (!text.trim().is_empty()).then_some(Self(text))
    }

    /// Borrows the validated, nonblank announcement text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a toast's announcement reads after the toaster's label: its text
/// in chunks (a title, a description) and its action's alternative text,
/// not its Close (reka's `getAnnounceTextContent` over the toast).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Announcement {
    text: String,
}

impl Announcement {
    /// Begins an empty announcement to which text can be appended.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Then `text`; a blank one is left out.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if text.trim().is_empty() {
            return self;
        }
        if self.text.is_empty() {
            self.text = text;
        } else {
            self.text.truncate(self.text.trim_end().len());
            end_sentence(&mut self.text);
            self.text.push(' ');
            self.text.push_str(text.trim());
        }
        self
    }

    /// Then an action, read as its alternative text.
    #[must_use]
    pub fn action(self, alt: &Spoken) -> Self {
        self.text(alt.as_str())
    }

    /// What is read: `label`, then each chunk, each one ending a sentence
    /// so that a reader pauses between them (reka renders each chunk as a
    /// text node of its own for that pause; a live node's name is one
    /// string).
    #[must_use]
    pub fn read(&self, label: &Spoken) -> String {
        let label = label.as_str().trim();
        let text = self.text.trim();
        let mut out = String::with_capacity(label.len().saturating_add(text.len()).saturating_add(3));
        out.push_str(label);
        end_sentence(&mut out);
        if !text.is_empty() {
            out.push(' ');
            out.push_str(text);
            end_sentence(&mut out);
        }
        out
    }
}

fn end_sentence(text: &mut String) {
    if !text.ends_with(['.', '!', '?', ':', ';', '…']) {
        text.push('.');
    }
}

/// A place an anchored toast shows beside (reka's `positionerProps.anchor`):
/// made once, in the setup of what declares its [`Toaster::positioner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastAnchor(Interaction);

impl Default for ToastAnchor {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastAnchor {
    /// Creates an interaction target beside which a toast can be positioned.
    #[must_use]
    pub fn new() -> Self {
        Self(Interaction::new())
    }
}

/// How a toast is shown, beside its content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ShowOptions {
    /// Chooses immediate or idle-time screen reader delivery.
    pub sensitivity: Sensitivity,
    /// Controls how long the notification stays visible.
    pub lifetime: Lifetime,
    /// Describes the operation's current outcome or loading state.
    pub status: ToastStatus,
    /// Shown beside this anchor, not in the region.
    pub anchor: Option<ToastAnchor>,
    /// What is read of it.
    pub announcement: Announcement,
}

impl ShowOptions {
    setters!(
        sensitivity: Sensitivity,
        lifetime: Lifetime,
        status: ToastStatus,
        anchor: Option<ToastAnchor>,
        announcement: Announcement,
    );
}

/// A key and the modifiers held with it (reka's `hotkey`: every one must
/// be down; others may be too).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hotkey {
    /// Key that focuses the toast region with the configured modifiers.
    pub key: Key,
    /// Modifiers required with the region's focus key.
    pub modifiers: Modifiers,
}

impl Hotkey {
    setters!(
        key: Key,
        modifiers: Modifiers,
    );
}

impl Default for Hotkey {
    /// F8 (reka's `VIEWPORT_DEFAULT_HOTKEY`).
    fn default() -> Self {
        Self {
            key: Key::Named(NamedKey::F8),
            modifiers: Modifiers::default(),
        }
    }
}

impl Hotkey {
    /// Whether `ev` presses it: its key (a letter in either case), and at
    /// least its modifiers.
    #[must_use]
    pub fn matches(&self, ev: &KeyEvent) -> bool {
        let m = ev.modifiers;
        let held = (!self.modifiers.shift || m.shift)
            && (!self.modifiers.control || m.control)
            && (!self.modifiers.alt || m.alt)
            && (!self.modifiers.command || m.command);
        let key = match (&self.key, &ev.key) {
            (Key::Character(a), Key::Character(b)) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        };
        held && key
    }
}

/// What a toaster's caller chooses (reka's `ToastProvider` and
/// `ToastViewport` props).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToasterOptions {
    /// How long a toast stays by default (`None`: until dismissed).
    pub duration: Option<Duration>,
    /// Countdowns pause while the pointer is over the region (reka: on).
    pub pause_on_hover: bool,
    /// Countdowns pause while the window is not focused (reka: on).
    pub pause_on_window_blur: bool,
    /// How many toasts take input at once (reka: no limit).
    pub limit: Option<usize>,
    /// What focuses the region (reka: F8).
    pub hotkey: Hotkey,
    /// The way a toast is swiped away (reka: right).
    pub swipe: SwipeWay,
    /// Asked before a swipe takes toast `id` away.
    pub veto_swipe: Option<Callback<ToastId, Dismiss>>,
    /// Read before each toast's announcement (reka: "Notification").
    pub label: Spoken,
}

impl ToasterOptions {
    setters!(const
        pause_on_hover: bool,
        pause_on_window_blur: bool,
    );
    setters!(
        duration: Option<Duration>,
        limit: Option<usize>,
        hotkey: Hotkey,
        swipe: SwipeWay,
        veto_swipe: Option<Callback<ToastId, Dismiss>>,
        label: Spoken,
    );
}

impl Default for ToasterOptions {
    fn default() -> Self {
        Self {
            duration: Some(DURATION),
            pause_on_hover: true,
            pause_on_window_blur: true,
            limit: None,
            hotkey: Hotkey::default(),
            swipe: SwipeWay::Right,
            veto_swipe: None,
            label: Spoken("Notification".to_owned()),
        }
    }
}

/// One toast as the store holds it.
#[derive(Clone, Debug)]
pub struct Shown<T> {
    /// Stable identifier for updating or dismissing this notification.
    pub id: ToastId,
    /// Application payload rendered for this notification.
    pub content: T,
    /// Determines the urgency of the screen reader announcement.
    pub sensitivity: Sensitivity,
    /// Current outcome exposed to the toast presentation.
    pub status: ToastStatus,
    /// Positioning target, or `None` to display in the toast region.
    pub anchor: Option<ToastAnchor>,
    /// Text delivered to assistive technology for this notification.
    pub announcement: Announcement,
    /// How many times it was updated in place (reka's `updateKey`).
    pub updates: u64,
    /// Time left; `None` while it stays.
    pub left: Option<Duration>,
    /// The running countdown and when it started (on the clock).
    running: Option<(TimerId, Duration)>,
}

/// Why the countdowns pause; they run while none holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
struct Paused {
    hover: bool,
    focus: bool,
    press: bool,
    /// The window is not focused.
    blurred: bool,
    /// The caller's own reason (vue-sonner's expanded stack).
    held: bool,
}

impl Paused {
    const fn any(self) -> bool {
        self.hover || self.focus || self.press || self.blurred || self.held
    }
}

/// A toast being swiped: which, how, how far.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Swiping {
    id: ToastId,
    swipe: ToastSwipe,
    offset: Option<(f32, f32)>,
}

enum Speech {
    Show(ToastId, String, Live),
    Withdraw(ToastId),
}

/// The toasts of one toaster: made once in its setup (`Copy`). Engine
/// handles alone: a logged collection keeps it behind an
/// `engine::AppHandle`, which it never changes through.
pub struct Toaster<T: 'static> {
    shown: Signal<Vec<Shown<T>>>,
    speech: gui::Port<Speech>,
    paused: Signal<Paused>,
    /// What every countdown's timer belongs to.
    owner: Scope,
    region: Interaction,
    region_focus: FocusHandle,
    options: Signal<ToasterOptions>,
    swiping: Signal<Option<Swiping>>,
    /// A swipe just ended: the click it makes presses nothing.
    swallow: Signal<bool>,
}

impl<T: 'static> Clone for Toaster<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Toaster<T> {}

impl<T: 'static> PartialEq for Toaster<T> {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown
    }
}

impl<T: 'static> std::fmt::Debug for Toaster<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toaster").finish_non_exhaustive()
    }
}

impl<T: Clone + 'static> Toaster<T> {
    /// A toaster as `options` choose; called in its setup, which owns the
    /// countdowns.
    #[must_use]
    #[track_caller]
    pub fn new(options: ToasterOptions) -> Self {
        let owner = Scope::new();
        // Promise completions may arrive from another window. The port runs
        // in this toaster's window and drops its handles when its owner ends.
        let speech = owner.run(|| {
            let mut pending = Map::default();
            gui::port(move |message| match message {
                Speech::Show(id, text, live) => {
                    pending.insert(id, owner.run(|| access::announce(text, live)));
                }
                Speech::Withdraw(id) => {
                    pending.remove(&id);
                }
            })
        });
        let t = Self {
            shown: Signal::new(Vec::new()),
            speech,
            paused: Signal::labeled("toasts paused", Paused::default()),
            owner,
            region: Interaction::new(),
            region_focus: FocusHandle::new(),
            options: Signal::new(options),
            swiping: Signal::labeled("toast swiping", None),
            swallow: Signal::labeled("toast swallow", false),
        };
        let region = t.region;
        // Watched from the first frame: a node's flags read while setup
        // renders are not subscribed to. The toaster's scope owns it. The
        // positioners of the anchored toasts count as the region does.
        gui::on_mounted(move || {
            t.owner.run(|| {
                gui::watch(
                    move || {
                        let anchors: Vec<Interaction> = t
                            .shown
                            .with(|all| all.iter().filter_map(|s| s.anchor.map(|a| a.0)).collect());
                        let any = |f: fn(Interaction) -> bool| f(region) || anchors.iter().any(|&a| f(a));
                        (
                            any(Interaction::hovered),
                            any(Interaction::focus_within) && gui::focus::focus_visible(),
                            any(Interaction::pressed),
                        )
                    },
                    move |&(hover, focus, press), _| {
                        let on_hover = t.options.with_untracked(|o| o.pause_on_hover);
                        t.paused.update(|p| {
                            p.hover = hover && on_hover;
                            p.focus = focus;
                            p.press = press;
                        });
                    },
                );
            });
        });
        let blur = move |active: bool| {
            let on_blur = t.options.with_untracked(|o| o.pause_on_window_blur);
            t.paused.update(|p| p.blurred = !active && on_blur);
        };
        if !gui::untracked(gui::interact::window_active) {
            blur(false);
        }
        gui::watch(gui::interact::window_active, move |&active, _| blur(active));
        gui::watch(
            move || t.paused.get().any(),
            move |&paused, _| {
                if paused { t.pause_all() } else { t.resume_all() }
            },
        );
        t
    }

    /// The toasts, newest first (tracked).
    pub fn with<R>(self, f: impl FnOnce(&[Shown<T>]) -> R) -> R {
        self.shown.with(|s| f(s))
    }

    /// The toasts shown beside `anchor`, or in the region when `None`,
    /// newest first (tracked).
    #[must_use]
    pub fn at(self, anchor: Option<ToastAnchor>) -> Vec<Shown<T>> {
        self.shown
            .with(|all| all.iter().filter(|s| s.anchor == anchor).cloned().collect())
    }

    /// Whether the countdowns are paused (tracked).
    #[must_use]
    pub fn is_paused(self) -> bool {
        self.paused.get().any()
    }

    /// Pause (or resume) for the caller's own reason, beside hover, focus
    /// and press.
    pub fn hold(self, held: bool) {
        self.paused.update(|p| p.held = held);
    }

    /// A fresh id, never minted from state a rollback restores: one a
    /// fork handed out names no toast shown live after it (ADR-0028,
    /// rule 3).
    #[must_use]
    pub fn next_id(self) -> ToastId {
        /// The toast ids handed out.
        static NEXT: gui::engine::IdKind = gui::engine::IdKind::new("toast");
        ToastId(gui::engine::unique_id(&NEXT))
    }

    /// Show `content` as toast `id`, as `options` say; an id already shown
    /// is updated in place, its countdown started again, read again.
    pub fn show(self, id: ToastId, content: T, options: ShowOptions) {
        let left = match (options.status, options.lifetime) {
            (ToastStatus::Loading, _) | (_, Lifetime::Stays) => None,
            (_, Lifetime::Toaster) => self.duration(),
            (_, Lifetime::For(d)) => Some(d),
        }
        .filter(|d| !d.is_zero());
        let paused = self.paused.get_untracked().any();
        let existing = self.shown.with_untracked(|all| all.iter().position(|s| s.id == id));
        let (message, evicted) = self.options.with_untracked(|opts| {
            let limit = opts.limit.unwrap_or(usize::MAX);
            let message = (existing.unwrap_or(0) < limit).then(|| options.announcement.read(&opts.label));
            let evicted = if existing.is_none() {
                limit
                    .checked_sub(1)
                    .and_then(|i| self.shown.with_untracked(|all| all.get(i).map(|s| s.id)))
            } else {
                None
            };
            (message, evicted)
        });
        let live = match options.sensitivity {
            Sensitivity::Foreground => Live::Assertive,
            Sensitivity::Background => Live::Polite,
        };
        if let Some(evicted) = evicted {
            self.speech.post(Speech::Withdraw(evicted));
        }
        if let Some(message) = message {
            self.speech.post(Speech::Show(id, message, live));
        }
        let mut fresh = Shown {
            id,
            content,
            sensitivity: options.sensitivity,
            status: options.status,
            anchor: options.anchor,
            announcement: options.announcement,
            updates: 0,
            left,
            running: None,
        };
        if !paused {
            self.start(&mut fresh);
        }
        self.shown.update(|all| match all.iter_mut().find(|s| s.id == id) {
            Some(s) => {
                fresh.updates = s.updates.wrapping_add(1);
                stop(s.running.take());
                *s = fresh;
            }
            None => all.insert(0, fresh),
        });
    }

    /// Show `loading` as loading toast `id` (its status set so: it stays),
    /// which the result sent through the returned sender, from any thread,
    /// turns into what `settle` makes of it, in place, as a success or an
    /// error (reka's `promise`; a fresh id is [`Self::next_id`]). A result
    /// for a toast dismissed meanwhile shows nothing, and only the first
    /// result counts; the toaster unmounting closes the mailbox.
    pub fn promise<V: Send + 'static, E: Send + 'static>(
        self,
        id: ToastId,
        loading: (T, ShowOptions),
        settle: impl FnOnce(Result<V, E>) -> (T, ShowOptions) + 'static,
    ) -> Sender<Result<V, E>> {
        let (content, mut options) = loading;
        options.status = ToastStatus::Loading;
        self.show(id, content, options);
        let mut settle = Some(settle);
        self.owner.run(|| {
            gui::mailbox(move |result: Result<V, E>| {
                let Some(settle) = settle.take() else {
                    return;
                };
                let status = if result.is_ok() {
                    ToastStatus::Success
                } else {
                    ToastStatus::Error
                };
                let (content, mut options) = settle(result);
                options.status = status;
                if self.shown.is_alive() && self.shown.with_untracked(|all| all.iter().any(|s| s.id == id)) {
                    self.show(id, content, options);
                }
            })
        })
    }

    /// The toaster's default duration.
    #[must_use]
    pub fn duration(self) -> Option<Duration> {
        self.options.with_untracked(|o| o.duration)
    }

    /// Whether toast `id` is past the limit (tracked): inert, the look may
    /// hide it.
    #[must_use]
    pub fn limited(self, id: ToastId) -> bool {
        let Some(limit) = self.options.with(|o| o.limit) else {
            return false;
        };
        self.shown
            .with(|all| all.iter().position(|s| s.id == id).is_some_and(|at| at >= limit))
    }

    /// Take toast `id` away.
    pub fn dismiss(self, id: ToastId) {
        if !self.shown.is_alive() {
            return;
        }
        self.speech.post(Speech::Withdraw(id));
        let mut gone = None;
        self.shown.update(|all| {
            all.retain_mut(|s| {
                let keep = s.id != id;
                if !keep {
                    gone = s.running.take();
                }
                keep
            });
        });
        stop(gone);
    }

    /// Take every toast away.
    pub fn dismiss_all(self) {
        let all = self
            .shown
            .with_untracked(|s| s.iter().map(|s| s.id).collect::<Vec<_>>());
        for id in all {
            self.dismiss(id);
        }
    }

    fn start(self, s: &mut Shown<T>) {
        let Some(left) = s.left else {
            return;
        };
        if !self.owner.is_alive() {
            return;
        }
        let id = s.id;
        let timer = self.owner.run(|| clock::after(left, move || self.dismiss(id)));
        s.running = Some((timer, clock::current_time()));
    }

    fn pause_all(self) {
        let now = clock::current_time();
        self.shown.update(|all| {
            for s in all.iter_mut() {
                if let Some((timer, since)) = s.running.take() {
                    clock::cancel(timer);
                    let spent = now.saturating_sub(since);
                    s.left = s.left.map(|l| l.saturating_sub(spent));
                }
            }
        });
    }

    fn resume_all(self) {
        let mut all = self.shown.get_untracked();
        for s in &mut all {
            if s.running.is_none() {
                self.start(s);
            }
        }
        self.shown.update(|now| *now = all);
    }

    /// `d` as the region holding the toasts not anchored elsewhere: a
    /// `region` named `label` (reka: "Notifications (F8)"), focusable for
    /// the focus a closed toast gives back and for the hotkey, which
    /// focuses it from anywhere; pausing every countdown while hovered,
    /// focused within by keyboard or pressed; a branch of every layer; Tab
    /// visiting its children last first. Give it its toasts oldest first (the
    /// newest painted on top). Its node's [`Interaction`] is the toaster's.
    #[must_use]
    pub fn region(self, d: Div, label: &str) -> Div {
        d.interaction(self.region)
            .role(Role::Region)
            .aria_label(label)
            .track_focus(self.region_focus)
            .tab_stop(false)
            .tab_children_reversed(true)
            .layer(Layer::new().branch().dismiss(DismissPolicy::NONE))
            .on_window_key(move |ev| {
                if !self.options.with_untracked(|o| o.hotkey.matches(ev)) {
                    return false;
                }
                self.region_focus.focus();
                true
            })
    }

    /// `d`, holding the toasts shown beside `anchor` (oldest first), as
    /// their positioner (reka's `ToastPositioner`): on a layer of its own
    /// beside the element it is declared in, as `popper` places it
    /// ([`POSITIONER`] by default), pausing the countdowns as the region
    /// does, a branch of every layer, Tab visiting the newest first.
    #[must_use]
    pub fn positioner(self, anchor: ToastAnchor, popper: &Popper, d: Div) -> Deferred {
        deferred(
            popper.positioning(),
            d.interaction(anchor.0)
                .tab_children_reversed(true)
                .layer(Layer::new().branch().dismiss(DismissPolicy::NONE)),
        )
    }

    /// The region's focus: what the hotkey, and a close from the keyboard,
    /// focus.
    #[must_use]
    pub fn region_focus(self) -> FocusHandle {
        self.region_focus
    }

    /// The region's interaction: what a look reads its hover from (a stack
    /// spread out while hovered).
    #[must_use]
    pub fn region_interaction(self) -> Interaction {
        self.region
    }

    /// How far toast `id` is swiped from where it rests (tracked; `None`
    /// while it is not).
    #[must_use]
    pub fn swipe_offset(self, id: ToastId) -> Option<(f32, f32)> {
        self.swiping.with(|s| s.filter(|s| s.id == id).and_then(|s| s.offset))
    }

    /// `d` as toast `id`: a Tab stop, inert past the limit; Escape on it
    /// closes it and gives focus to the region; swiped its way, it goes.
    /// What is read of it as it comes is its announcement, which the region
    /// or its positioner holds.
    #[must_use]
    pub fn toast(self, d: Div, id: ToastId) -> Div {
        d.role(Role::Group)
            .focusable()
            .inert(move || self.limited(id))
            .on_key_down(move |ev| {
                if !ev.is(NamedKey::Escape) {
                    return false;
                }
                self.close_from_keyboard(id);
                true
            })
            .on_drag(move |e| self.drag(id, e))
    }

    fn drag(self, id: ToastId, e: &DragEvent) {
        match e.phase {
            DragPhase::Start => {
                self.swallow.set(false);
                let way = self.options.with_untracked(|o| o.swipe);
                let swipe = ToastSwipe::new(way, (e.x, e.y), e.kind == PointerKind::Touch, clock::current_time());
                self.swiping.set(Some(Swiping {
                    id,
                    swipe,
                    offset: None,
                }));
            }
            DragPhase::Move => {
                let Some(mut s) = self.swiping.get_untracked().filter(|s| s.id == id) else {
                    return;
                };
                let offset = match s.swipe.moved((e.x, e.y)) {
                    SwipeStep::Moved(o) => Some(o),
                    SwipeStep::Idle => None,
                };
                if offset != s.offset || s.offset.is_none() {
                    s.offset = offset;
                    self.swiping.set(Some(s));
                }
            }
            DragPhase::End => {
                let Some(s) = self.swiping.get_untracked().filter(|s| s.id == id) else {
                    return;
                };
                self.swiping.set(None);
                if s.offset.is_some() {
                    self.swallow.set(true);
                }
                if s.swipe.release(clock::current_time()) {
                    let veto = self.options.with_untracked(|o| o.veto_swipe.clone());
                    if veto.is_none_or(|v| v.call(id) != Some(Dismiss::Veto)) {
                        self.dismiss(id);
                    }
                }
            }
            // Cancelled (the toast was disabled mid-swipe): it goes back,
            // not dismissed.
            DragPhase::Cancel => {
                if self.swiping.get_untracked().is_some_and(|s| s.id == id) {
                    self.swiping.set(None);
                }
            }
        }
    }

    /// `d` as a button that closes toast `id` (reka's `ToastClose`).
    #[must_use]
    pub fn closer(self, d: Div, id: ToastId) -> Div {
        self.closing(d, id, gui::Callback::new(|()| {}))
    }

    /// `d` as toast `id`'s action (reka's `ToastAction`): it runs `act`,
    /// then closes the toast; it is read as `alt` (give the same to the
    /// toast's [`Announcement::action`]).
    #[must_use]
    pub fn action(self, d: Div, id: ToastId, alt: &Spoken, act: impl Into<gui::Callback<()>>) -> Div {
        self.closing(d.aria_label(alt.as_str()), id, act.into())
    }

    fn closing(self, d: Div, id: ToastId, act: gui::Callback<()>) -> Div {
        d.focusable().on_click(move |_| {
            // The click a swipe ends with presses nothing.
            if self.swallow.get_untracked() {
                self.swallow.set(false);
                return;
            }
            act.call(());
            if gui::focus::modality() == gui::Modality::Keyboard {
                self.close_from_keyboard(id);
            } else {
                self.dismiss(id);
            }
        })
    }

    fn close_from_keyboard(self, id: ToastId) {
        self.dismiss(id);
        self.region_focus.focus();
    }
}

/// Cancel a countdown.
fn stop(running: Option<(TimerId, Duration)>) {
    if let Some((timer, _)) = running {
        clock::cancel(timer);
    }
}

/// The way a toast is swiped away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SwipeWay {
    /// Accepts an upward swipe for dismissal.
    Up,
    /// Accepts a downward swipe for dismissal.
    Down,
    /// Accepts a leftward swipe for dismissal.
    Left,
    /// Accepts a rightward swipe for dismissal.
    #[default]
    Right,
}

/// What a toast's swipe did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwipeStep {
    /// Not started, or given up.
    Idle,
    /// Started or moving, the toast this far from where it rests.
    Moved((f32, f32)),
}

/// A toast's swipe (reka's `ToastRootImpl` pointer handlers): fed the
/// pointer's moves from where it went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastSwipe {
    way: SwipeWay,
    start: Option<(f32, f32)>,
    delta: Option<(f32, f32)>,
    buffer: f32,
    /// When it went down.
    began: Duration,
}

impl ToastSwipe {
    /// A press at `start`, by touch or not, at `time` on the frame clock.
    #[must_use]
    pub fn new(way: SwipeWay, start: (f32, f32), touch: bool, time: Duration) -> Self {
        Self {
            way,
            start: Some(start),
            delta: None,
            buffer: if touch { SWIPE_START_TOUCH } else { SWIPE_START_MOUSE },
            began: time,
        }
    }

    fn toward(way: SwipeWay, (x, y): (f32, f32), past: f32) -> bool {
        match way {
            SwipeWay::Left => x < -past,
            SwipeWay::Right => x > past,
            SwipeWay::Up => y < -past,
            SwipeWay::Down => y > past,
        }
    }

    /// The pointer moved to `at`.
    pub fn moved(&mut self, at: (f32, f32)) -> SwipeStep {
        let Some(start) = self.start else {
            return SwipeStep::Idle;
        };
        let (x, y) = (at.0 - start.0, at.1 - start.1);
        let horizontal = matches!(self.way, SwipeWay::Left | SwipeWay::Right);
        let toward_negative = matches!(self.way, SwipeWay::Left | SwipeWay::Up);
        let clamp = |v: f32| if toward_negative { v.min(0.0) } else { v.max(0.0) };
        let delta = if horizontal { (clamp(x), 0.0) } else { (0.0, clamp(y)) };
        if self.delta.is_some() || Self::toward(self.way, delta, self.buffer) {
            self.delta = Some(delta);
            SwipeStep::Moved(delta)
        } else {
            if x.abs() > self.buffer || y.abs() > self.buffer {
                // The wrong way: no swipe for this press.
                self.start = None;
            }
            SwipeStep::Idle
        }
    }

    /// Let go at `time`: whether the toast closes (past 50 px the swipe's
    /// way, or past 10 px in a flick).
    #[must_use]
    pub fn release(self, time: Duration) -> bool {
        let held = time.saturating_sub(self.began).as_secs_f32() * 1000.0;
        self.delta.is_some_and(|d| {
            let flicked = held > 0.0 && Self::toward(self.way, d, FLICK_DISTANCE.max(SWIPE_VELOCITY * held));
            flicked || Self::toward(self.way, d, SWIPE_THRESHOLD)
        })
    }
}

#[cfg(test)]
mod tests {
    use gui::events::{Key, KeyEvent, Modifiers, NamedKey};

    use std::time::Duration;

    use super::{Announcement, Hotkey, Spoken, SwipeStep, SwipeWay, ToastSwipe};

    fn press(key: Key, modifiers: Modifiers) -> KeyEvent {
        KeyEvent::for_test(key, None, modifiers)
    }

    #[test]
    fn a_hotkey_matches_its_key_with_at_least_its_modifiers() {
        let f8 = Hotkey::default();
        assert!(f8.matches(&press(Key::Named(NamedKey::F8), Modifiers::default())));
        assert!(!f8.matches(&press(Key::Named(NamedKey::F7), Modifiers::default())));
        let alt = Modifiers::default().alt(true);
        let alt_t = Hotkey {
            key: Key::Character("t".into()),
            modifiers: alt,
        };
        assert!(alt_t.matches(&press(Key::Character("T".into()), alt)), "either case");
        assert!(
            alt_t.matches(&press(Key::Character("t".into()), alt.shift(true))),
            "more modifiers held than asked"
        );
        assert!(
            !alt_t.matches(&press(Key::Character("t".into()), Modifiers::default())),
            "Alt not held"
        );
    }

    #[test]
    fn a_swipe_starts_past_its_buffer_and_closes_past_fifty_pixels() {
        let mut s = ToastSwipe::new(SwipeWay::Right, (0.0, 0.0), false, Duration::ZERO);
        assert_eq!(s.moved((2.0, 0.0)), SwipeStep::Idle, "2 px is not past a mouse's 2");
        assert_eq!(s.moved((3.0, 1.0)), SwipeStep::Moved((3.0, 0.0)));
        assert_eq!(
            s.moved((-20.0, 0.0)),
            SwipeStep::Moved((0.0, 0.0)),
            "clamped: no way back"
        );
        assert!(!s.release(Duration::from_secs(1)));
        assert_eq!(s.moved((51.0, 0.0)), SwipeStep::Moved((51.0, 0.0)));
        assert!(s.release(Duration::from_secs(1)));
        let mut touch = ToastSwipe::new(SwipeWay::Right, (0.0, 0.0), true, Duration::ZERO);
        assert_eq!(touch.moved((8.0, 0.0)), SwipeStep::Idle, "a touch's buffer is 10 px");
    }

    #[test]
    fn an_announcement_reads_the_label_then_each_chunk_as_a_sentence() {
        let label = Spoken::new("Notification").expect("not blank");
        let alt = Spoken::new("Undo the move").expect("not blank");
        let a = Announcement::new()
            .text("Moved to Trash")
            .text("  ")
            .text("3 files left.")
            .action(&alt);
        assert_eq!(
            a.read(&label),
            "Notification. Moved to Trash. 3 files left. Undo the move."
        );
        assert_eq!(Announcement::new().read(&label), "Notification.", "the label alone");
        assert!(Spoken::new(" \t").is_none(), "never blank");
    }

    #[test]
    fn a_start_the_wrong_way_gives_the_press_up() {
        let mut s = ToastSwipe::new(SwipeWay::Right, (0.0, 0.0), false, Duration::ZERO);
        assert_eq!(s.moved((0.0, 5.0)), SwipeStep::Idle);
        assert_eq!(s.moved((60.0, 0.0)), SwipeStep::Idle, "given up for this press");
        assert!(!s.release(Duration::from_secs(1)));
    }
}
