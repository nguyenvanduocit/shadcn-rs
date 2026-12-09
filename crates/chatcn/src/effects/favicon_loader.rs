//! Publish a tab progress mark through an explicit host callback.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, picture, pixel_count, size, unit, visible};
use crate::data::parts::{canvas, rounded, stroke};
use crate::theme::use_chatcn;
use gui::{Callback, PathBuilder, Role};

/// Tab job state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FaviconStatus {
    /// Activity.
    #[default]
    Running,
    /// Success.
    Done,
    /// Failure.
    Error,
}
/// One tab mark, supplied to a native host that owns the window title and icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaviconFrame {
    /// Cells lit in row-major order.
    pub cells: [bool; 9],
    /// Terminal badge, if any.
    pub status: FaviconStatus,
    /// Prefix to apply to the host's unchanged base title.
    pub title_prefix: Option<String>,
}

fn frame(p: &FaviconLoaderProps, tick: u32, animation: bool) -> FaviconFrame {
    let label = match p.status {
        FaviconStatus::Running => &p.running_label,
        FaviconStatus::Done => &p.done_label,
        FaviconStatus::Error => &p.error_label,
    };
    let title_prefix = p.title.then(|| label.clone());
    let mut cells = [false; 9];
    if let Some(fraction) = p.progress {
        let count = usize::try_from(pixel_count(unit(fraction) * 9.0)).unwrap_or(0).min(9);
        for (i, cell) in cells.iter_mut().enumerate() {
            *cell = i < count || animation && i == count && tick % 2 == 0;
        }
    } else {
        let path = [0_usize, 1, 2, 5, 8, 7, 6, 3];
        let step = usize::try_from(tick % 8).unwrap_or(0);
        if let Some(cell) = path.get(step).and_then(|i| cells.get_mut(*i)) {
            *cell = true;
        }
    }
    FaviconFrame {
        cells,
        status: p.status,
        title_prefix,
    }
}

/// Inputs to [favicon_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct FaviconLoaderProps {
    /// active.
    pub active: bool,
    /// progress.
    pub progress: Option<f32>,
    /// status.
    pub status: FaviconStatus,
    /// title.
    pub title: bool,
    /// running label.
    pub running_label: String,
    /// done label.
    pub done_label: String,
    /// error label.
    pub error_label: String,
    /// preview.
    pub preview: bool,
    /// on update.
    pub on_update: Option<Callback<Option<FaviconFrame>>>,
    /// size.
    pub size: f32,
}

impl Default for FaviconLoaderProps {
    fn default() -> Self {
        Self {
            active: true,
            progress: Default::default(),
            status: Default::default(),
            title: true,
            running_label: "Working".into(),
            done_label: "Done".into(),
            error_label: "Failed".into(),
            preview: Default::default(),
            on_update: Default::default(),
            size: 76.0,
        }
    }
}

impl FaviconLoaderProps {
    /// Set active.
    #[must_use]
    pub fn active(mut self, value: bool) -> Self {
        self.active = value;
        self
    }

    /// Set progress.
    #[must_use]
    pub fn progress(mut self, value: Option<f32>) -> Self {
        self.progress = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: FaviconStatus) -> Self {
        self.status = value;
        self
    }

    /// Set title.
    #[must_use]
    pub fn title(mut self, value: bool) -> Self {
        self.title = value;
        self
    }

    /// Set running label.
    #[must_use]
    pub fn running_label(mut self, value: String) -> Self {
        self.running_label = value;
        self
    }

    /// Set done label.
    #[must_use]
    pub fn done_label(mut self, value: String) -> Self {
        self.done_label = value;
        self
    }

    /// Set error label.
    #[must_use]
    pub fn error_label(mut self, value: String) -> Self {
        self.error_label = value;
        self
    }

    /// Set preview.
    #[must_use]
    pub fn preview(mut self, value: bool) -> Self {
        self.preview = value;
        self
    }

