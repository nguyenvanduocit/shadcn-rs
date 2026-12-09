//! Dither upload interaction.

use super::run_check::{button, column, note, row};
use super::swipe_reply::fraction;
use super::upload_resolve::{PreviewMode, sample_preview};
use crate::composer::{ComposerFile, FileDrop, FileRules};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, ValueRange, div, text_bound};

/// File identity, final decoded preview, and optional progressive dither passes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DitherUploadFile {
    /// File name.
    pub name: String,
    /// File size in bytes.
    pub size: u64,
    /// Full image.
    pub source: Option<gui::ImageSource>,
    /// Coarse monochrome, fine monochrome and limited-palette images.
    pub passes: Vec<gui::ImageSource>,
}
impl DitherUploadFile {
    setters!(name:String,size:u64,source:Option<gui::ImageSource>,passes:Vec<gui::ImageSource>);

    /// Decode the finished preview and prepare the monochrome and palette passes.
    pub fn from_rgba(name: impl Into<String>, size: u64, width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let source = gui::ImageSource::from_rgba(width, height, rgba)?;
        let passes = [
            sample_preview(width, height, rgba, 12, PreviewMode::Mono)?,
            sample_preview(width, height, rgba, 6, PreviewMode::Mono)?,
            sample_preview(width, height, rgba, 3, PreviewMode::Palette)?,
        ];
        Some(Self {
            name: name.into(),
            size,
            source: Some(source),
            passes: passes.to_vec(),
        })
    }
}

/// Source channel shared with a native picker or file drop adapter.
#[derive(Clone, Copy, PartialEq)]
pub struct DitherUploadChannel(pub FileDrop);
impl Eq for DitherUploadChannel {}
impl std::fmt::Debug for DitherUploadChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DitherUploadChannel")
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct DitherUploadProps {
    /// file setting.
    pub file: Option<DitherUploadFile>,
    /// progress setting.
    pub progress: f64,
    /// rate setting.
    pub rate: f64,
    /// channel setting.
    pub channel: Option<DitherUploadChannel>,
    /// on pick setting.
    pub on_pick: Option<gui::Callback<crate::composer::FileDrop>>,
    /// on files setting.
    pub on_files: Option<gui::Callback<Vec<crate::composer::ComposerFile>>>,
    /// on reject setting.
    pub on_reject: Option<gui::Callback<Vec<crate::composer::ComposerFile>>>,
    /// on remove setting.
    pub on_remove: Option<gui::Callback<()>>,
    /// error setting.
    pub error: Option<String>,
    /// on retry setting.
    pub on_retry: Option<gui::Callback<()>>,
    /// accept setting.
    pub accept: String,
    /// max size setting.
    pub max_size: Option<u64>,
    /// hint setting.
    pub hint: String,
    /// disabled setting.
    pub disabled: bool,
}
impl Default for DitherUploadProps {
    fn default() -> Self {
        Self {
            file: Default::default(),
            progress: Default::default(),
            rate: Default::default(),
            channel: Default::default(),
            on_pick: None,
            on_files: None,
            on_reject: None,
            on_remove: None,
            error: Default::default(),
            on_retry: None,
            accept: "image/*".into(),
            max_size: Default::default(),
            hint: "Drop an image here".into(),
            disabled: Default::default(),
        }
    }
}
impl DitherUploadProps {
    setters!(file: Option<DitherUploadFile>, progress: f64, rate: f64, channel: Option<DitherUploadChannel>, error: Option<String>, accept: String, max_size: Option<u64>, hint: String, disabled: bool);
    /// Install the on pick callback.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(crate::composer::FileDrop) + 'static) -> Self {
        self.on_pick = Some(gui::Callback::new(f));
        self
    }
    /// Install the on files callback.
    #[must_use]
    pub fn on_files(mut self, f: impl Fn(Vec<crate::composer::ComposerFile>) + 'static) -> Self {
        self.on_files = Some(gui::Callback::new(f));
        self
    }
    /// Install the on reject callback.
    #[must_use]
    pub fn on_reject(mut self, f: impl Fn(Vec<crate::composer::ComposerFile>) + 'static) -> Self {
        self.on_reject = Some(gui::Callback::new(f));
        self
    }
    /// Install the on remove callback.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the dither upload.
