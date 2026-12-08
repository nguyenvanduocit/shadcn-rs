//! Remote cursors and selections on a shared normalized surface.

use super::presence_stack::{CollabMember, column, row};
use crate::{motion, read};
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Color, Computed, Element, Role, clock, div, text_bound};
use std::{cell::Cell, rc::Rc, time::Duration};

/// Coordinates expressed as fractions of the shared surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorPosition {
    /// Horizontal fraction.
    pub x: f32,
    /// Vertical fraction.
    pub y: f32,
}
/// A remote selection in surface coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorSelection {
    /// Horizontal origin.
    pub x: f32,
    /// Vertical origin.
    pub y: f32,
    /// Width fraction.
    pub width: f32,
    /// Height fraction.
    pub height: f32,
}
/// A remote participant's cursor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveCursor {
    /// Participant.
    pub member: CollabMember,
    /// Fractional coordinates. Out-of-range values pin to the edge.
    pub position: CursorPosition,
    /// What this agent is doing.
    pub activity: Option<String>,
    /// A message attached to this cursor.
    pub message: Option<String>,
    /// Selected surface rectangle.
    pub selection: Option<CursorSelection>,
    /// Optional override for the cursor's colour.
    pub color: Option<Color>,
    /// Hide the label while idle.
    pub idle: bool,
}
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveCursorsLabels {
    /// Text for agent.
    pub agent: String,
    /// Text for offscreen.
    pub offscreen: String,
}
impl Default for LiveCursorsLabels {
    fn default() -> Self {
        Self {
            agent: "agent".into(),
            offscreen: "is out of view".into(),
        }
    }
}
/// Configures LiveCursors.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LiveCursorsProps {
    /// The cursors setting.
    pub cursors: Vec<LiveCursor>,
    /// The on cursor move setting.
    pub on_cursor_move: Option<Callback<Option<CursorPosition>>>,
    /// The show labels setting.
    pub show_labels: bool,
    /// The right to left setting.
    pub right_to_left: bool,
    /// Localized wording.
    pub labels: LiveCursorsLabels,
}
impl Default for LiveCursorsProps {
    fn default() -> Self {
        Self {
            cursors: Default::default(),
            on_cursor_move: Default::default(),
            show_labels: true,
            right_to_left: Default::default(),
            labels: LiveCursorsLabels::default(),
        }
    }
}
impl LiveCursorsProps {
    setters!(cursors: Vec<LiveCursor>, on_cursor_move: Option<Callback<Option<CursorPosition>>>, show_labels: bool, right_to_left: bool, labels: LiveCursorsLabels);
}

fn unit(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}
fn offscreen(p: CursorPosition) -> bool {
    !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y)
}

fn clipped_selection(raw: CursorSelection, rtl: bool) -> CursorSelection {
    let left = unit(raw.x);
    let right = unit(raw.x + raw.width.max(0.0));
    let top = unit(raw.y);
    let bottom = unit(raw.y + raw.height.max(0.0));
    CursorSelection {
        x: if rtl { 1.0 - right } else { left },
        y: top,
        width: (right - left).max(0.0),
        height: (bottom - top).max(0.0),
    }
}

