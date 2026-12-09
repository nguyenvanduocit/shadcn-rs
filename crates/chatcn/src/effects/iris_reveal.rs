//! Open or close a circular aperture around mounted content.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{size, tween, unit};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Div, Signal, div, text_bound};

/// Opening point in window coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IrisOrigin {
    /// Window x coordinate.
    pub x: f32,
    /// Window y coordinate.
    pub y: f32,
    /// Open immediately for a keyboard activation.
    pub keyboard: bool,
}

impl IrisOrigin {
    /// Capture a pointer location.
    #[must_use]
    pub fn pointer(event: &gui::ClickEvent) -> Self {
        Self {
            x: event.x,
            y: event.y,
            keyboard: false,
        }
    }
    /// Use a trigger's center for a keyboard activation.
    #[must_use]
    pub fn keyboard(bounds: gui::Bounds) -> Self {
        Self {
            x: bounds.x + bounds.width * 0.5,
            y: bounds.y + bounds.height * 0.5,
            keyboard: true,
        }
    }
}

/// Mount a custom child in the aperture. Its setup is owned by the mounted branch.
pub fn iris_reveal_with<M>(
    props: impl IntoValue<IrisRevealProps, M>,
    child: impl Fn() -> Element + Clone + 'static,
) -> Element {
    let props = props.into_value();
    once::component(move || {
        let child = child.clone();
        let data = props.clone();
        let source = crate::agents::parts::Latest::new(data.clone());
        aperture(Computed::new(move || crate::read(&data)), source, child)
    })
    .into_element()
}

fn aperture(
    data: Computed<IrisRevealProps>,
    source: crate::agents::parts::Latest<IrisRevealProps>,
    child: impl Fn() -> Element + 'static,
) -> Div {
    let c = use_chatcn();
    let bounds = Signal::new(None::<gui::Bounds>);
    let from = Signal::new(0.0_f32);
    let to = Signal::new(0.0_f32);
    let sequence = Signal::new(0_u64);
    let has_change = Signal::new(false);
    let open = move || data.with(|p| p.open);
    let by_key = move || data.with(|p| p.origin.is_some_and(|o| o.keyboard));
    let seconds = move || {
        data.with(|p| {
            if by_key() {
                0.0
            } else if crate::motion::reduced() {
                crate::motion::FAST
            } else if p.open {
                f32::from(p.duration_ms) / 1_000.0
            } else {
                crate::motion::exit_of(f32::from(p.duration_ms) / 1_000.0)
            }
        })
    };
    let phase = tween(move || sequence.get(), seconds, false);
    let real = Computed::new(move || {
        if let Some(p) = data.with(|p| p.progress) {
            return unit(p);
        }
        let p = phase();
        let eased = if open() {
            1.0 - (1.0 - p).powi(3)
        } else {
            p * p * (3.0 - 2.0 * p)
        };
        (to.get() - from.get()).mul_add(eased, from.get())
    });
    gui::component::on_mounted(move || {
        let initial = f32::from(u8::from(gui::untrack(open)));
        to.set(initial);
        from.set(initial);
    });
    let finish = move || {
        source.now(|p| {
            if let Some(call) = &p.on_open_change_complete {
                call.call(p.open);
            }
        })
    };
    gui::watch(open, move |on, _| {
        from.set(real.get_untracked());
        to.set(f32::from(u8::from(*on)));
        if gui::untrack(by_key) {
            finish();
        } else {
            has_change.set(true);
            sequence.update(|n| *n = n.saturating_add(1));
        }
    });
    gui::watch(
        move || phase() >= 1.0,
        move |done, _| {
            if *done && has_change.get_untracked() {
                has_change.set(false);
                finish();
            }
        },
    );
    let width = move || size(data.with(|p| p.width), 340.0);
    let height = move || size(data.with(|p| p.height), 180.0);
    let origin = move || {
        let (w, h) = (width(), height());
        data.with(|p| p.origin)
            .zip(bounds.get())
            .map_or((w * 0.5, h * 0.5), |(origin, b)| {
                ((origin.x - b.x).clamp(0.0, w), (origin.y - b.y).clamp(0.0, h))
            })
    };
    let radius = move || {
        let (x, y) = origin();
        x.max(width() - x).hypot(y.max(height() - y)) * real.get()
    };
    let plain = move || crate::motion::reduced() || gui::untrack(by_key);
    let fully = move || real.get() >= 1.0;
    div()
        .named("iris-reveal")
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .width(width)
        .height(height)
        .on_measured(move |gui::Placed { bounds: b, .. }| bounds.set(Some(*b)))
        .child(show(
            move || data.with(|p| p.keep_mounted) || open() || real.get() > 0.0,
            move || {
                div()
                    .named("iris-reveal-aperture")
                    .position(Position::Absolute)
                    .overflow(Overflow::Hidden)
                    .left(move || if plain() || fully() { 0.0 } else { origin().0 - radius() })
                    .top(move || if plain() || fully() { 0.0 } else { origin().1 - radius() })
                    .width(move || if plain() || fully() { width() } else { radius() * 2.0 })
                    .height(move || if plain() || fully() { height() } else { radius() * 2.0 })
                    .radius(move || if plain() || fully() { 0.0 } else { radius() })
                    .opacity(move || if plain() { real.get() } else { 1.0 })
                    .inert(move || !open())
                    .aria_hidden(move || !open())
                    .child(
                        div()
                            .position(Position::Absolute)
                            .width(width)
                            .height(height)
                            .left(move || if plain() || fully() { 0.0 } else { radius() - origin().0 })
                            .top(move || if plain() || fully() { 0.0 } else { radius() - origin().1 })
                            .background(move || c.get().card)
                            .padding(12.0)
                            .child(child()),
                    )
            },
        ))
}

