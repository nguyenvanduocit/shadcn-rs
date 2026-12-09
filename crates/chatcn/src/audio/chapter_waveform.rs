//! Seek through a recording by chapter.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

pub(super) use crate::observability::parts::{col, panel, quiet, row};
pub(super) use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::list::{ListState, virtual_each};
use gui::{Callback, Div, DragPhase, KeyEvent, Live, NamedKey, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// A named chapter in playback order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChapterWaveformChapter {
    /// Offset in seconds.
    pub start: f32,
    /// Chapter name.
    pub title: String,
}

/// Provide time handling for chapter waveform chapter.
pub(super) fn time(value: f32, end: f32) -> f32 {
    if value.is_finite() && end.is_finite() {
        value.clamp(0.0, end.max(0.0))
    } else {
        0.0
    }
}

/// Provide fraction handling for chapter waveform chapter.
pub(super) fn fraction(value: f32, end: f32) -> f32 {
    if end > 0.0 { time(value, end) / end } else { 0.0 }
}

/// Provide window handling for chapter waveform chapter.
pub(super) fn window<T: Clone + Default + PartialEq + 'static>(
    rows: Computed<Vec<T>>,
    key: impl Fn(&T) -> String + 'static,
    height: f32,
    view: impl Fn(Computed<T>) -> Div + 'static,
) -> Div {
    let list = ListState::new(38.0);
    list.fit_rows(Some(height));
    window_in(list, rows, key, view)
}

/// Provide window in handling for chapter waveform chapter.
pub(super) fn window_in<T: Clone + Default + PartialEq + 'static>(
    list: ListState,
    rows: Computed<Vec<T>>,
    key: impl Fn(&T) -> String + 'static,
    view: impl Fn(Computed<T>) -> Div + 'static,
) -> Div {
    virtual_each(
        &list,
        move || u64::try_from(rows.with(Vec::len)).unwrap_or(u64::MAX),
        move |index| {
            let id = rows.with(|rows| {
                usize::try_from(index)
                    .ok()
                    .and_then(|index| rows.get(index))
                    .map(&key)
                    .unwrap_or_default()
            });
            gui::key_of(&id)
        },
        move |item| {
            view(Computed::new(move || {
                rows.with(|rows| {
                    usize::try_from(item.index())
                        .ok()
                        .and_then(|index| rows.get(index))
                        .cloned()
                        .unwrap_or_default()
                })
            }))
        },
    )
}

/// Provide keyed handling for chapter waveform chapter.
pub(super) fn keyed<T: Clone + Default + PartialEq + 'static, E: IntoElement>(
    source: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> String + 'static,
    view: impl Fn(String, Computed<T>) -> E + 'static,
) -> Element {
    let rows = Computed::new(move || {
        let mut order = Vec::new();
        let mut by_id = std::collections::BTreeMap::new();
        for item in source() {
            let id = key(&item);
            if !by_id.contains_key(&id) {
                order.push(id.clone());
            }
            by_id.insert(id, item);
        }
        (order, by_id)
    });
    each(
        move || rows.with(|(order, _)| order.clone()),
        String::clone,
        move |row| {
            let id = row.key();
            let lookup = id.clone();
            view(
                id,
                Computed::new(move || rows.with(|(_, by_id)| by_id.get(&lookup).cloned().unwrap_or_default())),
            )
        },
    )
    .into_element()
}

/// Provide wave handling for chapter waveform chapter.
pub(super) fn wave(peaks: impl Fn() -> Vec<f32> + 'static, progress: impl Fn() -> f32 + 'static) -> Div {
    const BARS: u8 = 52;
    let c = use_chatcn();
    let peaks = Computed::new(move || crate::conversation::resample_peaks(&peaks(), usize::from(BARS)));
    let progress = Computed::new(progress);
    row(2.0).height(32.0).aria_hidden(true).child(each(
        || (0..BARS).collect::<Vec<_>>(),
        |i| *i,
        move |bar| {
            let i = bar.key();
            div()
                .width(3.0)
                .radius(move || c.get().radius.xs)
                .height(move || f32::from(peaks.with(|p| p.get(usize::from(i)).copied().unwrap_or(0))) * 0.3)
                .background(move || {
                    if f32::from(i) / f32::from(BARS) < progress.get() {
                        c.get().primary
                    } else {
                        c.get().border
                    }
                })
        },
    ))
}

