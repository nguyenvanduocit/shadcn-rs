//! Model parameters: sampling controls for a prompt playground. Temperature, top P, max output tokens (log scale),
//! frequency and presence penalty and stop sequences, with presets, Reset, help tooltips, typed values and a
//! modified dot.
//!
//! Uncontrolled with `default_value`, or controlled with `value`; anything missing comes from `defaults`, which
//! is also what Reset and the modified dot compare against, and `on_value_change` always hears the whole value.
//! `parameters` picks the controls and their order, `config` matches a provider's ranges or disables one with a
//! reason. A preset sets only what it names and reads as pressed while the values match it.
//!
//! Keys: on a slider the arrows step and Home/End go to the ends; in a value field ArrowUp/ArrowDown step (Shift
//! for ten), Enter commits clamped to the range and Escape reverts what was typed; in stop sequences Enter adds and
//! Backspace on an empty field removes the last. Nothing animates while dragging or typing.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Div, Element, Icon, Key, KeyEvent, Model, NamedKey, Role, Signal, TextField, Toggled, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, Orientation, button, input, slider, tooltip};

use super::parts::group_digits;
use crate::conversation::parts::icon_button;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelParameterField {
    /// Temperature, 0 to 2.
    Temperature,
    /// Top P, 0 to 1.
    TopP,
    /// Max output tokens, 1 to 128 000 on a log scale.
    MaxTokens,
    /// Frequency penalty, -2 to 2.
    FrequencyPenalty,
    /// Presence penalty, -2 to 2.
    PresencePenalty,
    /// Up to four stop sequences.
    Stop,
}

/// Every control, in the default order.
pub const MODEL_PARAMETER_FIELDS: [ModelParameterField; 6] = [
    ModelParameterField::Temperature,
    ModelParameterField::TopP,
    ModelParameterField::MaxTokens,
    ModelParameterField::FrequencyPenalty,
    ModelParameterField::PresencePenalty,
    ModelParameterField::Stop,
];

/// The sampling values.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelParametersValue {
    /// Temperature.
    pub temperature: f64,
    /// Top P.
    pub top_p: f64,
    /// Max output tokens.
    pub max_tokens: u64,
    /// Frequency penalty.
    pub frequency_penalty: f64,
    /// Presence penalty.
    pub presence_penalty: f64,
    /// Stop sequences.
    pub stop: Vec<String>,
}

impl Default for ModelParametersValue {
    fn default() -> Self {
        Self {
            temperature: 1.0,
            top_p: 1.0,
            max_tokens: 4_096,
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            stop: Vec::new(),
        }
    }
}

impl ModelParametersValue {
    setters!(
        temperature: f64,
        top_p: f64,
        max_tokens: u64,
        frequency_penalty: f64,
        presence_penalty: f64,
        stop: Vec<String>,
    );

    /// A numeric value by control (max tokens as a float).
    #[must_use]
    pub fn number(&self, f: ModelParameterField) -> f64 {
        match f {
            ModelParameterField::Temperature => self.temperature,
            ModelParameterField::TopP => self.top_p,
            ModelParameterField::MaxTokens => u32::try_from(self.max_tokens).map_or(f64::MAX, f64::from),
            ModelParameterField::FrequencyPenalty => self.frequency_penalty,
            ModelParameterField::PresencePenalty => self.presence_penalty,
            ModelParameterField::Stop => 0.0,
        }
    }

    /// This value with control `f` set to `v` (rounded to whole tokens for max tokens).
    #[must_use]
    pub fn with_number(mut self, f: ModelParameterField, v: f64) -> Self {
        match f {
            ModelParameterField::Temperature => self.temperature = v,
            ModelParameterField::TopP => self.top_p = v,
            ModelParameterField::MaxTokens => self.max_tokens = whole(v),
            ModelParameterField::FrequencyPenalty => self.frequency_penalty = v,
            ModelParameterField::PresencePenalty => self.presence_penalty = v,
            ModelParameterField::Stop => {}
        }
        self
    }
}

// Total equality (the floats' bits), so presets are list items the engine can compare.
impl PartialEq for ModelParametersPartial {
    fn eq(&self, o: &Self) -> bool {
        let b = |v: Option<f64>| v.map(f64::to_bits);
        b(self.temperature) == b(o.temperature)
            && b(self.top_p) == b(o.top_p)
            && self.max_tokens == o.max_tokens
            && b(self.frequency_penalty) == b(o.frequency_penalty)
            && b(self.presence_penalty) == b(o.presence_penalty)
            && self.stop == o.stop
    }
}
impl Eq for ModelParametersPartial {}
impl Eq for ModelParametersPreset {}

