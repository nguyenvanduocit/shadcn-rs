//! Progressive image variations and a keyboard-operated viewer.
use super::image_loader::{
    ImageLoaderProps, ImageLoaderStatus, ImageLoaderVariant, MediaRatio, action, column, image_loader, picture,
    progress_label, queued, row, unit,
};
use crate::evals::scores_parts::OnePress;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Div, FocusHandle, ImageSource, NamedKey, Registry, Role, Signal, ValueRange};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::collections::BTreeSet;

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GenerationStatus {
    /// Queued.
    #[default]
    Queued,
    /// Generating.
    Generating,
    /// Done.
    Done,
    /// Failed.
    Failed,
    /// Blocked.
    Blocked,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageGenerationAction {
    /// Upscale.
    #[default]
    Upscale,
    /// Vary.
    Vary,
    /// Reference.
    Reference,
}

/// One image variation, with a stable id and independently supplied preview pixels.
#[derive(Clone, Debug, Default)]
pub struct GeneratedImage {
    /// Stable variation identity across provider updates.
    pub id: String,
    /// Decoded final image, supplied by the host.
    pub src: Option<ImageSource>,
    /// Decoded preview or incremental result.
    pub preview_src: Option<ImageSource>,
    /// Original provider URL, when available.
    pub url: Option<String>,
    /// Alternative text describing the image.
    pub alt: String,
    /// Intrinsic width in pixels.
    pub width: Option<u32>,
    /// Intrinsic height in pixels.
    pub height: Option<u32>,
    /// Default filename for a host download.
    pub filename: Option<String>,
    /// Per-image percent complete, 0 to 100.
    pub progress: Option<f32>,
}

// Pictures compare by their shared pixels and progress by its bits, so equality is total.
impl PartialEq for GeneratedImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.src == other.src
            && self.preview_src == other.preview_src
            && self.url == other.url
            && self.alt == other.alt
            && self.width == other.width
            && self.height == other.height
            && self.filename == other.filename
            && self.progress.map(f32::to_bits) == other.progress.map(f32::to_bits)
    }
}
impl Eq for GeneratedImage {}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageGenerationProps {
    /// Prompt.
    pub prompt: Value<String>,
    /// Status.
    pub status: Value<GenerationStatus>,
    /// Images.
    pub images: Value<Vec<GeneratedImage>>,
    /// Count.
    pub count: Value<Option<usize>>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Progress.
    pub progress: Value<Option<f32>>,
    /// Eta ms.
    pub eta_ms: Value<Option<u64>>,
    /// Queue position.
    pub queue_position: Value<Option<u32>>,
    /// Status text.
    pub status_text: Value<Option<String>>,
    /// Settings.
    pub settings: Value<Vec<String>>,
    /// Show prompt.
    pub show_prompt: Value<bool>,
    /// Error text.
    pub error_text: Value<String>,
    /// Blocked text.
    pub blocked_text: Value<String>,
    /// On retry.
    pub on_retry: Option<Callback<()>>,
    /// On cancel.
    pub on_cancel: Option<Callback<()>>,
    /// On edit prompt.
    pub on_edit_prompt: Option<Callback<()>>,
    /// On upscale.
    pub on_upscale: Option<Callback<(GeneratedImage, usize)>>,
    /// On vary.
    pub on_vary: Option<Callback<(GeneratedImage, usize)>>,
    /// On use as reference.
    pub on_use_as_reference: Option<Callback<(GeneratedImage, usize)>>,
    /// On download.
    pub on_download: Option<Callback<(GeneratedImage, usize)>>,
    /// Busy action.
    pub busy_action: Value<Option<ImageGenerationAction>>,
    /// Selected index.
    pub selected_index: Bind<usize>,
}
impl Default for ImageGenerationProps {
    fn default() -> Self {
        Self {
            prompt: Value::Fixed("".to_owned()),
            status: Value::Fixed(GenerationStatus::Queued),
            images: Value::Fixed(Vec::new()),
            count: Value::Fixed(None),
            aspect_ratio: Value::Fixed(MediaRatio::default()),
            progress: Value::Fixed(None),
            eta_ms: Value::Fixed(None),
            queue_position: Value::Fixed(None),
            status_text: Value::Fixed(None),
            settings: Value::Fixed(Vec::new()),
            show_prompt: Value::Fixed(true),
            error_text: Value::Fixed("Image generation failed. Try again.".to_owned()),
            blocked_text: Value::Fixed(
                "The provider did not create this image. Revise the prompt and try again.".to_owned(),
            ),
            on_retry: None,
            on_cancel: None,
            on_edit_prompt: None,
            on_upscale: None,
            on_vary: None,
            on_use_as_reference: None,
            on_download: None,
            busy_action: Value::Fixed(None),
            selected_index: Bind::default(),
        }
    }
}
impl ImageGenerationProps {
    setters!(selected_index: Bind<usize>);
    /// Bind prompt to a value or getter.
    #[must_use]
    pub fn prompt<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.prompt = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<GenerationStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind images to a value or getter.
    #[must_use]
    pub fn images<M>(mut self, value: impl IntoValue<Vec<GeneratedImage>, M>) -> Self {
        self.images = value.into_value();
        self
    }

