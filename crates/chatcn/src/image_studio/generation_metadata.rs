//! Read and copy parameters from a generated image.

use super::studio_parts::{action, button, card, col, row};
use super::studio_parts::{handler, reactive};
use crate::read;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element};
use gui::{Computed, Role, Signal, text, text_bound};

/// Recorded generation parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageParameters {
    /// Positive prompt.
    pub prompt: String,
    /// Optional negative prompt.
    pub negative: String,
    /// Model name.
    pub model: String,
    /// Seed; absence means unrecorded.
    pub seed: Option<u64>,
    /// Inference steps.
    pub steps: Option<u32>,
    /// Guidance scale.
    pub guidance: Option<f32>,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
    /// Sampler name.
    pub sampler: String,
    /// Job duration.
    pub duration_ms: Option<u64>,
    /// Creation time as Unix seconds.
    pub created_at: Option<u64>,
}
/// One metadata field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MetadataField {
    /// Positive prompt.
    Prompt,
    /// Negative prompt.
    Negative,
    /// Model.
    Model,
    /// Seed.
    Seed,
    /// Inference step count.
    Steps,
    /// Guidance scale.
    Guidance,
    /// Dimensions.
    Size,
    /// Sampler.
    Sampler,
    /// Duration.
    Duration,
    /// Creation time.
    Created,
}
impl MetadataField {
    const ALL: [Self; 10] = [
        Self::Prompt,
        Self::Negative,
        Self::Model,
        Self::Seed,
        Self::Steps,
        Self::Guidance,
        Self::Size,
        Self::Sampler,
        Self::Duration,
        Self::Created,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Prompt => "Prompt",
            Self::Negative => "Negative",
            Self::Model => "Model",
            Self::Seed => "Seed",
            Self::Steps => "Steps",
            Self::Guidance => "Guidance",
            Self::Size => "Size",
            Self::Sampler => "Sampler",
            Self::Duration => "Duration",
            Self::Created => "Created",
        }
    }
    fn value(self, p: &ImageParameters) -> Option<String> {
        match self {
            Self::Prompt => Some(p.prompt.clone()),
            Self::Negative => Some(p.negative.clone()),
            Self::Model => Some(p.model.clone()),
            Self::Seed => p.seed.map(|n| n.to_string()),
            Self::Steps => p.steps.map(|n| n.to_string()),
            Self::Guidance => p.guidance.filter(|g| g.is_finite()).map(|n| n.to_string()),
            Self::Size => (p.width > 0 && p.height > 0).then(|| format!("{} × {}", p.width, p.height)),
            Self::Sampler => Some(p.sampler.clone()),
            Self::Duration => p.duration_ms.map(|n| format!("{n} ms")),
            Self::Created => p.created_at.map(|n| format!("Unix time {n}")),
        }
        .filter(|s| !s.is_empty())
    }
}
/// Metadata density.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MetadataVariant {
    /// Field-by-field.
    #[default]
    List,
    /// One wrapped summary.
    Compact,
}
/// Configuration for generation metadata.
#[non_exhaustive]
#[derive(Clone)]
pub struct GenerationMetadataProps {
    /// Original generation parameters.
    pub parameters: Value<ImageParameters>,
    /// Parameter order.
    pub fields: Value<Vec<MetadataField>>,
    /// Open the generation in a composer.
    pub on_open_in_studio: Option<Callback<ImageParameters>>,
    /// Detailed list or compact line.
    pub variant: Value<MetadataVariant>,
    /// Prompt lines before disclosure.
    pub prompt_lines: Value<u16>,
    /// Field label overrides.
    pub labels: Value<std::collections::BTreeMap<MetadataField, String>>,
    /// Parameters are loading.
    pub loading: Value<bool>,
}

