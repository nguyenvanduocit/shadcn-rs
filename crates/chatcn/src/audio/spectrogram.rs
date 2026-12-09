//! Inspect the frequencies in a recording.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{fraction, panel, quiet, row, use_chatcn};
use crate::data::parts::{canvas, fill, rounded};
use crate::observability::parts::fl;
use gui::component::show;
use gui::{Callback, DragPhase, Role, Signal, div, text_bound};

/// Inputs to [spectrogram].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpectrogramProps {
    /// columns.
    pub columns: Vec<Vec<f32>>,
    /// duration.
    pub duration: f32,
    /// progress.
    pub progress: f32,
    /// min hz.
    pub min_hz: f32,
    /// max hz.
    pub max_hz: f32,
    /// floor.
    pub floor: f32,
    /// ceiling.
    pub ceiling: f32,
    /// axis.
    pub axis: bool,
    /// live.
    pub live: bool,
    /// error.
    pub error: Option<String>,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
}

impl Default for SpectrogramProps {
    fn default() -> Self {
        Self {
            columns: Default::default(),
            duration: Default::default(),
            progress: Default::default(),
            min_hz: 30.0,
            max_hz: 16000.0,
            floor: -100.0,
            ceiling: -25.0,
            axis: true,
            live: Default::default(),
            error: Default::default(),
            on_seek: Default::default(),
        }
    }
}

impl SpectrogramProps {
    /// Sets columns.
    #[must_use]
    pub fn columns(mut self, value: Vec<Vec<f32>>) -> Self {
        self.columns = value;
        self
    }

    /// Sets duration.
    #[must_use]
    pub fn duration(mut self, value: f32) -> Self {
        self.duration = value;
        self
    }

    /// Sets progress.
    #[must_use]
    pub fn progress(mut self, value: f32) -> Self {
        self.progress = value;
        self
    }

    /// Sets min hz.
    #[must_use]
    pub fn min_hz(mut self, value: f32) -> Self {
        self.min_hz = value;
        self
    }

    /// Sets max hz.
    #[must_use]
    pub fn max_hz(mut self, value: f32) -> Self {
        self.max_hz = value;
        self
    }

    /// Sets floor.
    #[must_use]
    pub fn floor(mut self, value: f32) -> Self {
        self.floor = value;
        self
    }

    /// Sets ceiling.
    #[must_use]
    pub fn ceiling(mut self, value: f32) -> Self {
        self.ceiling = value;
        self
    }

    /// Sets axis.
    #[must_use]
    pub fn axis(mut self, value: bool) -> Self {
        self.axis = value;
        self
    }

    /// Sets live.
    #[must_use]
    pub fn live(mut self, value: bool) -> Self {
        self.live = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }
}

/// Inspect the frequencies in a recording.
pub fn spectrogram<M>(props: impl IntoValue<SpectrogramProps, M>) -> Element {
    let props: Value<SpectrogramProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let hover = Signal::new(None::<(f32, f32)>);
        let heat = move || {
            data.with(|p| {
                let width = 400.0;
                let height = 116.0;
                let stride = p.columns.len().div_ceil(240).max(1);
                let dx = width / fl(p.columns.len().div_ceil(stride).max(1));
                let mut cells = Vec::new();
                let low = p.min_hz.max(1.0);
                let high = p.max_hz.max(low);
                for (x, columns) in p.columns.chunks(stride).enumerate() {
                    for y in 0_u16..48 {
                        let hz = low * (high / low).powf(f32::from(y) / 47.0);
                        let ratio = fraction(hz, high);
                        let db = columns
                            .iter()
                            .filter_map(|bins| {
                                let last = bins.len().checked_sub(1)?;
                                let i = crate::observability::parts::floor_count(f64::from(fl(last) * ratio));
                                bins.get(i).copied().filter(|db| db.is_finite())
                            })
                            .fold(p.floor, f32::max);
                        let strength = fraction(db - p.floor, p.ceiling - p.floor);
                        let shade = (1_u16..=10).find(|i| f32::from(*i) >= strength * 10.0).unwrap_or(10);
                        let dy = height / 48.0;
                        cells.push(fill(
                            rounded(fl(x) * dx, (47.0 - f32::from(y)) * dy, dx, dy, 0.0),
                            c.get().gray.get(shade * 100),
                        ));
                    }
                }
                if !p.live && !p.columns.is_empty() {
                    cells.push(fill(
                        rounded(width * fraction(p.progress, 1.0), 0.0, 1.0, height, 0.0),
                        c.get().accent,
                    ));
                }
                cells
            })
        };
        panel(c, "spectrogram")
            .padding(12.0)
            .gap(8.0)
            .child(show(
                move || data.with(|p| p.error.is_some() || p.columns.is_empty()),
                move || {
                    div().role(Role::Status).child(text_bound(move || {
                        data.with(|p| p.error.clone().unwrap_or_else(|| "No audio to show".into()))
                    }))
                },
            ))
            .child(show(
                move || data.with(|p| p.error.is_none() && !p.columns.is_empty()),
                move || {
                    div()
                        .named("spectrogram-image")
                        .role(Role::Image)
                        .aria_label(move || {
                            Some(data.with(|p| {
                                format!(
                                    "Spectrogram, {:.0} seconds, {:.0} to {:.0} Hz",
                                    p.duration, p.min_hz, p.max_hz
                                )
                            }))
                        })
                        .width(400.0)
                        .height(116.0)
                        .on_pointer_move(move |ev| {
                            if ev.bounds.width <= 0.0 || ev.bounds.height <= 0.0 {
                                return;
                            }
                            let x = fraction(ev.x - ev.bounds.x, ev.bounds.width);
                            let y = 1.0 - fraction(ev.y - ev.bounds.y, ev.bounds.height);
                            let readout = data.with_untracked(|p| {
                                let low = p.min_hz.max(1.0);
                                let high = p.max_hz.max(low);
                                (x * p.duration.max(0.0), low * (high / low).powf(y))
                            });
                            hover.set(Some(readout));
                        })
                        .on_hover(move |inside| {
                            if !inside {
                                hover.set(None);
                            }
                        })
                        .on_drag(move |ev| {
                            if ev.phase != DragPhase::End || ev.bounds.width <= 0.0 {
                                return;
                            }
                            source.now(|p| {
                                if !p.live
                                    && let Some(seek) = &p.on_seek
                                {
                                    seek.call(fraction(ev.x - ev.bounds.x, ev.bounds.width) * p.duration.max(0.0));
                                }
                            });
                        })
                        .child(canvas(heat))
                },
            ))
            .child(show(
                move || hover.get().is_some(),
                move || {
                    quiet(c, move || {
                        hover
                            .get()
                            .map_or_else(String::new, |(seconds, hz)| format!("{seconds:.2} s · {hz:.0} Hz"))
                    })
                },
            ))
            .child(show(
                move || data.with(|p| p.axis),
                move || {
                    row(8.0).child(quiet(c, move || {
                        data.with(|p| format!("{:.0} Hz – {:.0} Hz", p.min_hz, p.max_hz))
                    }))
                },
            ))
    })
    .into_element()
}
