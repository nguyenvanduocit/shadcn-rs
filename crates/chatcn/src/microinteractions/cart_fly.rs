//! Cart fly interaction.

use super::run_check::{button, note, phase, pointer_motion, row};
use super::send_morph::valid_bounds;
use gui::component::once;
use gui::component::{dynamic_view, each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bounds, Role, Signal, div};
use gui::{Computed, Element};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Debug, PartialEq)]
/// A unique request to toss a thumbnail into the cart.
pub struct CartFlight {
    /// Identity reported on landing.
    pub id: u64,
    /// Thumbnail bounds in window coordinates.
    pub source: Bounds,
    /// Decoded thumbnail. If omitted, a themed tile flies to the cart.
    pub preview: Option<gui::ImageSource>,
    /// Flight duration in milliseconds.
    pub duration_ms: u64,
}
/// Request a flight; the mounted cart reports this id through its landing callback.
pub fn fly_to_cart(id: u64, source: Bounds, preview: Option<gui::ImageSource>, duration_ms: Option<u64>) -> CartFlight {
    CartFlight {
        id,
        source,
        preview,
        duration_ms: duration_ms.unwrap_or(640),
    }
}
fn cart_arc(route: Option<(Bounds, Bounds, u64)>) -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    use gui::style::Calc;
    let Some((from, to, millis)) = route else {
        return crate::motion::fade_in(0.0);
    };
    let dx = from.x - to.x;
    let dy = from.y - to.y;
    let frames = (0_u16..=17)
        .map(|frame| {
            let t = f32::from(frame) / 17.0;
            Keyframe::new(
                t,
                Pose::default()
                    .translate_x(Some(Calc::px(dx * (1.0 - t))))
                    .translate_y(Some(Calc::px(dy * (1.0 - t) - 48.0 * 4.0 * t * (1.0 - t))))
                    .scale(Some(1.0 - 0.84 * t))
                    .rotate(Some(-17.0 * t))
                    .opacity(Some(1.0 - t.powi(6))),
            )
        })
        .collect();
    gui::Animation::new(
        frames,
        Duration::from_millis(millis).as_secs_f32(),
        crate::motion::EASE_IN_OUT,
    )
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CartFlyProps {
    /// count setting.
    pub count: u32,
    /// total setting.
    pub total: f64,
    /// currency setting.
    pub currency: String,
    /// flight setting.
    pub flight: Option<CartFlight>,
    /// on land setting.
    pub on_land: Option<gui::Callback<u64>>,
    /// on open setting.
    pub on_open: Option<gui::Callback<()>>,
}
impl Default for CartFlyProps {
    fn default() -> Self {
        Self {
            count: Default::default(),
            total: Default::default(),
            currency: "USD".into(),
            flight: Default::default(),
            on_land: None,
            on_open: None,
        }
    }
}
impl CartFlyProps {
    setters!(count: u32, total: f64, currency: String, flight: Option<CartFlight>);
    /// Install the on land callback.
    #[must_use]
    pub fn on_land(mut self, f: impl Fn(u64) + 'static) -> Self {
        self.on_land = Some(gui::Callback::new(f));
        self
    }
    /// Install the on open callback.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the cart fly.
pub fn cart_fly<M>(props: impl IntoValue<CartFlyProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let cart = Signal::new(None::<Bounds>);
        let root = Signal::new(None::<Bounds>);
        let flights = Signal::new(BTreeMap::<u64, (CartFlight, Bounds, Bounds)>::new());
        let scheduled = gui::Scope::new();
        let latest_flight = Signal::new(None::<u64>);
        let land = source;
        let takeoff = move |request: Option<CartFlight>| {
            let Some(request) = request else {
                return;
            };
            if latest_flight.get_untracked() == Some(request.id)
                || flights.with_untracked(|v| v.contains_key(&request.id))
            {
                return;
            }
            let id = request.id;
            latest_flight.set(Some(id));
            let finish = {
                move || {
                    flights.update(|v| {
                        v.remove(&id);
                    });
                    if let Some(f) = land.now(|x| x.on_land.clone()) {
                        let _ = f.call(id);
                    }
                }
            };
            if pointer_motion()
                && request.duration_ms > 0
                && valid_bounds(request.source)
                && let Some((to, base)) = cart.get_untracked().zip(root.get_untracked())
            {
                let local = |mut b: Bounds| {
                    b.x -= base.x;
                    b.y -= base.y;
                    b
                };
                flights.update(|v| {
                    v.insert(id, (request.clone(), local(request.source), local(to)));
                });
                let duration = Duration::from_millis(request.duration_ms);
                scheduled.run(move || {
                    let _ = gui::clock::after(duration, finish);
                });
            } else {
                finish();
            }
        };
        let request = move || p.with(|x| x.flight.clone());
        gui::component::on_mounted(move || takeoff(request()));
        let _watch = gui::watch(request, move |next, previous| {
            if next.as_ref().map(|x| x.id) != previous.as_ref().map(|x| x.id) {
                takeoff(next.clone());
            }
        });
        let count = move || p.with(|x| x.count);
        let old = Signal::new((0_u32, 0.0));
        let _rolling = gui::watch(move || p.with(|x| (x.count, x.total)), move |_, prev| old.set(*prev));
        let (at, tick) = phase(count, Duration::from_millis(480), |old, next| next > old);
        let time = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                (tick.get().saturating_sub(at).as_secs_f32() / 0.48).clamp(0.0, 1.0)
            })
        };
        let display_count = move || {
            let current = f64::from(count());
            let before = f64::from(old.get().0);
            let value = before + (current - before) * f64::from(crate::motion::EASE_OUT.at(time()));
            crate::generative_ui::parts::whole(value.round())
        };
        let lock = crate::evals::scores_parts::OnePress::new(count);
        row()
            .named("cart-fly")
            .position(Position::Relative)
            .on_measured(move |gui::Placed { bounds: b, .. }| root.set(Some(*b)))
            .child(
                button(
                    "cart-fly-cart",
                    move || format!("Cart · {}", display_count()),
                    move || {
                        if let Some(f) = source.now(|x| x.on_open.clone()) {
                            lock.run(|| {
                                let _ = f.call(());
                            });
                        }
                    },
                )
                .aria_label(move || {
                    if count() == 1 {
                        "Cart, 1 item".into()
                    } else {
                        format!("Cart, {} items", count())
                    }
                })
                .on_measured(move |gui::Placed { bounds: b, .. }| cart.set(Some(*b)))
                .translate_y(move || gui::style::Calc::px((time() * std::f32::consts::PI).sin() * 4.0))
                .child(
                    note(move || {
                        p.with(|x| {
                            let was = old.get().1;
                            let now = x.total;
                            let at = f64::from(crate::motion::EASE_OUT.at(time()));
                            let value = if was.is_finite() && now.is_finite() && at < 1.0 {
                                was * (1.0 - at) + now * at
                            } else {
                                now
                            };
                            if value.is_finite() {
                                crate::commerce::parts::format_price(value, &x.currency)
                            } else {
                                "Total unavailable".into()
                            }
                        })
                    })
                    .aria_hidden(true),
                ),
            )
            .child(
                note(move || format!("{} in cart", count()))
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite),
            )
            .child(each(
                move || flights.with(|v| v.keys().copied().collect::<Vec<_>>()),
                |id| *id,
                move |row| {
                    let id = row.key();
                    let target = move || flights.with(|v| v.get(&id).cloned());
                    div()
                        .position(Position::Absolute)
                        .aria_hidden(true)
                        .inert(true)
                        .overflow(Overflow::Hidden)
                        .left(move || target().map_or(0.0, |v| v.2.x))
                        .top(move || target().map_or(0.0, |v| v.2.y))
                        .width(move || target().map_or(32.0, |v| v.1.width))
                        .height(move || target().map_or(32.0, |v| v.1.height))
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().fill_active)
                        .opacity(move || if crate::motion::reduced() { 0.0 } else { 1.0 })
                        .animation(move || {
                            (!crate::motion::reduced()).then(|| {
                                cart_arc(target().as_ref().map(|(arg, from, to)| (*from, *to, arg.duration_ms)))
                            })
                        })
                        .child(dynamic_view(
                            move || crate::agents::parts::Pic(target().and_then(|x| x.0.preview)),
                            |pic| div().child(pic.0.map(|img| gui::image(img).width(pct(100.0)).height(pct(100.0)))),
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}
/// The cart control and its flight target.
pub use cart_fly as cart_button;