    /// Set the on update callback.
    #[must_use]
    pub fn on_update(mut self, callback: impl Fn(Option<FaviconFrame>) + 'static) -> Self {
        self.on_update = Some(Callback::new(callback));
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: f32) -> Self {
        self.size = value;
        self
    }
}

/// Publish a tab progress mark through an explicit host callback.
pub fn favicon_loader<M>(props: impl IntoValue<FaviconLoaderProps, M>) -> Element {
    let props: Value<FaviconLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || size(data.with(|p| p.size), 76.0);
        let animate = move || !visible() && !crate::motion::reduced();
        let time = elapsed(
            move || {
                animate()
                    && data.with(|p| {
                        p.active && p.status == FaviconStatus::Running && p.progress.is_none_or(|n| unit(n) < 1.0)
                    })
            },
            1_000,
        );
        let shown = Computed::new(move || {
            let animate = animate();
            let tick = if animate { pixel_count(time()) } else { 0 };
            data.with(|p| frame(p, tick, animate))
        });
        let update = move || {
            source.now(|p| {
                if p.preview {
                    return;
                }
                if let Some(update) = &p.on_update {
                    let value = if p.active { Some(shown.get_untracked()) } else { None };
                    update.call(value);
                }
            })
        };
        gui::component::on_mounted(update);
        gui::watch(
            move || (shown.get(), data.with(|p| (p.active, p.preview))),
            move |_, _| update(),
        );
        let initial = std::rc::Rc::new(std::cell::Cell::new(None::<Callback<Option<FaviconFrame>>>));
        let save = initial.clone();
        gui::component::on_mounted(move || {
            save.set(source.now(|p| if p.preview { None } else { p.on_update.clone() }))
        });
        gui::on_cleanup(move || {
            if let Some(call) = initial.take() {
                call.call(None);
            }
        });
        let label = move || {
            data.with(|p| match p.status {
                FaviconStatus::Running => p.running_label.clone(),
                FaviconStatus::Done => p.done_label.clone(),
                FaviconStatus::Error => p.error_label.clone(),
            })
        };
        picture("favicon-loader", label)
            .width(n)
            .height(n)
            .role(Role::Image)
            .child(
                canvas(move || {
                    let n = n();
                    let t = c.get();
                    let value = shown.get();
                    let step = n * 0.19;
                    let mut all = vec![rounded(0.0, 0.0, n, n, n * 0.21).fill(t.primary)];
                    for (i, on) in value.cells.into_iter().enumerate() {
                        let x = super::line_draw_reveal::count_length(i % 3) * step + n * 0.25;
                        let y = super::line_draw_reveal::count_length(i / 3) * step + n * 0.25;
                        all.push(
                            rounded(x, y, step * 0.7, step * 0.7, step * 0.12).fill(t.primary_fg.opacity(if on {
                                1.0
                            } else {
                                0.24
                            })),
                        );
                    }
                    if value.status != FaviconStatus::Running {
                        let x = n * 0.75;
                        let y = n * 0.75;
                        let r = n * 0.21;
                        let ok = value.status == FaviconStatus::Done;
                        all.push(PathBuilder::circle(x, y, r + 2.0).fill(t.bg));
                        all.push(PathBuilder::circle(x, y, r).fill(if ok {
                            t.status.green.fg
                        } else {
                            t.status.red.fg
                        }));
                        let mark = if ok {
                            PathBuilder::default()
                                .move_to(x - r * 0.50, y)
                                .line_to(x - r * 0.1, y + r * 0.35)
                                .line_to(x + r * 0.54, y - r * 0.40)
                        } else {
                            PathBuilder::default()
                                .move_to(x - r * 0.4, y - r * 0.4)
                                .line_to(x + r * 0.4, y + r * 0.4)
                                .move_to(x + r * 0.4, y - r * 0.4)
                                .line_to(x - r * 0.4, y + r * 0.4)
                        };
                        all.push(stroke(mark, t.bg, (n * 0.035).max(1.0), None));
                    }
                    all
                })
                .width(n)
                .height(n)
                .aria_hidden(true),
            )
    })
    .into_element()
}