pub fn dither_upload<M>(props: impl IntoValue<DitherUploadProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = DitherUploadChannel(FileDrop::new());
        dynamic_view(
            move || p.with(|p| p.channel.unwrap_or(local)),
            move |channel| {
                let channel = channel.0;
                let report = Signal::new(None::<String>);
                let busy = move || p.with(|p| p.file.is_some() && fraction(p.progress) < 1.0 && p.error.is_none());
                channel.on_land(move |files, _| {
                    if busy() || source.now(|p| p.disabled) {
                        return;
                    }
                    let (rules, ok, no) = source.now(|p| {
                        (
                            FileRules::accept(&p.accept).max_size(p.max_size).max_files(Some(1)),
                            p.on_files.clone(),
                            p.on_reject.clone(),
                        )
                    });
                    let (accepted, refused) = rules.sort(files);
                    if !refused.is_empty() {
                        report.set(Some(format!("{} file(s) rejected", refused.len())));
                        if let Some(f) = no {
                            let _ = f.call(refused.into_iter().map(|r| r.file).collect());
                        }
                    } else if !accepted.is_empty() {
                        report.set(Some("Upload started".into()));
                    }
                    if !accepted.is_empty()
                        && let Some(f) = ok
                    {
                        let _ = f.call(accepted);
                    }
                });
                let progress = move || p.with(|p| fraction(p.progress));
                let pixels = move || {
                    p.with(|p| {
                        p.file.as_ref().map_or(crate::agents::parts::Pic(None), |file| {
                            let step = if progress() >= 1.0 {
                                None
                            } else if crate::motion::reduced() {
                                Some(0)
                            } else if progress() < 0.25 {
                                Some(0)
                            } else if progress() < 0.58 {
                                Some(1)
                            } else {
                                Some(2)
                            };
                            crate::agents::parts::Pic(
                                step.and_then(|i| file.passes.get(i).cloned())
                                    .or_else(|| file.source.clone()),
                            )
                        })
                    })
                };
                let name = move || p.with(|p| p.file.as_ref().map_or_else(String::new, |file| file.name.clone()));
                let status = move || {
                    p.with(|p| {
                        if let Some(error) = p.error.as_ref() {
                            return error.clone();
                        }
                        if p.file.is_none() {
                            return report.get().unwrap_or_default();
                        }
                        if progress() >= 1.0 {
                            return "Upload complete".into();
                        }
                        let percent = format!("{:.0}%", progress() * 100.0);
                        if p.rate.is_finite() && p.rate > 0.0 {
                            let size = p.file.as_ref().map_or(0, |f| u32::try_from(f.size).unwrap_or(u32::MAX));
                            let left = f64::from(size) * (1.0 - f64::from(progress())) / p.rate;
                            format!("{percent} · {:.0} B/s · {:.0}s left", p.rate, left.ceil())
                        } else {
                            percent
                        }
                    })
                };
                column()
                    .named("dither-upload")
                    .padding(12.0)
                    .border(1.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || {
                        if channel.is_over() && !busy() {
                            c.get().fill_active
                        } else {
                            c.get().card
                        }
                    })
                    .border_color(move || {
                        if channel.is_over() && !busy() {
                            c.get().accent
                        } else {
                            c.get().border
                        }
                    })
                    .child(
                        show(
                            move || p.with(|p| p.file.is_none()),
                            move || {
                                column().child(note(move || p.with(|p| p.hint.clone()))).child(
                                    button(
                                        "dither-upload-pick",
                                        || "Choose image".into(),
                                        move || {
                                            if let Some(f) =
                                                source.now(|p| if p.disabled { None } else { p.on_pick.clone() })
                                            {
                                                let _ = f.call(channel);
                                            }
                                        },
                                    )
                                    .disabled(move || p.with(|p| p.disabled || p.on_pick.is_none())),
                                )
                            },
                        )
                        .or_else(move || {
                            column()
                                .child(text_bound(name).truncate(true))
                                .child(dynamic_view(pixels, |pic| {
                                    pic.0
                                        .clone()
                                        .map(|src| gui::image(src).width(200.0).height(118.0).aria_hidden(true))
                                }))
                                .child(
                                    div()
                                        .named("dither-upload-progress")
                                        .role(Role::ProgressIndicator)
                                        .aria_value_range(move || {
                                            ValueRange::default()
                                                .min(0.0)
                                                .max(100.0)
                                                .now(Some(f64::from(progress()) * 100.0))
                                        })
                                        .height(5.0)
                                        .background(move || c.get().border)
                                        .child(
                                            div()
                                                .height(5.0)
                                                .width(move || pct(progress() * 100.0))
                                                .background(move || c.get().accent),
                                        ),
                                )
                                .child(
                                    row()
                                        .child(show(
                                            move || p.with(|p| p.on_remove.is_some()),
                                            move || {
                                                button(
                                                    "dither-upload-remove",
                                                    move || {
                                                        if busy() {
                                                            format!("Cancel {}", name())
                                                        } else {
                                                            format!("Remove {}", name())
                                                        }
                                                    },
                                                    move || {
                                                        if let Some(f) = source.now(|p| p.on_remove.clone()) {
                                                            let _ = f.call(());
                                                        }
                                                    },
                                                )
                                            },
                                        ))
                                        .child(show(
                                            move || p.with(|p| p.error.is_some() && p.on_retry.is_some()),
                                            move || {
                                                button(
                                                    "dither-upload-retry",
                                                    move || format!("Retry {}", name()),
                                                    move || {
                                                        if let Some(f) = source.now(|p| p.on_retry.clone()) {
                                                            let _ = f.call(());
                                                        }
                                                    },
                                                )
                                            },
                                        )),
                                )
                        }),
                    )
                    .child(note(status).role(Role::Status).aria_live(gui::Live::Polite))
                    .into_element()
            },
        )
    })
    .into_element()
}
