//! Media widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row};
use crate::agents::parts::Latest;
use crate::agents::parts::use_now;
use crate::commerce::parts::windowed;
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::div;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use std::time::Duration;

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaWidgetChapter {
    /// at value.
    pub at: f64,
    /// title value.
    pub title: String,
}
impl MediaWidgetChapter {
    setters!(at: f64, title: String);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaWidgetTransport {
    /// position value.
    pub position: f64,
    /// Media identifier supplied by the host.
    pub src: Option<String>,
    /// playing value.
    pub playing: bool,
    /// rate value.
    pub rate: f64,
}
impl MediaWidgetTransport {
    setters!(position: f64, playing: bool, rate: f64);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MediaWidgetProps {
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// kind setting.
    pub kind: MediaWidgetKind,
    /// src setting.
    pub src: Option<String>,
    /// poster setting.
    pub poster: Option<gui::ImageSource>,
    /// duration setting.
    pub duration: f64,
    /// chapters setting.
    pub chapters: Vec<MediaWidgetChapter>,
    /// rates setting.
    pub rates: Vec<f64>,
    /// on transport setting.
    pub on_transport: Option<Callback<MediaWidgetTransport, ()>>,
    /// play label setting.
    pub play_label: String,
    /// pause label setting.
    pub pause_label: String,
}
impl Default for MediaWidgetProps {
    fn default() -> Self {
        Self {
            title: "Recording".to_owned(),
            meta: Default::default(),
            kind: Default::default(),
            src: Default::default(),
            poster: Default::default(),
            duration: Default::default(),
            chapters: Default::default(),
            rates: vec![1.0, 1.25, 1.5, 2.0],
            on_transport: None,
            play_label: "Play".to_owned(),
            pause_label: "Pause".to_owned(),
        }
    }
}
impl MediaWidgetProps {
    setters!(title: String, meta: Vec<String>, kind: MediaWidgetKind, src: Option<String>, poster: Option<gui::ImageSource>, duration: f64, chapters: Vec<MediaWidgetChapter>, rates: Vec<f64>, play_label: String, pause_label: String);
    /// Install the on transport handler.
    #[must_use]
    pub fn on_transport(mut self, f: impl Fn(MediaWidgetTransport) + 'static) -> Self {
        self.on_transport = Some(Callback::new(f));
        self
    }
}

/// Player layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaWidgetKind {
    /// Player with a picture.
    #[default]
    Video,
    /// Controls only.
    Audio,
}

/// Build the media widget.
pub fn media_widget<M>(props: impl IntoValue<MediaWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let start = Signal::new(0.0_f64);
        let rate = Signal::new(1.0_f64);
        let since = Signal::new(None::<Duration>);
        let fullscreen = Signal::new(false);
        let _reset_source = gui::watch(
            move || p.with(|p| p.src.clone()),
            move |_, _| {
                since.set(None);
                start.set(0.0);
            },
        );
        let tick = use_now(Duration::from_millis(100), move || since.get().is_some());
        let length = move || {
            p.with(|p| {
                if p.duration.is_finite() {
                    p.duration.max(0.0)
                } else {
                    0.0
                }
            })
        };
        let time_at = move |now: Duration| {
            let elapsed = since.get().map_or(0.0, |at| now.saturating_sub(at).as_secs_f64());
            (start.get() + elapsed * rate.get()).clamp(0.0, length())
        };
        let time = move || time_at(tick.get());
        let scrub = Signal::new(vec![0.0]);
        let _follow = gui::watch(time, move |t, _| scrub.set(vec![*t]));
        let update = move |position: f64, playing: bool, speed: f64| {
            let position = position.clamp(0.0, length());
            let playing = playing && position < length();
            start.set(position);
            since.set(playing.then(gui::clock::current_time));
            rate.set(speed);
            if let Some(f) = source.now(|p| p.on_transport.clone()) {
                let _ = f.call(MediaWidgetTransport {
                    src: source.now(|p| p.src.clone()),
                    position,
                    playing,
                    rate: speed,
                });
            }
        };
        let _finish = gui::watch(
            move || since.get().is_some() && time() >= length(),
            move |ended, _| {
                if *ended {
                    update(length(), false, rate.get_untracked());
                }
            },
        );
        let toggle = move || {
            let position = time_at(gui::clock::current_time());
            let playing = since.get_untracked().is_some();
            update(
                if !playing && position >= length() {
                    0.0
                } else {
                    position
                },
                !playing,
                rate.get_untracked(),
            );
        };
        let skip = move |by: f64| {
            update(
                time_at(gui::clock::current_time()) + by,
                since.get_untracked().is_some(),
                rate.get_untracked(),
            )
        };
        let chapter_step = move |previous: bool| {
            let t = time_at(gui::clock::current_time());
            let chapter = p.with(|p| {
                let candidates = p
                    .chapters
                    .iter()
                    .map(|chapter| chapter.at)
                    .filter(|at| at.is_finite() && *at >= 0.0 && *at <= length());
                if previous {
                    candidates.filter(|at| *at < t - 0.25).max_by(f64::total_cmp)
                } else {
                    candidates.filter(|at| *at > t + 0.25).min_by(f64::total_cmp)
                }
            });
            if let Some(at) = chapter {
                update(at, true, rate.get_untracked());
            }
        };
        card("media-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .on_key_down(move |event| {
                match &event.key {
                    Key::Named(NamedKey::Space) => toggle(),
                    Key::Named(NamedKey::ArrowLeft) => skip(-5.0),
                    Key::Named(NamedKey::ArrowRight) => skip(5.0),
                    Key::Character(key) if key.eq_ignore_ascii_case("k") => toggle(),
                    Key::Character(key) if key.eq_ignore_ascii_case("j") => skip(-10.0),
                    Key::Character(key) if key.eq_ignore_ascii_case("l") => skip(10.0),
                    Key::Character(key) if key.eq_ignore_ascii_case("n") => chapter_step(false),
                    Key::Character(key) if key.eq_ignore_ascii_case("p") => chapter_step(true),
                    _ => return false,
                }
                true
            })
            .child(show(
                move || p.with(|p| p.kind == MediaWidgetKind::Video),
                move || {
                    let c = crate::use_chatcn();
                    div()
                        .named("media-widget-poster")
                        .height(150.0)
                        .background(move || c.get().inset)
                        .child(dynamic_view(
                            move || crate::agents::parts::Pic(p.with(|p| p.poster.clone())),
                            |pic| {
                                pic.0
                                    .clone()
                                    .map(|src| gui::image(src).width(pct(100.0)).height(150.0).aria_hidden(true))
                            },
                        ))
                },
            ))
            .child(show(
                move || p.with(|p| p.kind == MediaWidgetKind::Video),
                move || {
                    action(
                        "media-widget-fullscreen",
                        || "Full screen".into(),
                        move || fullscreen.set(true),
                    )
                },
            ))
            .child(
                crate::primitives::dialog::dialog(
                    crate::primitives::dialog::DialogSize::Full,
                    gui::text_bound(move || p.with(|p| p.title.clone())),
                    move |panel| {
                        panel
                            .child(dynamic_view(
                                move || crate::agents::parts::Pic(p.with(|p| p.poster.clone())),
                                |poster| {
                                    poster
                                        .0
                                        .clone()
                                        .map(|src| gui::image(src).width(pct(100.0)).height(360.0).aria_hidden(true))
                                },
                            ))
                            .child(action(
                                "media-widget-fullscreen-play",
                                move || {
                                    p.with(|p| {
                                        if since.get().is_some() {
                                            p.pause_label.clone()
                                        } else {
                                            p.play_label.clone()
                                        }
                                    })
                                },
                                toggle,
                            ))
                    },
                )
                .open(fullscreen),
            )
            .child(line(move || format!("{:.1} / {:.1} seconds", time(), length())).named("media-widget-time"))
            .child(
                shadcn::slider(shadcn::Orientation::Horizontal)
                    .named("media-widget-scrubber")
                    .max(move || length().max(0.1))
                    .step(0.1)
                    .disabled(move || length() == 0.0)
                    .model(scrub)
                    .on_change(move |values: Vec<f64>| {
                        if let Some(t) = values.first().copied().filter(|t| t.is_finite()) {
                            update(t, since.get_untracked().is_some(), rate.get_untracked());
                        }
                    }),
            )
            .child(line(move || {
                p.with(|p| {
                    p.chapters
                        .iter()
                        .filter(|chapter| chapter.at.is_finite() && chapter.at <= time())
                        .max_by(|a, b| a.at.total_cmp(&b.at))
                        .map_or_else(String::new, |c| c.title.clone())
                })
            }))
            .child(
                row()
                    .child(action(
                        "media-widget-play",
                        move || {
                            p.with(|p| {
                                if since.get().is_some() {
                                    p.pause_label.clone()
                                } else {
                                    p.play_label.clone()
                                }
                            })
                        },
                        toggle,
                    ))
                    .child(action("media-widget-back", || "−5 seconds".into(), move || skip(-5.0)))
                    .child(action(
                        "media-widget-forward",
                        || "+5 seconds".into(),
                        move || skip(5.0),
                    ))
                    .child(each(
                        move || {
                            p.with(|p| {
                                let mut seen = std::collections::BTreeSet::new();
                                p.rates
                                    .iter()
                                    .copied()
                                    .filter(|r| r.is_finite() && *r > 0.0)
                                    .map(f64::to_bits)
                                    .filter(|r| seen.insert(*r))
                                    .collect::<Vec<_>>()
                            })
                        },
                        |v| *v,
                        move |item| {
                            let r = item;
                            action(
                                "media-widget-rate",
                                move || format!("{}×", f64::from_bits(item.item())),
                                move || {
                                    update(
                                        time_at(gui::clock::current_time()),
                                        since.get_untracked().is_some(),
                                        f64::from_bits(r.item()),
                                    );
                                },
                            )
                        },
                    )),
            )
            .child(column().child(windowed(
                36.0,
                220.0,
                Computed::new(move || p.with(|p| p.chapters.clone())),
                |chapter| format!("{}:{}", chapter.at.to_bits(), chapter.title),
                move |item| {
                    let r = item;
                    action(
                        "media-widget-chapter",
                        move || item.with(|ch| format!("{} · {:.0}s", ch.title, ch.at)),
                        move || {
                            let at = r.with(|ch| ch.at);
                            if at.is_finite() {
                                update(at, true, rate.get_untracked());
                            }
                        },
                    )
                },
            )))
            .into_element()
    })
    .into_element()
}
