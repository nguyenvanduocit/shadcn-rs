//! Show a windowed batch of queued, running, and finished tiles.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_length, pixel_count, size, unit};
use super::pixel_image::EffectRaster;
use super::threshold_reveal::photo;
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::list::{ListState, virtual_each};
use gui::{Callback, Icon, Live, Role, Signal, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// Stage of a result slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatchTileStatus {
    /// Waiting to start.
    #[default]
    Queued,
    /// Producer is sending progress.
    Running,
    /// Selectable result.
    Done,
    /// May be retried.
    Failed,
    /// Not shown because the host filtered it.
    Filtered,
}
impl BatchTileStatus {
    fn terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Filtered)
    }
}
/// One stable result slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchTile {
    /// Stable job id.
    pub id: String,
    /// Decoded result, once supplied.
    pub image: Option<EffectRaster>,
    /// Description of the result.
    pub alt: String,
    /// Producer status.
    pub status: BatchTileStatus,
    /// Measurable fraction, while running.
    pub progress: Option<f32>,
    /// Failure or filtering reason.
    pub reason: String,
}
/// Localizable state and action names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchGridLabels {
    /// Queued tile.
    pub queued: String,
    /// Running tile without a number.
    pub running: String,
    /// Completed tile.
    pub ready: String,
    /// Failed tile.
    pub failed: String,
    /// Filtered tile.
    pub filtered: String,
    /// Per-tile retry.
    pub retry: String,
    /// Batch retry action.
    pub retry_failed: String,
    /// Cancel action.
    pub cancel_all: String,
}
impl Default for BatchGridLabels {
    fn default() -> Self {
        Self {
            queued: "Queued".into(),
            running: "Rendering".into(),
            ready: "Ready".into(),
            failed: "Failed".into(),
            filtered: "Filtered".into(),
            retry: "Retry".into(),
            retry_failed: "Retry failed".into(),
            cancel_all: "Cancel all".into(),
        }
    }
}
impl BatchGridLabels {
    fn state(&self, tile: &BatchTile) -> String {
        match tile.status {
            BatchTileStatus::Queued => self.queued.clone(),
            BatchTileStatus::Running => tile
                .progress
                .map_or_else(|| self.running.clone(), |n| format!("{:.0}%", 100.0 * unit(n))),
            BatchTileStatus::Done => self.ready.clone(),
            BatchTileStatus::Failed => self.failed.clone(),
            BatchTileStatus::Filtered => self.filtered.clone(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    all: usize,
    ready: usize,
    failed: usize,
    filtered: usize,
}
impl Counts {
    fn settled(self) -> usize {
        self.ready.saturating_add(self.failed).saturating_add(self.filtered)
    }
}

/// Inputs to [batch_progress_grid].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct BatchProgressGridProps {
    /// items.
    pub items: Vec<BatchTile>,
    /// title.
    pub title: String,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// columns.
    pub columns: Option<u16>,
    /// width.
    pub width: f32,
    /// noun.
    pub noun: String,
    /// on retry.
    pub on_retry: Option<Callback<String>>,
    /// on retry failed.
    pub on_retry_failed: Option<Callback<()>>,
    /// on cancel all.
    pub on_cancel_all: Option<Callback<()>>,
    /// on select.
    pub on_select: Option<Callback<String>>,
    /// labels.
    pub labels: BatchGridLabels,
}

impl Default for BatchProgressGridProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            title: "Generation batch".into(),
            aspect_ratio: 1.0,
            columns: Default::default(),
            width: 540.0,
            noun: "image".into(),
            on_retry: Default::default(),
            on_retry_failed: Default::default(),
            on_cancel_all: Default::default(),
            on_select: Default::default(),
            labels: Default::default(),
        }
    }
}

impl BatchProgressGridProps {
    /// Set items.
    #[must_use]
    pub fn items(mut self, value: Vec<BatchTile>) -> Self {
        self.items = value;
        self
    }

    /// Set title.
    #[must_use]
    pub fn title(mut self, value: String) -> Self {
        self.title = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: Option<u16>) -> Self {
        self.columns = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set noun.
    #[must_use]
    pub fn noun(mut self, value: String) -> Self {
        self.noun = value;
        self
    }

    /// Set the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, callback: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(callback));
        self
    }

    /// Set the on retry failed callback.
    #[must_use]
    pub fn on_retry_failed(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_retry_failed = Some(Callback::new(callback));
        self
    }

    /// Set the on cancel all callback.
    #[must_use]
    pub fn on_cancel_all(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_cancel_all = Some(Callback::new(callback));
        self
    }

    /// Set the on select callback.
    #[must_use]
    pub fn on_select(mut self, callback: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(callback));
        self
    }

    /// Set labels.
    #[must_use]
    pub fn labels(mut self, value: BatchGridLabels) -> Self {
        self.labels = value;
        self
    }
}