/// Inputs to [iris_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct IrisRevealProps {
    /// open.
    pub open: bool,
    /// origin.
    pub origin: Option<IrisOrigin>,
    /// progress.
    pub progress: Option<f32>,
    /// duration ms.
    pub duration_ms: u16,
    /// keep mounted.
    pub keep_mounted: bool,
    /// on open change complete.
    pub on_open_change_complete: Option<Callback<bool>>,
    /// content.
    pub content: String,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
}

impl Default for IrisRevealProps {
    fn default() -> Self {
        Self {
            open: Default::default(),
            origin: Default::default(),
            progress: Default::default(),
            duration_ms: 280,
            keep_mounted: Default::default(),
            on_open_change_complete: Default::default(),
            content: Default::default(),
            width: 340.0,
            height: 180.0,
        }
    }
}

impl IrisRevealProps {
    /// Set open.
    #[must_use]
    pub fn open(mut self, value: bool) -> Self {
        self.open = value;
        self
    }

    /// Set origin.
    #[must_use]
    pub fn origin(mut self, value: Option<IrisOrigin>) -> Self {
        self.origin = value;
        self
    }

    /// Set progress.
    #[must_use]
    pub fn progress(mut self, value: Option<f32>) -> Self {
        self.progress = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set keep mounted.
    #[must_use]
    pub fn keep_mounted(mut self, value: bool) -> Self {
        self.keep_mounted = value;
        self
    }

    /// Set the on open change complete callback.
    #[must_use]
    pub fn on_open_change_complete(mut self, callback: impl Fn(bool) + 'static) -> Self {
        self.on_open_change_complete = Some(Callback::new(callback));
        self
    }

    /// Set content.
    #[must_use]
    pub fn content(mut self, value: String) -> Self {
        self.content = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set height.
    #[must_use]
    pub fn height(mut self, value: f32) -> Self {
        self.height = value;
        self
    }
}

/// Open or close a circular aperture around mounted content.
pub fn iris_reveal<M>(props: impl IntoValue<IrisRevealProps, M>) -> Element {
    let props: Value<IrisRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        aperture(data, source, move || {
            text_bound(move || data.with(|p| p.content.clone())).into_element()
        })
    })
    .into_element()
}
