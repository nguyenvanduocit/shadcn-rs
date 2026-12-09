//! Finished frames arrive independently while pending and failed slots keep their place.
use super::parts::{
    OnePress, action, clamp, col, narrow, optional_action, panel, picture, quiet, row, status, title, toggle, windowed,
};
use super::timecode::{FrameRate, to_timecode};
use crate::agents::parts::Latest;
use gui::Role;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// State of a filmstrip slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilmstripFrameStatus {
    /// The waiting case.
    #[default]
    Waiting,
    /// The rendering case.
    Rendering,
    /// The ready case.
    Ready,
    /// The failed case.
    Failed,
}
/// State of the render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilmstripStatus {
    /// The idle case.
    #[default]
    Idle,
    /// The rendering case.
    Rendering,
    /// The done case.
    Done,
    /// The error case.
    Error,
    /// The canceled case.
    Canceled,
}
/// Rows wrap in Grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilmstripLayout {
    /// The row case.
    #[default]
    Row,
    /// The grid case.
    Grid,
}
/// One filmstrip slot, ready or pending.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FilmstripFrame {
    /// Stable identifier.
    pub id: String,
    /// The frame for this record.
    pub frame: Option<u64>,
    /// The src for this record.
    pub src: Option<gui::ImageSource>,
    /// The status for this record.
    pub status: FilmstripFrameStatus,
    /// Alternative text.
    pub alt: String,
}

