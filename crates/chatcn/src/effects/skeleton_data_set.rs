//! Reserve code, table, chart and map geometry while data loads.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{count_float, moved_path, size};
use super::scanline_loader::{delayed, rhythm};
use crate::data::parts::{canvas, rounded, stroke};
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, each, show};
use gui::list::{ListState, virtual_each};
use gui::{Div, Role, div, text_bound};

/// Table tracks passed by the corresponding data renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonTableSpec {
    /// The real grid's tracks.
    pub columns: Vec<gui::style::Track>,
    /// Right-aligned numeric tracks.
    pub numeric: Vec<u16>,
    /// Visible data rows.
    pub rows: u32,
    /// Reserve a header.
    pub header: bool,
}
impl Default for SkeletonTableSpec {
    fn default() -> Self {
        Self {
            columns: vec![
                gui::style::Track::Fr(2.0),
                gui::style::Track::Fr(1.0),
                gui::style::Track::Fr(1.0),
            ],
            numeric: vec![2],
            rows: 6,
            header: true,
        }
    }
}

/// Placeholder geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum SkeletonKind {
    /// Code lines, optional gutter, and optional filename.
    Code {
        /// Number of rows.
        lines: u32,
        /// Show line numbers.
        numbered: bool,
        /// Name above the code.
        filename: String,
    },
    /// Table tracks and alignment.
    Table(SkeletonTableSpec),
    /// Bar or line chart.
    Chart {
        /// Whether this is a line chart.
        line: bool,
        /// Number of points or bars.
        points: u16,
        /// Horizontal grid-line count.
        grid_lines: u16,
        /// Reserved plot height.
        height: f32,
    },
    /// Map tile matrix.
    Map {
        /// Tiles per row.
        tiles: u16,
        /// Width over height.
        aspect_ratio: f32,
        /// Whether to mark the focal point.
        pin: bool,
    },
}
impl Default for SkeletonKind {
    fn default() -> Self {
        Self::Table(SkeletonTableSpec::default())
    }
}

fn list(count: impl Fn() -> u64 + 'static, view: impl Fn(gui::list::ListRow) -> Div + 'static) -> Div {
    let state = ListState::new(24.0);
    state.fit_rows(Some(300.0));
    virtual_each(&state, count, |index| gui::key_of(&index.to_string()), view)
}

/// Reserve a code block.
pub fn skeleton_code(lines: u32, numbered: bool, filename: impl Into<String>) -> Element {
    skeleton_data_set(
        SkeletonDataSetProps::default()
            .kind(SkeletonKind::Code {
                lines,
                numbered,
                filename: filename.into(),
            })
            .label("Loading code".into()),
    )
}
/// Reserve a table using its real column tracks.
pub fn skeleton_table(spec: SkeletonTableSpec) -> Element {
    skeleton_data_set(
        SkeletonDataSetProps::default()
            .kind(SkeletonKind::Table(spec))
            .label("Loading table".into()),
    )
}
/// Reserve a chart before its series are known.
pub fn skeleton_chart(line: bool, points: u16, grid_lines: u16, height: f32) -> Element {
    skeleton_data_set(
        SkeletonDataSetProps::default()
            .kind(SkeletonKind::Chart {
                line,
                points,
                grid_lines,
                height,
            })
            .label("Loading chart".into()),
    )
}
/// Reserve a tiled map surface.
pub fn skeleton_map(tiles: u16, aspect_ratio: f32, pin: bool) -> Element {
    skeleton_data_set(
        SkeletonDataSetProps::default()
            .kind(SkeletonKind::Map {
                tiles,
                aspect_ratio,
                pin,
            })
            .label("Loading map".into()),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Code,
    Table,
    Chart,
    Map,
}

/// Inputs to [skeleton_data_set].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SkeletonDataSetProps {
    /// kind.
    pub kind: SkeletonKind,
    /// pulse.
    pub pulse: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// seed.
    pub seed: u32,
    /// label.
    pub label: String,
    /// pending.
    pub pending: bool,
    /// width.
    pub width: f32,
}

impl Default for SkeletonDataSetProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            pulse: true,
            delay_ms: 300,
            seed: 1,
            label: "Loading data".into(),
            pending: true,
            width: 360.0,
        }
    }
}

