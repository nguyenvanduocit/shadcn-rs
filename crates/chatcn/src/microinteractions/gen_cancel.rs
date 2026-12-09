//! Gen cancel interaction.

use super::run_check::{button, column, note, row};
use super::swipe_reply::fraction;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div};
use std::time::Duration;

use gui::{Color, Figure, Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Current image-generation state.
pub enum GenCancelStatus {
    /// Preview and progress are arriving.
    #[default]
    Generating,
    /// The final image arrived.
    Done,
    /// Work was interrupted.
    Cancelled,
}

fn landscape(w: f32, h: f32, progress: f32, palette: [Color; 4]) -> Vec<Figure> {
    let [sky, near, far, light] = palette;
    let mut shapes = vec![
        Path::rect(0.0, 0.0, w, h).fill(sky),
        Path::circle(w * 0.71, h * 0.32, h * 0.10).fill(light),
        Path::builder()
            .move_to(0.0, h * 0.73)
            .line_to(w * 0.29, h * 0.32)
            .line_to(w * 0.55, h * 0.68)
            .line_to(w * 0.72, h * 0.45)
            .line_to(w, h * 0.76)
            .line_to(w, h)
            .line_to(0.0, h)
            .close()
            .fill(far),
        Path::builder()
            .move_to(0.0, h * 0.88)
            .quad_to(w * 0.42, h * 0.52, w, h * 0.90)
            .line_to(w, h)
            .line_to(0.0, h)
            .close()
            .fill(near),
    ];
    if progress < 1.0 {
        for y in 0_u16..18 {
            for x in 0_u16..32 {
                let mix = x.wrapping_mul(139).wrapping_add(y.wrapping_mul(61)).wrapping_mul(11) % 127;
                let n = f32::from(mix) / 127.0;
                if n > progress {
                    let tone = if mix.is_multiple_of(3) {
                        near
                    } else if mix.is_multiple_of(2) {
                        light
                    } else {
                        far
                    };
                    shapes.push(
                        Path::rect(
                            f32::from(x) * w / 32.0,
                            f32::from(y) * h / 18.0,
                            w / 32.0 + 0.5,
                            h / 18.0 + 0.5,
                        )
                        .fill(tone.opacity((n - progress).min(0.96))),
                    );
                }
            }
        }
    }
    shapes
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct GenCancelProps {
    /// status setting.
    pub status: GenCancelStatus,
    /// progress setting.
    pub progress: f64,
    /// on cancel setting.
    pub on_cancel: Option<gui::Callback<()>>,
    /// on retry setting.
    pub on_retry: Option<gui::Callback<()>>,
    /// prompt setting.
    pub prompt: String,
    /// preview setting.
    pub preview: Option<gui::ImageSource>,
    /// preview steps setting.
    pub preview_steps: Vec<gui::ImageSource>,
}
impl Default for GenCancelProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            progress: Default::default(),
            on_cancel: None,
            on_retry: None,
            prompt: "Image generation".into(),
            preview: Default::default(),
            preview_steps: Default::default(),
        }
    }
}
impl GenCancelProps {
    setters!(status: GenCancelStatus, progress: f64, prompt: String, preview: Option<gui::ImageSource>, preview_steps: Vec<gui::ImageSource>);
    /// Install the on cancel callback.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the gen cancel.
pub fn gen_cancel<M>(props: impl IntoValue<GenCancelProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|x| x.status);
        let progress = move || p.with(|x| fraction(x.progress));

        let frame = move || {
            p.with(|x| {
                (
                    x.status,
                    fraction(x.progress),
                    x.preview.clone(),
                    x.preview_steps.clone(),
                )
            })
        };
        let frozen = Signal::new(None::<(f32, Option<gui::ImageSource>, Vec<gui::ImageSource>)>);
        let _freeze = gui::watch(frame, move |next, previous| {
            if next.0 == GenCancelStatus::Cancelled {
                if frozen.get_untracked().is_none() {
                    let settled = if previous.0 != GenCancelStatus::Done {
                        previous
                    } else {
                        next
                    };
                    frozen.set(Some((settled.1, settled.2.clone(), settled.3.clone())));
                }
            } else {
                frozen.set(None);
            }
        });
        let target = move || match state() {
            GenCancelStatus::Done => 1.0,
            GenCancelStatus::Cancelled => frozen
                .with(|value| value.as_ref().map(|value| value.0))
                .unwrap_or_else(progress),
            GenCancelStatus::Generating => progress(),
        };
        let before = Signal::new(0.0_f32);
        let _prior = gui::watch(target, move |_, old| before.set(*old));
        let (at, tick) = super::run_check::phase(move || (state(), target()), Duration::from_millis(320), |_, _| true);
        let washed = move || state() == GenCancelStatus::Cancelled;
        let visual = move || {
            let base = before.get();
            let end = if washed() { (target() - 0.07).max(0.0) } else { target() };
            at.get().filter(|_| !crate::motion::reduced()).map_or(end, |start| {
                let t = (tick.get().saturating_sub(start).as_secs_f32() / 0.32).clamp(0.0, 1.0);
                base + (end - base) * crate::motion::EASE_OUT.at(t)
            })
        };