    /// Bind count to a value or getter.
    #[must_use]
    pub fn count<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.count = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind progress to a value or getter.
    #[must_use]
    pub fn progress<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Bind eta ms to a value or getter.
    #[must_use]
    pub fn eta_ms<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.eta_ms = value.into_value();
        self
    }

    /// Bind queue position to a value or getter.
    #[must_use]
    pub fn queue_position<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.queue_position = value.into_value();
        self
    }

    /// Bind status text to a value or getter.
    #[must_use]
    pub fn status_text<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.status_text = value.into_value();
        self
    }

    /// Bind settings to a value or getter.
    #[must_use]
    pub fn settings<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.settings = value.into_value();
        self
    }

    /// Bind show prompt to a value or getter.
    #[must_use]
    pub fn show_prompt<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.show_prompt = value.into_value();
        self
    }

    /// Bind error text to a value or getter.
    #[must_use]
    pub fn error_text<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_text = value.into_value();
        self
    }

    /// Bind blocked text to a value or getter.
    #[must_use]
    pub fn blocked_text<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.blocked_text = value.into_value();
        self
    }

    /// Register the retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the cancel handler.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the edit prompt handler.
    #[must_use]
    pub fn on_edit_prompt(mut self, f: impl Fn() + 'static) -> Self {
        self.on_edit_prompt = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the upscale handler.
    #[must_use]
    pub fn on_upscale(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_upscale = Some(Callback::from(f));
        self
    }

    /// Register the vary handler.
    #[must_use]
    pub fn on_vary(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_vary = Some(Callback::from(f));
        self
    }

    /// Register the use as reference handler.
    #[must_use]
    pub fn on_use_as_reference(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_use_as_reference = Some(Callback::from(f));
        self
    }

    /// Register the download handler.
    #[must_use]
    pub fn on_download(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_download = Some(Callback::from(f));
        self
    }

    /// Bind busy action to a value or getter.
    #[must_use]
    pub fn busy_action<M>(mut self, value: impl IntoValue<Option<ImageGenerationAction>, M>) -> Self {
        self.busy_action = value.into_value();
        self
    }
}
impl ImageGenerationProps {
    /// Initial selected index when locally owned.
    pub fn default_selected_index(mut self, value: usize) -> Self {
        self.selected_index = self.selected_index.with_default(value);
        self
    }
    /// Observe selected index changes.
    pub fn on_selected_index_change(mut self, action: impl Into<Callback<usize>>) -> Self {
        self.selected_index = self.selected_index.on_change(action);
        self
    }
}

/// Provide focus item handling for image generation props.
pub(crate) fn focus_item(foci: Registry<(String, FocusHandle)>, id: &str) {
    if let Some(handle) = foci.with_untracked(|mut it| it.find(|(k, _)| k == id).map(|(_, handle)| *handle)) {
        handle.focus();
    }
}
/// Provide prompt line handling for image generation props.
pub(crate) fn prompt_line(name: &'static str, read_prompt: impl Fn() -> String + Clone + 'static) -> Div {
    let c = use_chatcn();
    let copier = crate::hooks::use_copy();
    let words = read_prompt.clone();
    row(8.0)
        .child(text_bound(move || words()).named(name).flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .aria_label(Some("Copy prompt".to_owned()))
                .child(text_bound(move || {
                    if copier.copied() { "Copied" } else { "Copy" }.to_owned()
                }))
                .on_click(move |_| copier.copy(read_prompt())),
        )
        .text_color(move || c.get().fg)
}

