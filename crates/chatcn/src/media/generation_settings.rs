//! Typed image generation controls with a shared normalization path.
use super::{
    aspect_ratio_picker::{AspectRatioLayout, AspectRatioOption, AspectRatioPickerProps, aspect_ratio_picker},
    image_loader::{MediaRatio, column, row},
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Live, Signal, TextField, UseModel};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{CollapsibleOptions, Orientation, collapsible, select, slider};
use std::collections::BTreeSet;

/// One model the user may select.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GenerationModel {
    /// Stable provider/model id.
    pub id: String,
    /// Display name.
    pub label: String,
    /// Optional model description.
    pub description: Option<String>,
    /// Whether the model is currently selectable.
    pub disabled: bool,
}
/// Adjustable finite range with a step from the lower bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GenerationRange {
    /// Lower bound.
    pub min: f64,
    /// Upper bound.
    pub max: f64,
    /// Increment.
    pub step: f64,
}
impl GenerationRange {
    /// Bounds and increment as supplied by the app.
    pub const fn new(min: f64, max: f64, step: f64) -> Self {
        Self { min, max, step }
    }
    fn valid(self, fallback: Self) -> Self {
        if self.min.is_finite()
            && self.max.is_finite()
            && self.max > self.min
            && self.step.is_finite()
            && self.step > 0.0
        {
            Self {
                step: self.step.min(self.max - self.min),
                ..self
            }
        } else {
            fallback
        }
    }
    fn clamp(self, n: f64) -> f64 {
        if !n.is_finite() {
            return self.min;
        }
        let n = n.clamp(self.min, self.max);
        if n == self.max {
            return n;
        }
        (self.min + ((n - self.min) / self.step).round() * self.step).clamp(self.min, self.max)
    }
}