        let stage = move || {
            let level = visual();
            if washed()
                && let Some((_, image, steps)) = frozen.get()
            {
                return image_at(level, image, &steps);
            }
            p.with(|x| {
                if x.status == GenCancelStatus::Done {
                    x.preview.clone().or_else(|| x.preview_steps.last().cloned())
                } else {
                    image_at(level, x.preview.clone(), &x.preview_steps)
                }
            })
        };
        let caption = move || {
            let pct = target() * 100.0;
            match state() {
                GenCancelStatus::Generating => format!("Generating, {pct:.0}%"),
                GenCancelStatus::Done => "Image ready".into(),
                GenCancelStatus::Cancelled => format!("Cancelled at {pct:.0}%"),
            }
        };
        let busy = crate::evals::scores_parts::OnePress::new(state);
        let toggle = move || {
            let (s, callback) = source.now(|x| {
                (
                    x.status,
                    match x.status {
                        GenCancelStatus::Generating => x.on_cancel.clone(),
                        GenCancelStatus::Cancelled => x.on_retry.clone(),
                        GenCancelStatus::Done => None,
                    },
                )
            });
            if let Some(f) = callback {
                if s == GenCancelStatus::Generating {
                    if busy.take() {
                        let _ = f.call(());
                    }
                } else {
                    busy.run(|| {
                        let _ = f.call(());
                    });
                }
            }
        };
        let extent = Signal::new((320.0_f32, 174.0_f32));
        column()
            .named("gen-cancel")
            .padding(8.0)
            .border(1.0)
            .radius(move || c.get().radius.lg)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                div()
                    .named("gen-cancel-image")
                    .role(Role::Image)
                    .aria_label(move || p.with(|x| format!("{} · {}", x.prompt, caption())))
                    .height(174.0)
                    .width(pct(100.0))
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .radius(move || c.get().radius.md)
                    .on_measured(move |gui::Placed { bounds: b, .. }| extent.set((b.width, b.height)))
                    .child(dynamic_view(
                        move || crate::agents::parts::Pic(stage()),
                        move |preview| {
                            if let Some(image) = preview.0 {
                                return div()
                                    .width(pct(100.0))
                                    .height(174.0)
                                    .child(gui::image(image).width(pct(100.0)).height(174.0))
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .left(0.0)
                                            .right(0.0)
                                            .bottom(0.0)
                                            .background(move || c.get().bg)
                                            .opacity(move || if washed() { 0.29 } else { 0.0 })
                                            .inert(true),
                                    );
                            }
                            div().width(pct(100.0)).height(174.0).child(
                                crate::data::parts::canvas(move || {
                                    let (w, h) = extent.get();
                                    let t = c.get();
                                    let progress = visual();
                                    let muted = washed();
                                    landscape(
                                        w,
                                        h,
                                        progress,
                                        if muted {
                                            [t.inset, t.fg_muted, t.fill_active, t.border]
                                        } else {
                                            [
                                                t.status.blue.bg,
                                                t.status.green.fg,
                                                t.status.purple.fg,
                                                t.status.amber.fg,
                                            ]
                                        },
                                    )
                                })
                                .width(pct(100.0))
                                .height(174.0)
                                .aria_hidden(true),
                            )
                        },
                    )),
            )
            .child(
                row()
                    .child(
                        note(caption)
                            .named("gen-cancel-status")
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite)
                            .flex_grow(1.0),
                    )
                    .child(show(
                        move || {
                            p.with(|x| match x.status {
                                GenCancelStatus::Generating => x.on_cancel.is_some(),
                                GenCancelStatus::Cancelled => x.on_retry.is_some(),
                                GenCancelStatus::Done => false,
                            })
                        },
                        move || {
                            button(
                                "gen-cancel-action",
                                move || if washed() { "Try again".into() } else { "Cancel".into() },
                                toggle,
                            )
                            .unavailable(move || busy.held())
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
fn image_at(level: f32, image: Option<gui::ImageSource>, steps: &[gui::ImageSource]) -> Option<gui::ImageSource> {
    let count = crate::generative_ui::parts::fcount(steps.len());
    let slot = crate::generative_ui::parts::whole(f64::from((level * count).floor()));
    usize::try_from(slot)
        .ok()
        .and_then(|i| steps.get(i.min(steps.len().saturating_sub(1))))
        .cloned()
        .or(image)
}