fn variations(p: &ImageGenerationProps) -> Vec<GeneratedImage> {
    let mut seen = BTreeSet::new();
    read(&p.images)
        .into_iter()
        .filter(|image| seen.insert(image.id.clone()))
        .take(4)
        .collect()
}

fn image_caption(image: &GeneratedImage, fallback: String) -> String {
    if image.alt.is_empty() {
        fallback
    } else {
        image.alt.clone()
    }
}

fn status_copy(p: &ImageGenerationProps, estimate: Option<u64>) -> String {
    let eta = read(&p.eta_ms).map(|ms| ms.div_ceil(1000)).or(estimate);
    match read(&p.status) {
        GenerationStatus::Queued => progress_label(None, eta, &queued(read(&p.queue_position))),
        GenerationStatus::Generating => {
            let progress = read(&p.progress).map(|n| unit(n / 100.0));
            let stage = read(&p.status_text).unwrap_or_else(|| {
                match progress {
                    Some(n) if n >= 0.9 => "Finishing",
                    Some(n) if n >= 0.45 => "Adding details",
                    _ => "Creating image",
                }
                .into()
            });
            progress_label(progress, eta, &stage)
        }
        GenerationStatus::Done => "Images ready".into(),
        GenerationStatus::Failed => read(&p.error_text),
        GenerationStatus::Blocked => read(&p.blocked_text),
    }
}

