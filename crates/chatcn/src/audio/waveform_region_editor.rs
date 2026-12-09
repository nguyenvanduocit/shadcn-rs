//! Select a region and compare its replacement.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, fraction, panel, range, row, time, use_chatcn, wave};
use super::song_card::{AudioStatus, AudioTake};
use crate::observability::parts::narrow;
use gui::component::show;
use gui::{Bind, Callback, DragPhase, NamedKey, Role, Signal, div, text_bound};

/// A selected interval in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaveRegion {
    /// Inclusive start.
    pub start: f32,
    /// End boundary.
    pub end: f32,
}
fn region_for(a: f32, b: f32, duration: f32, min_length: f32) -> WaveRegion {
    let low = time(a.min(b), duration);
    let high = time(a.max(b), duration);
    let length = time(min_length, duration);
    let end = time(high.max(low + length), duration);
    WaveRegion {
        start: low.min(end - length).max(0.0),
        end,
    }
}

/// Inputs to [waveform_region_editor].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct WaveformRegionEditorProps {
    /// peaks.
    pub peaks: Vec<f32>,
    /// duration.
    pub duration: f32,
    /// source.
    pub source: String,
    /// region.
    pub region: Bind<Option<WaveRegion>>,
    /// min length.
    pub min_length: f32,
    /// status.
    pub status: AudioStatus,
    /// result.
    pub result: Option<AudioTake>,
    /// error.
    pub error: Option<String>,
    /// on regenerate.
    pub on_regenerate: Option<Callback<(WaveRegion, String)>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// on accept.
    pub on_accept: Option<Callback<AudioTake>>,
    /// on discard.
    pub on_discard: Option<Callback<AudioTake>>,
    /// on play.
    pub on_play: Option<Callback<(WaveRegion, bool)>>,
}

impl Default for WaveformRegionEditorProps {
    fn default() -> Self {
        Self {
            peaks: Default::default(),
            duration: Default::default(),
            source: Default::default(),
            region: Default::default(),
            min_length: 1.0,
            status: Default::default(),
            result: Default::default(),
            error: Default::default(),
            on_regenerate: Default::default(),
            on_stop: Default::default(),
            on_accept: Default::default(),
            on_discard: Default::default(),
            on_play: Default::default(),
        }
    }
}

impl WaveformRegionEditorProps {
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

    /// Sets source.
    #[must_use]
    pub fn source(mut self, value: String) -> Self {
        self.source = value;
        self
    }

    /// Sets region.
    #[must_use]
    pub fn region(mut self, value: Bind<Option<WaveRegion>>) -> Self {
        self.region = value;
        self
    }

    /// Sets min length.
    #[must_use]
    pub fn min_length(mut self, value: f32) -> Self {
        self.min_length = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioStatus) -> Self {
        self.status = value;
        self
    }

