//! A seekable timeline with marks for important steps.

use gui::component::{
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, DragPhase, Element, Key, NamedKey, Role, Signal, ValueRange, div, text_bound};

use super::parts::{
    KeyframeKind, Mark, RunKeyframe, RunStep, Sketch, col, format_span_ms, narrow, row, sketch, step_at,
};
use crate::read;
use crate::theme::use_chatcn;

/// Timeline length, annotations, and interaction settings.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RunScrubberProps {
    /// Length in milliseconds.
    pub duration_ms: f64,
    /// Markers that attract the playhead.
    pub keyframes: Vec<RunKeyframe>,
    /// Steps named in the readout.
    pub steps: Vec<RunStep>,
    /// Label the right edge Live.
    pub live: bool,
    /// Use the smaller form.
    pub compact: bool,
    /// Disable seeking.
    pub disabled: bool,
    /// Wait for a recording.
    pub loading: bool,
    /// Name for assistive technology.
    pub label: String,
    /// Space and K call this action.
    pub on_toggle_play: Option<Callback<()>>,
}

impl RunScrubberProps {
    setters!(duration_ms: f64, keyframes: Vec<RunKeyframe>, steps: Vec<RunStep>, live: bool,
        compact: bool, disabled: bool, loading: bool, label: String);

    /// Handle the playback toggle keys.
    #[must_use]
    pub fn on_toggle_play(mut self, action: impl Fn() + 'static) -> Self {
        self.on_toggle_play = Some(Callback::new(move |()| action()));
        self
    }
}

/// A timeline builder.
#[must_use]
pub struct RunScrubber {
    props: Value<RunScrubberProps>,
    playhead: Bind<f64>,
}

/// Show a timeline with a seekable playhead.
pub fn run_scrubber<M>(props: impl IntoValue<RunScrubberProps, M>) -> RunScrubber {
    RunScrubber {
        props: props.into_value(),
        playhead: Bind::default(),
    }
}

impl RunScrubber {
    bind_setters!(playhead: f64, model, value, default_value, on_value_change);
}

pub(crate) fn clamp_time(time: f64, duration: f64) -> f64 {
    if time.is_finite() {
        time.clamp(0.0, duration.max(0.0))
    } else {
        0.0
    }
}

pub(crate) fn duration_of(steps: &[RunStep]) -> f64 {
    steps
        .iter()
        .map(RunStep::end_ms)
        .filter(|v| v.is_finite())
        .fold(0.0, f64::max)
}

fn step_title(steps: &[RunStep], at: f64) -> Option<String> {
    step_at(steps, at)
        .and_then(|index| steps.get(index))
        .map(|step| step.title.clone())
}

