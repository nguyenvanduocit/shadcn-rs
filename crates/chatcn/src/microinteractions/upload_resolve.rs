//! Upload resolve interaction.

use super::run_check::{button, note, row};
use super::swipe_reply::fraction;
use super::trace_outline::outline;
use crate::agents::parts::Pic;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div};

/// State of the thumbnail's upload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UploadResolveStatus {
    /// Bytes arriving.
    #[default]
    Uploading,
    /// Transfer completed.
    Done,
    /// Transfer failed.
    Error,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct UploadResolveProps {
    /// src setting.
    pub src: Option<gui::ImageSource>,
    /// preview steps setting.
    pub preview_steps: Vec<gui::ImageSource>,
    /// name setting.
    pub name: String,
    /// bytes setting.
    pub bytes: u64,
    /// progress setting.
    pub progress: f64,
    /// status setting.
    pub status: UploadResolveStatus,
    /// on remove setting.
    pub on_remove: Option<gui::Callback<()>>,
    /// on retry setting.
    pub on_retry: Option<gui::Callback<()>>,
}
impl Default for UploadResolveProps {
    fn default() -> Self {
        Self {
            src: Default::default(),
            preview_steps: Default::default(),
            name: "Image".into(),
            bytes: Default::default(),
            progress: Default::default(),
            status: Default::default(),
            on_remove: None,
            on_retry: None,
        }
    }
}
impl UploadResolveProps {
    setters!(src: Option<gui::ImageSource>, preview_steps: Vec<gui::ImageSource>, name: String, bytes: u64, progress: f64, status: UploadResolveStatus);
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

/// Build a complete thumbnail and its five coarse passes from straight-alpha RGBA.
///
/// Preparing the passes is independent of progress. A progress update picks one
/// held image and never decodes pixels in a paint binding.
pub fn upload_resolve_previews(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Option<(gui::ImageSource, Vec<gui::ImageSource>)> {
    let sharp = gui::ImageSource::from_rgba(width, height, rgba)?;
    let steps = [20, 10, 5, 3, 2]
        .into_iter()
        .map(|cell| sample_preview(width, height, rgba, cell, PreviewMode::Color))
        .collect::<Option<Vec<_>>>()?;
    Some((sharp, steps))
}

/// Preview mode for this component.
pub(super) enum PreviewMode {
    /// The color case.
    Color,
    /// The mono case.
    Mono,
    /// The palette case.
    Palette,
}

/// Provide sample preview handling for preview mode.
pub(super) fn sample_preview(
    width: u32,
    height: u32,
    rgba: &[u8],
    cell: u32,
    mode: PreviewMode,
) -> Option<gui::ImageSource> {
    if width == 0 || height == 0 || cell == 0 {
        return None;
    }
    let longer = width.max(height);
    let extent = |edge| {
        u32::try_from(u64::from(edge) * 96 / u64::from(longer))
            .ok()
            .map(|n| n.max(1))
    };
    let w = extent(width)?;
    let h = extent(height)?;
    let mut preview = Vec::new();
    for y in 0..h {
        let row = (y / cell * cell + cell / 2).min(h - 1);
        for x in 0..w {
            let col = (x / cell * cell + cell / 2).min(w - 1);
            let u = u64::from(col) * u64::from(width) / u64::from(w);
            let v = u64::from(row) * u64::from(height) / u64::from(h);
            let offset = usize::try_from(v.checked_mul(u64::from(width))?.checked_add(u)?.checked_mul(4)?).ok()?;
            let [r, g, b, a]: [u8; 4] = rgba.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
            match mode {
                PreviewMode::Color => preview.extend([r, g, b, a]),
                PreviewMode::Palette => {
                    let channel = |n: u8| n / 64 * 85;
                    preview.extend([channel(r), channel(g), channel(b), a]);
                }
                PreviewMode::Mono => {
                    let luma = (u16::from(r) * 3 + u16::from(g) * 6 + u16::from(b)) / 10;
                    let gate = match (x % 2, y % 2) {
                        (0, 0) => 31,
                        (1, 0) => 159,
                        (0, 1) => 223,
                        _ => 95,
                    };
                    let shade = if luma > gate { 255 } else { 0 };
                    preview.extend([shade, shade, shade, a]);
                }
            }
        }
    }
    gui::ImageSource::from_rgba(w, h, &preview)
}

/// Build the upload resolve.
pub fn upload_resolve<M>(props: impl IntoValue<UploadResolveProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|p| p.status);
        let done = move || state() == UploadResolveStatus::Done;
        let progress = move || p.with(|p| fraction(p.progress));
        let preview = move || {
            p.with(|p| {
                Pic(if done() {
                    p.src.clone()
                } else {
                    let n = p.preview_steps.len();
                    let pos = if crate::motion::reduced() {
                        0
                    } else {
                        (0..n)
                            .take_while(|i| {
                                f32::from(u16::try_from(*i).unwrap_or(u16::MAX))
                                    < progress() * f32::from(u16::try_from(n).unwrap_or(u16::MAX))
                            })
                            .count()
                            .saturating_sub(1)
                    };
                    p.preview_steps.get(pos).cloned().or_else(|| p.src.clone())
                })
            })
        };
        let info = move || {
            p.with(|p| match p.status {
                UploadResolveStatus::Uploading => format!("{:.0}%", progress() * 100.0),
                UploadResolveStatus::Done => format!("{} bytes", p.bytes),
                UploadResolveStatus::Error => "Upload failed".into(),
            })
        };
        row()
            .named("upload-resolve")
            .padding(8.0)
            .radius(move || c.get().radius.md)
            .background(move || c.get().card)
            .child(
                div()
                    .size(58.0)
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().inset)
                    .radius(move || c.get().radius.sm)
                    .aria_hidden(true)
                    .child(dynamic_view(preview, |pic| {
                        pic.0.clone().map(|src| gui::image(src).size(58.0))
                    }))
                    .child(show(
                        move || !done(),
                        move || {
                            crate::data::parts::canvas(move || {
                                vec![outline(
                                    58.0,
                                    58.0,
                                    0.0,
                                    progress(),
                                    if state() == UploadResolveStatus::Error {
                                        c.get().status.red.fg
                                    } else {
                                        c.get().accent
                                    },
                                )]
                            })
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .size(58.0)
                            .aria_hidden(true)
                            .inert(true)
                        },
                    )),
            )
            .child(
                super::run_check::column()
                    .gap(3.0)
                    .child(note(move || p.with(|p| p.name.clone())).truncate(true))
                    .child(note(info).role(Role::Status).aria_live(gui::Live::Polite)),
            )
            .child(show(
                move || state() == UploadResolveStatus::Error && p.with(|p| p.on_retry.is_some()),
                move || {
                    button(
                        "upload-resolve-retry",
                        move || p.with(|p| format!("Retry {}", p.name)),
                        move || {
                            if let Some(f) = source.now(|p| {
                                if p.status == UploadResolveStatus::Error {
                                    p.on_retry.clone()
                                } else {
                                    None
                                }
                            }) {
                                let _ = f.call(());
                            }
                        },
                    )
                },
            ))
            .child(show(
                move || p.with(|p| p.on_remove.is_some()),
                move || {
                    button(
                        "upload-resolve-remove",
                        move || p.with(|p| format!("Remove {}", p.name)),
                        move || {
                            if let Some(f) = source.now(|p| p.on_remove.clone()) {
                                let _ = f.call(());
                            }
                        },
                    )
                },
            ))
            .into_element()
    })
    .into_element()
}