    /// Sets result.
    #[must_use]
    pub fn result(mut self, value: Option<AudioTake>) -> Self {
        self.result = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on regenerate handler.
    #[must_use]
    pub fn on_regenerate(mut self, handler: impl Fn((WaveRegion, String)) + 'static) -> Self {
        self.on_regenerate = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Installs the on accept handler.
    #[must_use]
    pub fn on_accept(mut self, handler: impl Fn(AudioTake) + 'static) -> Self {
        self.on_accept = Some(Callback::new(handler));
        self
    }

    /// Installs the on discard handler.
    #[must_use]
    pub fn on_discard(mut self, handler: impl Fn(AudioTake) + 'static) -> Self {
        self.on_discard = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn((WaveRegion, bool)) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }
}

/// Select a region and compare its replacement.
pub fn waveform_region_editor<M>(props: impl IntoValue<WaveformRegionEditorProps, M>) -> Element {
    let props: Value<WaveformRegionEditorProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let selection = once::use_model(data.with_untracked(|p| p.region.clone()));
        let region = move || {
            data.with(|p| {
                selection
                    .get()
                    .flatten()
                    .map(|r| region_for(r.start, r.end, p.duration, p.min_length))
            })
        };
        let anchor = Signal::new(None::<(f32, Option<WaveRegion>)>);
        let draft = Signal::new(None::<WaveRegion>);
        let focus_start = gui::FocusHandle::new();
        let focus_end = gui::FocusHandle::new();
        let prompt = Signal::new(String::new());
        let compare = Signal::new(false);
        let blocked = move || data.with(|p| p.status == AudioStatus::Generating);
        let generate = move || {
            source.now(|p| {
                if p.status == AudioStatus::Generating {
                    if let Some(stop) = &p.on_stop {
                        stop.call(());
                    }
                } else if let (Some(r), Some(generate)) = (gui::untrack(region), &p.on_regenerate) {
                    let prompt = prompt.get_untracked();
                    if !prompt.trim().is_empty() {
                        generate.call((r, prompt));
                    }
                }
            })
        };
        panel(c, "waveform-region-editor")
            .padding(12.0)
            .gap(8.0)
            .child(
                div()
                    .named("waveform-region-editor-wave")
                    .height(40.0)
                    .position(Position::Relative)
                    .on_drag(move |ev| {
                        if gui::untrack(blocked) || ev.bounds.width <= 0.0 {
                            return;
                        }
                        let at = fraction(ev.x - ev.bounds.x, ev.bounds.width)
                            * data.with_untracked(|p| p.duration.max(0.0));
                        match ev.phase {
                            DragPhase::Start => anchor.set(Some((at, gui::untrack(region)))),
                            DragPhase::Move => {
                                if let Some((a, old)) = anchor.get_untracked().filter(|(a, _)| (*a - at).abs() > 0.05) {
                                    gui::interact::claim_press();
                                    draft.set(Some(data.with_untracked(|p| {
                                        let tolerance = 8.0 / ev.bounds.width * p.duration.max(0.0);
                                        let Some(old) = old else {
                                            return region_for(a, at, p.duration, p.min_length);
                                        };
                                        let min = time(p.min_length, p.duration);
                                        if (a - old.start).abs() <= tolerance {
                                            region_for(at.min(old.end - min), old.end, p.duration, min)
                                        } else if (a - old.end).abs() <= tolerance {
                                            region_for(old.start, at.max(old.start + min), p.duration, min)
                                        } else if (old.start..old.end).contains(&a) {
                                            let length = old.end - old.start;
                                            let start = time(old.start + at - a, p.duration - length);
                                            region_for(start, start + length, p.duration, min)
                                        } else {
                                            region_for(a, at, p.duration, min)
                                        }
                                    })));
                                }
                            }
                            DragPhase::End => {
                                let next = draft.get_untracked();
                                if next.is_some() {
                                    selection.set(next);
                                    focus_start.focus();
                                }
                                anchor.set(None);
                                draft.set(None);
                            }
                            DragPhase::Cancel => {
                                anchor.set(None);
                                draft.set(None);
                            }
                        }
                    })
                    .child(wave(move || data.with(|p| p.peaks.clone()), || 0.0))
                    .child(show(
                        move || draft.get().or_else(region).is_some(),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .top(0.0)
                                .height(32.0)
                                .pass_through()
                                .left(move || {
                                    pct(data.with(|p| {
                                        draft
                                            .get()
                                            .or_else(region)
                                            .map_or(0.0, |r| fraction(r.start, p.duration) * 100.0)
                                    }))
                                })
                                .width(move || {
                                    pct(data.with(|p| {
                                        draft
                                            .get()
                                            .or_else(region)
                                            .map_or(0.0, |r| fraction(r.end - r.start, p.duration) * 100.0)
                                    }))
                                })
                                .border(1.0)
                                .border_color(move || c.get().accent)
                                .background(move || c.get().accent.opacity(0.18))
                        },
                    )),
            )
            .child(text_bound(move || {
                region().map_or_else(
                    || "Select a region".into(),
                    |r| format!("Region {:.1} to {:.1} s", r.start, r.end),
                )
            }))
            .child(show(
                move || region().is_some(),
                move || {
                    row(8.0).children([true, false].map(|start| {
                        let title = if start { "Region start" } else { "Region end" };
                        let handle = if start { focus_start } else { focus_end };
                        div()
                            .child(title)
                            .child(range(
                                if start {
                                    "waveform-region-editor-start"
                                } else {
                                    "waveform-region-editor-end"
                                },
                                move || region().map_or(0.0, |r| f64::from(if start { r.start } else { r.end })),
                                || 0.0,
                                move || f64::from(data.with(|p| p.duration.max(0.0))),
                                0.1,
                                blocked,
                                move |next| {
                                    if let Some(r) = gui::untrack(region) {
                                        let updated = data.with_untracked(|p| {
                                            let min = time(p.min_length, p.duration);
                                            if start {
                                                region_for(narrow(next).min(r.end - min), r.end, p.duration, min)
                                            } else {
                                                region_for(r.start, narrow(next).max(r.start + min), p.duration, min)
                                            }
                                        });
                                        selection.set(Some(updated));
                                    }
                                },
                            ))
                            .focusable()
                            .track_focus(handle)
                            .role(Role::Slider)
                            .aria_label(Some(title.to_owned()))
                            .on_key_down(move |ev| {
                                let left = ev.is(NamedKey::ArrowLeft);
                                if gui::untrack(blocked) || (!left && !ev.is(NamedKey::ArrowRight)) {
                                    return false;
                                }
                                if let Some(r) = gui::untrack(region) {
                                    let step =
                                        if ev.modifiers.shift { 1.0 } else { 0.1 } * if left { -1.0 } else { 1.0 };
                                    let updated = data.with_untracked(|p| {
                                        let min = time(p.min_length, p.duration);
                                        if start {
                                            region_for((r.start + step).min(r.end - min), r.end, p.duration, min)
                                        } else {
                                            region_for(r.start, (r.end + step).max(r.start + min), p.duration, min)
                                        }
                                    });
                                    selection.set(Some(updated));
                                }
                                true
                            })
                    }))
                },
            ))
            .child(
                row(6.0)
                    .child(
                        shadcn::input()
                            .named("waveform-region-editor-prompt")
                            .model(prompt)
                            .placeholder("Describe the replacement".to_owned())
                            .map(move |el| {
                                el.on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) {
                                        generate();
                                        true
                                    } else {
                                        false
                                    }
                                })
                            }),
                    )
                    .child(action(
                        "waveform-region-editor-generate",
                        move || if blocked() { "Stop" } else { "Regenerate" }.into(),
                        move || {
                            if blocked() {
                                data.with(|p| p.on_stop.is_none())
                            } else {
                                region().is_none() || prompt.with(|p| p.trim().is_empty())
                            }
                        },
                        generate,
                    )),
            )
            .child(show(
                move || data.with(|p| p.result.is_some()),
                move || {
                    row(6.0)
                        .child(action(
                            "waveform-region-editor-compare",
                            move || if compare.get() { "New" } else { "Original" }.into(),
                            || false,
                            move || compare.set(!compare.get_untracked()),
                        ))
                        .child(action(
                            "waveform-region-editor-play",
                            || "Play region".into(),
                            move || region().is_none(),
                            move || {
                                source.now(|p| {
                                    if let (Some(region), Some(play)) = (gui::untrack(region), &p.on_play) {
                                        play.call((region, compare.get_untracked()));
                                    }
                                })
                            },
                        ))
                        .children([true, false].map(|accept| {
                            action(
                                "waveform-region-editor-decision",
                                move || if accept { "Keep" } else { "Discard" }.into(),
                                blocked,
                                move || {
                                    source.now(|p| {
                                        let callback = if accept { &p.on_accept } else { &p.on_discard };
                                        if let (Some(take), Some(callback)) = (&p.result, callback) {
                                            callback.call(take.clone());
                                        }
                                    })
                                },
                            )
                        }))
                },
            ))
            .child(
                div()
                    .role(Role::Alert)
                    .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))),
            )
    })
    .into_element()
}