/// Add a pointer-transparent overlay over app-supplied content.
pub fn live_cursors<M>(props: impl IntoValue<LiveCursorsProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let props_now = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let cursors = Computed::new(move || {
            data.with(|p| p.cursors.iter().filter(|c| !c.member.you).cloned().collect::<Vec<_>>())
        });
        let ids = move || {
            cursors.with(|all| {
                let mut seen = std::collections::BTreeSet::new();
                all.iter()
                    .rev()
                    .filter(|c| seen.insert(c.member.id.as_str()))
                    .map(|c| c.member.id.clone())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            })
        };
        let latest = Rc::new(Cell::new(None::<CursorPosition>));
        let timer = Rc::new(Cell::new(None));
        let cancel = timer.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cancel.take() {
                clock::cancel(id);
            }
        });
        let (position, schedule) = (latest, timer);
        let report = move |next| {
            if position.replace(next) == next || schedule.get().is_some() {
                return;
            }
            let (position, schedule_again) = (position.clone(), schedule.clone());
            schedule.set(Some(clock::after(Duration::from_millis(16), move || {
                schedule_again.set(None);
                if let Some(cb) = props_now.now(|p| p.on_cursor_move.clone()) {
                    cb.call(position.get());
                }
            })));
        };
        let report_out = report.clone();
        let c = crate::use_chatcn();
        div()
            .position(Position::Relative)
            .named("live-cursors")
            .on_pointer_move(move |event| {
                if event.bounds.width <= 0.0 || event.bounds.height <= 0.0 {
                    return;
                }
                let x = unit((event.x - event.bounds.x) / event.bounds.width);
                let y = unit((event.y - event.bounds.y) / event.bounds.height);
                report(Some(CursorPosition {
                    x: if data.with_untracked(|p| p.right_to_left) {
                        1.0 - x
                    } else {
                        x
                    },
                    y,
                }));
            })
            .on_hover(move |inside| {
                if !inside {
                    report_out(None);
                }
            })
            .child(children)
            .child(
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .overflow(Overflow::Hidden)
                    .pass_through()
                    .aria_hidden(true)
                    .child(each(ids, Clone::clone, move |item_row| {
                        let item = cursor_for(cursors, item_row.key());
                        let index_number = move || item_row.index();
                        let ink = move || {
                            item.with(|cursor| {
                                cursor.color.unwrap_or_else(|| {
                                    let palette = c.shadcn().colors();
                                    palette
                                        .chart
                                        .get(index_number().checked_rem(palette.chart.len()).unwrap_or(0))
                                        .copied()
                                        .unwrap_or_else(|| c.get().accent)
                                })
                            })
                        };
                        let data_rtl = move || data.with(|p| p.right_to_left);
                        let selection = move || {
                            item.with(|cursor| clipped_selection(cursor.selection.unwrap_or_default(), data_rtl()))
                        };
                        let x = move || {
                            item.with(|cursor| {
                                let x = unit(cursor.position.x);
                                if data_rtl() { 1.0 - x } else { x }
                            })
                        };
                        let y = move || item.with(|cursor| unit(cursor.position.y));
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .pass_through()
                            .child(show(
                                move || item.with(|c| c.selection.is_some()),
                                move || {
                                    div()
                                        .named("live-cursors-selection")
                                        .position(Position::Absolute)
                                        .pass_through()
                                        .left(move || Length::Fraction(selection().x))
                                        .top(move || Length::Fraction(selection().y))
                                        .width(move || Length::Fraction(selection().width))
                                        .height(move || Length::Fraction(selection().height))
                                        .background(move || ink().opacity(0.15))
                                        .border(1.0)
                                        .border_color(ink)
                                },
                            ))
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .inset(0.0)
                                    .pass_through()
                                    .translate_x(move || Calc::fraction(x()))
                                    .translate_y(move || Calc::fraction(y()))
                                    .when(!motion::reduced(), |d| {
                                        d.transition(Properties::TRANSFORM)
                                            .duration_ms(140.0)
                                            .ease(gui::motion::Easing::Linear)
                                    })
                                    .child(
                                        row(0.0)
                                            .named("live-cursors-pointer")
                                            .position(Position::Absolute)
                                            .pass_through()
                                            .left(move || if x() >= 1.0 { -13.0 } else { 0.0 })
                                            .top(move || if y() >= 1.0 { -15.0 } else { 0.0 })
                                            .opacity(move || if item.with(|c| c.idle) { 0.60 } else { 1.0 })
                                            .text_color(ink)
                                            .child(text_bound(move || {
                                                item.with(|c| {
                                                    let p = c.position;
                                                    if p.y < 0.0 {
                                                        "↑"
                                                    } else if p.y > 1.0 {
                                                        "↓"
                                                    } else if p.x < 0.0 {
                                                        if data_rtl() { "→" } else { "←" }
                                                    } else if p.x > 1.0 {
                                                        if data_rtl() { "←" } else { "→" }
                                                    } else if c.member.agent {
                                                        "▣"
                                                    } else {
                                                        "➤"
                                                    }
                                                    .to_owned()
                                                })
                                            })),
                                    )
                                    .child(show(
                                        move || data.with(|p| p.show_labels) && item.with(|c| !c.idle),
                                        move || {
                                            column(2.0)
                                                .named("live-cursors-label")
                                                .position(Position::Absolute)
                                                .pass_through()
                                                .translate_x(move || Calc::fraction(if x() > 0.6 { -1.0 } else { 0.0 }))
                                                .translate_y(move || {
                                                    Calc::fraction(if y() > 0.75 { -1.0 } else { 0.0 })
                                                })
                                                .margin_left(move || if x() > 0.6 { -4.0 } else { 8.0 })
                                                .margin_top(move || if y() > 0.75 { -4.0 } else { 14.0 })
                                                .padding_x(6.0)
                                                .padding_y(3.0)
                                                .max_width(148.0)
                                                .radius(move || c.get().radius.sm)
                                                .background(move || c.get().card)
                                                .border(1.0)
                                                .border_color(ink)
                                                .text_size(12.0)
                                                .animation(motion::enter(0.15))
                                                .child(
                                                    text_bound(move || {
                                                        item.with(|c| {
                                                            c.activity.as_ref().map_or_else(
                                                                || c.member.name.clone(),
                                                                |work| format!("{} · {work}", c.member.name),
                                                            )
                                                        })
                                                    })
                                                    .font_family(
                                                        move || {
                                                            if item.with(|c| c.member.agent) {
                                                                c.mono()
                                                            } else {
                                                                c.shadcn().font(shadcn::design::FontRole::Sans)
                                                            }
                                                        },
                                                    ),
                                                )
                                                .child(dynamic_view(
                                                    move || item.with(|c| c.message.clone()),
                                                    move |message| {
                                                        message.as_ref().map(|text| {
                                                            gui::text(text.clone()).animation(motion::fade_in(0.15))
                                                        })
                                                    },
                                                ))
                                        },
                                    )),
                            )
                    })),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .size(1.0)
                    .overflow(Overflow::Hidden)
                    .opacity(0.0)
                    .pass_through()
                    .role(Role::List)
                    .child(each(ids, Clone::clone, move |item| {
                        let item = cursor_for(cursors, item.key());
                        row(0.0).role(Role::ListItem).child(text_bound(move || {
                            item.with(|cursor| {
                                data.with(|p| {
                                    let mut words = cursor.member.name.clone();
                                    if offscreen(cursor.position) {
                                        words.push_str(&format!(" {}", p.labels.offscreen));
                                    }
                                    if cursor.member.agent {
                                        words.push_str(&format!(", {}", p.labels.agent));
                                    }
                                    if let Some(activity) = &cursor.activity {
                                        words.push_str(&format!(", {activity}"));
                                    }
                                    if let Some(message) = &cursor.message {
                                        words.push_str(&format!(": {message}"));
                                    }
                                    words
                                })
                            })
                        }))
                    })),
            )
    })
    .into_element()
}

fn cursor_for(cursors: Computed<Vec<LiveCursor>>, id: String) -> Computed<LiveCursor> {
    Computed::new(move || {
        cursors.with(|all| {
            all.iter()
                .rev()
                .find(|cursor| cursor.member.id == id)
                .cloned()
                .unwrap_or_default()
        })
    })
}