impl SkeletonDataSetProps {
    /// Set kind.
    #[must_use]
    pub fn kind(mut self, value: SkeletonKind) -> Self {
        self.kind = value;
        self
    }

    /// Set pulse.
    #[must_use]
    pub fn pulse(mut self, value: bool) -> Self {
        self.pulse = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }
}

/// Reserve code, table, chart and map geometry while data loads.
pub fn skeleton_data_set<M>(props: impl IntoValue<SkeletonDataSetProps, M>) -> Element {
    let props: Value<SkeletonDataSetProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let width = move || size(data.with(|p| p.width), 360.0);
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let pulse = move || data.with(|p| p.pulse);
        let time = rhythm(shown, move || !pulse(), || false, || 1.0, 32);
        let shape = move || {
            data.with(|p| match &p.kind {
                SkeletonKind::Code { .. } => Shape::Code,
                SkeletonKind::Table(_) => Shape::Table,
                SkeletonKind::Chart { .. } => Shape::Chart,
                SkeletonKind::Map { .. } => Shape::Map,
            })
        };
        let color = move || c.get().fill_active;
        let bars = move |y: u16, x: u16| data.with(|p| 30.0 + 62.0 * grain_at(x, y, p.seed));
        let hint = move || {
            data.with(|p| match &p.kind {
                SkeletonKind::Code { lines, .. } => count_float(*lines).min(12.0) * 24.0 + 30.0,
                SkeletonKind::Table(spec) => {
                    count_float(spec.rows).min(12.0) * 24.0 + if spec.header { 24.0 } else { 0.0 }
                }
                SkeletonKind::Chart { height, .. } => size(*height, 140.0),
                SkeletonKind::Map { aspect_ratio, .. } => width() / size(*aspect_ratio, 1.6),
            })
        };
        div()
            .named("skeleton-data-set")
            .width(width)
            .min_height(hint)
            .child(show(
                move || shown.get(),
                move || {
                    col(4.0)
                        .role(Role::Status)
                        .aria_label(move || Some(data.with(|p| p.label.clone())))
                        .opacity(move || {
                            if pulse() && !crate::motion::reduced() {
                                0.80 + 0.20 * (time() * 2.8).cos()
                            } else {
                                1.0
                            }
                        })
                        .animation(crate::motion::fade_in(crate::motion::FAST))
                        .child(dynamic_view(shape, move |shape| match shape {
                            Shape::Code => col(4.0)
                                .child(text_bound(move || {
                                    data.with(|p| {
                                        if let SkeletonKind::Code { filename, .. } = &p.kind {
                                            filename.clone()
                                        } else {
                                            String::new()
                                        }
                                    })
                                }))
                                .child(list(
                                    move || {
                                        data.with(|p| {
                                            if let SkeletonKind::Code { lines, .. } = p.kind {
                                                u64::from(lines)
                                            } else {
                                                0
                                            }
                                        })
                                    },
                                    move |r| {
                                        row(8.0)
                                            .height(24.0)
                                            .child(show(
                                                move || {
                                                    data.with(|p| {
                                                        matches!(p.kind, SkeletonKind::Code { numbered: true, .. })
                                                    })
                                                },
                                                move || {
                                                    text_bound(move || r.index().saturating_add(1).to_string())
                                                        .width(30.0)
                                                        .font_family(move || c.mono())
                                                        .text_color(move || c.get().fg_muted)
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .height(8.0)
                                                    .width(move || {
                                                        pct(bars(u16::try_from(r.index()).unwrap_or(u16::MAX), 0))
                                                    })
                                                    .radius(move || c.get().radius.xs)
                                                    .background(color)
                                                    .aria_hidden(true),
                                            )
                                    },
                                )),
                            Shape::Table => {
                                let spec = Computed::new(move || {
                                    data.with(|p| {
                                        if let SkeletonKind::Table(ref spec) = p.kind {
                                            spec.clone()
                                        } else {
                                            SkeletonTableSpec::default()
                                        }
                                    })
                                });
                                let cells = move |r: Option<gui::list::ListRow>| {
                                    div()
                                        .display(Display::Grid)
                                        .grid_columns(move || spec.with(|s| s.columns.clone()))
                                        .gap(8.0)
                                        .height(24.0)
                                        .child(each(
                                            move || (0..spec.with(|s| s.columns.len())).collect::<Vec<_>>(),
                                            |i| *i,
                                            move |item| {
                                                let index = item.key();
                                                div()
                                                    .padding_x(4.0)
                                                    .display(Display::Flex)
                                                    .align_items(Align::Center)
                                                    .justify_content(move || {
                                                        if spec.with(|s| {
                                                            u16::try_from(index)
                                                                .ok()
                                                                .is_some_and(|i| s.numeric.contains(&i))
                                                        }) {
                                                            Justify::End
                                                        } else {
                                                            Justify::Start
                                                        }
                                                    })
                                                    .child(
                                                        div()
                                                            .width(move || {
                                                                pct(if let Some(r) = r {
                                                                    bars(
                                                                        u16::try_from(r.index()).unwrap_or(u16::MAX),
                                                                        u16::try_from(index).unwrap_or(u16::MAX),
                                                                    )
                                                                } else {
                                                                    70.0
                                                                })
                                                            })
                                                            .height(8.0)
                                                            .radius(move || c.get().radius.xs)
                                                            .background(color),
                                                    )
                                            },
                                        ))
                                };
                                col(2.0)
                                    .aria_hidden(true)
                                    .child(show(
                                        move || spec.with(|s| s.header),
                                        move || cells(None).background(move || c.get().fill),
                                    ))
                                    .child(list(move || spec.with(|s| u64::from(s.rows)), move |r| cells(Some(r))))
                            }
                            Shape::Chart | Shape::Map => div().aria_hidden(true).child(
                                canvas(move || {
                                    data.with(|p| {
                                        let w = width();
                                        let h = hint();
                                        let mut figures = Vec::new();
                                        match p.kind {
                                            SkeletonKind::Chart {
                                                line,
                                                points,
                                                grid_lines,
                                                ..
                                            } => {
                                                let n = points.clamp(2, 180);
                                                for i in 1..=grid_lines.min(20) {
                                                    let y = h * f32::from(i) / f32::from(grid_lines.saturating_add(1));
                                                    figures.push(stroke(
                                                        gui::PathBuilder::default().move_to(0.0, y).line_to(w, y),
                                                        c.get().border,
                                                        1.0,
                                                        None,
                                                    ));
                                                }
                                                let values = (0..n).map(|x| {
                                                    let y = h * (0.16 + 0.68 * grain_at(x, 0, p.seed));
                                                    (w / f32::from(n) * f32::from(x), y)
                                                });
                                                if line {
                                                    if let Some(path) = moved_path(values) {
                                                        figures.push(stroke(path, color(), 2.0, None));
                                                    }
                                                } else {
                                                    figures.extend(values.map(|(x, y)| {
                                                        rounded(x, y, w / f32::from(n) * 0.7, h - y, 2.0).fill(color())
                                                    }));
                                                }
                                            }
                                            SkeletonKind::Map { tiles, pin, .. } => {
                                                let n = tiles.clamp(1, 24);
                                                let dx = w / f32::from(n);
                                                let dy = h / f32::from(n);
                                                for y in 0..n {
                                                    for x in 0..n {
                                                        let ink =
                                                            c.get().fill.mix_oklab(color(), grain_at(x, y, p.seed));
                                                        figures.push(
                                                            rounded(
                                                                f32::from(x) * dx,
                                                                f32::from(y) * dy,
                                                                dx * 0.94,
                                                                dy * 0.94,
                                                                3.0,
                                                            )
                                                            .fill(ink),
                                                        );
                                                    }
                                                }
                                                if pin {
                                                    figures.push(
                                                        gui::PathBuilder::circle(w * 0.54, h * 0.46, 5.0)
                                                            .fill(c.get().accent),
                                                    );
                                                }
                                            }
                                            _ => {}
                                        }
                                        figures
                                    })
                                })
                                .width(width)
                                .height(hint),
                            ),
                        }))
                },
            ))
    })
    .into_element()
}
