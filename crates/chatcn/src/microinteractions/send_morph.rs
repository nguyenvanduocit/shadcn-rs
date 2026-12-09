//! Send morph interaction.

use super::run_check::pointer_motion;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Bounds, Div, Signal, div, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// Provide valid bounds handling for this component.
pub(super) fn valid_bounds(b: Bounds) -> bool {
    b.x.is_finite() && b.y.is_finite() && b.width.is_finite() && b.height.is_finite() && b.width > 0.0 && b.height > 0.0
}

/// Provide flight layer handling for this component.
pub(super) fn flight_layer(
    from: Bounds,
    to: Bounds,
    ms: u64,
    words: impl Fn() -> String + 'static,
    bubble: bool,
) -> Div {
    let c = crate::use_chatcn();
    let (x, y) = (from.x - to.x, from.y - to.y);
    let secs = Duration::from_millis(ms).as_secs_f32();
    div()
        .position(Position::Absolute)
        .left(to.x)
        .top(to.y)
        .width(to.width)
        .aria_hidden(true)
        .inert(true)
        .padding(10.0)
        .radius(move || c.get().radius.lg)
        .background(move || if bubble { c.get().fill_active } else { c.get().surface })
        .child(text_bound(words))
        .animation(gui::Animation::new(
            vec![
                Keyframe::new(
                    0.0,
                    Pose::default()
                        .translate_x(Some(Calc::px(x)))
                        .translate_y(Some(Calc::px(y)))
                        .scale(Some(0.96))
                        .opacity(Some(0.72)),
                ),
                Keyframe::new(
                    0.45,
                    Pose::default()
                        .translate_x(Some(Calc::px(x * 0.55)))
                        .translate_y(Some(Calc::px(y * 0.55 - 18.0)))
                        .opacity(Some(1.0)),
                ),
                Keyframe::new(
                    1.0,
                    Pose::default()
                        .translate_x(Some(Calc::px(0.0)))
                        .translate_y(Some(Calc::px(0.0)))
                        .scale(Some(1.0))
                        .opacity(Some(1.0)),
                ),
            ],
            secs,
            crate::motion::EASE_OUT,
        ))
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SendMorphProps {
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// to setting.
    pub to: Option<gui::Bounds>,
    /// text setting.
    pub text: String,
    /// duration setting.
    pub duration: u64,
    /// revision setting.
    pub revision: u64,
    /// on land setting.
    pub on_land: Option<gui::Callback<()>>,
}
impl Default for SendMorphProps {
    fn default() -> Self {
        Self {
            from: Default::default(),
            to: Default::default(),
            text: "".into(),
            duration: 420,
            revision: Default::default(),
            on_land: None,
        }
    }
}
impl SendMorphProps {
    setters!(from: Option<gui::Bounds>, to: Option<gui::Bounds>, text: String, duration: u64, revision: u64);
    /// Install the on land callback.
    #[must_use]
    pub fn on_land(mut self, f: impl Fn() + 'static) -> Self {
        self.on_land = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the send morph.
pub fn send_morph<M>(props: impl IntoValue<SendMorphProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let moving = Signal::new(None::<(u64, Bounds, Bounds, u64)>);
        let next = Signal::new(0_u64);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let text = move || p.with(|p| p.text.clone());
        let land = move || {
            moving.set(None);
            if let Some(f) = source.now(|p| p.on_land.clone()) {
                let _ = f.call(());
            }
        };
        let _watch = gui::watch(
            move || p.with(|p| (p.revision, p.text.clone())),
            move |(_, text), _| {
                timer.stop();
                if text.is_empty() {
                    moving.set(None);
                    return;
                }
                let flight = source.now(|p| p.from.zip(p.to).map(|(from, to)| (from, to, p.duration)));
                if let Some((from, to, ms)) =
                    flight.filter(|(a, b, ms)| valid_bounds(*a) && valid_bounds(*b) && *ms > 0)
                    && pointer_motion()
                {
                    let id = next.get_untracked().wrapping_add(1);
                    next.set(id);
                    moving.set(Some((id, from, to, ms)));
                    timer.start(Duration::from_millis(ms), land);
                } else {
                    land();
                }
            },
        );
        let c = crate::use_chatcn();
        div()
            .named("send-morph")
            .position(Position::Relative)
            .child(show(
                move || !text().is_empty(),
                move || {
                    div()
                        .named("send-morph-bubble")
                        .width(move || {
                            p.with(|p| p.to.filter(|b| valid_bounds(*b)).map_or(Length::Auto, |b| px(b.width)))
                        })
                        .margin_left(move || p.with(|p| p.to.filter(|b| valid_bounds(*b)).map_or(0.0, |b| b.x)))
                        .margin_top(move || p.with(|p| p.to.filter(|b| valid_bounds(*b)).map_or(0.0, |b| b.y)))
                        .padding(10.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().fill_active)
                        .opacity(move || if moving.get().is_some() { 0.0 } else { 1.0 })
                        .child(text_bound(text))
                },
            ))
            .child(dynamic_view(
                move || moving.get().map(|(id, _, _, _)| id),
                move |id| {
                    if id.is_none() {
                        return div();
                    }
                    moving
                        .get_untracked()
                        .map_or_else(div, |(_, from, to, ms)| flight_layer(from, to, ms, text, true))
                },
            ))
            .into_element()
    })
    .into_element()
}