impl IntoElement for RunScrubber {
    fn into_element(self) -> Element {
        let Self { props, playhead } = self;
        component(move || {
            let c = use_chatcn();
            let latest = props.clone();
            let data = Computed::new(move || read(&props));
            let playhead = use_model(playhead);
            let total = move || {
                data.with(|p| {
                    if p.duration_ms.is_finite() {
                        p.duration_ms.max(0.0)
                    } else {
                        0.0
                    }
                })
            };
            let current = move || clamp_time(playhead.get().unwrap_or_default(), total());
            let interactive = move || data.with(|p| !p.disabled && !p.loading);
            let seek = move |at| {
                if gui::untrack(interactive) {
                    playhead.set(clamp_time(at, gui::untrack(total)));
                }
            };
            let _bound = gui::watch(total, move |duration, _| {
                if !playhead.is_controlled() {
                    playhead.set(clamp_time(playhead.get_untracked().unwrap_or_default(), *duration));
                }
            });
            let hover = Signal::new(None::<f64>);
            let dragging = Signal::new(false);
            let ratio = move |value| narrow(clamp_time(value, total()) / total().max(1.0));
            let point = move |x: f32, bounds: gui::Bounds| {
                let duration = total();
                let value = f64::from(((x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0)) * duration;
                let snap = 5.0 / f64::from(bounds.width.max(1.0)) * duration;
                data.with(|p| {
                    p.keyframes
                        .iter()
                        .filter(|key| (key.at_ms - value).abs() <= snap)
                        .min_by(|a, b| (a.at_ms - value).abs().total_cmp(&(b.at_ms - value).abs()))
                        .map_or(value, |key| key.at_ms)
                })
            };
            let description = move || {
                data.with(|p| {
                    let step = step_title(&p.steps, current()).map_or_else(String::new, |title| format!(" · {title}"));
                    format!("{} of {}{step}", format_span_ms(current()), format_span_ms(total()))
                })
            };
            let slider = div()
                .named("run-scrubber-slider")
                .role(Role::Slider)
                .focusable()
                .width(pct(100.0))
                .aria_label(move || {
                    Some(data.with(|p| {
                        if p.label.is_empty() {
                            "Playhead".to_owned()
                        } else {
                            p.label.clone()
                        }
                    }))
                })
                .aria_value_range(move || {
                    ValueRange::default()
                        .min(0.0)
                        .max(total())
                        .now(Some(current()))
                        .text(Some(description()))
                })
                .disabled(move || !interactive())
                .position(Position::Relative)
                .height(move || data.with(|p| if p.compact { 24.0 } else { 34.0 }))
                .cursor(Cursor::Pointer)
                .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
                .on_hover(move |inside| {
                    if !inside {
                        hover.set(None);
                    }
                })
                .on_pointer_move(move |event| hover.set(Some(gui::untrack(|| point(event.x, event.bounds)))))
                .on_click(move |event| seek(gui::untrack(|| point(event.x, event.bounds))))
                .on_drag(move |event| {
                    if !gui::untrack(interactive) {
                        return;
                    }
                    dragging.set(matches!(event.phase, DragPhase::Start | DragPhase::Move));
                    if event.phase != DragPhase::Cancel {
                        seek(gui::untrack(|| point(event.x, event.bounds)));
                    }
                })
                .on_key_down(move |event| {
                    gui::untrack(|| {
                        if !interactive() {
                            return false;
                        }
                        let at = current();
                        let step = total() * if event.modifiers.shift { 0.10 } else { 0.01 };
                        let to = match &event.key {
                            Key::Named(NamedKey::Home) => 0.0,
                            Key::Named(NamedKey::End) => total(),
                            Key::Named(NamedKey::ArrowLeft) => at - step,
                            Key::Named(NamedKey::ArrowRight) => at + step,
                            Key::Character(ch) if ch == "[" || ch == "]" => {
                                let previous = ch == "[";
                                data.with(|p| {
                                    p.keyframes
                                        .iter()
                                        .filter(|key| if previous { key.at_ms < at } else { key.at_ms > at })
                                        .min_by(|a, b| {
                                            let order = a.at_ms.total_cmp(&b.at_ms);
                                            if previous { order.reverse() } else { order }
                                        })
                                        .map_or(if previous { 0.0 } else { total() }, |key| key.at_ms)
                                })
                            }
                            key if matches!(key, Key::Named(NamedKey::Space))
                                || matches!(key, Key::Character(ch) if ch.eq_ignore_ascii_case("k")) =>
                            {
                                if let Some(toggle) = read(&latest).on_toggle_play {
                                    toggle.call(());
                                    return true;
                                }
                                return false;
                            }
                            _ => return false,
                        };
                        seek(to);
                        true
                    })
                })
                .child(sketch(move || {
                    let tokens = c.get();
                    let played = ratio(current());
                    let mut marks = vec![
                        Mark::Line {
                            pts: vec![(0.0, 0.5), (1.0, 0.5)],
                            color: tokens.fill,
                            width: 4.0,
                            dash: None,
                        },
                        Mark::Line {
                            pts: vec![(0.0, 0.5), (played, 0.5)],
                            color: tokens.primary,
                            width: 4.0,
                            dash: None,
                        },
                    ];
                    data.with(|p| {
                        marks.extend(p.keyframes.iter().map(|key| {
                            let x = ratio(key.at_ms);
                            match key.kind {
                                KeyframeKind::Tool => Mark::Line {
                                    pts: vec![(x, 0.28), (x, 0.72)],
                                    color: tokens.fg_muted,
                                    width: 2.0,
                                    dash: None,
                                },
                                KeyframeKind::Approval => Mark::Fill {
                                    pts: vec![(x, 0.29), (x + 0.006, 0.50), (x, 0.71), (x - 0.006, 0.50)],
                                    color: tokens.status.amber.fg,
                                },
                                KeyframeKind::Error => Mark::Dot {
                                    at: (x, 0.5),
                                    r: 4.0,
                                    color: tokens.status.red.fg,
                                },
                            }
                        }))
                    });
                    let active = hover.get().is_some() || dragging.get();
                    let r = if active && !gui::environment::reduced_motion() {
                        7.7
                    } else {
                        7.0
                    };
                    marks.push(Mark::Dot {
                        at: (played, 0.5),
                        r,
                        color: tokens.primary,
                    });
                    Sketch { marks, relative: true }
                }));
            col(4.0)
                .named("run-scrubber")
                .child(show(
                    move || data.with(|p| p.loading),
                    || shadcn::skeleton().height(34.0),
                ))
                .child(
                    div()
                        .display(move || {
                            if data.with(|p| p.loading) {
                                Display::None
                            } else {
                                Display::Flex
                            }
                        })
                        .child(slider),
                )
                .child(
                    row(8.0)
                        .child(text_bound(move || format_span_ms(current())).named("run-scrubber-time"))
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    step_title(&p.steps, hover.get().unwrap_or_else(current)).unwrap_or_default()
                                })
                            })
                            .flex_grow(1.0),
                        )
                        .child(text_bound(move || {
                            if data.with(|p| p.live) {
                                "Live".to_owned()
                            } else {
                                format_span_ms(total())
                            }
                        })),
                )
                .child(show(
                    move || data.with(|p| !p.compact),
                    move || {
                        text_bound(move || {
                            data.with(|p| {
                                [KeyframeKind::Tool, KeyframeKind::Approval, KeyframeKind::Error]
                                    .into_iter()
                                    .map(|kind| {
                                        format!(
                                            "{} {}",
                                            p.keyframes.iter().filter(|key| key.kind == kind).count(),
                                            kind.plural()
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            })
                        })
                        .text_color(move || c.get().fg_muted)
                    },
                ))
        })
        .into_element()
    }
}
