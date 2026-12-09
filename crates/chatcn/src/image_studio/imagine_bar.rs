//! Compose an image-generation request with model credits and reference controls.

use super::batch_stepper::{BatchStepperProps, BatchStepperVariant, batch_stepper};
use super::generation_parts::StudioAnswer;
use super::image_model_picker::{ImageModelLayout, ImageModelPickerProps, StudioImageModel, image_model_picker};
use super::reference_tray::{ReferenceTrayProps, StudioReference, reference_tray};
use super::studio_parts::{action, button, card, character, col, input_field, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Key, NamedKey, Role, Signal, text, text_bound};

/// Image request parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagineParams {
    /// Aspect ratio.
    pub aspect: String,
    /// Style id.
    pub style: Option<String>,
    /// Batch count.
    pub count: u32,
    /// Model id.
    pub model: String,
    /// Optional seed.
    pub seed: Option<u64>,
}
impl Default for ImagineParams {
    fn default() -> Self {
        Self {
            aspect: "1:1".into(),
            style: None,
            count: 1,
            model: String::new(),
            seed: None,
        }
    }
}
/// One style preset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImagineStyle {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub label: String,
}
/// Generation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImagineStatus {
    /// Ready for a prompt.
    #[default]
    Idle,
    /// Request being submitted.
    Submitting,
    /// Rendering.
    Generating,
}
/// Composer appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImagineVariant {
    /// Standard composer.
    #[default]
    Default,
    /// Compact floating bar.
    Floating,
    /// Larger landing composer.
    Hero,
}
/// A fully assembled generation request.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagineRequest {
    /// Trimmed request text with recognized flags removed.
    pub prompt: String,
    /// Selected parameters.
    pub params: ImagineParams,
    /// Conditioning images.
    pub references: Vec<StudioReference>,
    /// Quoted request cost.
    pub cost: u32,
}
/// Enhance a draft, guarded by its edit revision.
#[derive(Clone, Debug)]
pub struct ImagineEnhance {
    /// Original draft.
    pub prompt: String,
    /// Deliver the enhanced text or a failure.
    pub answer: StudioAnswer<String>,
}
/// Parse recognized terminal flags while preserving the preceding prompt verbatim.
pub fn parse_flags(text: &str, mut params: ImagineParams, ratios: &[String], max: u32) -> (String, ImagineParams) {
    let mut rest = text.trim();
    while let Some((head, arg)) = rest.rsplit_once(char::is_whitespace) {
        let Some((prompt, flag)) = head.trim_end().rsplit_once(char::is_whitespace) else {
            break;
        };
        let recognized = match flag {
            "--ar" if ratios.iter().any(|ratio| ratio == arg) => {
                params.aspect = arg.into();
                true
            }
            "--seed" => match arg.parse::<u64>() {
                Ok(seed) => {
                    params.seed = Some(seed);
                    true
                }
                Err(_) => false,
            },
            "--count" => match arg.parse::<u32>() {
                Ok(n) => {
                    params.count = n.clamp(1, max.max(1));
                    true
                }
                Err(_) => false,
            },
            _ => false,
        };
        if !recognized {
            break;
        }
        rest = prompt.trim_end();
    }
    (rest.into(), params)
}
/// Configuration for imagine bar.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImagineBarProps {
    /// Prompt.
    pub value: Bind<String>,
    /// Generation parameters.
    pub params: Bind<ImagineParams>,
    /// Model catalog.
    pub models: Value<Vec<StudioImageModel>>,
    /// Style choices.
    pub styles: Value<Vec<ImagineStyle>>,
    /// Allowed ratios.
    pub aspect_ratios: Value<Vec<String>>,
    /// Maximum batch count.
    pub max_count: Value<u32>,
    /// Pure cost calculation.
    pub get_cost: Option<std::rc::Rc<dyn Fn(&ImagineParams) -> u32>>,
    /// Available credits.
    pub balance: Value<Option<u32>>,
    /// Buy credits.
    pub on_top_up: Option<Callback<()>>,
    /// Submit the generation.
    pub on_generate: Option<Callback<ImagineRequest>>,
    /// Generation phase.
    pub status: Value<ImagineStatus>,
    /// Stop generation.
    pub on_stop: Option<Callback<()>>,
    /// Enhance the prompt.
    pub on_enhance: Option<Callback<ImagineEnhance>>,
    /// Repeat the previous generation.
    pub on_reroll: Option<Callback<()>>,
    /// Previous prompt.
    pub last_prompt: Value<String>,
    /// Image references.
    pub references: Bind<Vec<StudioReference>>,
    /// Reference limit.
    pub max_references: Value<usize>,
    /// Content above the prompt.
    pub header: Option<Element>,
    /// Surface style.
    pub variant: Value<ImagineVariant>,
}