/// Show a windowed batch of queued, running, and finished tiles.
pub fn batch_progress_grid<M>(props: impl IntoValue<BatchProgressGridProps, M>) -> Element {
    let props: Value<BatchProgressGridProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let measured = Signal::new(0.0_f32);
        let width = move || size(measured.get(), size(data.with(|p| p.width), 540.0));
        let cols = move || {
            data.with(|p| {
                p.columns
                    .map_or_else(
                        || usize::try_from(pixel_count(width() / 120.0)).unwrap_or(1),
                        usize::from,
                    )
                    .clamp(1, 16)
            })
        };
        let tile_w =
            move || ((width() - 6.0 * count_length(cols().saturating_sub(1))) / count_length(cols())).max(24.0);
        let tile_h = move || tile_w() / size(data.with(|p| p.aspect_ratio), 1.0);
        let ids = Computed::new(move || data.with(|p| p.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>()));
        let items = Computed::new(move || {
            data.with(|p| {
                p.items
                    .iter()
                    .map(|i| (i.id.clone(), i.clone()))
                    .collect::<std::collections::BTreeMap<_, _>>()
            })
        });
        let counts = Computed::new(move || {
            data.with(|p| {
                p.items.iter().fold(
                    Counts {
                        all: p.items.len(),
                        ..Counts::default()
                    },
                    |mut counts, tile| {
                        match tile.status {
                            BatchTileStatus::Done => counts.ready = counts.ready.saturating_add(1),
                            BatchTileStatus::Failed => counts.failed = counts.failed.saturating_add(1),
                            BatchTileStatus::Filtered => counts.filtered = counts.filtered.saturating_add(1),
                            _ => {}
                        }
                        counts
                    },
                )
            })
        });
        let progress = Computed::new(move || {
            data.with(|p| {
                let total = p
                    .items
                    .iter()
                    .map(|tile| {
                        if tile.status.terminal() {
                            1.0
                        } else {
                            tile.progress.map(unit).unwrap_or(0.0)
                        }
                    })
                    .sum::<f32>();
                if p.items.is_empty() {
                    0.0
                } else {
                    total / count_length(p.items.len())
                }
            })
        });
        let announcement = Signal::new(String::new());
        let announce = move |counts: Counts| {
            if counts.all != 0 && counts.settled() == counts.all {
                announcement.set(data.with_untracked(|p| {
                    format!(
                        "{} {}{} {}, {} {}, {} {}",
                        counts.ready,
                        p.noun,
                        if counts.ready == 1 { "" } else { "s" },
                        p.labels.ready.to_lowercase(),
                        counts.failed,
                        p.labels.failed.to_lowercase(),
                        counts.filtered,
                        p.labels.filtered.to_lowercase()
                    )
                }));
            } else {
                announcement.set(String::new());
            }
        };
        gui::component::on_mounted(move || announce(counts.get_untracked()));
        gui::watch(
            move || (ids.get(), counts.get()),
            move |(_, counts), _| announce(*counts),
        );
        let state = ListState::new(150.0);
        state.fit_rows(Some(560.0));
        col(9.0)
            .named("batch-progress-grid")
            .width(move || size(data.with(|p| p.width), 540.0))
            .on_measured(move |gui::Placed { bounds: b, .. }| measured.set(b.width))
            .child(
                row(7.0)
                    .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                    .child(show(
                        move || counts.with(|c| c.failed > 0) && data.with(|p| p.on_retry_failed.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("batch-progress-grid-retry-failed")
                                .child(text_bound(move || data.with(|p| p.labels.retry_failed.clone())))
                                .on_click(move |_| {
                                    source.now(|p| {
                                        if let Some(retry) = &p.on_retry_failed {
                                            retry.call(());
                                        }
                                    })
                                })
                        },
                    ))
                    .child(show(
                        move || counts.with(|c| c.settled() < c.all) && data.with(|p| p.on_cancel_all.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("batch-progress-grid-cancel-all")
                                .child(text_bound(move || data.with(|p| p.labels.cancel_all.clone())))
                                .on_click(move |_| {
                                    source.now(|p| {
                                        if let Some(cancel) = &p.on_cancel_all {
                                            cancel.call(());
                                        }
                                    })
                                })
                        },
                    )),
            )
            .child(
                div()
                    .role(Role::ProgressIndicator)
                    .aria_label(Some("Batch progress".into()))
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(100.0)
                            .now(Some(f64::from(progress.get()) * 100.0))
                            .text(Some(counts.with(|c| format!("{} of {} done", c.settled(), c.all))))
                    })
                    .position(Position::Relative)
                    .height(4.0)
                    .background(move || c.get().border)
                    .child(
                        div()
                            .height(4.0)
                            .width(move || pct(progress.get() * 100.0))
                            .background(move || c.get().accent),
                    ),
            )
            .child(div().role(Role::List).child(virtual_each(
                &state,
                move || u64::try_from(ids.with(Vec::len).div_ceil(cols())).unwrap_or(u64::MAX),
                |index| gui::key_of(&index.to_string()),
                move |r| {
                    let keys = Computed::new(move || {
                        let i = usize::try_from(r.index()).unwrap_or(usize::MAX).saturating_mul(cols());
                        ids.with(|ids| ids.iter().skip(i).take(cols()).cloned().collect::<Vec<_>>())
                    });
                    row(6.0).height(move || tile_h() + 10.0).child(each(
                        move || keys.get(),
                        String::clone,
                        move |item| {
                            let tile = Computed::new(move || {
                                items.with(|items| items.get(&item.key()).cloned().unwrap_or_default())
                            });
                            let status = move || tile.with(|tile| tile.status);
                            let detail = move || tile.with(|tile| data.with(|p| p.labels.state(tile)));
                            let name = move || {
                                let index = ids.with(|ids| {
                                    ids.iter()
                                        .position(|id| id == &item.key())
                                        .unwrap_or(0)
                                        .saturating_add(1)
                                });
                                data.with(|p| {
                                    format!(
                                        "{} {index}: {}{}",
                                        p.noun,
                                        detail(),
                                        tile.with(|t| if t.reason.is_empty() {
                                            String::new()
                                        } else {
                                            format!(", {}", t.reason)
                                        })
                                    )
                                })
                            };
                            col(4.0)
                                .named("batch-progress-grid-tile")
                                .role(Role::ListItem)
                                .aria_label(move || Some(name()))
                                .width(tile_w)
                                .height(tile_h)
                                .position(Position::Relative)
                                .overflow(Overflow::Hidden)
                                .padding(6.0)
                                .radius(move || c.get().radius.md)
                                .border(1.0)
                                .border_color(move || {
                                    if status() == BatchTileStatus::Failed {
                                        c.get().status.red.border
                                    } else {
                                        c.get().border
                                    }
                                })
                                .background(move || c.get().inset)
                                .child(show(
                                    move || status() == BatchTileStatus::Done,
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .left(0.0)
                                            .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                                            .child(photo(
                                                move || tile.with(|t| t.image.clone()),
                                                tile_w,
                                                tile_h,
                                                || 1.0,
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || status() == BatchTileStatus::Running,
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .bottom(0.0)
                                            .left(0.0)
                                            .width(move || {
                                                pct(tile.with(|t| t.progress.map(unit).unwrap_or(0.0)) * 100.0)
                                            })
                                            .height(3.0)
                                            .background(move || c.get().accent)
                                    },
                                ))
                                .child(
                                    row(4.0)
                                        .child(show(
                                            move || {
                                                matches!(status(), BatchTileStatus::Failed | BatchTileStatus::Filtered)
                                            },
                                            move || {
                                                icon(Icon::CircleAlert).size(14.0).aria_hidden(true).text_color(
                                                    move || {
                                                        if status() == BatchTileStatus::Failed {
                                                            c.get().status.red.fg
                                                        } else {
                                                            c.get().fg_muted
                                                        }
                                                    },
                                                )
                                            },
                                        ))
                                        .child(text_bound(detail)),
                                )
                                .child(text_bound(move || tile.with(|t| t.reason.clone())))
                                .child(show(
                                    move || status() == BatchTileStatus::Failed && data.with(|p| p.on_retry.is_some()),
                                    move || {
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("batch-progress-grid-retry")
                                            .aria_label(move || {
                                                Some(format!("{} {}", data.with(|p| p.labels.retry.clone()), name()))
                                            })
                                            .child(text_bound(move || data.with(|p| p.labels.retry.clone())))
                                            .on_click(move |_| {
                                                source.now(|p| {
                                                    if let Some(retry) = &p.on_retry {
                                                        retry.call(item.key());
                                                    }
                                                })
                                            })
                                    },
                                ))
                                .child(show(
                                    move || status() == BatchTileStatus::Done && data.with(|p| p.on_select.is_some()),
                                    move || {
                                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                                            .named("batch-progress-grid-select")
                                            .position(Position::Absolute)
                                            .width(tile_w)
                                            .height(tile_h)
                                            .left(0.0)
                                            .top(0.0)
                                            .aria_label(move || Some(tile.with(|t| t.alt.clone())))
                                            .on_click(move |_| {
                                                source.now(|p| {
                                                    if let Some(select) = &p.on_select {
                                                        select.call(item.key());
                                                    }
                                                })
                                            })
                                    },
                                ))
                        },
                    ))
                },
            )))
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || announcement.get())),
            )
    })
    .into_element()
}