/// A value with some controls given: the rest come from the defaults.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ModelParametersPartial {
    /// Temperature.
    pub temperature: Option<f64>,
    /// Top P.
    pub top_p: Option<f64>,
    /// Max output tokens.
    pub max_tokens: Option<u64>,
    /// Frequency penalty.
    pub frequency_penalty: Option<f64>,
    /// Presence penalty.
    pub presence_penalty: Option<f64>,
    /// Stop sequences.
    pub stop: Option<Vec<String>>,
}

impl ModelParametersPartial {
    setters!(
        temperature: Option<f64>,
        top_p: Option<f64>,
        max_tokens: Option<u64>,
        frequency_penalty: Option<f64>,
        presence_penalty: Option<f64>,
        stop: Option<Vec<String>>,
    );

    /// `base` with what this gives laid over it.
    #[must_use]
    pub fn over(&self, base: &ModelParametersValue) -> ModelParametersValue {
        ModelParametersValue {
            temperature: self.temperature.unwrap_or(base.temperature),
            top_p: self.top_p.unwrap_or(base.top_p),
            max_tokens: self.max_tokens.unwrap_or(base.max_tokens),
            frequency_penalty: self.frequency_penalty.unwrap_or(base.frequency_penalty),
            presence_penalty: self.presence_penalty.unwrap_or(base.presence_penalty),
            stop: self.stop.clone().unwrap_or_else(|| base.stop.clone()),
        }
    }

    /// Whether `v` holds every value this gives.
    #[must_use]
    pub fn matched_by(&self, v: &ModelParametersValue) -> bool {
        let near = |a: Option<f64>, b: f64| a.is_none_or(|a| (a - b).abs() < 1e-9);
        near(self.temperature, v.temperature)
            && near(self.top_p, v.top_p)
            && self.max_tokens.is_none_or(|m| m == v.max_tokens)
            && near(self.frequency_penalty, v.frequency_penalty)
            && near(self.presence_penalty, v.presence_penalty)
            && self.stop.as_ref().is_none_or(|s| *s == v.stop)
    }
}

/// A finite number rounded to a whole count of at least 1.
fn whole(v: f64) -> u64 {
    if v.is_finite() && v >= 1.0 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::as_conversions,
            reason = "rounded, at least 1, saturating"
        )]
        let n = v.round() as u64;
        n
    } else {
        1
    }
}

/// How a control behaves: its words, range, step and scale, and whether it can be changed.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelParameterSpec {
    /// Its label.
    pub label: String,
    /// What it does, in the help tooltip.
    pub help: String,
    /// The lowest value.
    pub min: f64,
    /// The highest value.
    pub max: f64,
    /// One step.
    pub step: f64,
    /// A log-scale slider (max tokens).
    pub log: bool,
    /// The unit after the value (`tokens`).
    pub unit: String,
    /// The model ignores it.
    pub disabled: bool,
    /// Why, said under the label.
    pub disabled_reason: Option<String>,
}

impl ModelParameterSpec {
    /// The built-in spec of `f`.
    #[must_use]
    pub fn of(f: ModelParameterField) -> Self {
        let spec = |label: &str, help: &str, min: f64, max: f64, step: f64| Self {
            label: label.to_owned(),
            help: help.to_owned(),
            min,
            max,
            step,
            log: false,
            unit: String::new(),
            disabled: false,
            disabled_reason: None,
        };
        match f {
            ModelParameterField::Temperature => spec(
                "Temperature",
                "How random the sampling is. Lower is more focused and repeatable, higher more varied.",
                0.0,
                2.0,
                0.01,
            ),
            ModelParameterField::TopP => spec(
                "Top P",
                "Sample only from the smallest set of tokens whose probabilities add up to this.",
                0.0,
                1.0,
                0.01,
            ),
            ModelParameterField::MaxTokens => Self {
                log: true,
                unit: "tokens".to_owned(),
                ..spec(
                    "Max output tokens",
                    "The most tokens the answer may use before it is cut off.",
                    1.0,
                    128_000.0,
                    1.0,
                )
            },
            ModelParameterField::FrequencyPenalty => spec(
                "Frequency penalty",
                "Discourage repeating tokens in proportion to how often they already appeared.",
                -2.0,
                2.0,
                0.01,
            ),
            ModelParameterField::PresencePenalty => spec(
                "Presence penalty",
                "Discourage any token that already appeared, to move to new topics.",
                -2.0,
                2.0,
                0.01,
            ),
            ModelParameterField::Stop => spec("Stop sequences", "Generation stops before any of these.", 0.0, 0.0, 1.0),
        }
    }

    /// `v` printed: two decimals, or grouped whole tokens.
    #[must_use]
    pub fn format(&self, v: f64) -> String {
        if self.log || self.step >= 1.0 {
            group_digits(whole(v))
        } else {
            format!("{v:.2}")
        }
    }

