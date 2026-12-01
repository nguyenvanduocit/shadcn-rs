//! Slider (`ui/slider`): one value, or a range, picked along a track.
//!
//! As reka's `SliderRoot` it keeps its values itself (`default_value`) or
//! in the caller's model (`model`, `v-model`); `on_change` hears each move.
//! Its behaviour (keys, the pointer, snapping, the thumbs' semantics) is
//! `primitives::slider`'s; this module draws it.

use crate::focus::StateLook;
use crate::form::{Prop, with_style_from};
use crate::separator::Orientation;
use gui::layout::engine::typed::{Align as StackAlign, Anchor, Place};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Axis, Bind, Color, Div, Model, div, px};
use primitives::slider::{Slide, Slider, SliderConfig};
use primitives::{Availability, use_direction};

const TRACK: f32 = 6.0;
const THUMB: f32 = 16.0;
const OVERHANG: f32 = (TRACK - THUMB) / 2.0;

/// Configures the values of the thumbs and the numeric limits and step shared by them.
#[derive(Clone)]
pub struct SliderRoot {
    value: Bind<Vec<f64>>,
    orientation: Prop<Orientation>,
    min: Prop<f64>,
    max: Prop<f64>,
    step: Prop<f64>,
    disabled: Prop<bool>,
    name: &'static str,
    root: Div,
}

/// A slider retaining its thumbs by index when the bound values change.
pub fn slider<M>(orientation: impl IntoValue<Orientation, M>) -> SliderRoot {
    let orientation = Prop(orientation.into_value());
    let horizontal = {
        let axis = orientation.clone();
        move || axis.get() == Orientation::Horizontal
    };
    let width = horizontal.clone();
    let height = horizontal.clone();
    let root = div()
        .position(Position::Relative)
        .width(move || if width() { pct(100.0) } else { Length::Auto })
        .height(move || if height() { Length::Auto } else { pct(100.0) })
        .min_height(move || if horizontal() { Length::Auto } else { px(176.0) });
    SliderRoot {
        value: Bind::default_value(vec![0.0]),
        orientation,
        min: Prop::fixed(0.0),
        max: Prop::fixed(100.0),
        step: Prop::fixed(1.0),
        disabled: Prop::fixed(false),
        name: "slider",
        root,
    }
}

impl Fluent for SliderRoot {}
impl Styled for SliderRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}
impl SliderRoot {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<Vec<f64>>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: Vec<f64>) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<Vec<f64>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Sets the lower bound for the slider value.
    pub fn min<M>(mut self, v: impl IntoValue<f64, M>) -> Self {
        self.min = Prop(v.into_value());
        self
    }
    /// Sets the upper bound for the slider value.
    pub fn max<M>(mut self, v: impl IntoValue<f64, M>) -> Self {
        self.max = Prop(v.into_value());
        self
    }
    /// Sets the interval used when stepping the numeric value.
    pub fn step<M>(mut self, v: impl IntoValue<f64, M>) -> Self {
        self.step = Prop(v.into_value());
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(v.into_value());
        self
    }
    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }
}

impl IntoElement for SliderRoot {
    fn into_element(self) -> gui::Element {
        gui::component::once::component(move || {
            let slider = Slider::new(gui::component::once::use_model(self.value), use_direction(None));
            let config = move || {
                (
                    SliderConfig::default()
                        .min(self.min.get())
                        .max(self.max.get())
                        .step(self.step.get())
                        .orientation(match self.orientation.get() {
                            Orientation::Horizontal => Axis::Horizontal,
                            Orientation::Vertical => Axis::Vertical,
                        }),
                    Availability::from_disabled(self.disabled.get()),
                )
            };
            let configure = move |(c, a)| {
                slider.set_config(c);
                slider.set_availability(a);
            };
            configure(gui::untracked(&config));
            gui::watch(config, move |c, _| configure(*c));
            let root = gui::stack(|lay| {
                lay.child(
                    Place {
                        x: StackAlign::Center,
                        y: StackAlign::Center,
                    },
                    track(slider),
                );
                lay.overlay(
                    Anchor::FILL,
                    div().named("slider-thumbs").child(gui::component::each(
                        move || (0..slider.count()).collect(),
                        |i| *i,
                        move |row| thumb(slider, row.key()),
                    )),
                );
            });
            slider.root(
                with_style_from(root, self.root)
                    .named(self.name)
                    .with_interaction(|d, i| d.dim_disabled(i, 0.5)),
            )
        })
        .into_element()
    }
}

fn track(slider: Slider) -> Div {
    let theme = crate::use_theme();
    let horizontal = move || slider.config().orientation == Axis::Horizontal;
    let ends = gui::Computed::new(move || {
        let (lo, hi) = slider.range();
        let (lo, hi) = (f64_to_f32(lo), 1.0 - f64_to_f32(hi));
        match slider.slide_tracked() {
            Slide::FromLeft => (lo, hi, 0.0, 0.0),
            Slide::FromRight => (hi, lo, 0.0, 0.0),
            Slide::FromBottom => (0.0, 0.0, hi, lo),
            Slide::FromTop => (0.0, 0.0, lo, hi),
        }
    });
    let range = div()
        .named("slider-range")
        .position(Position::Absolute)
        .background(move || theme.colors().primary)
        .left(move || Length::Fraction(ends.get().0))
        .right(move || Length::Fraction(ends.get().1))
        .top(move || Length::Fraction(ends.get().2))
        .bottom(move || Length::Fraction(ends.get().3));
    div()
        .named("slider-track")
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .radius(9999.0)
        .background(move || theme.colors().muted)
        .height(move || if horizontal() { px(TRACK) } else { pct(100.0) })
        .width(move || if horizontal() { pct(100.0) } else { px(TRACK) })
        .child(range)
}

fn thumb(slider: Slider, i: usize) -> Div {
    let t = crate::use_theme();
    // Travel the rail less one thumb diameter, keeping both ends within its bounds.
    let position = gui::Computed::new(move || {
        let f = f64_to_f32(slider.fraction(i));
        let offset = Length::calc(f, -THUMB * f);
        match slider.slide_tracked() {
            Slide::FromLeft => (offset, Length::Auto, px(OVERHANG), Length::Auto),
            Slide::FromRight => (Length::Auto, offset, px(OVERHANG), Length::Auto),
            Slide::FromBottom => (px(OVERHANG), Length::Auto, Length::Auto, offset),
            Slide::FromTop => (px(OVERHANG), Length::Auto, offset, Length::Auto),
        }
    });
    let d = div()
        .named("slider-thumb")
        .transition(Properties::COLOR | Properties::SHADOW)
        .position(Position::Absolute)
        .left(move || position.get().0)
        .right(move || position.get().1)
        .top(move || position.get().2)
        .bottom(move || position.get().3)
        .size(THUMB)
        .radius(9999.0)
        .border(1.0)
        .border_color(move || t.colors().primary)
        .background(Color::WHITE)
        .shadow([
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(3.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(-1.0)
                .color(Color::BLACK.opacity(0.1)),
        ])
        .with_interaction(|d, it| {
            d.ring(move || (it.hovered() || it.focus_visible()).then(|| Ring::new(4.0, t.colors().ring.opacity(0.5))))
        });
    slider.thumb(d, i)
}
/// A fraction of the track as layout takes it.
#[expect(clippy::as_conversions, reason = "a fraction in 0..=1; `as` rounds to nearest")]
fn f64_to_f32(v: f64) -> f32 {
    v as f32
}