impl FilmstripFrame {
    setters!(id: String, frame: Option<u64>, src: Option<gui::ImageSource>, status: FilmstripFrameStatus, alt: String);
}
/// Inputs for [`render_filmstrip`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RenderFilmstripProps {
    /// The frames for this configuration.
    pub frames: Vec<FilmstripFrame>,
    /// The status for this configuration.
    pub status: FilmstripStatus,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// The frame step for this configuration.
    pub frame_step: u64,
    /// The eta for this configuration.
    pub eta: Option<std::time::Duration>,
    /// The layout for this configuration.
    pub layout: FilmstripLayout,
    /// The columns for this configuration.
    pub columns: usize,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The selected for this configuration.
    pub selected: Option<String>,
    /// Callback invoked for frame select.
    pub on_frame_select: Option<gui::Callback<String>>,
    /// Callback invoked for stop.
    pub on_stop: Option<gui::Callback<()>>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// Callback invoked for retry frame.
    pub on_retry_frame: Option<gui::Callback<String>>,
    /// Error message, if any.
    pub error: Option<String>,
}
impl Default for RenderFilmstripProps {
    fn default() -> Self {
        Self {
            frames: Default::default(),
            status: Default::default(),
            fps: Default::default(),
            frame_step: 1,
            eta: Default::default(),
            layout: Default::default(),
            columns: 4,
            aspect_ratio: 16.0 / 9.0,
            selected: Default::default(),
            on_frame_select: Default::default(),
            on_stop: Default::default(),
            on_retry: Default::default(),
            on_retry_frame: Default::default(),
            error: Default::default(),
        }
    }
}
impl RenderFilmstripProps {
    setters!(frames: Vec<FilmstripFrame>, status: FilmstripStatus, fps: FrameRate, frame_step: u64, eta: Option<std::time::Duration>, layout: FilmstripLayout, columns: usize, aspect_ratio: f64, selected: Option<String>, error: Option<String>);
    /// Set the handler.
    #[must_use]
    pub fn on_frame_select(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_frame_select = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_stop = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry_frame(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_retry_frame = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the render filmstrip.
pub fn render_filmstrip<M>(props: impl IntoValue<RenderFilmstripProps, M>) -> Element {
    let props: Value<RenderFilmstripProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let chunks = Computed::new(move || {
            data.with(|p| {
                let columns = if p.layout == FilmstripLayout::Row {
                    1
                } else {
                    p.columns.clamp(1, 12)
                };
                p.frames
                    .chunks(columns)
                    .map(<[FilmstripFrame]>::to_vec)
                    .collect::<Vec<_>>()
            })
        });
        let guard = OnePress::new(move || data.with(|p| p.status));
        panel("render-filmstrip")
            .child(title(|| "Render filmstrip".into()))
            .child(status(move || {
                data.with(|p| {
                    let done = p
                        .frames
                        .iter()
                        .filter(|f| f.status == FilmstripFrameStatus::Ready)
                        .count();
                    let eta = p.eta.map(|t| format!(" · {} s left", t.as_secs())).unwrap_or_default();
                    match p.status {
                        FilmstripStatus::Idle if p.frames.is_empty() => "No frames yet".into(),
                        FilmstripStatus::Done => format!("Render complete · {done} frames"),
                        FilmstripStatus::Canceled => format!("Render stopped · {done} frames ready"),
                        FilmstripStatus::Error => format!("Render failed · {done} frames ready"),
                        _ => format!("{done} of {} frames{eta}", p.frames.len()),
                    }
                })
            }))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    col(0.0)
                        .role(Role::Alert)
                        .child(quiet(c, move || data.with(|p| p.error.clone().unwrap_or_default())))
                },
            ))
            .child(windowed(
                104.0,
                410.0,
                chunks,
                |r| r.first().map(|f| f.id.clone()).unwrap_or_default(),
                move |chunk| {
                    row(6.0).child(super::parts::keyed(
                        move || chunk.get(),
                        |f| f.id.clone(),
                        move |f| {
                            let ready = move || f.item().status == FilmstripFrameStatus::Ready;
                            let id = move || f.item().id;
                            let time = move || {
                                data.with(|p| {
                                    let f = f.item();
                                    let number = f.frame.unwrap_or_else(|| {
                                        p.frames
                                            .iter()
                                            .position(|r| r.id == f.id)
                                            .and_then(|i| u64::try_from(i).ok())
                                            .unwrap_or_default()
                                            .saturating_mul(p.frame_step)
                                    });
                                    to_timecode(number, p.fps, false)
                                })
                            };
                            col(4.0)
                                .width(120.0)
                                .child(show(ready, move || {
                                    picture(
                                        move || f.item().src,
                                        move || f.item().alt,
                                        move || narrow(120.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)),
                                    )
                                    .animation(crate::motion::fade_in(0.2))
                                }))
                                .child(show(ready, move || {
                                    toggle(
                                        action(
                                            "render-filmstrip-frame",
                                            time,
                                            move || data.with(|p| p.on_frame_select.is_none()),
                                            move || {
                                                if let Some(cb) = latest.now(|p| p.on_frame_select.clone()) {
                                                    cb.call(gui::untrack(id));
                                                }
                                            },
                                        ),
                                        move || data.with(|p| p.selected.as_ref() == Some(&id())),
                                    )
                                }))
                                .child(show(
                                    move || !ready(),
                                    move || {
                                        quiet(c, move || {
                                            format!(
                                                "{} · {}",
                                                time(),
                                                match f.item().status {
                                                    FilmstripFrameStatus::Waiting => "Waiting",
                                                    FilmstripFrameStatus::Rendering => "Rendering",
                                                    FilmstripFrameStatus::Failed => "Frame failed",
                                                    FilmstripFrameStatus::Ready => "Ready",
                                                }
                                            )
                                        })
                                    },
                                ))
                                .child(optional_action(
                                    move || {
                                        f.item().status == FilmstripFrameStatus::Failed
                                            && data.with(|p| p.on_retry_frame.is_some())
                                    },
                                    "render-filmstrip-retry-frame",
                                    "Retry frame",
                                    move || {
                                        if let Some(cb) = latest.now(|p| p.on_retry_frame.clone()) {
                                            cb.call(gui::untrack(id));
                                        }
                                    },
                                ))
                        },
                    ))
                },
            ))
            .child(
                row(6.0)
                    .child(optional_action(
                        move || data.with(|p| p.status == FilmstripStatus::Rendering && p.on_stop.is_some()),
                        "render-filmstrip-stop",
                        "Stop",
                        move || {
                            if let Some(f) = latest.now(|p| p.on_stop.clone())
                                && guard.take()
                            {
                                f.call(());
                            }
                        },
                    ))
                    .child(optional_action(
                        move || {
                            data.with(|p| {
                                matches!(p.status, FilmstripStatus::Error | FilmstripStatus::Canceled)
                                    && p.on_retry.is_some()
                            })
                        },
                        "render-filmstrip-retry",
                        "Retry render",
                        move || {
                            if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                guard.run(|| {
                                    f.call(());
                                });
                            }
                        },
                    )),
            )
    })
    .into_element()
}
