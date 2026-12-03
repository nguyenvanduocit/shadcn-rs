//! Carousel (`ui/carousel`): slides in a row (or column) shown a view at a
//! time, moved with the previous and next buttons, the arrow keys or autoplay.
//!
//! The behaviour is `primitives::carousel` (shadcn-vue's Carousel over
//! Embla): [`carousel`](fn@crate::carousel) keeps the snap shown, its own or the caller's
//! through `.model(…)` (Embla's `selectedScrollSnap`, which shadcn-vue's API
//! demo reads); its slides join it as they are laid out, so it counts them
//! as Embla does once mounted; the keys, the rotation and the semantics are
//! the primitive's. This file draws the track, the slides' gutters and the
//! arrows.
//!
//! Embla moves the track with a transform each animation frame; here the
//! track is translated by what the primitive says (a fraction of its own
//! size per snap, plus what a drag holds it at), bound to the node so a move
//! renders nothing, and eased over [`SLIDE_SECONDS`] to a snap (`easeOutCubic`),
//! 250 ms back from an overscroll, at once while dragged. Embla measures each
//! slide; `gui` hands a render no sizes, so a slide's step is its declared
//! basis (`.flex_basis(…)`), which holds while no slide outgrows it.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Bind, Computed, Div, Easing, Icon, Length, div, icon};
use primitives::Availability;
use primitives::carousel::{Carousel, CarouselOptions, Motion, Pace, Rotation};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::form::Prop;
use crate::part::{Brand, ScopedPart};
use crate::separator::Orientation;

/// Duration in seconds of the eased transition to a carousel snap.
pub const SLIDE_SECONDS: f32 = 0.4;

/// Live presentation and rotation settings for a carousel.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CarouselProps {
    /// Axis used to lay out the carousel.
    pub orientation: Orientation,
    /// Fraction of the viewport allocated to each slide.
    pub basis: f32,
    /// Interval between automatic advances, when enabled.
    pub autoplay: Option<Duration>,
    /// Stops automatic advancement when the pointer enters.
    pub stop_on_mouse_enter: bool,
}

impl CarouselProps {
    setters!(const
        orientation: Orientation,
        basis: f32,
        autoplay: Option<Duration>,
        stop_on_mouse_enter: bool,
    );
}

impl Default for CarouselProps {
    fn default() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            basis: 1.0,
            autoplay: None,
            stop_on_mouse_enter: false,
        }
    }
}

impl CarouselProps {
    fn rotation(self) -> Option<Rotation> {
        self.autoplay.map(|delay| {
            Rotation::default()
                .pace(Pace::Step {
                    delay,
                    stop_on_last: false,
                })
                .pause_on_hover(self.stop_on_mouse_enter)
                .stop_on_interaction(false)
        })
    }
}

/// Returns the number of snap positions for the slide count and basis.
pub fn carousel_snaps(count: usize, basis: f32) -> usize {
    primitives::carousel::snaps(count, basis)
}

/// Brands children accepted by the carousel scope.
pub enum CarouselParent {}
/// Brands children accepted by the carousel track scope.
pub enum CarouselTrackParent {}
/// A child accepted only by the matching carousel scope.
pub type CarouselPart<'s> = ScopedPart<'s, CarouselParent>;
/// A child accepted only by the matching carousel track scope.
pub type CarouselSlide<'s> = ScopedPart<'s, CarouselTrackParent>;

/// Creates parts tied to one carousel instance.
pub struct CarouselCx<'s> {
    carousel: Carousel,
    brand: Brand<'s>,
}

/// Creates parts tied to one carousel track instance.
pub struct CarouselTrackCx<'s> {
    carousel: Carousel,
    brand: Brand<'s>,
}

/// The current snap belongs to `index`. Slides register as they are laid out.
pub fn carousel<M>(
    index: impl Into<Bind<usize>>,
    props: impl IntoValue<CarouselProps, M>,
    body: impl for<'s> FnOnce(CarouselCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let index = index.into();
    let props = Prop(props.into_value());
    once::component(move || {
        let props = Computed::new(move || props.get());
        let rotation = move || props.get().rotation();
        let carousel = Carousel::new(
            once::use_model(index),
            move || {
                let p = props.get();
                CarouselOptions::default()
                    .orientation(match p.orientation {
                        Orientation::Horizontal => Axis::Horizontal,
                        Orientation::Vertical => Axis::Vertical,
                    })
                    .per_view(p.basis)
                    .at_end(Availability::Disabled)
                    .duration(Duration::from_secs_f32(SLIDE_SECONDS))
            },
            gui::untracked(rotation),
            primitives::use_direction(None),
        );
        gui::watch(rotation, move |new, _| carousel.set_rotation(*new));
        body(CarouselCx {
            carousel,
            brand: Default::default(),
        })
    })
}

impl<'s> CarouselCx<'s> {
    /// Collects the scoped carousel parts in a focusable root.
    pub fn region(&self, style: impl FnOnce(Div) -> Div, parts: impl IntoIterator<Item = CarouselPart<'s>>) -> Div {
        self.carousel.root(
            style(div().named("carousel").position(Position::Relative))
                .focusable()
                .children(parts.into_iter().map(ScopedPart::take)),
        )
    }

