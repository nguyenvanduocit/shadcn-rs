//! Configure image exports with dimension guards and progress.

use super::collection_board::CollectionImage;
use super::relight_sphere::range;
use super::studio_parts::{action, button, card, checked, input_field, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Role, Signal, text_bound};

/// Encoder format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// Lossless PNG.
    #[default]
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
    /// AVIF.
    Avif,
}
impl ExportFormat {
    const ALL: [Self; 4] = [Self::Png, Self::Jpeg, Self::Webp, Self::Avif];
    fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Avif => "AVIF",
        }
    }
}
/// Export scale choice.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportScale {
    /// Output scale.
    pub value: f32,
    /// Visible text.
    pub label: String,
    /// Explicitly disabled.
    pub disabled: bool,
}
impl ExportScale {
    fn standard() -> Vec<Self> {
        [0.5, 1.0, 2.0, 4.0]
            .map(|value| Self {
                value,
                label: format!("{value}×"),
                disabled: false,
            })
            .to_vec()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct ScaleKey {
    bits: u32,
    label: String,
    disabled: bool,
}
impl From<ExportScale> for ScaleKey {
    fn from(s: ExportScale) -> Self {
        Self {
            bits: s.value.to_bits(),
            label: s.label,
            disabled: s.disabled,
        }
    }
}
/// Export settings delivered to the encoder.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportSettings {
    /// File format.
    pub format: ExportFormat,
    /// Encoder quality (1–100).
    pub quality: f32,
    /// Output scale.
    pub scale: f32,
    /// Strip ordinary metadata.
    pub strip_metadata: bool,
    /// Preserve content credentials.
    pub keep_credentials: bool,
    /// Package into a ZIP.
    pub zip: bool,
    /// Filename pattern.
    pub pattern: String,
}
impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: ExportFormat::Png,
            quality: 90.0,
            scale: 1.0,
            strip_metadata: true,
            keep_credentials: true,
            zip: false,
            pattern: "{name}".into(),
        }
    }
}
/// Export job state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExportStatus {
    /// Editable settings.
    #[default]
    Idle,
    /// Running.
    Exporting,
    /// Finished.
    Done,
    /// At least one result failed.
    Error,
}
/// Host export request.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportRequest {
    /// Output images.
    pub images: Vec<CollectionImage>,
    /// Requested settings.
    pub settings: ExportSettings,
    /// Safe archive stem.
    pub archive_name: String,
}
fn get_pattern(model: gui::UseModel<ExportSettings>) -> String {
    model.get_untracked().unwrap_or_default().pattern
}
fn slug(input: &str) -> String {
    let stem = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    if stem.is_empty() { "images".into() } else { stem }
}
/// Configuration for image export dialog.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageExportDialogProps {
    /// Images to export.
    pub images: Value<Vec<CollectionImage>>,
    /// Export settings.
    pub value: Bind<ExportSettings>,
    /// Available file formats.
    pub formats: Value<Vec<ExportFormat>>,
    /// Available sizes.
    pub scales: Value<Vec<ExportScale>>,
    /// Maximum output edge.
    pub max_long_edge: Value<u32>,
    /// Show credentials setting.
    pub credentials: Value<bool>,
    /// ZIP name before slugging.
    pub archive_name: Value<String>,
    /// Export state.
    pub status: Value<ExportStatus>,
    /// Completed outputs.
    pub completed: Value<usize>,
    /// Failed outputs.
    pub failures: Value<Vec<String>>,
    /// Failure reason.
    pub error: Value<String>,
    /// Start export.
    pub on_export: Option<Callback<ExportRequest>>,
    /// Stop the export.
    pub on_stop: Option<Callback<()>>,
    /// Retry failures.
    pub on_retry: Option<Callback<()>>,
    /// Report cancellation.
    pub on_cancel: Option<Callback<()>>,
    /// Dialog visibility.
    pub open: Bind<bool>,
    /// Alternate dialog trigger.
    pub trigger: Option<gui::Div>,
}