    /// `v` held in range and on a step.
    #[must_use]
    pub fn clamp(&self, v: f64) -> f64 {
        let v = if v.is_finite() {
            v.clamp(self.min, self.max)
        } else {
            self.min
        };
        if self.step > 0.0 {
            let n = ((v - self.min) / self.step).round();
            (self.min + n * self.step).clamp(self.min, self.max)
        } else {
            v
        }
    }
}

/// Changes to a control's spec: only what is given.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ModelParameterConfig {
    /// Its label.
    pub label: Option<String>,
    /// Its help.
    pub help: Option<String>,
    /// The lowest value.
    pub min: Option<f64>,
    /// The highest value.
    pub max: Option<f64>,
    /// One step.
    pub step: Option<f64>,
    /// The unit.
    pub unit: Option<String>,
    /// The model ignores it.
    pub disabled: bool,
    /// Why.
    pub disabled_reason: Option<String>,
}

impl ModelParameterConfig {
    setters!(
        label: Option<String>,
        help: Option<String>,
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        unit: Option<String>,
        disabled: bool,
        disabled_reason: Option<String>,
    );

    fn over(&self, mut s: ModelParameterSpec) -> ModelParameterSpec {
        if let Some(v) = &self.label {
            s.label.clone_from(v);
        }
        if let Some(v) = &self.help {
            s.help.clone_from(v);
        }
        s.min = self.min.unwrap_or(s.min);
        s.max = self.max.unwrap_or(s.max);
        s.step = self.step.unwrap_or(s.step);
        if let Some(v) = &self.unit {
            s.unit.clone_from(v);
        }
        s.disabled = s.disabled || self.disabled;
        s.disabled_reason = self.disabled_reason.clone().or(s.disabled_reason);
        s
    }
}

/// A preset: a named set of values.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelParametersPreset {
    /// Unique among the presets.
    pub id: String,
    /// Its label.
    pub label: String,
    /// What it is for, in its tooltip.
    pub description: Option<String>,
    /// What it sets.
    pub values: ModelParametersPartial,
}

impl ModelParametersPreset {
    /// The preset `id` named `label` setting `values`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: ModelParametersPartial) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
            values,
        }
    }

    setters!(description: Option<String>);
}

/// Precise, Balanced and Creative.
#[must_use]
pub fn model_parameter_presets() -> Vec<ModelParametersPreset> {
    vec![
        ModelParametersPreset::new(
            "precise",
            "Precise",
            ModelParametersPartial::default().temperature(Some(0.2)),
        )
        .description(Some("Focused and repeatable: extraction, code, facts.".to_owned())),
        ModelParametersPreset::new(
            "balanced",
            "Balanced",
            ModelParametersPartial::default().temperature(Some(0.7)),
        )
        .description(Some("A sensible middle for most chat.".to_owned())),
        ModelParametersPreset::new(
            "creative",
            "Creative",
            ModelParametersPartial::default()
                .temperature(Some(1.2))
                .top_p(Some(0.95))
                .frequency_penalty(Some(0.3))
                .presence_penalty(Some(0.3)),
        )
        .description(Some("Varied wording: brainstorming and fiction.".to_owned())),
    ]
}

/// How dense the rows are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ModelParametersDensity {
    /// Label and value over the slider.
    #[default]
    Comfortable,
    /// Label, slider and value on one 32 px row.
    Compact,
}

/// The controls being built.
#[must_use = "the controls do nothing until placed"]
pub struct ModelParameters {
    value: Bind<ModelParametersValue>,
    defaults: Value<ModelParametersPartial>,
    parameters: Value<Vec<ModelParameterField>>,
    config: Value<Vec<(ModelParameterField, ModelParameterConfig)>>,
    presets: Value<Option<Vec<ModelParametersPreset>>>,
    max_stop: usize,
    density: Value<ModelParametersDensity>,
    disabled: Value<bool>,
    /// A controlled value was given.
    started: bool,
    /// The start value, over the defaults.
    start: Option<ModelParametersPartial>,
}

/// Sampling controls, uncontrolled at the defaults.
pub fn model_parameters() -> ModelParameters {
    ModelParameters {
        started: false,
        start: None,
        value: Bind::default_value(ModelParametersValue::default()),
        defaults: Value::Fixed(ModelParametersPartial::default()),
        parameters: Value::Fixed(MODEL_PARAMETER_FIELDS.to_vec()),
        config: Value::Fixed(Vec::new()),
        presets: Value::Fixed(Some(model_parameter_presets())),
        max_stop: 4,
        density: Value::Fixed(ModelParametersDensity::Comfortable),
        disabled: Value::Fixed(false),
    }
}

impl ModelParameters {
    /// The values are the caller's, both ways.
    pub fn value(mut self, v: impl Into<Model<ModelParametersValue>>) -> Self {
        self.value = self.value.with_model(v);
        self.started = true;
        self
    }