/// Provide delayed pending handling for chapter waveform chapter.
pub(super) fn delayed_pending(
    active: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + Clone + 'static,
) -> Element {
    use gui::clock::{self, TimerId};
    use shadcn::ShimmerExt;
    use std::time::Duration;

    once::component(move || {
        let active = active.clone();
        let label = label.clone();
        let shown = Signal::new(false);
        let timer = Signal::new(None::<TimerId>);
        let arm = move |on: bool| {
            if let Some(timer) = timer.get_untracked() {
                clock::cancel(timer);
            }
            shown.set(false);
            timer.set(on.then(|| {
                clock::after(Duration::from_millis(300), move || {
                    shown.set(true);
                    timer.set(None);
                })
            }));
        };
        let initial = active.clone();
        gui::component::on_mounted(move || arm(gui::untrack(initial)));
        gui::watch(active, move |on, _| arm(*on));
        div().min_height(18.0).child(show(
            move || shown.get(),
            move || {
                let label = label.clone();
                text_bound(label).shimmer(crate::motion::shimmer())
            },
        ))
    })
    .into_element()
}

/// Provide action handling for chapter waveform chapter.
pub(super) fn action(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + 'static,
    f: impl Fn() + 'static,
) -> shadcn::Button {
    let guard = crate::evals::scores_parts::OnePress::new(|| ());
    let disabled = std::rc::Rc::new(disabled);
    let off = disabled.clone();
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .disabled(move || off())
        .child(text_bound(label))
        .on_click(move |_| {
            if !gui::untrack(|| disabled()) {
                guard.run(&f);
            }
        })
}

/// Provide field handling for chapter waveform chapter.
pub(super) fn field(
    input: shadcn::Input,
    value: impl Fn() -> String + 'static,
    changed: impl Fn(String) + 'static,
) -> shadcn::Input {
    let text = gui::Signal::new(String::new());
    gui::reactive::Effect::new(move || {
        let value = value();
        gui::untrack(|| text.set(value));
    });
    input.model(text).on_change(changed)
}

/// Provide range handling for chapter waveform chapter.
pub(super) fn range(
    name: &'static str,
    value: impl Fn() -> f64 + 'static,
    min: impl Fn() -> f64 + 'static,
    max: impl Fn() -> f64 + 'static,
    step: f64,
    disabled: impl Fn() -> bool + 'static,
    changed: impl Fn(f64) + 'static,
) -> shadcn::SliderRoot {
    let values = gui::Signal::new(vec![0.0]);
    gui::reactive::Effect::new(move || {
        let value = value();
        gui::untrack(|| values.set(vec![value]));
    });
    shadcn::slider(shadcn::Orientation::Horizontal)
        .named(name)
        .model(values)
        .min(min)
        .max(max)
        .step(step)
        .disabled(disabled)
        .on_change(move |values: Vec<f64>| {
            if let Some(value) = values.first() {
                changed(*value);
            }
        })
}

/// Provide seek keys handling for chapter waveform chapter.
pub(super) fn seek_keys(ev: &KeyEvent, at: f32, duration: f32, step: f32) -> Option<f32> {
    let next = if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowDown) {
        at - step
    } else if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowUp) {
        at + step
    } else if ev.is(NamedKey::Home) {
        0.0
    } else if ev.is(NamedKey::End) {
        duration
    } else {
        return None;
    };
    Some(time(next, duration))
}

/// Inputs to [chapter_waveform].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ChapterWaveformProps {
    /// peaks.
    pub peaks: Vec<f32>,
    /// duration.
    pub duration: f32,
    /// current time.
    pub current_time: f32,
    /// chapters.
    pub chapters: Vec<ChapterWaveformChapter>,
    /// list.
    pub list: bool,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
}

impl Default for ChapterWaveformProps {
    fn default() -> Self {
        Self {
            peaks: Default::default(),
            duration: Default::default(),
            current_time: Default::default(),
            chapters: Default::default(),
            list: true,
            on_seek: Default::default(),
        }
    }
}

impl ChapterWaveformProps {
    /// Sets peaks.
    #[must_use]
    pub fn peaks(mut self, value: Vec<f32>) -> Self {
        self.peaks = value;
        self
    }

    /// Sets duration.
    #[must_use]
    pub fn duration(mut self, value: f32) -> Self {
        self.duration = value;
        self
    }

    /// Sets current time.
    #[must_use]
    pub fn current_time(mut self, value: f32) -> Self {
        self.current_time = value;
        self
    }

    /// Sets chapters.
    #[must_use]
    pub fn chapters(mut self, value: Vec<ChapterWaveformChapter>) -> Self {
        self.chapters = value;
        self
    }

    /// Sets list.
    #[must_use]
    pub fn list(mut self, value: bool) -> Self {
        self.list = value;
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }
}