/// Typed values published after each accepted change.
#[derive(Clone, Debug, PartialEq)]
pub struct GenerationSettingsValue {
    /// Selected model id. Empty when none are available.
    pub model: String,
    /// Image variation count.
    pub count: u8,
    /// Ratio, or a custom width and height.
    pub aspect_ratio: String,
    /// Sampling steps.
    pub steps: f64,
    /// Guidance strength.
    pub guidance: f64,
    /// Fixed seed, when supplied.
    pub seed: Option<u64>,
    /// Reuse the seed on subsequent runs.
    pub seed_locked: bool,
    /// What to avoid.
    pub negative_prompt: String,
}
impl Default for GenerationSettingsValue {
    fn default() -> Self {
        Self {
            model: String::new(),
            count: 1,
            aspect_ratio: "1:1".to_owned(),
            steps: 28.0,
            guidance: 7.0,
            seed: None,
            seed_locked: false,
            negative_prompt: String::new(),
        }
    }
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GenerationSettingsVariant {
    /// Card.
    #[default]
    Card,
    /// Plain.
    Plain,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct GenerationSettingsProps {
    /// Models.
    pub models: Value<Vec<GenerationModel>>,
    /// Value.
    pub value: Bind<GenerationSettingsValue>,
    /// Initial.
    pub initial: GenerationSettingsValue,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Generating.
    pub generating: Value<bool>,
    /// Steps range.
    pub steps_range: Value<GenerationRange>,
    /// Guidance range.
    pub guidance_range: Value<GenerationRange>,
    /// Negative prompt max.
    pub negative_prompt_max: Value<usize>,
    /// Aspect ratio options.
    pub aspect_ratio_options: Value<Option<Vec<AspectRatioOption>>>,
    /// Advanced open.
    pub advanced_open: Bind<bool>,
    /// Title.
    pub title: Value<Option<String>>,
    /// Resettable.
    pub resettable: Value<bool>,
    /// Variant.
    pub variant: Value<GenerationSettingsVariant>,
}
impl Default for GenerationSettingsProps {
    fn default() -> Self {
        Self {
            models: Value::Fixed(Vec::new()),
            value: Bind::default(),
            initial: GenerationSettingsValue::default(),
            disabled: Value::Fixed(false),
            generating: Value::Fixed(false),
            steps_range: Value::Fixed(GenerationRange::new(1.0, 50.0, 1.0)),
            guidance_range: Value::Fixed(GenerationRange::new(1.0, 20.0, 0.5)),
            negative_prompt_max: Value::Fixed(400),
            aspect_ratio_options: Value::Fixed(None),
            advanced_open: Bind::default(),
            title: Value::Fixed(Some("Image settings".to_owned())),
            resettable: Value::Fixed(true),
            variant: Value::Fixed(GenerationSettingsVariant::Card),
        }
    }
}
impl GenerationSettingsProps {
    setters!(value: Bind<GenerationSettingsValue>, initial: GenerationSettingsValue, advanced_open: Bind<bool>);
    /// Bind models to a value or getter.
    #[must_use]
    pub fn models<M>(mut self, value: impl IntoValue<Vec<GenerationModel>, M>) -> Self {
        self.models = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Bind generating to a value or getter.
    #[must_use]
    pub fn generating<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.generating = value.into_value();
        self
    }

    /// Bind steps range to a value or getter.
    #[must_use]
    pub fn steps_range<M>(mut self, value: impl IntoValue<GenerationRange, M>) -> Self {
        self.steps_range = value.into_value();
        self
    }

    /// Bind guidance range to a value or getter.
    #[must_use]
    pub fn guidance_range<M>(mut self, value: impl IntoValue<GenerationRange, M>) -> Self {
        self.guidance_range = value.into_value();
        self
    }

    /// Bind negative prompt max to a value or getter.
    #[must_use]
    pub fn negative_prompt_max<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.negative_prompt_max = value.into_value();
        self
    }

    /// Bind aspect ratio options to a value or getter.
    #[must_use]
    pub fn aspect_ratio_options<M>(mut self, value: impl IntoValue<Option<Vec<AspectRatioOption>>, M>) -> Self {
        self.aspect_ratio_options = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind resettable to a value or getter.
    #[must_use]
    pub fn resettable<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.resettable = value.into_value();
        self
    }

    /// Bind variant to a value or getter.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<GenerationSettingsVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }
}
impl GenerationSettingsProps {
    /// Baseline for the local settings and Reset. Use a struct update to set only selected fields.
    pub fn default_value(mut self, value: GenerationSettingsValue) -> Self {
        self.initial = value.clone();
        self.value = self.value.with_default(value);
        self
    }
    /// Called with the new settings.
    pub fn on_value_change(mut self, f: impl Into<Callback<GenerationSettingsValue>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}
impl GenerationSettingsProps {
    /// Initial advanced open when locally owned.
    pub fn default_advanced_open(mut self, value: bool) -> Self {
        self.advanced_open = self.advanced_open.with_default(value);
        self
    }
    /// Observe advanced open changes.
    pub fn on_advanced_open_change(mut self, action: impl Into<Callback<bool>>) -> Self {
        self.advanced_open = self.advanced_open.on_change(action);
        self
    }
}

fn locked(p: &GenerationSettingsProps) -> bool {
    read(&p.disabled) || read(&p.generating)
}
fn models(p: &GenerationSettingsProps) -> Vec<GenerationModel> {
    let mut seen = BTreeSet::new();
    read(&p.models)
        .into_iter()
        .filter(|m| !m.id.is_empty() && seen.insert(m.id.clone()))
        .collect()
}
fn normalized(mut value: GenerationSettingsValue, p: &GenerationSettingsProps) -> GenerationSettingsValue {
    let models = models(p);
    if !models.iter().any(|m| m.id == value.model && !m.disabled) {
        value.model = models
            .into_iter()
            .find(|m| !m.disabled)
            .map(|m| m.id)
            .unwrap_or_default();
    }
    value.count = value.count.clamp(1, 4);
    if MediaRatio::parse(&value.aspect_ratio).is_none() {
        value.aspect_ratio = "1:1".to_owned();
    }
    value.steps = range(p, Metric::Steps).clamp(value.steps);
    value.guidance = range(p, Metric::Guidance).clamp(value.guidance);
    if value.negative_prompt.chars().count() > read(&p.negative_prompt_max) {
        value.negative_prompt = value
            .negative_prompt
            .chars()
            .take(read(&p.negative_prompt_max))
            .collect();
    }
    value
}
fn update(
    model: UseModel<GenerationSettingsValue>,
    p: &GenerationSettingsProps,
    edit: impl FnOnce(&mut GenerationSettingsValue),
) {
    if locked(p) {
        return;
    }
    let mut next = model.get_untracked().unwrap_or_else(|| p.initial.clone());
    edit(&mut next);
    model.set(normalized(next, p));
}
#[derive(Clone, Copy)]
enum Metric {
    Steps,
    Guidance,
}
fn range(p: &GenerationSettingsProps, m: Metric) -> GenerationRange {
    match m {
        Metric::Steps => read(&p.steps_range).valid(GenerationRange::new(1.0, 50.0, 1.0)),
        Metric::Guidance => read(&p.guidance_range).valid(GenerationRange::new(1.0, 20.0, 0.5)),
    }
}
fn number(v: &GenerationSettingsValue, m: Metric) -> f64 {
    match m {
        Metric::Steps => v.steps,
        Metric::Guidance => v.guidance,
    }
}
fn number_row(
    p: GenerationSettingsProps,
    data: Computed<GenerationSettingsValue>,
    model: UseModel<GenerationSettingsValue>,
    m: Metric,
) -> impl IntoElement {
    component(move || {
        let source = move || data.with(|v| number(v, m));
        let state = Signal::new(vec![1.0]);
        gui::on_mounted(move || state.set(vec![source()]));
        let _watch = gui::watch(source, move |v, _| state.set(vec![*v]));
        let (minimum, maximum, step, disabled, sink) = (p.clone(), p.clone(), p.clone(), p.clone(), p);
        let caption = match m {
            Metric::Steps => "Steps",
            Metric::Guidance => "Guidance",
        };
        column(6.0)
            .child(text_bound(move || format!("{caption} · {:.1}", source())).font_weight(500))
            .child(
                slider(Orientation::Horizontal)
                    .model(state)
                    .min(move || range(&minimum, m).min)
                    .max(move || range(&maximum, m).max)
                    .step(move || range(&step, m).step)
                    .disabled(move || locked(&disabled))
                    .on_change(move |values: Vec<f64>| {
                        if let Some(value) = values.first() {
                            update(model, &sink, |v| match m {
                                Metric::Steps => v.steps = *value,
                                Metric::Guidance => v.guidance = *value,
                            });
                            state.set(vec![source()]);
                        }
                    }),
            )
    })
}
fn prompt_field(
    props: GenerationSettingsProps,
    data: Computed<GenerationSettingsValue>,
    model: UseModel<GenerationSettingsValue>,
    seed: bool,
) -> impl IntoElement {
    component(move || {
        let c = use_chatcn();
        let field = TextField::new("");
        let interaction = Interaction::new();
        let current = move || {
            data.with(|p| {
                if seed {
                    p.seed.map(|n| n.to_string()).unwrap_or_default()
                } else {
                    p.negative_prompt.clone()
                }
            })
        };
        gui::on_mounted(move || field.set_text(current()));
        let _bound = gui::watch(current, move |next, _| {
            if field.text() != *next {
                field.set_text(next.clone());
            }
        });
        let policy = props.clone();
        let _typed = gui::watch(
            move || field.text(),
            move |draft, _| {
                if *draft == current() || locked(&policy) {
                    return;
                }
                if seed {
                    if let Ok(value) = draft.trim().parse::<u64>() {
                        update(model, &policy, |v| {
                            v.seed = Some(value);
                            v.seed_locked = true;
                        });
                    } else if draft.is_empty() {
                        update(model, &policy, |v| {
                            v.seed = None;
                            v.seed_locked = false;
                        });
                    }
                } else {
                    let count = read(&policy.negative_prompt_max);
                    let next: String = draft.chars().take(count).collect();
                    update(model, &policy, |v| v.negative_prompt = next.clone());
                    if next != *draft {
                        field.set_text(next);
                    }
                }
            },
        );
        let (disabled, count, warning) = (props.clone(), props.clone(), props.clone());
        let label = if seed { "Seed" } else { "Negative prompt" };
        column(5.0)
            .child(text(label).font_weight(500))
            .child(
                gui::text_input(&field)
                    .named(if seed {
                        "generation-settings-seed"
                    } else {
                        "generation-settings-negative"
                    })
                    .interaction(interaction)
                    .aria_label(Some(label.to_owned()))
                    .when(!seed, gui::TextInput::multiline)
                    .disabled(move || locked(&disabled))
                    .aria_invalid(move || {
                        seed && !field.text().is_empty() && field.text().trim().parse::<u64>().is_err()
                    })
                    .padding(8.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.md),
            )
            .when(!seed, move |d| {
                d.child(
                    text_bound(move || {
                        format!(
                            "{} / {}",
                            field.text().chars().count(),
                            read(&count.negative_prompt_max)
                        )
                    })
                    .named("generation-settings-negative-count")
                    .text_size(12.0)
                    .text_color(move || {
                        if field.text().chars().count().saturating_mul(10)
                            >= read(&warning.negative_prompt_max).saturating_mul(9)
                        {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_muted
                        }
                    }),
                )
            })
    })
}

/// Build the settings panel. Every edit and Reset passes through the same budget and range checks.
pub fn generation_settings(p: GenerationSettingsProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let model = use_model(p.value.clone());
        let source = p.clone();
        let data = Computed::new(move || normalized(model.get().unwrap_or_else(|| source.initial.clone()), &source));
        let reset_visibility = p.clone();
        let reset_policy = p.clone();
        let reset = move || normalized(reset_policy.initial.clone(), &reset_policy);
        let copy = p.title.clone();
        let heading = p.title.clone();
        let skin = p.variant.clone();
        let inset = p.variant.clone();
        let generating = p.generating.clone();
        let blocked = p.clone();
        let (pickers, options, model_change, ratio_policy, ratio_options, ratio_change, images, advanced) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.aspect_ratio_options.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let lock_state = p.clone();
        let reset_is = reset.clone();
        let reset_show = reset.clone();
        let current_lock = p.clone();
        let disclosure = p.advanced_open.clone();
        column(12.0)
            .named("generation-settings")
            .padding(move || {
                if read(&skin) == GenerationSettingsVariant::Card {
                    16.0
                } else {
                    0.0
                }
            })
            .background(move || (read(&inset) == GenerationSettingsVariant::Card).then(|| c.get().card))
            .radius(move || c.get().radius.xl)
            .child(show(
                move || read(&heading).is_some() || read(&reset_visibility.resettable) && data.get() != reset_show(),
                move || {
                    let (copy, p, reset) = (copy.clone(), blocked.clone(), reset.clone());
                    let active = reset.clone();
                    let resettable = p.resettable.clone();
                    row(8.0)
                        .child(
                            text_bound(move || read(&copy).unwrap_or_default())
                                .font_weight(600)
                                .flex_grow(1.0),
                        )
                        .child(show(
                            move || read(&resettable) && data.get() != active(),
                            move || {
                                let p = p.clone();
                                let reset = reset.clone();
                                button(ButtonVariant::Ghost, ButtonSize::Xs)
                                    .named("generation-settings-reset")
                                    .disabled(move || locked(&p))
                                    .child(text("Reset"))
                                    .on_click({
                                        let reset = reset.clone();
                                        move |_| model.set(reset())
                                    })
                            },
                        ))
                },
            ))
            .child(
                div().aria_live(Live::Polite).child(
                    text_bound(move || {
                        if read(&generating) {
                            "Settings are locked until this image finishes".to_owned()
                        } else {
                            String::new()
                        }
                    })
                    .text_color(move || c.get().fg_muted),
                ),
            )
            .child(
                column(5.0).child(text("Model").font_weight(500)).child(
                    select(
                        Bind::value(move || data.with(|v| (!v.model.is_empty()).then(|| v.model.clone()))).on_change(
                            move |setting: Option<String>| {
                                if let Some(id) = setting {
                                    update(model, &model_change, |v| v.model = id);
                                }
                            },
                        ),
                        move |cx| {
                            let options = options.clone();
                            vec![
                                cx.value("Choose a model"),
                                cx.content_layout(move |_, slots| {
                                    slots.each(
                                        move || models(&options),
                                        |model| model.id.clone(),
                                        |cx, slots, opt| {
                                            let p = opt.item();
                                            let disabled = p.disabled;
                                            slots.push(
                                                cx.item(opt.key(), move || {
                                                    p.description.as_ref().map_or_else(
                                                        || p.label.clone(),
                                                        |d| format!("{} · {d}", p.label),
                                                    )
                                                })
                                                .disabled(disabled)
                                                .finish(),
                                            );
                                        },
                                    );
                                })
                                .finish(),
                            ]
                        },
                    )
                    .disabled(move || locked(&pickers)),
                ),
            )
            .child(column(5.0).child(text("Aspect ratio").font_weight(500)).child({
                let mut picker = AspectRatioPickerProps::default();
                let fallback = picker.options.clone();
                picker.options = (move || read(&ratio_options).unwrap_or_else(|| read(&fallback))).into_value();
                aspect_ratio_picker(
                    picker
                        .layout(AspectRatioLayout::Popover)
                        .value(
                            Bind::value(move || data.with(|v| v.aspect_ratio.clone()))
                                .on_change(move |ratio| update(model, &ratio_change, |v| v.aspect_ratio = ratio)),
                        )
                        .disabled(move || locked(&ratio_policy)),
                )
            }))
            .child({
                let keys = images.clone();
                let foci: [gui::FocusHandle; 4] = std::array::from_fn(|_| gui::FocusHandle::new());
                let direction = primitives::use_direction(None);
                column(5.0).child(text("Images").font_weight(500)).child(
                    row(4.0)
                        .role(gui::Role::RadioGroup)
                        .aria_label(Some("Images".to_owned()))
                        .on_key_down(move |ev| {
                            if locked(&keys) {
                                return false;
                            }
                            let n = data.with(|v| v.count);
                            let rtl = direction.get() == Direction::Rtl;
                            let previous = ev.is(gui::NamedKey::ArrowUp)
                                || (ev.is(gui::NamedKey::ArrowLeft) && !rtl)
                                || (ev.is(gui::NamedKey::ArrowRight) && rtl);
                            let next = if previous {
                                if n == 1 { 4 } else { n - 1 }
                            } else if ev.is(gui::NamedKey::ArrowRight)
                                || ev.is(gui::NamedKey::ArrowLeft)
                                || ev.is(gui::NamedKey::ArrowDown)
                            {
                                if n == 4 { 1 } else { n + 1 }
                            } else if ev.is(gui::NamedKey::Home) {
                                1
                            } else if ev.is(gui::NamedKey::End) {
                                4
                            } else {
                                return false;
                            };
                            update(model, &keys, |v| v.count = next);
                            if let Some(focus) = foci.get(usize::from(next - 1)) {
                                focus.focus();
                            }
                            true
                        })
                        .children((1..=4_u8).zip(foci).map(|(n, focus)| {
                            let (blocked, p) = (images.clone(), images.clone());
                            let picked = move || data.with(|v| v.count == n);
                            button(
                                move || {
                                    if picked() {
                                        ButtonVariant::Secondary
                                    } else {
                                        ButtonVariant::Outline
                                    }
                                },
                                ButtonSize::Sm,
                            )
                            .into_div()
                            .disabled(move || locked(&blocked))
                            .role(gui::Role::RadioButton)
                            .track_focus(focus)
                            .tab_stop(picked)
                            .aria_checked(move || Some(gui::Toggled::from(picked())))
                            .child(text(n.to_string()))
                            .on_click(move |_| update(model, &p, |v| v.count = n))
                        })),
                )
            })
            .child(collapsible(
                disclosure,
                move || CollapsibleOptions::default().disabled(locked(&lock_state)),
                move |cx| {
                    let (steps, guidance, seed, negative) =
                        (advanced.clone(), advanced.clone(), advanced.clone(), advanced.clone());
                    let lock = current_lock.clone();
                    cx.column([
                        cx.trigger(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .into_div()
                                .named("generation-settings-advanced")
                                .child(text("Advanced"))
                                .child(text_bound(move || {
                                    data.with(|v| {
                                        format!(
                                            "{:.0} steps · guidance {:.1} · {}",
                                            v.steps,
                                            v.guidance,
                                            if v.seed_locked { "fixed seed" } else { "random seed" }
                                        )
                                    })
                                })),
                        ),
                        cx.content(
                            column(10.0)
                                .padding_top(8.0)
                                .child(number_row(steps, data, model, Metric::Steps))
                                .child(
                                    text("More steps add detail and take longer")
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(number_row(guidance, data, model, Metric::Guidance))
                                .child(prompt_field(seed, data, model, true))
                                .child(
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("generation-settings-seed-lock")
                                        .disabled(move || locked(&lock))
                                        .into_div()
                                        .aria_pressed(move || Some(gui::Toggled::from(data.with(|v| v.seed_locked))))
                                        .child(text_bound(move || {
                                            data.with(|v| {
                                                if v.seed_locked {
                                                    "Same seed every run"
                                                } else {
                                                    "New seed every run"
                                                }
                                                .to_owned()
                                            })
                                        }))
                                        .on_click({
                                            let p = advanced.clone();
                                            move |_| {
                                                update(model, &p, |v| {
                                                    v.seed_locked = !v.seed_locked;
                                                    if v.seed_locked && v.seed.is_none() {
                                                        v.seed = Some(gui::random::next_u64());
                                                    }
                                                })
                                            }
                                        }),
                                )
                                .child(prompt_field(negative, data, model, false)),
                        ),
                    ])
                },
            ))
            .aria_label(move || {
                Some(if data.get() == reset_is() {
                    "Generation settings".into()
                } else {
                    "Generation settings, modified".into()
                })
            })
    })
    .into_element()
}