/// Show a batch of image variations without resetting selection on progress updates.
pub fn image_generation(p: ImageGenerationProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let selected = use_model(p.selected_index.clone());
        let foci = Registry::<(String, FocusHandle)>::new();
        let direction = primitives::use_direction(None);
        let open = Signal::new(false);
        let viewer_id = Signal::new(None::<String>);
        let local_id = Signal::new(None::<String>);
        let guard = OnePress::new(|| ());
        let images_source = p.clone();
        let data = Computed::new(move || variations(&images_source));
        let index = move || {
            if !selected.is_controlled() {
                if let Some(index) = local_id
                    .get()
                    .and_then(|id| data.with(|v| v.iter().position(|im| im.id == id)))
                {
                    return index;
                }
            }
            selected
                .get()
                .unwrap_or_default()
                .min(data.with(Vec::len).saturating_sub(1))
        };
        let pick = move |i: usize| {
            if !selected.is_controlled() {
                local_id.set(data.with_untracked(|v| v.get(i).map(|im| im.id.clone())));
            }
            selected.set(i);
        };
        let action_input = move || {
            let index = index();
            data.with(|images| images.get(index).cloned())
                .map(|image| (image, index))
        };
        let read_selected = move || {
            let index = index();
            data.with(|images| images.get(index).map(|x| x.id.clone()))
        };
        let view_item = Computed::new(move || {
            data.with(|images| {
                viewer_id
                    .get()
                    .and_then(|id| images.iter().find(|x| x.id == id).cloned())
            })
        });
        let _viewer = gui::watch(
            move || view_item.with(Option::is_some),
            move |valid, _| {
                if !valid {
                    open.set(false);
                }
            },
        );
        let started = Signal::new(None::<u64>);
        let estimate = Signal::new(None::<u64>);
        let sample = p.clone();
        let start = p.clone();
        gui::on_mounted(move || {
            if read(&start.status) == GenerationStatus::Generating {
                started.set(Some(gui::clock::current_nanos()));
            }
        });
        let state = p.status.clone();
        let _clock = gui::watch(
            move || read(&state),
            move |status, _| {
                started.set((*status == GenerationStatus::Generating).then(gui::clock::current_nanos));
                estimate.set(None);
                if *status != GenerationStatus::Done {
                    open.set(false);
                }
            },
        );
        let _eta = gui::watch(
            move || read(&sample.progress),
            move |progress, _| {
                let p = progress.map(|n| unit(n / 100.0)).filter(|n| *n > 0.0);
                let left = started.get_untracked().zip(p).map(|(from, p)| {
                    let ago = gui::clock::span(from, gui::clock::current_nanos());
                    let left = (ago * (1.0 - p) / p).clamp(0.0, 86_400.0);
                    std::time::Duration::from_secs_f32(left).as_secs()
                });
                estimate.set(left);
            },
        );
        let stage = p.clone();
        let read_status = p.clone();
        let speech = p.clone();
        let (prompt, meta, tiles, controls, availability) = (p.clone(), p.clone(), p.clone(), p.clone(), p.clone());
        let prompt_text = p.prompt.clone();
        let open_id = move |id: String| {
            viewer_id.set(Some(id));
            open.set(true);
        };
        let picture_original = open_id;
        let page = move |forward: bool| {
            let id = viewer_id.get_untracked();
            let target = data.with_untracked(|images| {
                let at = images.iter().position(|x| Some(&x.id) == id.as_ref())?;
                let i = if forward {
                    (at + 1) % images.len()
                } else {
                    (at + images.len() - 1) % images.len()
                };
                images.get(i).map(|next| (i, next.id.clone()))
            });
            if let Some((i, id)) = target {
                viewer_id.set(Some(id));
                pick(i);
            }
        };
        column(10.0)
            .named("image-generation")
            .child(show(
                move || read(&prompt.show_prompt) && !read(&prompt.prompt).is_empty(),
                move || {
                    let x = prompt_text.clone();
                    prompt_line("image-generation-prompt", move || read(&x))
                },
            ))
            .child(
                text_bound(move || {
                    let mut facts = vec![read(&meta.aspect_ratio).label()];
                    let total = read(&meta.count).unwrap_or_else(|| data.with(Vec::len)).clamp(1, 4);
                    if total > 1 {
                        facts.push(format!("{total} variations"));
                    }
                    facts.extend(read(&meta.settings));
                    facts.join(" · ")
                })
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            )
            .child({
                let a = p.clone();
                crate::conversation::parts::announcer("image-generation-announcement", move || match read(&a.status) {
                    GenerationStatus::Queued => queued(read(&a.queue_position)),
                    GenerationStatus::Generating => "Creating images".into(),
                    GenerationStatus::Done => "Images ready".into(),
                    GenerationStatus::Failed => "Image generation failed".into(),
                    GenerationStatus::Blocked => "Images were not created".into(),
                })
            })
            .child(show(
                {
                    let p = p.clone();
                    move || {
                        matches!(
                            read(&p.status),
                            GenerationStatus::Generating | GenerationStatus::Queued | GenerationStatus::Done
                        )
                    }
                },
                move || {
                    let (tiles, placeholder) = (tiles.clone(), tiles.clone());
                    let playing = tiles.status.clone();
                    let keyboard = tiles.status.clone();
                    let a = tiles.clone();
                    let actual = move || data.with(Vec::len);
                    let placeholder_count = move || {
                        if read(&placeholder.status) == GenerationStatus::Done {
                            0
                        } else {
                            read(&placeholder.count)
                                .unwrap_or_else(|| actual().max(1))
                                .clamp(1, 4)
                                .saturating_sub(actual())
                        }
                    };
                    row(8.0)
                        .named("image-generation-variations")
                        .role(move || {
                            if actual() > 1 && read(&playing) == GenerationStatus::Done {
                                Role::RadioGroup
                            } else {
                                Role::Group
                            }
                        })
                        .aria_label("Image variations")
                        .on_key_down(move |ev| {
                            if read(&keyboard) != GenerationStatus::Done {
                                return false;
                            }
                            let prev = ev.is(NamedKey::ArrowUp)
                                || (ev.is(NamedKey::ArrowLeft) && direction.get() == Direction::Ltr)
                                || (ev.is(NamedKey::ArrowRight) && direction.get() == Direction::Rtl);
                            let next =
                                ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowRight);
                            let n = actual();
                            if n == 0 {
                                return false;
                            }
                            let i = if prev {
                                (index() + n - 1) % n
                            } else if next {
                                (index() + 1) % n
                            } else if ev.is(NamedKey::Home) {
                                0
                            } else if ev.is(NamedKey::End) {
                                n - 1
                            } else if ev.is(NamedKey::Enter) {
                                if let Some(id) = read_selected() {
                                    open_id(id);
                                }
                                return true;
                            } else {
                                return false;
                            };
                            if let Some(id) = data.with_untracked(|images| images.get(i).map(|image| image.id.clone()))
                            {
                                pick(i);
                                focus_item(foci, &id);
                            }
                            true
                        })
                        .child(each(
                            move || data.get(),
                            |v| v.id.clone(),
                            move |entry| {
                                let focus = FocusHandle::new();
                                foci.register((entry.key(), focus));
                                let (p, alt, enabled, press, ratio) = (
                                    a.clone(),
                                    a.prompt.clone(),
                                    a.status.clone(),
                                    a.clone(),
                                    a.aspect_ratio.clone(),
                                );
                                let finished = Computed::new(move || read(&enabled) == GenerationStatus::Done);
                                let done = move || finished.get();
                                let n = data;
                                let picked = move || read_selected().as_ref() == Some(&entry.key());
                                let still = move || {
                                    entry.with_item(|image| image.src.clone().or_else(|| image.preview_src.clone()))
                                };
                                div()
                                    .named("image-generation-tile")
                                    .position(Position::Relative)
                                    .width(move || if data.with(Vec::len) > 1 { pct(46.0) } else { pct(100.0) })
                                    .radius(move || c.get().radius.lg)
                                    .ring(move || (done() && picked()).then(|| Ring::new(2.0, c.get().accent)))
                                    .role(move || {
                                        if !done() {
                                            Role::Group
                                        } else if n.with(Vec::len) > 1 {
                                            Role::RadioButton
                                        } else {
                                            Role::Button
                                        }
                                    })
                                    .aria_checked(move || {
                                        (done() && n.with(Vec::len) > 1).then(|| gui::Toggled::from(picked()))
                                    })
                                    .aria_hidden(move || !done())
                                    .focusable()
                                    .track_focus(focus)
                                    .tab_stop(move || done() && picked())
                                    .aria_label(move || Some(entry.with_item(|im| image_caption(im, read(&alt)))))
                                    .on_click(move |_| {
                                        if read(&press.status) != GenerationStatus::Done {
                                            return;
                                        }
                                        let id = entry.key();
                                        if let Some((i, len)) = data.with_untracked(|images| {
                                            images.iter().position(|v| v.id == id).map(|i| (i, images.len()))
                                        }) {
                                            let was = index();
                                            pick(i);
                                            if len == 1 || was == i {
                                                picture_original(id);
                                            }
                                        }
                                    })
                                    .child(image_loader(
                                        ImageLoaderProps::default()
                                            .variant(ImageLoaderVariant::Scan)
                                            .status(move || {
                                                if done() {
                                                    ImageLoaderStatus::Done
                                                } else {
                                                    ImageLoaderStatus::Generating
                                                }
                                            })
                                            .src(still)
                                            .aspect_ratio(move || read(&ratio))
                                            .alt(move || entry.with_item(|im| image_caption(im, read(&p.prompt))))
                                            .progress(move || {
                                                entry
                                                    .with_item(|im| im.progress)
                                                    .or_else(|| read(&p.progress))
                                                    .map(|v| v / 100.0)
                                            }),
                                    ))
                            },
                        ))
                        .child(each(
                            move || (0..placeholder_count()).collect(),
                            |i| *i,
                            move |slot| {
                                let ratio = tiles.aspect_ratio.clone();
                                div().aria_hidden(true).width(pct(46.0)).child(image_loader(
                                    ImageLoaderProps::default()
                                        .status(ImageLoaderStatus::Generating)
                                        .variant(ImageLoaderVariant::Scan)
                                        .aspect_ratio(move || read(&ratio))
                                        .seed(u64::try_from(slot.key()).unwrap_or_default()),
                                ))
                            },
                        ))
                },
            ))
            .child(
                div()
                    .named("image-generation-status-group")
                    .role(move || {
                        if read(&stage.status) == GenerationStatus::Generating {
                            Role::ProgressIndicator
                        } else {
                            Role::Group
                        }
                    })
                    .aria_value_range(move || {
                        ValueRange::default()
                            .min(0.0)
                            .max(100.0)
                            .now(read(&read_status.progress).map(|n| f64::from(unit(n / 100.0) * 100.0)))
                            .text(Some(status_copy(&read_status, estimate.get())))
                    })
                    .child(
                        text_bound(move || status_copy(&speech, estimate.get()))
                            .named("image-generation-status")
                            .text_size(13.0)
                            .text_color({
                                let status = p.status.clone();
                                move || {
                                    if read(&status) == GenerationStatus::Failed {
                                        c.get().status.red.fg
                                    } else {
                                        c.get().fg_muted
                                    }
                                }
                            }),
                    ),
            )
            .child(show(
                move || read(&availability.status) == GenerationStatus::Done && data.with(|v| !v.is_empty()),
                move || {
                    let cp = controls.clone();
                    let copy = crate::hooks::use_copy();
                    let dl = cp.on_download.clone();
                    let download_visible = dl.clone();
                    row(6.0)
                        .children(
                            [
                                ("Upscale", ImageGenerationAction::Upscale, cp.on_upscale),
                                ("Vary", ImageGenerationAction::Vary, cp.on_vary),
                                (
                                    "Use as reference",
                                    ImageGenerationAction::Reference,
                                    cp.on_use_as_reference,
                                ),
                            ]
                            .into_iter()
                            .filter_map(|(label, kind, call)| {
                                call.map(|f| {
                                    let disabled = cp.busy_action.clone();
                                    let caption = disabled.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .disabled(move || read(&disabled).is_some())
                                        .child(text_bound(move || {
                                            if read(&caption) == Some(kind) {
                                                format!("{label}…")
                                            } else {
                                                label.to_owned()
                                            }
                                        }))
                                        .on_click(move |_| {
                                            guard.run(|| {
                                                if let Some(im) = action_input() {
                                                    f.call(im);
                                                }
                                            })
                                        })
                                })
                            }),
                        )
                        .child(show(
                            move || {
                                download_visible.is_some() || action_input().is_some_and(|(im, _)| im.url.is_some())
                            },
                            move || {
                                let f = dl.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("image-generation-download")
                                    .child(text(if f.is_some() { "Download" } else { "Copy image link" }))
                                    .on_click(move |_| {
                                        guard.run(|| {
                                            if let Some((im, i)) = action_input() {
                                                if let Some(f) = &f {
                                                    f.call((im, i));
                                                } else if let Some(url) = im.url {
                                                    copy.copy(url);
                                                }
                                            }
                                        })
                                    })
                            },
                        ))
                },
            ))
            .child({
                let p = p.clone();
                let state = p.status.clone();
                gui::component::dynamic_view(
                    move || read(&state),
                    move |state| match state {
                        GenerationStatus::Queued | GenerationStatus::Generating => row(6.0)
                            .when_some(p.on_cancel.clone(), |d, f| {
                                d.child(action("image-generation-cancel", "Cancel", guard, f))
                            }),
                        GenerationStatus::Failed => row(6.0)
                            .when_some(p.on_retry.clone(), |d, f| {
                                d.child(action("image-generation-retry", "Retry", guard, f))
                            })
                            .when_some(p.on_edit_prompt.clone(), |d, f| {
                                d.child(action("image-generation-edit", "Edit prompt", guard, f))
                            }),
                        GenerationStatus::Blocked => row(6.0).when_some(p.on_edit_prompt.clone(), |d, f| {
                            d.child(action("image-generation-edit", "Edit prompt", guard, f))
                        }),
                        GenerationStatus::Done => div(),
                    },
                )
            })
            .child(
                dialog(DialogSize::Xl, "Image viewer", move |panel| {
                    panel.child(
                        column(8.0)
                            .named("image-generation-viewer")
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::ArrowLeft) {
                                    page(false);
                                    true
                                } else if ev.is(NamedKey::ArrowRight) {
                                    page(true);
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                div()
                                    .position(Position::Relative)
                                    .aspect_ratio(move || {
                                        view_item.with(|im| {
                                            im.as_ref()
                                                .and_then(|im| im.width.zip(im.height))
                                                .map_or(1.0, |(w, h)| MediaRatio::Size(w, h).value())
                                        })
                                    })
                                    .child(picture(
                                        move || {
                                            view_item.with(|im| {
                                                im.as_ref()
                                                    .and_then(|i| i.src.clone().or_else(|| i.preview_src.clone()))
                                            })
                                        },
                                        move || {
                                            view_item.with(|im| im.as_ref().map(|i| i.alt.clone()).unwrap_or_default())
                                        },
                                    )),
                            )
                            .child(
                                row(8.0)
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .child(text("Previous"))
                                            .on_click(move |_| page(false)),
                                    )
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .child(text("Next"))
                                            .on_click(move |_| page(true)),
                                    )
                                    .child(
                                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                                            .child(text("Close"))
                                            .on_click(move |_| open.set(false)),
                                    ),
                            ),
                    )
                })
                .open(open),
            )
    })
    .into_element()
}
