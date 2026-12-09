//! Result flip grid interaction.

use super::run_check::{column, note, phase, row};
use gui::component::once;
use gui::component::{dynamic_view, each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Result of a single eval.
pub enum ResultFlipStatus {
    /// Awaiting a result.
    #[default]
    Pending,
    /// The case passed.
    Pass,
    /// The case failed.
    Fail,
}
impl ResultFlipStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Pass => "passed",
            Self::Fail => "failed",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// A case tile.
pub struct ResultFlipCase {
    /// Stable case id.
    pub id: String,
    /// Name shown on hover or focus.
    pub name: String,
    /// Current result.
    pub status: ResultFlipStatus,
}
impl ResultFlipCase {
    /// Create a case.
    pub fn new(id: impl Into<String>, name: impl Into<String>, status: ResultFlipStatus) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status,
        }
    }
}
/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ResultFlipGridProps {
    /// cases setting.
    pub cases: Vec<ResultFlipCase>,
    /// columns setting.
    pub columns: usize,
    /// label setting.
    pub label: String,
}
impl Default for ResultFlipGridProps {
    fn default() -> Self {
        Self {
            cases: Default::default(),
            columns: 12,
            label: "Results".into(),
        }
    }
}
impl ResultFlipGridProps {
    setters!(cases: Vec<ResultFlipCase>, columns: usize, label: String);
}

/// Build the result flip grid.
pub fn result_flip_grid<M>(props: impl IntoValue<ResultFlipGridProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let cases = Computed::new(move || {
            p.with(|x| {
                let mut seen = std::collections::HashSet::new();
                x.cases
                    .iter()
                    .rev()
                    .filter(|case| seen.insert(case.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let rows = Computed::new(move || {
            cases.with(|cases| {
                cases
                    .chunks(p.with(|x| x.columns.max(1)))
                    .map(<[ResultFlipCase]>::to_vec)
                    .collect::<Vec<_>>()
            })
        });
        let count = Computed::new(move || {
            cases.with(|v| {
                v.iter().fold((0usize, 0usize, 0usize), |(p, y, n), x| match x.status {
                    ResultFlipStatus::Pending => (p.saturating_add(1), y, n),
                    ResultFlipStatus::Pass => (p, y.saturating_add(1), n),
                    ResultFlipStatus::Fail => (p, y, n.saturating_add(1)),
                })
            })
        });
        column()
            .named("result-flip-grid")
            .child(
                row()
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .child(text_bound(move || p.with(|x| x.label.clone())).font_weight(650))
                    .child(note(move || {
                        count.with(|(p, y, n)| format!("{y} passed · {n} failed · {p} pending"))
                    })),
            )
            .child(crate::commerce::parts::windowed(
                34.0,
                272.0,
                rows,
                |row| row.first().map_or_else(String::new, |case| case.id.clone()),
                move |cases| {
                    row().gap(6.0).padding_y(3.0).child(each(
                        move || cases.get(),
                        |case| case.id.clone(),
                        move |item| {
                            let state = move || item.with_item(|case| case.status);
                            let previous = Signal::new(ResultFlipStatus::Pending);
                            let _remember = gui::watch(state, move |_, old| previous.set(*old));
                            let (begin, tick) = phase(state, Duration::from_millis(520), |_, next| {
                                *next != ResultFlipStatus::Pending
                            });
                            let fraction = move || {
                                begin.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |start| {
                                    crate::motion::EASE_IN_OUT
                                        .at((tick.get().saturating_sub(start).as_secs_f32() / 0.52).clamp(0.0, 1.0))
                                })
                            };
                            let visible = move || if fraction() < 0.5 { previous.get() } else { state() };
                            let label = move || item.with_item(|x| format!("{}: {}", x.name, x.status.label()));
                            shadcn::tooltip(
                                div()
                                    .focusable()
                                    .named("result-flip-grid-tile")
                                    .role(Role::Image)
                                    .aria_label(label)
                                    .flex_grow(1.0)
                                    .min_width(16.0)
                                    .height(26.0)
                                    .radius(move || c.get().radius.sm)
                                    .display(Display::Flex)
                                    .justify_content(Justify::Center)
                                    .child(dynamic_view(visible, move |now| {
                                        let face = div()
                                            .width(move || {
                                                pct(((std::f32::consts::PI * fraction()).cos().abs() * 100.0).max(4.0))
                                            })
                                            .overflow(Overflow::Hidden)
                                            .height(26.0)
                                            .display(Display::Flex)
                                            .justify_content(Justify::Center)
                                            .align_items(Align::Center)
                                            .radius(move || c.get().radius.sm)
                                            .background(move || match now {
                                                ResultFlipStatus::Pending => c.get().inset,
                                                ResultFlipStatus::Pass => c.get().status.green.bg,
                                                ResultFlipStatus::Fail => c.get().status.red.bg,
                                            });
                                        match now {
                                            ResultFlipStatus::Pending => face,
                                            ResultFlipStatus::Pass | ResultFlipStatus::Fail => face.child(
                                                super::run_check::icon_mark(
                                                    if now == ResultFlipStatus::Pass {
                                                        Icon::Check
                                                    } else {
                                                        Icon::X
                                                    },
                                                    13.0,
                                                )
                                                .text_color(
                                                    move || {
                                                        if now == ResultFlipStatus::Pass {
                                                            c.get().status.green.fg
                                                        } else {
                                                            c.get().status.red.fg
                                                        }
                                                    },
                                                ),
                                            ),
                                        }
                                    })),
                                note(label),
                            )
                        },
                    ))
                },
            ))
            .into_element()
    })
    .into_element()
}
