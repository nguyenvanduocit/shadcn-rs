//! Streaming caret: the kit's mark at the end of text the model is writing. A small rounded square sized from the
//! text it follows (0.55 of its size), solid while tokens arrive, blinking slowly once they have held still for
//! `idle` (600 ms) or the caller says the model is waiting, and gone when the text is done.
//!
//! Decorative: hidden from the reader, who hears the message's busy state instead.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{ComponentElement, Effect, Scope, Signal, div};

use crate::motion;
use crate::theme::use_chatcn;

/// Where the text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CaretStatus {
    /// Tokens are arriving: solid, blinking only after `idle` without one.
    #[default]
    Streaming,
    /// The model is there but writing nothing: blinking.
    Waiting,
    /// Finished: no caret.
    Done,
}

/// What the streaming caret shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct StreamingCaretProps {
    /// Streaming, waiting or done (a value or a closure).
    pub status: Value<CaretStatus>,
    /// What changes with each token, read tracked: each change restarts the quiet time.
    pub activity: Option<Rc<dyn Fn()>>,
    /// Quiet time before a streaming caret blinks.
    pub idle: Duration,
    /// The size of the text it follows, in px; the square is 0.55 of it.
    pub text_size: f32,
}

impl Default for StreamingCaretProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(CaretStatus::Streaming),
            activity: None,
            idle: Duration::from_millis(600),
            text_size: 15.0,
        }
    }
}

impl StreamingCaretProps {
    setters!(idle: Duration, text_size: f32);

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<CaretStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`activity`](Self::activity): a closure reading what changes with each token (`move || text.get()`).
    #[must_use]
    pub fn activity<T: 'static>(mut self, activity: impl Fn() -> T + 'static) -> Self {
        self.activity = Some(Rc::new(move || {
            let _ = activity();
        }));
        self
    }
}

/// The square's side for text of `text_size` px.
#[must_use]
pub fn caret_side(text_size: f32) -> f32 {
    (text_size * 0.55).round().max(4.0)
}

/// A streaming caret: an instance that keeps its quiet-time timer.
#[must_use]
pub fn streaming_caret(props: StreamingCaretProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let StreamingCaretProps {
            status,
            activity,
            idle,
            text_size,
        } = props;
        let quiet = Signal::labeled("caret quiet", false);
        let pending: Signal<Option<TimerId>> = Signal::new(None);
        let owner = Scope::new();
        // Each token restarts the quiet time; mounting starts it too.
        let _activity = Effect::new(move || {
            if let Some(a) = &activity {
                a();
            }
            gui::untrack(|| {
                if let Some(t) = pending.get_untracked() {
                    clock::cancel(t);
                }
                quiet.set(false);
                pending.set(Some(owner.run(|| clock::after(idle, move || quiet.set(true)))));
            });
        });
        let status_now = status.clone();
        let blinking = move || {
            let s = crate::read(&status_now);
            (s == CaretStatus::Waiting || (s == CaretStatus::Streaming && quiet.get())) && !motion::reduced()
        };
        let side = caret_side(text_size);
        show(
            move || crate::read(&status) != CaretStatus::Done,
            move || {
                let blinking = blinking.clone();
                div()
                    .named("streaming-caret")
                    .aria_hidden(true)
                    .flex_shrink(0.0)
                    .size(side)
                    .margin_left(2.0)
                    .margin_bottom((text_size * 0.3).round())
                    .child(dynamic_blink(c, (side * 0.22).round(), blinking))
            },
        )
    })
}

/// The square: an animated layer while `blinking`, a still one otherwise (a solid caret runs no animation).
fn dynamic_blink(
    c: crate::ChatcnHandle,
    radius: f32,
    blinking: impl Fn() -> bool + 'static,
) -> gui::component::Dynamic {
    gui::component::dynamic_view(blinking, move |on| {
        div()
            .named(if *on {
                "streaming-caret-blink"
            } else {
                "streaming-caret-solid"
            })
            .size(pct(100.0))
            .radius(radius)
            .background(move || c.get().accent)
            .when(*on, |d| d.animation(motion::blink()))
    })
}