impl Default for GenerationMetadataProps {
    fn default() -> Self {
        Self {
            parameters: Value::Fixed(ImageParameters::default()),
            fields: Value::Fixed(MetadataField::ALL.to_vec()),
            on_open_in_studio: None,
            variant: Value::Fixed(MetadataVariant::List),
            prompt_lines: Value::Fixed(4),
            labels: Value::Fixed(Default::default()),
            loading: Value::Fixed(false),
        }
    }
}

impl GenerationMetadataProps {
    reactive!(parameters: ImageParameters, fields: Vec<MetadataField>, variant: MetadataVariant, prompt_lines: u16, labels: std::collections::BTreeMap<MetadataField,String>, loading: bool);
    handler!(on_open_in_studio: ImageParameters);
}

/// Read and copy parameters from a generated image.
pub fn generation_metadata(props: GenerationMetadataProps) -> Element {
    component(move || {
        let data = Computed::new(move || read(&props.parameters));
        let fields = props.fields;
        let order = fields.clone();
        let labels = props.labels;
        let expanded = Signal::new(false);
        let load = Computed::new(move || read(&props.loading));
        let compact = Computed::new(move || read(&props.variant) == MetadataVariant::Compact);
        let open = props.on_open_in_studio;
        let c = crate::use_chatcn();
        card()
            .named("generation-metadata")
            .child(show(
                move || load.get(),
                || text("Loading parameters…").role(Role::Status),
            ))
            .child(show(
                move || !load.get() && compact.get(),
                move || {
                    let fields = order.clone();
                    text_bound(move || {
                        data.with(|p| {
                            read(&fields)
                                .iter()
                                .filter(|f| **f != MetadataField::Prompt)
                                .filter_map(|f| f.value(p))
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                    })
                },
            ))
            .child(show(
                move || !load.get() && !compact.get(),
                move || {
                    let fields = fields.clone();
                    let labels = labels.clone();
                    let prompt_lines = props.prompt_lines.clone();
                    col(4.0).role(Role::DescriptionList).child(each(
                        move || data.with(|p| read(&fields).into_iter().filter(|f| f.value(p).is_some()).collect()),
                        |f| *f,
                        move |item| {
                            let field = item.key();
                            let label = labels.clone();
                            let copy = crate::hooks::use_copy();
                            let current = move || data.with(|p| field.value(p).unwrap_or_default());
                            let width = prompt_lines.clone();
                            row(8.0)
                                .child(
                                    text_bound(move || {
                                        read(&label)
                                            .get(&field)
                                            .cloned()
                                            .unwrap_or_else(|| field.label().into())
                                    })
                                    .role(Role::Term)
                                    .text_color(move || c.get().fg_muted)
                                    .width(90.0),
                                )
                                .child(
                                    col(4.0)
                                        .flex_grow(1.0)
                                        .child(text_bound(current).role(Role::Definition).line_clamp(move || {
                                            if field == MetadataField::Prompt && !expanded.get() {
                                                read(&width).max(1)
                                            } else {
                                                u16::MAX
                                            }
                                        }))
                                        .child(show(
                                            move || field == MetadataField::Prompt && current().chars().count() > 100,
                                            move || {
                                                button("generation-metadata-expand", move || {
                                                    if expanded.get() {
                                                        "Show less".into()
                                                    } else {
                                                        "Show more".into()
                                                    }
                                                })
                                                .aria_expanded(move || Some(expanded.get()))
                                                .on_click(move |_| expanded.set(!expanded.get_untracked()))
                                            },
                                        )),
                                )
                                .child(
                                    button("generation-metadata-copy", move || {
                                        if copy.copied() { "Copied".into() } else { "Copy".into() }
                                    })
                                    .aria_label(format!("Copy {}", field.label()))
                                    .on_click(move |_| copy.copy(current())),
                                )
                        },
                    ))
                },
            ))
            .children(open.into_iter().map(|f| {
                action("generation-metadata-open", "Open in Studio", move || {
                    f.call(data.get_untracked());
                })
                .disabled(move || load.get())
            }))
    })
    .into_element()
}
