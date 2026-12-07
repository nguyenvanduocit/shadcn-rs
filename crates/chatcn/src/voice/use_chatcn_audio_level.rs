//! Envelope filtering for audio provided by a native host.
use super::waveform::{fraction, unit};
use crate::read;
use gui::component::once::component;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, IntoElement, div};

/// A timestamped spectrum and RMS measurement from the audio host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioLevelFrame {
    /// Seconds since the capture stream began.
    pub seconds: f32,
    /// RMS in decibels relative to full scale.
    pub dbfs: f32,
    /// Ascending spectrum bins as frequency in Hz and dBFS.
    pub spectrum: Vec<(f32, f32)>,
}

/// Audio level normalization and publishing options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioLevelOptions {
    /// Published readings per second, or zero for getter-only operation.
    pub update_rate: f32,
    /// Adapt the silence threshold to room noise.
    pub adaptive_floor: bool,
    /// Number of published bands.
    pub bands: usize,
    /// Lower end of the dBFS mapping.
    pub floor_db: f32,
    /// Upper end of the dBFS mapping.
    pub ceiling_db: f32,
    /// Rising envelope rate per second.
    pub attack: f32,
    /// Falling envelope rate per second.
    pub release: f32,
    /// Lower and upper frequencies in Hz.
    pub frequency_range: (f32, f32),
}

impl Default for AudioLevelOptions {
    fn default() -> Self {
        Self {
            update_rate: 20.0,
            adaptive_floor: true,
            bands: 0,
            floor_db: -60.0,
            ceiling_db: -12.0,
            attack: 30.0,
            release: 7.0,
            frequency_range: (80.0, 8000.0),
        }
    }
}

/// Capture state supplied by the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioLevelSource {
    /// True when capture is running.
    pub active: bool,
    /// Capture error with instructions for recovery.
    pub error: Option<String>,
    /// Measurements from the current capture, in timestamp order.
    pub frames: Vec<AudioLevelFrame>,
}

/// A read handle shared by meters in one reactive scope.
#[derive(Clone, Copy)]
pub struct AudioLevel {
    source: Computed<AudioLevelSource>,
    level: Computed<f32>,
    published: Computed<(f32, Vec<f32>)>,
    options: AudioLevelOptions,
}

fn normalized(db: f32, bottom: f32, top: f32) -> f32 {
    unit((db - bottom) / (top - bottom).max(0.001))
}

fn levels(source: &AudioLevelSource, o: AudioLevelOptions, until: f32) -> f32 {
    if !source.active {
        return 0.0;
    }
    let mut value = 0.0;
    let mut floor = o.floor_db;
    let mut last = None;
    for frame in source
        .frames
        .iter()
        .filter(|x| x.seconds.is_finite() && x.seconds <= until)
    {
        let delta = last.map_or(1.0_f32 / 60.0, |t: f32| (frame.seconds - t).max(0.0));
        last = Some(frame.seconds);
        if o.adaptive_floor && frame.dbfs.is_finite() && frame.dbfs < o.floor_db + 12.0 {
            floor += ((frame.dbfs + 3.0).min(o.ceiling_db - 1.0) - floor) * (1.0 - (-delta).exp());
        }
        let target = normalized(frame.dbfs, floor, o.ceiling_db);
        let rate = if target > value { o.attack } else { o.release };
        value += (target - value) * (1.0 - (-rate.max(0.0) * delta).exp());
    }
    value
}

fn spectrum(frame: &AudioLevelFrame, options: AudioLevelOptions, count: usize) -> Vec<f32> {
    let count = count.min(4096);
    let start = options.frequency_range.0.max(1.0);
    let ratio = options.frequency_range.1.max(start) / start;
    let mut out = vec![0.0_f32; count];
    let mut bins = frame.spectrum.iter().peekable();
    for (i, band) in out.iter_mut().enumerate() {
        let floor = start * ratio.powf(fraction(i, count));
        let ceiling = start * ratio.powf(fraction(i.saturating_add(1), count));
        while let Some(&(hz, db)) = bins.peek().copied() {
            if hz >= ceiling {
                break;
            }
            let _ = bins.next();
            if hz >= floor {
                *band = band.max(normalized(db, options.floor_db, options.ceiling_db));
            }
        }
    }
    out
}

impl AudioLevel {
    /// Latest envelope, cached across readers.
    pub fn get_level(self) -> f32 {
        self.level.get()
    }
    /// Latest frequency bands.
    pub fn get_bands(self, count: usize) -> Vec<f32> {
        self.source.with(|s| {
            s.frames
                .last()
                .filter(|_| s.active)
                .map(|f| spectrum(f, self.options, count))
                .unwrap_or_default()
        })
    }
    /// Throttled envelope.
    pub fn level(self) -> f32 {
        self.published.with(|p| p.0)
    }
    /// Throttled bands.
    pub fn bands(self) -> Vec<f32> {
        self.published.with(|p| p.1.clone())
    }
    /// Capture is running.
    pub fn active(self) -> bool {
        self.source.with(|s| s.active)
    }
    /// Capture failure.
    pub fn error(self) -> Option<String> {
        self.source.with(|s| s.error.clone())
    }
}

/// Create a meter from timestamped host measurements in the current scope.
pub fn use_chatcn_audio_level<M>(
    source: impl IntoValue<AudioLevelSource, M>,
    options: AudioLevelOptions,
) -> AudioLevel {
    let source: Value<AudioLevelSource> = source.into_value();
    let source = Computed::new(move || read(&source));
    let level = Computed::new(move || source.with(|s| levels(s, options, f32::INFINITY)));
    let published = Computed::new(move || {
        source.with(|s| {
            let Some(last) = s.frames.last().filter(|_| s.active && options.update_rate > 0.0) else {
                return (0.0, Vec::new());
            };
            let until = (last.seconds * options.update_rate).floor() / options.update_rate;
            let bands = s
                .frames
                .iter()
                .rev()
                .find(|x| x.seconds <= until)
                .map(|f| spectrum(f, options, options.bands))
                .unwrap_or_default();
            (levels(s, options, until), bands)
        })
    });
    AudioLevel {
        source,
        level,
        published,
        options,
    }
}

/// A waveform that shares the audio-level hook's current envelope.
pub fn audio_level_meter(source: Value<AudioLevelSource>, options: AudioLevelOptions) -> Element {
    component(move || {
        let meter = use_chatcn_audio_level(super::parts::live(&source), options);
        div().named("audio-level-meter").child(super::waveform::waveform(
            super::waveform::WaveformProps::default()
                .level(move || meter.get_level())
                .active(move || meter.active()),
        ))
    })
    .into_element()
}
