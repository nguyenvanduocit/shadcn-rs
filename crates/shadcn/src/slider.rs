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
use gui::{Axis, Bind, Div, Model, div, px};
use primitives::slider::{Slide, Slider, SliderConfig};
use primitives::{Availability, use_direction};

/// Configures the values of the thumbs and the numeric limits and step shared by them.
#[derive(Clone)]
pub struct SliderRoot {
    value: Bind<Vec<f64>>,
    on_commit: Option<gui::Callback<Vec<f64>>>,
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
        on_commit: None,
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
    /// Calls the supplied callback with the values at each commit: a key that changed one, or a release that ended a
    /// drag that changed one.
    pub fn on_commit(mut self, f: impl Into<gui::Callback<Vec<f64>>>) -> Self {
        self.on_commit = Some(f.into());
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
            if let Some(f) = self.on_commit {
                slider.set_on_commit(f);
            }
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

fn track(slider: Slider) -> gui::Element {
    let theme = crate::use_theme();
    let design = crate::use_design();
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
        .inset(move || {
            let (left, right, top, bottom) = ends.get();
            gui::style::Edges {
                left: Length::Fraction(left),
                right: Length::Fraction(right),
                top: Length::Fraction(top),
                bottom: Length::Fraction(bottom),
            }
        });
    div()
        .named("slider-track")
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .child(range)
        .into_element()
        .restyle(move |s| {
            let thickness = px(design.slider().track);
            let (width, height) = if horizontal() {
                (pct(100.0), thickness)
            } else {
                (thickness, pct(100.0))
            };
            s.width(width)
                .height(height)
                .radius(theme.corner(design.corners().indicator))
                .background(theme.ink(design.slider().track_fill))
        })
}

fn thumb(slider: Slider, i: usize) -> gui::Element {
    let t = crate::use_theme();
    let design = crate::use_design();
    let d = div()
        .named("slider-thumb")
        .transition(Properties::COLOR | Properties::SHADOW)
        .position(Position::Absolute)
        .with_interaction(|d, it| {
            d.ring(move || {
                let parts = design.slider();
                if it.hovered() || it.focus_visible() || parts.thumb_ring_pressed && it.pressed() {
                    Some(Ring::new(
                        parts.thumb_ring,
                        t.colors().ring.opacity(design.focus().ring_alpha),
                    ))
                } else {
                    let tint = t.ink(parts.thumb_rest_ring);
                    (tint.a > 0.0).then(|| Ring::new(1.0, tint))
                }
            })
        });
    slider.thumb(d, i).into_element().restyle(move |s| {
        let parts = design.slider();
        let [along, across] = parts.thumb;
        let fraction = f64_to_f32(slider.fraction(i));
        let travel = Length::calc(fraction, -along * fraction);
        let center = Length::calc(0.5, -across / 2.0);
        let auto = Length::Auto;
        let (width, height, left, right, top, bottom) = match slider.slide_tracked() {
            Slide::FromLeft => (along, across, travel, auto, center, auto),
            Slide::FromRight => (along, across, auto, travel, center, auto),
            Slide::FromBottom => (across, along, center, auto, auto, travel),
            Slide::FromTop => (across, along, center, auto, travel, auto),
        };
        s.width(width)
            .height(height)
            .duration_ms(design.motion().duration.as_secs_f32() * 1000.0)
            .inset(gui::style::Edges {
                left,
                right,
                top,
                bottom,
            })
            .radius(t.corner(design.corners().indicator))
            .hit_slop(gui::style::Edges::all(parts.hit_slop))
            .border(parts.thumb_border_width)
            .border_color(t.ink(parts.thumb_border))
            .background(t.ink(parts.thumb_fill))
            .shadow(t.shadow(parts.thumb_shadow))
    })
}
/// A fraction of the track as layout takes it.
#[expect(clippy::as_conversions, reason = "a fraction in 0..=1; `as` rounds to nearest")]
fn f64_to_f32(v: f64) -> f32 {
    v as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::window::Input;
    use gui::{Color, Scenario, ScenarioError};
    use std::sync::mpsc;

    #[test]
    fn a_drag_commits_once_and_a_press_that_changes_nothing_does_not() -> Result<(), ScenarioError> {
        let (changed, changes) = mpsc::channel();
        let (committed, commits) = mpsc::channel();
        let mut scene = Scenario::measuring(
            move || {
                slider(Orientation::Horizontal)
                    .default_value(vec![50.0])
                    .on_change(move |v| changed.send(v).expect("heard"))
                    .on_commit(move |v| committed.send(v).expect("heard"))
            },
            320,
            80,
            1.0,
        )?;
        scene.settle()?;
        let thumb = scene
            .last()
            .walk()
            .find(|node| node.name == Some("slider-thumb"))
            .expect("mounted slider thumb")
            .bounds(gui::inspect::OUTSIDE);
        let (x, y) = (thumb.x + thumb.width / 2.0, thumb.y + thumb.height / 2.0);

        scene.click(x, y);
        scene.settle()?;
        assert_eq!((changes.try_iter().count(), commits.try_iter().count()), (0, 0));

        scene.send(Input::MouseDown { x, y });
        for dx in [30.0, 60.0, 90.0] {
            scene.hover(x + dx, y);
            scene.settle()?;
        }
        let heard: Vec<Vec<f64>> = changes.try_iter().collect();
        assert!(heard.len() > 1, "{heard:?}");
        assert_eq!(commits.try_iter().count(), 0, "the drag goes on");
        scene.send(Input::MouseUp { x: x + 90.0, y });
        assert_eq!(commits.try_iter().collect::<Vec<_>>(), heard[heard.len() - 1..]);
        Ok(())
    }

    #[test]
    fn luma_replaces_the_resting_thumb_ring_on_hover_and_focus() -> Result<(), ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                crate::with_design(
                    |design| *design = crate::design::LUMA,
                    || {
                        div()
                            .padding(16.0)
                            .child(slider(Orientation::Horizontal).default_value(vec![25.0]))
                    },
                )
                .into_element()
            },
            320,
            80,
            1.0,
        )?;
        scene.settle()?;
        let thumb = |scene: &Scenario| {
            let node = scene
                .last()
                .walk()
                .find(|node| node.name == Some("slider-thumb"))
                .expect("mounted slider thumb");
            (node.bounds(gui::inspect::OUTSIDE), node.look.ring)
        };

        let (bounds, ring) = thumb(&scene);
        let rest = Some(Ring::new(1.0, Color::BLACK.opacity(0.1)));
        let active = Some(Ring::new(4.0, crate::use_theme().colors().ring.opacity(0.3)));
        assert_eq!((bounds.width, bounds.height), (24.0, 16.0));
        assert_eq!(ring, rest);
        scene.hover(bounds.x + 12.0, bounds.y + 8.0);
        scene.settle()?;
        assert_eq!(thumb(&scene), (bounds, active));
        scene.hover(0.0, 0.0);
        scene.settle()?;
        assert_eq!(thumb(&scene), (bounds, rest));
        scene.press(gui::NamedKey::Tab, gui::Modifiers::default());
        scene.settle()?;
        assert_eq!(thumb(&scene), (bounds, active));
        Ok(())
    }
}