    /// Configure the translated track. CSS resolves each slide's percentage basis against it.
    pub fn content(
        &self,
        track: impl FnOnce(Div) -> Div,
        slides: impl for<'t> FnOnce(CarouselTrackCx<'t>) -> Vec<CarouselSlide<'t>>,
    ) -> CarouselPart<'s> {
        let carousel = self.carousel;
        let vertical = move || carousel.options().orientation == Axis::Vertical;
        let direction = move || {
            if vertical() {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            }
        };
        let slider = div()
            .named("carousel-slider")
            .display(Display::Flex)
            .position(Position::Relative)
            .flex_shrink(0.0)
            .transition(Properties::TRANSFORM)
            .duration_ms(move || carousel.move_duration().as_secs_f32() * 1000.0)
            .ease(move || match carousel.motion() {
                Motion::Bounce => Easing::CubicBezier(0.0, 0.0, 0.58, 1.0),
                Motion::Snap | Motion::Follow => Easing::CubicBezier(0.33, 1.0, 0.68, 1.0),
            })
            .flex_direction(direction)
            .width(move || if vertical() { Length::Auto } else { pct(100.0) })
            .height(move || if vertical() { pct(100.0) } else { Length::Auto })
            .translate_x(move || if vertical() { Calc::px(0.0) } else { carousel.offset() })
            .translate_y(move || if vertical() { carousel.offset() } else { Calc::px(0.0) })
            .children(
                slides(CarouselTrackCx {
                    carousel,
                    brand: Default::default(),
                })
                .into_iter()
                .map(ScopedPart::take),
            );
        let track = track(
            div()
                .named("carousel-track")
                .display(Display::Flex)
                .flex_direction(direction)
                .margin_left(move || if vertical() { 0.0 } else { -16.0 })
                .margin_top(move || if vertical() { -16.0 } else { 0.0 })
                .height(move || if vertical() { pct(100.0) } else { Length::Auto }),
        )
        .child(slider);
        ScopedPart::new(carousel.content(div().named("carousel-content").overflow(Overflow::Hidden).child(track)))
    }

    /// Builds a control that moves to the previous snap position.
    pub fn previous(&self) -> CarouselPart<'s> {
        self.arrow(false)
    }
    /// Builds a control that advances to the next snap position.
    pub fn next(&self) -> CarouselPart<'s> {
        self.arrow(true)
    }

    fn arrow(&self, next: bool) -> CarouselPart<'s> {
        let carousel = self.carousel;
        let vertical = move || carousel.options().orientation == Axis::Vertical;
        let (theme, design) = (crate::use_theme(), crate::use_design());
        let glyph = if next { Icon::ChevronRight } else { Icon::ChevronLeft };
        let half = move || design.size().sm / 2.0;
        let b = button(ButtonVariant::Outline, ButtonSize::IconSm)
            .named(if next { "carousel-next" } else { "carousel-previous" })
            .position(Position::Absolute)
            .radius(move || {
                theme.corner(match design.corners().control.default_size {
                    crate::design::Corner::None => crate::design::Corner::None,
                    _ => crate::design::Corner::Full,
                })
            })
            .disabled(move || !carousel.step_availability(next).actionable())
            .margin_left(move || if vertical() { -half() } else { 0.0 })
            .margin_top(move || if vertical() { 0.0 } else { -half() })
            .left(move || {
                if vertical() {
                    pct(50.0)
                } else if next {
                    Length::Auto
                } else {
                    gui::px(-48.0)
                }
            })
            .right(move || {
                if next && !vertical() {
                    gui::px(-48.0)
                } else {
                    Length::Auto
                }
            })
            .top(move || {
                if !vertical() {
                    pct(50.0)
                } else if next {
                    Length::Auto
                } else {
                    gui::px(-48.0)
                }
            })
            .bottom(move || {
                if next && vertical() {
                    gui::px(-48.0)
                } else {
                    Length::Auto
                }
            })
            .child(icon(glyph).rotate(move || if vertical() { 90.0 } else { 0.0 }))
            .into_div();
        ScopedPart::new(carousel.step_button(b, next))
    }
}

impl<'s> CarouselTrackCx<'s> {
    /// Configures a slide whose size follows the track orientation and slide basis.
    pub fn item(&self, build: impl FnOnce(Div) -> Div) -> CarouselSlide<'s> {
        let carousel = self.carousel;
        let vertical = move || carousel.options().orientation == Axis::Vertical;
        let root = div()
            .named("carousel-item")
            .min_width(0.0)
            .flex_shrink(0.0)
            .padding_left(move || if vertical() { 0.0 } else { 16.0 })
            .padding_top(move || if vertical() { 16.0 } else { 0.0 })
            .flex_basis(move || Length::Fraction(carousel.options().per_view));
        ScopedPart::new(carousel.slide(build(root), carousel.slide_key()))
    }
}