impl Default for ImageExportDialogProps {
    fn default() -> Self {
        Self {
            images: Value::Fixed(Vec::new()),
            value: Bind::default_value(ExportSettings::default()),
            formats: Value::Fixed(ExportFormat::ALL.to_vec()),
            scales: Value::Fixed(ExportScale::standard()),
            max_long_edge: Value::Fixed(8192),
            credentials: Value::Fixed(true),
            archive_name: Value::Fixed("images".into()),
            status: Value::Fixed(ExportStatus::Idle),
            completed: Value::Fixed(0),
            failures: Value::Fixed(Vec::new()),
            error: Value::Fixed(String::new()),
            on_export: None,
            on_stop: None,
            on_retry: None,
            on_cancel: None,
            open: Bind::default_value(false),
            trigger: None,
        }
    }
}

impl ImageExportDialogProps {
    setters!(trigger: Option<gui::Div>);
    reactive!(images: Vec<CollectionImage>, formats: Vec<ExportFormat>, scales: Vec<ExportScale>, max_long_edge: u32, credentials: bool, archive_name: String, status: ExportStatus, completed: usize, failures: Vec<String>, error: String);
    handler!(on_export: ExportRequest, on_stop: (), on_retry: (), on_cancel: ());
    binding!(value, ExportSettings, value_model, default_value, on_value_change);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// Configure image exports with dimension guards and progress.
pub fn image_export_dialog(props: ImageExportDialogProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let chosen = use_model(props.value);
        let images = props.images.clone();
        let allowed = props.formats;
        let scales = props.scales;
        let status = Computed::new(move || read(&props.status));
        let read_status = status;
        let edge = props.max_long_edge;
        let permitted = move |scale: f32| {
            read(&images).iter().all(|i| {
                let longest = i.width.max(i.height);
                f64::from(longest) * f64::from(scale) <= f64::from(read(&edge))
            })
        };
        let valid_scale = permitted.clone();
        let valid_images = props.images.clone();
        let formats = allowed.clone();
        let valid_scales = scales.clone();
        let get = move || chosen.get().unwrap_or_default();
        let busy = move || read_status.get() == ExportStatus::Exporting;
        let sent = Signal::new(false);
        let _confirmed = gui::watch(move || status.get(), move |_, _| sent.set(false));
        let eligible = move || {
            let v = get();
            !busy()
                && !sent.get()
                && !read(&valid_images).is_empty()
                && read(&formats).contains(&v.format)
                && read(&valid_scales)
                    .iter()
                    .any(|s| s.value.to_bits() == v.scale.to_bits() && !s.disabled)
                && valid_scale(v.scale)
        };
        let source = props.images;
        let filename = props.archive_name;
        let export = props.on_export;
        let can_submit = eligible.clone();
        let run = move || {
            if !gui::untrack(&can_submit) {
                return;
            }
            if let Some(f) = &export {
                sent.set(true);
                f.call(ExportRequest {
                    images: read(&source),
                    settings: gui::untrack(get),
                    archive_name: slug(&read(&filename)),
                });
            }
        };
        let shade = crate::use_chatcn();
        let headings = status;
        let failures = Computed::new(move || read(&props.failures));
        let settings = card()
            .named("image-export-settings")
            .child(
                row(4.0)
                    .role(Role::RadioGroup)
                    .aria_label("Format")
                    .disabled(busy.clone())
                    .child(each(
                        move || read(&allowed),
                        |f| *f,
                        move |item| {
                            let format = item.key();
                            action("image-export-format", format.label(), move || {
                                chosen.update(|v| v.format = format)
                            })
                            .role(Role::RadioButton)
                            .aria_checked(move || checked(get().format == format))
                        },
                    )),
            )
            .child(
                row(4.0)
                    .role(Role::RadioGroup)
                    .aria_label("Output scale")
                    .disabled(busy.clone())
                    .child(each(
                        move || read(&scales).into_iter().map(ScaleKey::from).collect(),
                        |s| s.bits,
                        move |item| {
                            let allowed = permitted.clone();
                            let scale = f32::from_bits(item.key());
                            button("image-export-scale", move || item.with_item(|s| s.label.clone()))
                                .role(Role::RadioButton)
                                .aria_checked(move || checked(get().scale.to_bits() == scale.to_bits()))
                                .disabled(move || item.with_item(|s| s.disabled) || !allowed(scale))
                                .on_click(move |_| chosen.update(|v| v.scale = scale))
                        },
                    )),
            )
            .child(show(move || get().format != ExportFormat::Png, {
                let busy = busy.clone();
                move || {
                    range(
                        "image-export-quality",
                        "Quality",
                        1.0,
                        100.0,
                        1.0,
                        move || get().quality,
                        move |value| chosen.update(|v| v.quality = value),
                    )
                    .disabled(busy.clone())
                }
            }))
            .child(
                row(4.0)
                    .disabled(busy.clone())
                    .child(
                        action("image-export-metadata", "Strip metadata", move || {
                            chosen.update(|v| v.strip_metadata = !v.strip_metadata)
                        })
                        .aria_pressed(move || checked(get().strip_metadata)),
                    )
                    .child(show(
                        move || read(&props.credentials),
                        move || {
                            action("image-export-credentials", "Keep content credentials", move || {
                                chosen.update(|v| v.keep_credentials = !v.keep_credentials)
                            })
                            .aria_pressed(move || checked(get().keep_credentials))
                        },
                    )),
            )
            .child(
                row(4.0)
                    .role(Role::RadioGroup)
                    .aria_label("Packaging")
                    .disabled(busy)
                    .children(
                        [("Individual files", false), ("ZIP archive", true)].map(|(label, zip)| {
                            action("image-export-packaging", label, move || chosen.update(|v| v.zip = zip))
                                .role(Role::RadioButton)
                                .aria_checked(move || checked(get().zip == zip))
                        }),
                    ),
            )
            .child(
                shadcn::input()
                    .named("image-export-pattern")
                    .field(input_field(use_model(gui::Bind::default_value(get_pattern(chosen)))))
                    .on_change(move |text: String| chosen.update(|v| v.pattern = text)),
            )
            .child(
                text_bound(move || {
                    let status = headings.get();
                    match status {
                        ExportStatus::Idle => format!("{} · {:.1}×", get().format.label(), get().scale),
                        ExportStatus::Exporting => format!("Exporting · {} completed", read(&props.completed)),
                        ExportStatus::Done => format!("Export complete · {} exported", read(&props.completed)),
                        ExportStatus::Error => read(&props.error),
                    }
                })
                .role(Role::Status)
                .text_color(move || shade.get().fg_muted),
            )
            .child(show(
                move || !failures.with(Vec::is_empty),
                move || text_bound(move || failures.with(|items| items.join(", "))).role(Role::Alert),
            ))
            .child(
                row(4.0)
                    .child(action("image-export-start", "Export", run).disabled(move || !eligible()))
                    .children(props.on_stop.into_iter().map(|f| {
                        action("image-export-stop", "Stop", move || {
                            f.call(());
                        })
                    }))
                    .children(props.on_retry.into_iter().map(|f| {
                        action("image-export-retry", "Retry", move || {
                            f.call(());
                        })
                    }))
                    .child(action("image-export-cancel", "Close", move || {
                        open.set(false);
                        if let Some(f) = &props.on_cancel {
                            f.call(());
                        }
                    })),
            );
        let changed = move || open.get().unwrap_or_default();
        let shown = Signal::new(gui::untrack(changed));
        let _open = gui::watch(changed, move |on, _| shown.set(*on));
        shadcn::dialog("Export images", move |p| p.named("image-export-dialog").child(settings))
            .trigger(
                props
                    .trigger
                    .unwrap_or_else(|| button("image-export-trigger", || "Export images".into())),
            )
            .open(shown)
            .on_open_change(move |on| {
                shown.set(gui::untrack(changed));
                open.set(on);
            })
    })
    .into_element()
}