impl Default for ImagineBarProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value(String::new()),
            params: Bind::default_value(ImagineParams::default()),
            models: Value::Fixed(Vec::new()),
            styles: Value::Fixed(Vec::new()),
            aspect_ratios: Value::Fixed(
                ["1:1", "4:5", "3:2", "4:3", "16:9", "9:16", "21:9"]
                    .map(str::to_owned)
                    .to_vec(),
            ),
            max_count: Value::Fixed(8),
            get_cost: None,
            balance: Value::Fixed(None),
            on_top_up: None,
            on_generate: None,
            status: Value::Fixed(ImagineStatus::Idle),
            on_stop: None,
            on_enhance: None,
            on_reroll: None,
            last_prompt: Value::Fixed(String::new()),
            references: Bind::default_value(Vec::new()),
            max_references: Value::Fixed(4),
            header: None,
            variant: Value::Fixed(ImagineVariant::Default),
        }
    }
}

impl ImagineBarProps {
    setters!(get_cost: Option<std::rc::Rc<dyn Fn(&ImagineParams)->u32>>, header: Option<Element>);
    reactive!(models: Vec<StudioImageModel>, styles: Vec<ImagineStyle>, aspect_ratios: Vec<String>, max_count: u32, balance: Option<u32>, status: ImagineStatus, last_prompt: String, max_references: usize, variant: ImagineVariant);
    handler!(on_top_up: (), on_generate: ImagineRequest, on_stop: (), on_enhance: ImagineEnhance, on_reroll: ());
    binding!(value, String, value_model, default_value, on_value_change);
    binding!(params, ImagineParams, params_model, default_params, on_params_change);
    binding!(
        references,
        Vec<StudioReference>,
        references_model,
        default_references,
        on_references_change
    );
}

