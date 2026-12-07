//! Send button: Send that turns into Stop in the same footprint. An arrow while idle, a spinner while the message
//! is submitted, a stop square while the reply streams; each glyph is its own layer, so a change crossfades.
//!
//! Empty is the only reason Send is inactive, and it stays focusable (`aria-disabled`, not disabled): after a
//! stop the input is often empty, and a disabled button would drop focus onto the page. Its accessible name
//! follows the state.

use gui::component::dynamic_view;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Icon, Role, div, icon};

use crate::motion;
use crate::stream::StreamStatus;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SendStatus {
    /// Nothing in flight: Send.
    #[default]
    Idle,
    /// Sent, no token yet: a spinner, and a press stops it.
    Submitting,
    /// The reply streams: Stop.
    Streaming,
}

impl From<StreamStatus> for SendStatus {
    fn from(s: StreamStatus) -> Self {
        match s {
            StreamStatus::Ready | StreamStatus::Error => Self::Idle,
            StreamStatus::Submitted => Self::Submitting,
            StreamStatus::Streaming => Self::Streaming,
        }
    }
}

/// The outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SendButtonShape {
    /// A circle.
    #[default]
    Round,
    /// A rounded square.
    Square,
}

/// The size: 28, 32 or 36 px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SendButtonSize {
    /// 28 px.
    Sm,
    /// 32 px.
    #[default]
    Md,
    /// 36 px.
    Lg,
}

impl SendButtonSize {
    /// Its side and its glyph's, in pixels.
    #[must_use]
    pub const fn px(self) -> (f32, f32) {
        match self {
            Self::Sm => (28.0, 14.0),
            Self::Md => (32.0, 16.0),
            Self::Lg => (36.0, 18.0),
        }
    }
}

/// The accessible names, for the app's language.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SendButtonLabels {
    /// While idle.
    pub send: String,
    /// While streaming.
    pub stop: String,
    /// While submitted.
    pub submitting: String,
}

impl Default for SendButtonLabels {
    fn default() -> Self {
        Self {
            send: "Send message".to_owned(),
            stop: "Stop generating".to_owned(),
            submitting: "Sending, press to stop".to_owned(),
        }
    }
}

impl SendButtonLabels {
    setters!(
        send: String,
        stop: String,
        submitting: String,
    );

    fn of(&self, s: SendStatus) -> String {
        match s {
            SendStatus::Idle => self.send.clone(),
            SendStatus::Submitting => self.submitting.clone(),
            SendStatus::Streaming => self.stop.clone(),
        }
    }
}

/// What the send button shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct SendButtonProps {
    /// Arrow, spinner or stop square; a value or a closure (`move || stream.status().into()`).
    pub status: Value<SendStatus>,
    /// Nothing to send: Send is inactive but focusable.
    pub empty: Value<bool>,
    /// The outline.
    pub shape: SendButtonShape,
    /// The size.
    pub size: SendButtonSize,
    /// The accessible names.
    pub labels: SendButtonLabels,
    /// The composer's shortcut for Send, in ARIA key-shortcut syntax.
    pub shortcut: Option<String>,
    /// Called on a press while idle and not empty.
    pub on_send: Option<Callback<()>>,
    /// Called on a press while submitted or streaming.
    pub on_stop: Option<Callback<()>>,
}

impl Default for SendButtonProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(SendStatus::Idle),
            empty: Value::Fixed(false),
            shape: SendButtonShape::default(),
            size: SendButtonSize::default(),
            labels: SendButtonLabels::default(),
            shortcut: None,
            on_send: None,
            on_stop: None,
        }
    }
}

impl SendButtonProps {
    setters!(
        shape: SendButtonShape,
        size: SendButtonSize,
        labels: SendButtonLabels,
    );

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<SendStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`empty`](Self::empty): a value or a closure.
    #[must_use]
    pub fn empty<M>(mut self, empty: impl IntoValue<bool, M>) -> Self {
        self.empty = empty.into_value();
        self
    }

    /// Set the composer's shortcut for Send.
    #[must_use]
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Set [`on_send`](Self::on_send).
    #[must_use]
    pub fn on_send(mut self, f: impl Fn() + 'static) -> Self {
        self.on_send = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
}

/// A send button. A leaf with no instance: it renders into its caller, and a status change swaps only its glyph.
#[must_use]
pub fn send_button(props: SendButtonProps) -> Div {
    let c = use_chatcn();
    let i = Interaction::new();
    let (side, glyph) = props.size.px();
    let SendButtonProps {
        status,
        empty,
        shape,
        labels,
        shortcut,
        on_send,
        on_stop,
        ..
    } = props;
    let (status_of, empty_of) = (status.clone(), empty.clone());
    let inactive = move || crate::read(&empty_of) && crate::read(&status_of) == SendStatus::Idle;
    let (paint_inactive, label_status, key_status) = (inactive.clone(), status.clone(), status.clone());
    let ink_inactive = inactive.clone();
    let press_status = status.clone();
    let press_empty = empty;
    let el = div()
        .named("send-button")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || Some(labels.of(crate::read(&label_status))))
        .when_some(shortcut, |el, shortcut| {
            el.aria_keyshortcuts(move || (crate::read(&key_status) == SendStatus::Idle).then(|| shortcut.clone()))
        })
        .unavailable(inactive)
        .size(side)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .radius(move || match shape {
            SendButtonShape::Round => side / 2.0,
            SendButtonShape::Square => c.get().radius.md,
        })
        .background(move || {
            let t = c.get();
            if paint_inactive() {
                t.fill_active
            } else if i.hovered() {
                t.primary_hover
            } else {
                t.primary
            }
        })
        .text_color(move || {
            let t = c.get();
            if ink_inactive() { t.fg_faint } else { t.primary_fg }
        })
        .icon_size(glyph)
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| match crate::read(&press_status) {
            SendStatus::Idle if !crate::read(&press_empty) => {
                if let Some(f) = &on_send {
                    let _ = f.call(());
                }
            }
            SendStatus::Idle => {}
            SendStatus::Submitting | SendStatus::Streaming => {
                if let Some(f) = &on_stop {
                    let _ = f.call(());
                }
            }
        })
        .child(dynamic_view(
            move || crate::read(&status),
            move |s| send_glyph(*s, glyph, c),
        ));
    motion::pressable(el, i, 0.94)
}

/// The glyph of `status`, a layer of its own over the button's whole box, so the old one fades out under it.
fn send_glyph(status: SendStatus, glyph: f32, c: ChatcnHandle) -> Div {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)));
    match status {
        SendStatus::Idle => layer
            .named("send-glyph-arrow")
            .animation(motion::swap_in(0.9))
            .child(icon(Icon::ArrowUp)),
        SendStatus::Submitting => layer
            .named("send-glyph-spinner")
            .animation(motion::fade_in(motion::FAST))
            .child(shadcn::spinner().size(glyph)),
        SendStatus::Streaming => layer.named("send-glyph-stop").animation(motion::swap_in(0.5)).child(
            div()
                .size((glyph * 0.62).round())
                .radius(2.0)
                .background(move || c.get().primary_fg),
        ),
    }
}