    /// The values at the start, kept by the controls; what it leaves out comes from `defaults` (given before or
    /// after this).
    pub fn default_value(mut self, v: ModelParametersPartial) -> Self {
        self.start = Some(v);
        self
    }

    /// Hears every change, always the whole value.
    pub fn on_value_change(mut self, f: impl Fn(ModelParametersValue) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The Reset target and modified baseline, over the built-in defaults.
    pub fn defaults<M>(mut self, v: impl IntoValue<ModelParametersPartial, M>) -> Self {
        self.defaults = v.into_value();
        self
    }

    /// Which controls, in order.
    pub fn parameters<M>(mut self, v: impl IntoValue<Vec<ModelParameterField>, M>) -> Self {
        self.parameters = v.into_value();
        self
    }

    /// Per control changes to the spec.
    pub fn config<M>(mut self, v: impl IntoValue<Vec<(ModelParameterField, ModelParameterConfig)>, M>) -> Self {
        self.config = v.into_value();
        self
    }

    /// Your presets, or `None` to hide the row.
    pub fn presets<M>(mut self, v: impl IntoValue<Option<Vec<ModelParametersPreset>>, M>) -> Self {
        self.presets = v.into_value();
        self
    }

    /// At most this many stop sequences (4).
    pub fn max_stop_sequences(mut self, n: usize) -> Self {
        self.max_stop = n;
        self
    }

    /// How dense the rows are.
    pub fn density<M>(mut self, v: impl IntoValue<ModelParametersDensity, M>) -> Self {
        self.density = v.into_value();
        self
    }

    /// Nothing can be changed.
    pub fn disabled<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

/// What the parts share.
#[derive(Clone)]
struct Cx {
    c: ChatcnHandle,
    value: UseModel<ModelParametersValue>,
    me: Rc<ModelParameters>,
}

impl Cx {
    fn now(&self) -> ModelParametersValue {
        self.value.get().unwrap_or_default()
    }

    fn base(&self) -> ModelParametersValue {
        crate::read(&self.me.defaults).over(&ModelParametersValue::default())
    }

    fn spec(&self, f: ModelParameterField) -> ModelParameterSpec {
        let base = ModelParameterSpec::of(f);
        crate::read(&self.me.config)
            .iter()
            .filter(|(k, _)| *k == f)
            .fold(base, |s, (_, c)| c.over(s))
    }

    fn off(&self, f: ModelParameterField) -> bool {
        crate::read(&self.me.disabled) || self.spec(f).disabled
    }

    fn set(&self, f: ModelParameterField, v: f64) {
        let next = self.value.get_untracked().unwrap_or_default().with_number(f, v);
        self.write(next);
    }

    /// The one way a value reaches the model, from a typed figure, a slider or a preset: a control that is off
    /// keeps its value, every other number is clamped to its configured range and step.
    fn write(&self, next: ModelParametersValue) {
        let now = self.value.get_untracked().unwrap_or_default();
        let mut next = next;
        for f in MODEL_PARAMETER_FIELDS {
            let (spec, off) = gui::untrack(|| (self.spec(f), self.off(f)));
            next = match f {
                ModelParameterField::Stop if off => ModelParametersValue {
                    stop: now.stop.clone(),
                    ..next
                },
                ModelParameterField::Stop => next,
                f if off => next.with_number(f, now.number(f)),
                f if next.number(f).to_bits() == now.number(f).to_bits() => next,
                f => {
                    let v = spec.clamp(next.number(f));
                    next.with_number(f, v)
                }
            };
        }
        if next != now {
            self.value.set(next);
        }
    }
}

/// Slider position (0 to 1000) for a value on a log scale, and back.
fn to_position(spec: &ModelParameterSpec, v: f64) -> f64 {
    if spec.log {
        let (lo, hi) = (spec.min.max(1.0).ln(), spec.max.max(2.0).ln());
        ((v.max(1.0).ln() - lo) / (hi - lo) * 1000.0).clamp(0.0, 1000.0)
    } else {
        v
    }
}

/// The slider step of a log control, in positions: fine enough that a drag lands anywhere, and that a key's move
/// (one or ten steps) tells itself apart from Home and End.
const FINE: f64 = 0.001;

/// A log control's value `times` key steps up or down from `v`, in value space: to the next multiple of 64 below
/// 4096 and of 256 from there (the documented key steps), never below 1.
fn log_step(v: f64, up: bool, times: u32) -> f64 {
    let mut v = v;
    for _ in 0..times {
        let step = if (up && v >= 4_096.0) || (!up && v > 4_096.0) {
            256.0
        } else {
            64.0
        };
        v = if up {
            ((v / step).floor() + 1.0) * step
        } else {
            ((v / step).ceil() - 1.0) * step
        };
    }
    v.max(1.0)
}

/// The value a log slider's move from `old` to position `p` means: a key's step goes through [`log_step`],
/// anything else (a drag, Home, End) maps the position.
fn log_move(spec: &ModelParameterSpec, old: f64, p: f64, keyboard: bool) -> f64 {
    let d = p - to_position(spec, old);
    let near = |n: f64| (d.abs() - n * FINE).abs() <= FINE * 0.6;
    if keyboard && (near(1.0) || near(10.0)) {
        log_step(old, d > 0.0, if near(10.0) { 10 } else { 1 })
    } else {
        from_position(spec, p)
    }
}

fn from_position(spec: &ModelParameterSpec, p: f64) -> f64 {
    if spec.log {
        let (lo, hi) = (spec.min.max(1.0).ln(), spec.max.max(2.0).ln());
        let v = (lo + (p / 1000.0) * (hi - lo)).exp();
        // Round to a readable figure: 64s below 4k, 256s above.
        let step = if v < 4_096.0 { 64.0 } else { 256.0 };
        if v < step { v.round() } else { (v / step).round() * step }
    } else {
        p
    }
}

impl IntoElement for ModelParameters {
    fn into_element(mut self) -> Element {
        // Uncontrolled starts at the defaults when no start value was given.
        if !self.started {
            let base = crate::read(&self.defaults).over(&ModelParametersValue::default());
            let start = self.start.take().map_or_else(|| base.clone(), |s| s.over(&base));
            self.value = self.value.with_default(start);
        }
        let me = Rc::new(self);
        once::component(move || {
            let cx = Cx {
                c: use_chatcn(),
                value: once::use_model(me.value.clone()),
                me: me.clone(),
            };
            let c = cx.c;
            let cx2 = cx.clone();
            let has_presets = move || crate::read(&cx2.me.presets).is_some();
            let cx3 = cx.clone();
            let rows = each(move || crate::read(&cx3.me.parameters), |f: &ModelParameterField| *f, {
                let cx = cx.clone();
                move |row| match row.key() {
                    ModelParameterField::Stop => stop_row(cx.clone()).into_element(),
                    f => number_row(cx.clone(), f),
                }
            });
            let cx4 = cx.clone();
            div()
                .named("model-parameters")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .text_color(move || c.get().fg)
                .child(show(has_presets, move || header(cx4.clone())))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap({
                            move || match crate::read(&cx.me.density) {
                                ModelParametersDensity::Comfortable => 16.0,
                                ModelParametersDensity::Compact => 4.0,
                            }
                        })
                        .child(rows),
                )
        })
        .into_element()
    }
}

/// Presets and Reset.
fn header(cx: Cx) -> Div {
    let c = cx.c;
    let cx1 = cx.clone();
    let presets = each(
        move || crate::read(&cx1.me.presets).unwrap_or_default(),
        |p: &ModelParametersPreset| p.id.clone(),
        {
            let cx = cx.clone();
            move |row: gui::component::Row<ModelParametersPreset, String>| {
                let cx = cx.clone();
                let i = Interaction::new();
                let (a, b) = (cx.clone(), cx.clone());
                let d = cx;
                let on = Rc::new(move || row.with_item(|p| p.values.matched_by(&a.now())));
                let (on1, on2, on3) = (on.clone(), on.clone(), on);
                let t = div()
                    .named("model-parameters-preset")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(move || Some(row.with_item(|p| p.label.clone())))
                    .aria_pressed(move || Some(if on1() { Toggled::True } else { Toggled::False }))
                    .unavailable(move || crate::read(&d.me.disabled))
                    .height(24.0)
                    .padding_x(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.sm)
                    .text_size(13.0)
                    .cursor(Cursor::Pointer)
                    .text_color(move || {
                        if on2() || i.hovered() {
                            c.get().fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .background(move || on3().then(|| c.get().card))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        if gui::untrack(|| crate::read(&b.me.disabled)) {
                            return;
                        }
                        // A preset goes in as typed values do: off controls kept, numbers clamped.
                        let values = row.item_untracked().values;
                        let now = b.value.get_untracked().unwrap_or_default();
                        b.write(values.over(&now));
                    })
                    .child(text_bound(move || row.with_item(|p| p.label.clone())));
                tooltip(
                    t,
                    text_bound(move || row.with_item(|p| p.description.clone().unwrap_or_default())),
                )
            }
        },
    );
    let (r1, r2, r3) = (cx.clone(), cx.clone(), cx);
    let modified = move || r1.now() != r1.base();
    div()
        .named("model-parameters-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_bottom(12.0)
        .child(
            div()
                .role(Role::Group)
                .aria_label("Presets")
                .display(Display::Flex)
                .gap(2.0)
                .padding(2.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().fill)
                .child(presets),
        )
        .child(div().flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("model-parameters-reset")
                .disabled(move || !modified() || crate::read(&r2.me.disabled))
                .icon_start(icon(Icon::RotateCcw))
                .child("Reset")
                .on_click({
                    let cx = r3;
                    move |_| cx.write(gui::untrack(|| cx.base()))
                }),
        )
}

/// The label, help, modified dot and (comfortable) the value field.
fn label_row(cx: &Cx, f: ModelParameterField) -> Div {
    let c = cx.c;
    let (s1, s2, s3, s4) = (cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let modified = move || {
        let (now, base) = (s2.now(), s2.base());
        if f == ModelParameterField::Stop {
            now.stop != base.stop
        } else {
            (now.number(f) - base.number(f)).abs() > 1e-9
        }
    };
    let modified = Rc::new(modified);
    let m2 = modified;
    let help = icon_button(
        c,
        "model-parameters-help",
        20.0,
        move || format!("About {}", s1.spec(f).label.to_lowercase()),
        div().child(icon(Icon::CircleHelp).size(12.0)),
    );
    let help = tooltip(help, text_bound(move || s3.spec(f).help));
    let dot = div()
        .named("model-parameters-modified")
        .role(Role::Button)
        .focusable()
        .aria_label(move || {
            let spec = s4.spec(f);
            let base = s4.base();
            let back = if f == ModelParameterField::Stop {
                "none".to_owned()
            } else {
                spec.format(base.number(f))
            };
            Some(format!("{} modified. Reset to {back}", spec.label))
        })
        .size(24.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .cursor(Cursor::Pointer)
        .on_click({
            let cx = cx.clone();
            move |_| {
                let base = gui::untrack(|| cx.base());
                let now = cx.value.get_untracked().unwrap_or_default();
                let next = if f == ModelParameterField::Stop {
                    ModelParametersValue { stop: base.stop, ..now }
                } else {
                    now.with_number(f, base.number(f))
                };
                cx.write(next);
            }
        })
        .child(div().size(6.0).radius(3.0).background(move || c.get().fg));
    let s5 = cx.clone();
    let reason = move || s5.spec(f).disabled_reason.filter(|_| s5.spec(f).disabled);
    let r2 = reason.clone();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .min_height(28.0)
                .min_width(0.0)
                .child(
                    text_bound({
                        let cx = cx.clone();
                        move || cx.spec(f).label
                    })
                    .named("model-parameters-label")
                    .text_size(13.0)
                    .font_weight(500)
                    .truncate(true),
                )
                .child(help)
                .child(show(move || m2(), move || dot.clone())),
        )
        .child(show(
            move || reason().is_some(),
            move || {
                let r2 = r2.clone();
                text_bound(move || r2().unwrap_or_default())
                    .named("model-parameters-reason")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

/// A numeric control: label row, slider and typed value, laid out for the density (a different arrangement, so
/// a density change rebuilds the row).
fn number_row(cx: Cx, f: ModelParameterField) -> Element {
    let d = cx.clone();
    gui::component::dynamic_view(
        move || crate::read(&d.me.density),
        move |density: &ModelParametersDensity| number_body(cx.clone(), f, *density).into_element(),
    )
    .into_element()
}

fn number_body(cx: Cx, f: ModelParameterField, density: ModelParametersDensity) -> Div {
    let c = cx.c;
    let start = gui::untrack(|| cx.spec(f).format(cx.now().number(f)));
    let field = TextField::new(start.clone());
    // The text the field last took from the model: the user has edited the field only while it differs.
    let shown = Signal::new(start);
    let sync = {
        let cx = cx.clone();
        move || {
            let text = gui::untrack(|| cx.spec(f).format(cx.now().number(f)));
            shown.set(text.clone());
            field.set_text(text);
        }
    };
    let edited = move || field.edit.with_untracked(|e| e.text() != shown.get_untracked());
    // The field follows the value unless the user has typed in it.
    let s1 = sync.clone();
    let w = cx.clone();
    let _ = gui::watch(
        move || w.spec(f).format(w.now().number(f)),
        move |_: &String, _| {
            if !field.focus.is_focused() || !edited() {
                s1();
            }
        },
    );
    // A commit takes what the user typed; a field nobody typed in commits nothing, and shows the model.
    let commit = {
        let (cx, sync) = (cx.clone(), sync.clone());
        Rc::new(move || {
            if edited() {
                let typed: String = field
                    .text()
                    .chars()
                    .filter(|ch| !ch.is_whitespace() && *ch != ',' && *ch != '\u{202f}')
                    .collect();
                if let Ok(v) = typed.parse::<f64>() {
                    cx.set(f, v);
                }
            }
            sync();
        })
    };
    let k = cx.clone();
    let c2 = commit.clone();
    let _ = gui::watch(
        move || field.focus.is_focused(),
        move |on: &bool, _| {
            if !*on {
                c2();
            }
        },
    );
    let value_field = {
        let (d, label) = (cx.clone(), cx.clone());
        input()
            .named("model-parameters-value")
            .field(field)
            .disabled(move || d.off(f))
            .width(72.0)
            .height(28.0)
            .text_size(13.0)
            .tabular_nums(true)
            .map(move |t| {
                let k = k.clone();
                let commit = commit.clone();
                let label = label.clone();
                let sync = sync.clone();
                t.aria_label(move || label.spec(f).label)
                    .text_align(TextAlign::Right)
                    .on_key_down(move |ev: &KeyEvent| {
                        let (spec, now) = gui::untrack(|| (k.spec(f), k.now().number(f)));
                        let times = if ev.modifiers.shift { 10 } else { 1 };
                        // The same key steps as the slider: 64 or 256 in value space for a log control.
                        let stepped = |up: bool| {
                            if spec.log {
                                log_step(now, up, times)
                            } else {
                                let step = spec.step * f64::from(times);
                                if up { now + step } else { now - step }
                            }
                        };
                        match ev.key {
                            Key::Named(NamedKey::Enter) => {
                                commit();
                                true
                            }
                            Key::Named(NamedKey::Escape) => {
                                sync();
                                true
                            }
                            Key::Named(NamedKey::ArrowUp) => {
                                k.set(f, stepped(true));
                                sync();
                                true
                            }
                            Key::Named(NamedKey::ArrowDown) => {
                                k.set(f, stepped(false));
                                sync();
                                true
                            }
                            _ => false,
                        }
                    })
            })
    };
    let (sv, sm, sx, ss, sd, sc) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let positions = Signal::new(vec![gui::untrack(|| to_position(&cx.spec(f), cx.now().number(f)))]);
    let _ = gui::watch(
        move || {
            let spec = sv.spec(f);
            to_position(&spec, sv.now().number(f))
        },
        move |p: &f64, _| {
            if positions.with_untracked(|v| v.first().is_none_or(|x| (x - p).abs() > 1e-9)) {
                positions.set(vec![*p]);
            }
        },
    );
    let bar = slider(Orientation::Horizontal)
        .named("model-parameters-slider")
        .model(positions)
        .min(move || {
            let s = sm.spec(f);
            if s.log { 0.0 } else { s.min }
        })
        .max(move || {
            let s = sx.spec(f);
            if s.log { 1000.0 } else { s.max }
        })
        .step(move || {
            let s = ss.spec(f);
            if s.log { FINE } else { s.step }
        })
        .disabled(move || sd.off(f))
        .on_change(move |v: Vec<f64>| {
            if let Some(p) = v.first() {
                let (spec, old) = gui::untrack(|| (sc.spec(f), sc.now().number(f)));
                let keyboard = gui::untrack(gui::focus::modality) == gui::focus::Modality::Keyboard;
                let next = if spec.log {
                    log_move(&spec, old, *p, keyboard)
                } else {
                    *p
                };
                sc.set(f, next);
            }
        });
    let vt = cx.clone();
    let row = div()
        .named("model-parameters-row")
        .role(Role::Group)
        .aria_label({
            let cx = cx.clone();
            move || Some(cx.spec(f).label)
        })
        .aria_description(move || {
            let spec = vt.spec(f);
            let v = spec.format(vt.now().number(f));
            if spec.unit.is_empty() {
                v
            } else {
                format!("{v} {}", spec.unit)
            }
        })
        .display(Display::Flex)
        .text_color(move || c.get().fg)
        .opacity({
            let cx = cx.clone();
            move || if cx.off(f) { 0.6 } else { 1.0 }
        });
    let slot = div()
        .named("model-parameters-slot")
        .min_width(0.0)
        .flex_grow(1.0)
        .child(bar);
    match density {
        ModelParametersDensity::Compact => row
            .align_items(Align::Center)
            .gap(8.0)
            .min_height(32.0)
            .child(label_row(&cx, f).width(140.0).flex_shrink(0.0))
            .child(slot)
            .child(value_field),
        ModelParametersDensity::Comfortable => row
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .child(label_row(&cx, f).flex_grow(1.0))
                    .child(value_field),
            )
            .child(slot),
    }
}

/// `text` as shown in a chip: newlines as `\n`, spaces as `␣`.
#[must_use]
pub fn show_stop(text: &str) -> String {
    text.replace('\n', "\\n").replace('\t', "\\t").replace(' ', "\u{2423}")
}

/// Typed text as a stop sequence: `\n` and `\t` become the characters.
#[must_use]
pub fn parse_stop(typed: &str) -> String {
    typed.replace("\\n", "\n").replace("\\t", "\t")
}

/// Stop sequences: chips with a remove button each, and a field to add.
fn stop_row(cx: Cx) -> Div {
    let c = cx.c;
    let field = TextField::new("");
    let max = cx.me.max_stop;
    let add = {
        let cx = cx.clone();
        move || {
            if gui::untrack(|| cx.off(ModelParameterField::Stop)) {
                return;
            }
            let typed = parse_stop(&field.text());
            let now = cx.value.get_untracked().unwrap_or_default();
            if typed.is_empty() || now.stop.len() >= max || now.stop.contains(&typed) {
                return;
            }
            let mut stop = now.stop.clone();
            stop.push(typed);
            cx.value.set(ModelParametersValue { stop, ..now });
            field.set_text("");
        }
    };
    let k = cx.clone();
    let count = cx.clone();
    let off = cx.clone();
    let chips = each(
        {
            let cx = cx.clone();
            move || cx.now().stop
        },
        |s: &String| s.clone(),
        {
            let cx = cx.clone();
            move |row: gui::component::Row<String, String>| {
                let cx = cx.clone();
                let s = row.key();
                let shown = show_stop(&s);
                div()
                    .named("model-parameters-stop")
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(2.0)
                    .height(24.0)
                    .padding_left(8.0)
                    .radius(move || c.get().radius.sm)
                    .background(move || c.get().fill)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .child(gui::text(shown.clone()))
                    .child(
                        icon_button(
                            c,
                            "model-parameters-stop-remove",
                            20.0,
                            move || format!("Remove {shown}"),
                            div().child(icon(Icon::X).size(12.0)),
                        )
                        .on_click(move |_| {
                            if gui::untrack(|| cx.off(ModelParameterField::Stop)) {
                                return;
                            }
                            let now = cx.value.get_untracked().unwrap_or_default();
                            let stop = now.stop.iter().filter(|x| **x != s).cloned().collect();
                            cx.value.set(ModelParametersValue { stop, ..now });
                        }),
                    )
            }
        },
    );
    div()
        .named("model-parameters-stops")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .child(label_row(&cx, ModelParameterField::Stop).flex_grow(1.0))
                .child(
                    text_bound(move || format!("{}/{max}", count.now().stop.len()))
                        .named("model-parameters-stop-count")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .role(Role::List)
                .aria_label("Stop sequences")
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(4.0)
                .child(chips),
        )
        .child(
            input()
                .named("model-parameters-stop-input")
                .field(field)
                .placeholder("Add a stop sequence, \\n for a newline")
                .disabled(move || off.off(ModelParameterField::Stop))
                .height(28.0)
                .text_size(13.0)
                .map(move |t| {
                    let add = add.clone();
                    let k = k.clone();
                    t.aria_label("Add a stop sequence")
                        .on_key_down(move |ev: &KeyEvent| match ev.key {
                            Key::Named(NamedKey::Enter) => {
                                add();
                                true
                            }
                            Key::Named(NamedKey::Backspace) if field.text().is_empty() => {
                                let now = k.value.get_untracked().unwrap_or_default();
                                if now.stop.is_empty() || gui::untrack(|| k.off(ModelParameterField::Stop)) {
                                    return false;
                                }
                                let mut stop = now.stop.clone();
                                stop.pop();
                                k.value.set(ModelParametersValue { stop, ..now });
                                true
                            }
                            _ => false,
                        })
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_scale_round_trips_and_lands_on_readable_steps() {
        let s = ModelParameterSpec::of(ModelParameterField::MaxTokens);
        for v in [256.0, 4_096.0, 16_000.0, 64_000.0, 128_000.0] {
            let back = from_position(&s, to_position(&s, v));
            assert!((back - v).abs() / v < 0.02, "{v} -> {back}");
        }
        assert_eq!(s.format(16_000.0), "16\u{202f}000");
        assert!((s.clamp(500_000.0) - 128_000.0).abs() < 1e-9);
        let t = ModelParameterSpec::of(ModelParameterField::Temperature);
        assert!((t.clamp(3.0) - 2.0).abs() < 1e-9);
        assert_eq!(t.format(0.7), "0.70");
    }

    #[test]
    fn stop_sequences_show_escapes_and_parse_them_back() {
        assert_eq!(show_stop("\n\nHuman:"), "\\n\\nHuman:");
        assert_eq!(show_stop("a b"), "a\u{2423}b");
        assert_eq!(parse_stop("\\n\\nHuman:"), "\n\nHuman:");
    }

    #[test]
    fn a_preset_matches_only_what_it_names() {
        let creative = model_parameter_presets()
            .into_iter()
            .nth(2)
            .map(|p| p.values)
            .unwrap_or_default();
        let v = creative.over(&ModelParametersValue::default().max_tokens(8_192));
        assert!(creative.matched_by(&v));
        assert_eq!(v.max_tokens, 8_192);
        assert!(!creative.matched_by(&ModelParametersValue::default()));
    }
}