/// Compose an image-generation request with model credits and reference controls.
pub fn imagine_bar(props: ImagineBarProps) -> Element {
    component(move || {
        let prompt = use_model(props.value);
        let params = use_model(props.params);
        let references = use_model(props.references);
        let field = input_field(prompt);
        let models = Computed::new(move || read(&props.models));
        let styles = Computed::new(move || read(&props.styles));
        let ratios = Computed::new(move || read(&props.aspect_ratios));
        let max = Computed::new(move || read(&props.max_count).max(1));
        let status = Computed::new(move || read(&props.status));
        let balance = Computed::new(move || read(&props.balance));
        let max_refs = Computed::new(move || read(&props.max_references));
        let get_cost = props.get_cost;
        let normalize = move |mut p: ImagineParams| {
            p.count = p.count.clamp(1, max.get());
            if p.model.is_empty() {
                p.model = models.with(|m| m.iter().find(|m| !m.disabled).map(|m| m.id.clone()).unwrap_or_default());
            }
            p
        };
        let settings = Computed::new(move || normalize(params.get().unwrap_or_default()));
        let parsed = Computed::new(move || parse_flags(&field.text(), settings.get(), &ratios.get(), max.get()));
        let cost = Computed::new(move || {
            parsed.with(|(_, p)| {
                get_cost.as_ref().map_or_else(
                    || {
                        models.with(|models| {
                            models
                                .iter()
                                .find(|m| m.id == p.model)
                                .map_or(0, |m| m.credits.saturating_mul(p.count))
                        })
                    },
                    |f| f(p),
                )
            })
        });
        let sent = Signal::new(false);
        let stopped = Signal::new(false);
        let _status = gui::watch(
            move || status.get(),
            move |_, _| {
                sent.set(false);
                stopped.set(false);
            },
        );
        let generate = props.on_generate;
        let can_generate = generate.is_some();
        let message = Signal::new(String::new());
        let eligibility = move || {
            status.get() == ImagineStatus::Idle
                && !sent.get()
                && can_generate
                && parsed.with(|(text, _)| !text.trim().is_empty())
                && field.edit.with(|e| e.preedit().is_none())
                && balance.get().is_none_or(|b| b >= cost.get())
                && models.with(|all| settings.with(|p| all.iter().any(|m| m.id == p.model && !m.disabled)))
        };
        let run = move || {
            if !gui::untrack(eligibility) {
                if balance.get_untracked().is_some_and(|b| b < cost.get_untracked()) {
                    message.set("Not enough credits for this generation".into());
                }
                return;
            }
            if let Some(f) = &generate {
                let (text, p) = parsed.get_untracked();
                let actual = cost.get_untracked();
                sent.set(true);
                f.call(ImagineRequest {
                    prompt: text,
                    params: p,
                    references: references
                        .get_untracked()
                        .unwrap_or_default()
                        .into_iter()
                        .take(max_refs.get_untracked())
                        .collect(),
                    cost: actual,
                });
            }
        };
        let stop = props.on_stop;
        let cancel = move || {
            if status.get_untracked() == ImagineStatus::Generating && !stopped.get_untracked() {
                if let Some(f) = &stop {
                    stopped.set(true);
                    f.call(());
                }
            }
        };
        let key_run = run.clone();
        let key_cancel = cancel.clone();
        let reroll = props.on_reroll;
        let key_reroll = reroll.clone();
        let enhance = props.on_enhance;
        let enhancing = Signal::new(false);
        let previous = Signal::new(None::<(String, String)>);
        let revision = Signal::new(0_u64);
        let _revision = gui::watch(
            move || field.text(),
            move |_, _| revision.update(|n| *n = n.saturating_add(1)),
        );
        let improve = move || {
            if enhancing.get_untracked() || field.text().trim().is_empty() {
                return;
            }
            if let Some(f) = &enhance {
                let text = field.text();
                let source = text.clone();
                let id = revision.get_untracked();
                enhancing.set(true);
                f.call(ImagineEnhance {
                    prompt: text,
                    answer: StudioAnswer(Callback::new(move |result: Result<String, String>| {
                        if !revision.is_alive() || !enhancing.get_untracked() {
                            return;
                        }
                        enhancing.set(false);
                        if revision.get_untracked() != id || field.text() != source {
                            return;
                        }
                        match result {
                            Ok(text) => {
                                previous.set(Some((source.clone(), text.clone())));
                                field.set_text(text);
                            }
                            Err(error) => message.set(error),
                        }
                    })),
                });
            }
        };
        let c = crate::use_chatcn();
        card()
            .named("imagine-bar")
            .padding(move || match read(&props.variant) {
                ImagineVariant::Default => 14.0,
                ImagineVariant::Floating => 10.0,
                ImagineVariant::Hero => 22.0,
            })
            .children(props.header)
            .child(show(
                move || max_refs.get() > 0,
                move || {
                    reference_tray(
                        ReferenceTrayProps::default()
                            .value(move || references.get().unwrap_or_default())
                            .max(move || max_refs.get())
                            .on_value_change(move |next| references.set(next)),
                    )
                },
            ))
            .child(
                col(4.0)
                    .on_key_down(move |e| {
                        if e.key == Key::Named(NamedKey::Escape) {
                            key_cancel();
                            return status.get() == ImagineStatus::Generating;
                        }
                        if e.modifiers.alt && character(e, "r") {
                            if let Some(f) = &key_reroll {
                                f.call(());
                                return true;
                            }
                        }
                        if field.edit.with_untracked(|e| e.preedit().is_some()) {
                            return false;
                        }
                        if e.key == Key::Named(NamedKey::ArrowUp) && field.text().is_empty() {
                            field.set_text(read(&props.last_prompt));
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Enter) && !e.modifiers.shift && !e.modifiers.alt {
                            key_run();
                            return true;
                        }
                        false
                    })
                    .child(
                        shadcn::textarea()
                            .field(field)
                            .named("imagine-bar-prompt")
                            .placeholder("Imagine an image".to_owned()),
                    ),
            )
            .child(
                row(5.0)
                    .disabled(move || status.get() != ImagineStatus::Idle)
                    .child(
                        button("imagine-bar-aspect", move || {
                            settings.with(|p| format!("Aspect: {}", p.aspect))
                        })
                        .on_click(move |_| {
                            let all = ratios.get_untracked();
                            params.update(|p| {
                                let at = all
                                    .iter()
                                    .position(|ratio| ratio == &p.aspect)
                                    .and_then(|i| i.checked_add(1))
                                    .unwrap_or(0);
                                if let Some(next) = all.get(at).or_else(|| all.first()) {
                                    p.aspect = next.clone();
                                }
                            });
                        }),
                    )
                    .child(show(
                        move || !styles.with(Vec::is_empty),
                        move || {
                            button("imagine-bar-style", move || {
                                settings.with(|p| format!("Style: {}", p.style.as_deref().unwrap_or("None")))
                            })
                            .on_click(move |_| {
                                params.update(|p| {
                                    let all = styles.get_untracked();
                                    let at = all
                                        .iter()
                                        .position(|s| Some(&s.id) == p.style.as_ref())
                                        .map_or(0, |i| i.saturating_add(1));
                                    p.style = all.get(at).map(|style| style.id.clone());
                                })
                            })
                        },
                    ))
                    .child(batch_stepper(
                        BatchStepperProps::default()
                            .value(move || settings.with(|p| p.count))
                            .max(move || max.get())
                            .variant(BatchStepperVariant::Compact)
                            .on_value_change(move |count| params.update(|p| p.count = count)),
                    ))
                    .child(image_model_picker(
                        ImageModelPickerProps::default()
                            .models(move || models.get())
                            .value(move || settings.with(|p| p.model.clone()))
                            .layout(ImageModelLayout::Popover)
                            .on_value_change(move |model| params.update(|p| p.model = model)),
                    )),
            )
            .child(
                row(6.0)
                    .child(
                        action("imagine-bar-enhance", "Enhance", improve)
                            .disabled(move || enhancing.get() || field.text().trim().is_empty()),
                    )
                    .child(show(
                        move || previous.with(Option::is_some),
                        move || {
                            action("imagine-bar-undo-enhance", "Undo enhance", move || {
                                if let Some((old, enhanced)) = previous.get_untracked() {
                                    if field.text() == enhanced {
                                        field.set_text(old);
                                    }
                                    previous.set(None);
                                }
                            })
                        },
                    ))
                    .children(reroll.into_iter().map(|f| {
                        action("imagine-bar-reroll", "Reroll", move || {
                            f.call(());
                        })
                    }))
                    .child(text_bound(move || format!("{} credits", cost.get())).text_color(move || c.get().fg_muted))
                    .child(show(
                        move || balance.get().is_some_and(|b| b < cost.get()),
                        move || {
                            col(0.0).child(text("Not enough credits").role(Role::Status)).children(
                                props.on_top_up.clone().into_iter().map(|f| {
                                    action("imagine-bar-top-up", "Top up", move || {
                                        f.call(());
                                    })
                                }),
                            )
                        },
                    ))
                    .child(show(
                        move || status.get() != ImagineStatus::Generating,
                        move || {
                            let run = run.clone();
                            action("imagine-bar-generate", "Generate", run).disabled(move || !eligibility())
                        },
                    ))
                    .child(show(
                        move || status.get() == ImagineStatus::Generating,
                        move || action("imagine-bar-stop", "Stop", cancel.clone()).disabled(move || stopped.get()),
                    )),
            )
            .child(text_bound(move || message.get()).role(Role::Status))
    })
    .into_element()
}
