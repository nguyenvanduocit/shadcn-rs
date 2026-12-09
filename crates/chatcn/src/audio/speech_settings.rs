//! Tune how a voice delivers its lines.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, keyed, panel, quiet, range, row, use_chatcn};
use gui::component::{each, show};
use gui::{Bind, div, text_bound};

/// Values sent to a speech model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeechValues {
    /// Delivery consistency.
    pub stability: f64,
    /// Similarity to the original voice.
    pub similarity: f64,
    /// Style exaggeration.
    pub style: f64,
    /// Relative playback speed.
    pub speed: f64,
}
impl Default for SpeechValues {
    fn default() -> Self {
        Self {
            stability: 0.5,
            similarity: 0.75,
            style: 0.0,
            speed: 1.0,
        }
    }
}

/// A named starter configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechPreset {
    /// Visible name.
    pub name: String,
    /// Values applied together.
    pub value: SpeechValues,
}

/// The parameter a slider edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpeechSettingKey {
    /// Delivery consistency.
    Stability,
    /// Voice likeness.
    Similarity,
    /// Expressiveness.
    Style,
    /// Speaking rate.
    Speed,
}
impl SpeechSettingKey {
    const ALL: [Self; 4] = [Self::Stability, Self::Similarity, Self::Style, Self::Speed];
    fn details(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Stability => ("Stability", "Variable", "Consistent"),
            Self::Similarity => ("Similarity", "Loose", "Closest"),
            Self::Style => ("Style", "Neutral", "Exaggerated"),
            Self::Speed => ("Speed", "Slower", "Faster"),
        }
    }
    fn field(self, value: &mut SpeechValues) -> &mut f64 {
        match self {
            Self::Stability => &mut value.stability,
            Self::Similarity => &mut value.similarity,
            Self::Style => &mut value.style,
            Self::Speed => &mut value.speed,
        }
    }
}
fn bounds(field: SpeechSettingKey, speed: (f64, f64)) -> (f64, f64) {
    if field == SpeechSettingKey::Speed && speed.0.is_finite() && speed.1.is_finite() && speed.0 < speed.1 {
        speed
    } else if field == SpeechSettingKey::Speed {
        (0.7, 1.2)
    } else {
        (0.0, 1.0)
    }
}
fn normalized(mut v: SpeechValues, speed: (f64, f64)) -> SpeechValues {
    for key in SpeechSettingKey::ALL {
        let (lo, hi) = bounds(key, speed);
        let v = key.field(&mut v);
        *v = if v.is_finite() {
            v.clamp(lo, hi)
        } else {
            *key.field(&mut SpeechValues::default())
        };
    }
    v
}

/// Inputs to [speech_settings].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpeechSettingsProps {
    /// value.
    pub value: Bind<SpeechValues>,
    /// defaults.
    pub defaults: SpeechValues,
    /// presets.
    pub presets: Vec<SpeechPreset>,
    /// fields.
    pub fields: Vec<SpeechSettingKey>,
    /// speed range.
    pub speed_range: (f64, f64),
    /// compact.
    pub compact: bool,
    /// hide title.
    pub hide_title: bool,
    /// disabled.
    pub disabled: bool,
    /// locale.
    pub locale: String,
}

impl Default for SpeechSettingsProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            defaults: Default::default(),
            presets: vec![
                SpeechPreset {
                    name: "Natural".into(),
                    value: SpeechValues::default(),
                },
                SpeechPreset {
                    name: "Steady".into(),
                    value: SpeechValues {
                        stability: 0.85,
                        ..SpeechValues::default()
                    },
                },
                SpeechPreset {
                    name: "Expressive".into(),
                    value: SpeechValues {
                        style: 0.8,
                        ..SpeechValues::default()
                    },
                },
            ],
            fields: SpeechSettingKey::ALL.to_vec(),
            speed_range: (0.7, 1.2),
            compact: Default::default(),
            hide_title: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}

