//! Pendulum bell interaction.

use super::run_check::{button, note, toggled};
use gui::Signal;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use std::time::Duration;

fn bell_art(time: f32, ink: gui::Color, ring: gui::Color) -> Vec<gui::Figure> {
    let still = time >= 1.18;
    let shell = if still {
        0.0
    } else {
        (time * 19.0).sin() * 0.42 * (-time * 4.1).exp()
    };
    let clapper = if still {
        0.0
    } else {
        ((time - 0.06).max(0.0) * 16.0).sin() * 0.54 * (-time * 3.2).exp()
    };
    let rotate = |x: f32, y: f32, angle: f32| {
        let (s, c) = angle.sin_cos();
        let y = y - 4.0;
        (17.0 + (x - 17.0) * c - y * s, 4.0 + (x - 17.0) * s + y * c)
    };
    let (ax, ay) = rotate(8.0, 23.0, shell);
    let (bx, by) = rotate(26.0, 23.0, shell);
    let (cx, cy) = rotate(24.0, 6.0, shell);
    let (dx, dy) = rotate(10.0, 6.0, shell);
    let (ex, ey) = rotate(17.0, 25.0, clapper);
    let path = gui::Path::builder()
        .move_to(ax, ay)
        .cubic_to(dx, dy, dx, dy, 17.0, 5.0)
        .cubic_to(cx, cy, cx, cy, bx, by)
        .line_to(ax, ay)
        .close();
    let mut figures = vec![
        crate::data::parts::stroke(path, ink, 1.7, None),
        gui::Path::circle(ex, ey, 2.0).fill(ink),
    ];
    if (0.19..0.39).contains(&time) || (0.50..0.70).contains(&time) {
        let a = if time < 0.39 {
            1.0 - (time - 0.19) / 0.2
        } else {
            1.0 - (time - 0.50) / 0.2
        };
        for x in [4.0, 30.0] {
            figures.push(crate::data::parts::stroke(
                gui::Path::builder().move_to(x, 11.0).line_to(x, 15.0),
                ring.opacity(a),
                1.5,
                None,
            ));
        }
    }
    figures
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PendulumBellProps {
    /// count setting.
    pub count: u32,
    /// open setting.
    pub open: bool,
    /// label setting.
    pub label: String,
    /// on click setting.
    pub on_click: Option<gui::Callback<()>>,
}
impl Default for PendulumBellProps {
    fn default() -> Self {
        Self {
            count: Default::default(),
            open: Default::default(),
            label: "Notifications".into(),
            on_click: None,
        }
    }
}
impl PendulumBellProps {
    setters!(count: u32, open: bool, label: String);
    /// Install the on click callback.
    #[must_use]
    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_click = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the pendulum bell.
pub fn pendulum_bell<M>(props: impl IntoValue<PendulumBellProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let click = Signal::new(0_u64);
        let count = move || p.with(|p| p.count);
        let open = move || p.with(|p| p.open);
        let previous = Signal::new(0_u32);
        let _count = gui::watch(count, move |_, old| previous.set(*old));
        let (at, tick) = super::run_check::phase(
            move || (count(), click.get()),
            Duration::from_millis(1180),
            |old, next| old.0 != next.0 || old.1 != next.1,
        );
        let t = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.18, |start| {
                tick.get().saturating_sub(start).as_secs_f32().clamp(0.0, 1.18)
            })
        };
        let lock = crate::evals::scores_parts::OnePress::new(open);
        let visual_count = move || {
            if t() >= 0.54 {
                return count();
            }
            let f = f64::from(crate::motion::EASE_OUT.at((t() / 0.54).clamp(0.0, 1.0)));
            let before = f64::from(previous.get());
            u32::try_from(crate::generative_ui::parts::whole(
                (before + (f64::from(count()) - before) * f).round(),
            ))
            .unwrap_or(count())
        };
        button(
            "pendulum-bell",
            || String::new(),
            move || {
                click.update(|n| *n = n.wrapping_add(1));
                if let Some(f) = source.now(|p| p.on_click.clone()) {
                    lock.run(|| {
                        let _ = f.call(());
                    });
                }
            },
        )
        .width(50.0)
        .height(44.0)
        .position(Position::Relative)
        .aria_label(move || p.with(|p| format!("{} · {} unread", p.label, p.count)))
        .aria_expanded(move || Some(open()))
        .aria_pressed(move || toggled(open()))
        .child(
            crate::data::parts::canvas(move || bell_art(t(), c.get().fg, c.get().accent))
                .width(34.0)
                .height(32.0)
                .aria_hidden(true),
        )
        .child(show(
            move || count() > 0 || t() < 0.31 && previous.get() > 0,
            move || {
                note(move || visual_count().to_string())
                    .named("pendulum-bell-count")
                    .position(Position::Absolute)
                    .top(1.0)
                    .right(1.0)
                    .aria_hidden(true)
                    .padding_x(4.0)
                    .radius(7.0)
                    .text_size(10.0)
                    .background(move || c.get().accent)
                    .text_color(move || c.get().accent_fg)
                    .scale(move || {
                        if count() == 0 {
                            (1.0 - t() / 0.31).clamp(0.0, 1.0)
                        } else {
                            1.0
                        }
                    })
            },
        ))
        .into_element()
    })
    .into_element()
}
