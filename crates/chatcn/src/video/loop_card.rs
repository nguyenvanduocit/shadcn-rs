//! A poster card with intent-gated and manually triggered looping.
use super::parts::{
    ClipSource, Timer, action, animate, clamp, clock_text, col, narrow, panel, picture, ratio, status, title, toggle,
    unit,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Interaction, Signal};
/// Loop direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoopCardMode {
    /// The repeat case.
    #[default]
    Repeat,
    /// The bounce case.
    Bounce,
}
/// Clip processing state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoopCardStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The loading case.
    Loading,
    /// The rendering case.
    Rendering,
    /// The error case.
    Error,
}
/// Inputs for [`loop_card`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LoopCardProps {
    /// The src for this configuration.
    pub src: Option<String>,
    /// The clip for this configuration.
    pub clip: Option<ClipSource>,
    /// The poster for this configuration.
    pub poster: Option<gui::ImageSource>,
    /// Alternative text.
    pub alt: String,
    /// The loop mode for this configuration.
    pub loop_mode: LoopCardMode,
    /// Display title.
    pub title: String,
    /// The meta for this configuration.
    pub meta: String,
    /// The href for this configuration.
    pub href: Option<String>,
    /// Callback invoked for open.
    pub on_open: Option<gui::Callback<Option<String>>>,
    /// The playing for this configuration.
    pub playing: Option<bool>,
    /// The status for this configuration.
    pub status: LoopCardStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Error message, if any.
    pub error: Option<String>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The hover delay for this configuration.
    pub hover_delay: u64,
}
impl Default for LoopCardProps {
    fn default() -> Self {
        Self {
            src: Default::default(),
            clip: Default::default(),
            poster: Default::default(),
            alt: Default::default(),
            loop_mode: Default::default(),
            title: Default::default(),
            meta: Default::default(),
            href: Default::default(),
            on_open: Default::default(),
            playing: Default::default(),
            status: Default::default(),
            progress: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            aspect_ratio: 16.0 / 9.0,
            hover_delay: 120,
        }
    }
}
impl LoopCardProps {
    setters!(src: Option<String>, clip: Option<ClipSource>, poster: Option<gui::ImageSource>, alt: String, loop_mode: LoopCardMode, title: String, meta: String, href: Option<String>, playing: Option<bool>, status: LoopCardStatus, progress: Option<f64>, error: Option<String>, aspect_ratio: f64, hover_delay: u64);
    /// Set the handler.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(Option<String>) + 'static) -> Self {
        self.on_open = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| handler()));
        self
    }
}
/// Build the loop card.
pub fn loop_card<M>(props: impl IntoValue<LoopCardProps, M>) -> Element {
    let props: Value<LoopCardProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let hover = Signal::new(false);
        let start = Signal::new(false);
        let manual = Signal::new(None::<bool>);
        let touch = Signal::new(false);
        let elapsed = Signal::new(0.0);
        let it = Interaction::new();
        let timer = Timer::scoped();
        let requested = move || data.with(|p| p.status == LoopCardStatus::Ready && p.clip.is_some());
        let allowed = move || requested() && !touch.get() && !gui::environment::reduced_motion();
        let playing = move || {
            requested()
                && data.with(|p| p.playing).unwrap_or_else(|| {
                    manual
                        .get()
                        .unwrap_or_else(|| allowed() && (it.focused() || start.get()))
                })
        };
        let _intent = gui::watch(
            move || (hover.get() && allowed(), data.with(|p| p.hover_delay)),
            move |&(over, delay), _| {
                if over {
                    timer.start(std::time::Duration::from_millis(delay), move || start.set(true));
                } else {
                    timer.stop();
                    start.set(false);
                }
            },
        );
        let _reset = gui::watch(playing, move |&on, _| {
            if !on {
                elapsed.set(0.0);
            }
        });
        let duration = move || data.with(|p| p.clip.as_ref().map_or(0.0, ClipSource::duration));
        animate(
            move || playing() && duration() > 0.0,
            move |delta| {
                let period = gui::untrack(duration)
                    * if data.with_untracked(|p| p.loop_mode) == LoopCardMode::Bounce {
                        2.0
                    } else {
                        1.0
                    };
                if period > 0.0 {
                    elapsed.update(|n| *n = (*n + delta).rem_euclid(period));
                }
            },
        );
        let position = move || {
            let time = elapsed.get();
            let total = duration();
            if time > total { total * 2.0 - time } else { time }
        };
        panel("loop-card")
            .on_hover(move |v| {
                hover.set(v);
                if !v && !touch.get_untracked() {
                    manual.set(None);
                }
            })
            .on_touch(move |event| {
                if event.phase == gui::TouchPhase::Started {
                    touch.set(true);
                    hover.set(false);
                }
            })
            .child(
                gui::div()
                    .position(Position::Relative)
                    .child(picture(
                        move || {
                            data.with(|p| {
                                if playing() {
                                    p.clip
                                        .as_ref()
                                        .and_then(|clip| clip.frame_at(position()))
                                        .or_else(|| p.poster.clone())
                                } else {
                                    p.poster.clone()
                                }
                            })
                        },
                        move || data.with(|p| p.alt.clone()),
                        move || narrow(290.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)),
                    ))
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .bottom(0.0)
                            .left(0.0)
                            .height(2.0)
                            .width(move || pct(narrow(ratio(position(), duration()) * 100.0)))
                            .background(move || c.get().accent)
                            .aria_hidden(true),
                    ),
            )
            .child(title(move || data.with(|p| p.title.clone())))
            .child(super::parts::quiet(c, move || data.with(|p| p.meta.clone())))
            .child(toggle(
                action(
                    "loop-card-play",
                    move || {
                        if playing() {
                            format!("Pause preview · {}", clock_text(position()))
                        } else {
                            "Play preview".into()
                        }
                    },
                    move || !requested() || data.with(|p| p.playing.is_some()),
                    move || manual.set(Some(!gui::untrack(playing))),
                ),
                playing,
            ))
            .child(show(
                move || data.with(|p| p.on_open.is_some()),
                move || {
                    action(
                        "loop-card-open",
                        || "Open clip".into(),
                        || false,
                        move || {
                            let (href, open) = latest.now(|p| (p.href.clone(), p.on_open.clone()));
                            if let Some(f) = open {
                                f.call(href);
                            }
                        },
                    )
                    .interaction(it)
                },
            ))
            .child(show(
                move || data.with(|p| p.status != LoopCardStatus::Ready),
                move || {
                    col(4.0)
                        .child(status(move || {
                            data.with(|p| match p.status {
                                LoopCardStatus::Loading => "Loading preview".into(),
                                LoopCardStatus::Rendering => p.progress.map_or_else(
                                    || "Rendering".into(),
                                    |v| format!("Rendering · {:.0}%", unit(v) * 100.0),
                                ),
                                LoopCardStatus::Error => {
                                    p.error.clone().unwrap_or_else(|| "Preview unavailable".into())
                                }
                                LoopCardStatus::Ready => String::new(),
                            })
                        }))
                        .child(show(
                            move || data.with(|p| p.status == LoopCardStatus::Error && p.on_retry.is_some()),
                            move || {
                                super::parts::simple("loop-card-retry", "Retry", move || {
                                    if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                        f.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