impl SpeechSettingsProps {
    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<SpeechValues>) -> Self {
        self.value = value;
        self
    }

    /// Sets defaults.
    #[must_use]
    pub fn defaults(mut self, value: SpeechValues) -> Self {
        self.defaults = value;
        self
    }

    /// Sets presets.
    #[must_use]
    pub fn presets(mut self, value: Vec<SpeechPreset>) -> Self {
        self.presets = value;
        self
    }

    /// Sets fields.
    #[must_use]
    pub fn fields(mut self, value: Vec<SpeechSettingKey>) -> Self {
        self.fields = value;
        self
    }

    /// Sets speed range.
    #[must_use]
    pub fn speed_range(mut self, value: (f64, f64)) -> Self {
        self.speed_range = value;
        self
    }

    /// Sets compact.
    #[must_use]
    pub fn compact(mut self, value: bool) -> Self {
        self.compact = value;
        self
    }

    /// Sets hide title.
    #[must_use]
    pub fn hide_title(mut self, value: bool) -> Self {
        self.hide_title = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets locale.
    #[must_use]
    pub fn locale(mut self, value: String) -> Self {
        self.locale = value;
        self
    }
}

/// Tune how a voice delivers its lines.
pub fn speech_settings<M>(props: impl IntoValue<SpeechSettingsProps, M>) -> Element {
    let props: Value<SpeechSettingsProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let value = once::use_model(data.with_untracked(|p| p.value.clone()));
        let shown = move || normalized(value.get().unwrap_or_default(), data.with(|p| p.speed_range));
        let change = move |v| {
            if !data.with_untracked(|p| p.disabled) {
                value.set(normalized(v, data.with_untracked(|p| p.speed_range)));
            }
        };
        let disabled = move || data.with(|p| p.disabled);
        panel(c, "speech-settings")
            .padding(12.0)
            .gap(8.0)
            .child(show(
                move || data.with(|p| !p.hide_title),
                || div().child("Speech settings"),
            ))
            .child(row(6.0).child(keyed(
                move || data.with(|p| p.presets.clone()),
                |p| p.name.clone(),
                move |_, item| {
                    action(
                        "speech-settings-preset",
                        move || item.with(|p| p.name.clone()),
                        disabled,
                        move || change(item.with_untracked(|p| p.value)),
                    )
                },
            )))
            .child(quiet(c, move || {
                data.with(|p| {
                    p.presets
                        .iter()
                        .find(|preset| normalized(preset.value, p.speed_range) == shown())
                        .map_or_else(|| "Custom".into(), |preset| preset.name.clone())
                })
            }))
            .child(each(
                move || data.with(|p| p.fields.clone()),
                |k| *k,
                move |item| {
                    let key = item.key();
                    let (label, low, high) = key.details();
                    div()
                        .child(text_bound(move || {
                            let raw = *key.field(&mut shown());
                            if key == SpeechSettingKey::Speed {
                                format!("{label}  {raw:.2}×")
                            } else {
                                format!("{label}  {:.0}%", raw * 100.0)
                            }
                        }))
                        .child(range(
                            "speech-settings-slider",
                            move || *key.field(&mut shown()),
                            move || bounds(key, data.with(|p| p.speed_range)).0,
                            move || bounds(key, data.with(|p| p.speed_range)).1,
                            0.01,
                            disabled,
                            move |next| {
                                let mut v = gui::untrack(shown);
                                *key.field(&mut v) = next;
                                change(v);
                            },
                        ))
                        .child(show(
                            move || data.with(|p| !p.compact),
                            move || row(8.0).child(low).child(high),
                        ))
                },
            ))
            .child(show(
                move || {
                    let v = shown();
                    v.style >= 0.7 && v.stability <= 0.35
                },
                move || {
                    div()
                        .child("High style and low stability may make takes drift.")
                        .text_color(move || c.get().status.amber.fg)
                },
            ))
            .child(show(
                move || shown() != data.with(|p| normalized(p.defaults, p.speed_range)),
                move || {
                    action(
                        "speech-settings-reset",
                        || "Reset".into(),
                        disabled,
                        move || change(data.with_untracked(|p| p.defaults)),
                    )
                },
            ))
    })
    .into_element()
}