/// Seek through a recording by chapter.
pub fn chapter_waveform<M>(props: impl IntoValue<ChapterWaveformProps, M>) -> Element {
    let props: Value<ChapterWaveformProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let chapter = Computed::new(move || {
            data.with(|p| {
                p.chapters
                    .iter()
                    .rev()
                    .find(|ch| ch.start <= time(p.current_time, p.duration))
                    .cloned()
            })
        });
        let hover = Signal::new(None::<f32>);
        let chapters = Computed::new(move || data.with(|p| p.chapters.clone()));
        let seek = move |next| {
            source.now(|p| {
                if let Some(seek) = &p.on_seek {
                    seek.call(time(next, p.duration));
                }
            })
        };
        panel(c, "chapter-waveform")
            .padding(12.0)
            .gap(8.0)
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                chapter.with(|ch| ch.as_ref().map_or_else(|| "Waveform".into(), |ch| ch.title.clone()))
            })))
            .child(
                col(2.0)
                    .named("chapter-waveform-seek")
                    .role(Role::Slider)
                    .focusable()
                    .tab_stop(move || data.with(|p| p.on_seek.is_some()))
                    .aria_label(Some("Playback position".into()))
                    .aria_value_range(move || {
                        data.with(|p| {
                            gui::ValueRange::default()
                                .min(0.0)
                                .max(f64::from(time(p.duration, p.duration)))
                                .now(Some(f64::from(time(p.current_time, p.duration))))
                        })
                    })
                    .position(Position::Relative)
                    .on_pointer_move(move |ev| {
                        if ev.bounds.width > 0.0 {
                            hover.set(Some(
                                fraction(ev.x - ev.bounds.x, ev.bounds.width)
                                    * data.with_untracked(|p| p.duration.max(0.0)),
                            ));
                        }
                    })
                    .on_hover(move |over| {
                        if !over {
                            hover.set(None);
                        }
                    })
                    .on_drag(move |ev| {
                        if ev.phase == DragPhase::End && ev.bounds.width > 0.0 {
                            seek((ev.x - ev.bounds.x) / ev.bounds.width * data.with_untracked(|p| p.duration));
                        }
                    })
                    .on_key_down(move |ev| {
                        let next = data.with_untracked(|p| {
                            let at = time(p.current_time, p.duration);
                            if ev.is(NamedKey::PageUp) {
                                p.chapters.iter().rev().find(|ch| ch.start < at).map(|ch| ch.start)
                            } else if ev.is(NamedKey::PageDown) {
                                p.chapters.iter().find(|ch| ch.start > at).map(|ch| ch.start)
                            } else {
                                seek_keys(ev, at, p.duration, 5.0)
                            }
                        });
                        if let Some(next) = next {
                            seek(next);
                            true
                        } else {
                            false
                        }
                    })
                    .child(wave(
                        move || data.with(|p| p.peaks.clone()),
                        move || data.with(|p| fraction(p.current_time, p.duration)),
                    ))
                    .child(keyed(
                        move || chapters.get(),
                        |ch| ch.start.to_bits().to_string(),
                        move |_, ch| {
                            div()
                                .position(Position::Absolute)
                                .width(2.0)
                                .height(32.0)
                                .top(0.0)
                                .left(move || pct(data.with(|p| fraction(ch.with(|ch| ch.start), p.duration)) * 100.0))
                                .background(move || c.get().card)
                                .pass_through()
                        },
                    )),
            )
            .child(show(
                move || hover.get().is_some(),
                move || {
                    quiet(c, move || {
                        let at = hover.get().unwrap_or_default();
                        let title =
                            chapters.with(|all| all.iter().rev().find(|ch| ch.start <= at).map(|ch| ch.title.clone()));
                        title.map_or_else(|| format!("{at:.1} s"), |title| format!("{at:.1} s · {title}"))
                    })
                },
            ))
            .child(show(
                move || data.with(|p| p.list) && chapters.with(|ch| !ch.is_empty()),
                move || {
                    window(
                        chapters,
                        |ch| ch.start.to_bits().to_string(),
                        230.0,
                        move |item| {
                            row(8.0)
                                .child(action(
                                    "chapter-waveform-jump",
                                    move || item.with(|ch| format!("{:.0} s   {}", ch.start, ch.title)),
                                    move || data.with(|p| p.on_seek.is_none()),
                                    move || seek(item.with_untracked(|ch| ch.start)),
                                ))
                                .aria_current(move || {
                                    (chapter.get().as_ref() == Some(&item.get())).then_some(gui::AriaCurrent::True)
                                })
                        },
                    )
                },
            ))
            .child(quiet(c, move || {
                data.with(|p| format!("{:.0} / {:.0} s", time(p.current_time, p.duration), p.duration.max(0.0)))
            }))
    })
    .into_element()
}
