//! Pixel like interaction.

use super::run_check::{button, toggled};
use gui::Signal;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use std::time::Duration;

fn heart_pixels(level: f32, burst: f32, ink: gui::Color, edge: gui::Color) -> Vec<gui::Figure> {
    const HEART: [u16; 8] = [
        0b01100110, 0b11111111, 0b11111111, 0b11111111, 0b01111110, 0b00111100, 0b00011000, 0,
    ];
    let mut dots = Vec::new();
    for (y, bits) in HEART.into_iter().enumerate() {
        let y = crate::generative_ui::parts::fcount(y);
        for x in 0_u8..8 {
            if bits & (128_u16 >> x) == 0 {
                continue;
            }
            let xx = f32::from(x);
            let wave = ((xx * 0.85 + burst * 6.0).sin() * 0.10 * (1.0 - burst)).max(-0.08);
            let fill = 7.0 - y <= 7.0 * (level + wave);
            dots.push(gui::Path::rect(3.0 + xx * 3.0, 1.0 + y * 3.0, 2.6, 2.6).fill(if fill { ink } else { edge }));
        }
    }
    if (0.72..0.99).contains(&burst) {
        let t = (burst - 0.72) / 0.27;
        for (x, y) in [(-1.0_f32, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            dots.push(
                gui::Path::rect(14.0 + x * (7.0 + 8.0 * t), 11.0 + y * (7.0 + 7.0 * t), 2.0, 2.0)
                    .fill(ink.opacity(1.0 - t)),
            );
        }
    }
    dots
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PixelLikeProps {
    /// liked setting.
    pub liked: Option<bool>,
    /// default liked setting.
    pub default_liked: bool,
    /// on liked change setting.
    pub on_liked_change: Option<gui::Callback<bool>>,
    /// count setting.
    pub count: u64,
    /// label setting.
    pub label: String,
}
impl Default for PixelLikeProps {
    fn default() -> Self {
        Self {
            liked: Default::default(),
            default_liked: Default::default(),
            on_liked_change: None,
            count: Default::default(),
            label: "Like".into(),
        }
    }
}
impl PixelLikeProps {
    setters!(liked: Option<bool>, default_liked: bool, count: u64, label: String);
    /// Install the on liked change callback.
    #[must_use]
    pub fn on_liked_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_liked_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the pixel like.
pub fn pixel_like<M>(props: impl IntoValue<PixelLikeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(gui::untrack(move || p.with(|p| p.default_liked)));
        let liked = move || p.with(|p| p.liked).unwrap_or_else(|| local.get());
        let hover = Signal::new(false);
        let (at, tick) = super::run_check::phase(liked, Duration::from_millis(720), |_, _| true);
        let (hover_at, hover_tick) =
            super::run_check::phase(move || hover.get(), Duration::from_millis(320), |_, on| *on);
        let progress = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                crate::motion::EASE_OUT.at((tick.get().saturating_sub(t).as_secs_f32() / 0.72).clamp(0.0, 1.0))
            })
        };
        let amount = move || {
            if liked() {
                progress()
            } else if hover.get() {
                let t = hover_at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                    (hover_tick.get().saturating_sub(t).as_secs_f32() / 0.32).clamp(0.0, 1.0)
                });
                (1.0 - progress()).max(0.16 + 0.10 * (std::f32::consts::PI * t).sin())
            } else {
                1.0 - progress()
            }
        };
        let count = move || p.with(|p| p.count);
        let past = Signal::new(0_u64);
        let _count = gui::watch(count, move |_, old| past.set(*old));
        let display = move || {
            let n = count();
            if (0.78..1.0).contains(&progress()) {
                let before = past.get();
                let moved = n.abs_diff(before);
                if moved <= 3 {
                    return if progress() > 0.90 {
                        n.to_string()
                    } else {
                        before.to_string()
                    };
                }
            }
            n.to_string()
        };
        let guard = crate::evals::scores_parts::OnePress::new(liked);
        button("pixel-like", display, move || {
            let next = !liked();
            let (controlled, change) = source.now(|p| (p.liked.is_some(), p.on_liked_change.clone()));
            guard.run(|| {
                if !controlled {
                    local.set(next);
                }
                if let Some(f) = change {
                    let _ = f.call(next);
                }
            });
        })
        .aria_label(move || p.with(|p| format!("{} · {} likes", p.label, p.count)))
        .aria_pressed(move || toggled(liked()))
        .on_hover(move |on| hover.set(on))
        .unavailable(move || p.with(|p| p.liked.is_some() && p.on_liked_change.is_none()))
        .child(
            crate::data::parts::canvas(move || {
                heart_pixels(
                    amount(),
                    if liked() { progress() } else { 1.0 },
                    c.get().status.red.fg,
                    c.get().border,
                )
            })
            .width(30.0)
            .height(26.0)
            .aria_hidden(true),
        )
        .into_element()
    })
    .into_element()
}
