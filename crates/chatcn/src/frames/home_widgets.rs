//! Home and lock-screen widget compositions and bound progress figures.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, each, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, Role, div, text, text_bound};
/// A widget footprint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HomeWidgetSize {
    /// Two by two cells.
    #[default]
    Small,
    /// Four by two.
    Medium,
    /// Four by four.
    Large,
    /// Inline text.
    Inline,
    /// Circular lock slot.
    Circular,
    /// Two lock slots.
    Rectangular,
}
impl HomeWidgetSize {
    fn span(self) -> (usize, usize) {
        match self {
            Self::Small => (2, 2),
            Self::Medium => (4, 2),
            Self::Large => (4, 4),
            _ => (1, 1),
        }
    }
    fn size(self) -> (f32, f32) {
        match self {
            Self::Small => (155.0, 155.0),
            Self::Medium => (345.0, 155.0),
            Self::Large => (345.0, 345.0),
            Self::Inline => (0.0, 24.0),
            Self::Circular => (72.0, 72.0),
            Self::Rectangular => (160.0, 72.0),
        }
    }
    fn lock(self) -> bool {
        matches!(self, Self::Inline | Self::Circular | Self::Rectangular)
    }
}
/// Home card treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HomeWidgetTone {
    /// Normal system surface.
    #[default]
    Standard,
    /// Subdued tint.
    Tinted,
}
/// A widget on the launcher grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeWidgetPlacement {
    /// Stable identity.
    pub id: String,
    /// Footprint.
    pub size: HomeWidgetSize,
    /// Card tone.
    pub tone: HomeWidgetTone,
    /// Spoken name.
    pub label: String,
    /// Optional preferred zero-based column.
    pub col: Option<usize>,
    /// Optional preferred zero-based row.
    pub row: Option<usize>,
    /// Live widget content.
    pub content: FrameSlot,
}
/// Configuration for HomeScreen.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HomeScreenProps {
    /// The widgets.
    pub widgets: Vec<HomeWidgetPlacement>,
    /// The apps.
    pub apps: Vec<FrameSlot>,
    /// The dock.
    pub dock: Vec<FrameSlot>,
    /// The search.
    pub search: bool,
    /// The rows.
    pub rows: usize,
}
impl Default for HomeScreenProps {
    fn default() -> Self {
        Self {
            widgets: Default::default(),
            apps: Default::default(),
            dock: Default::default(),
            search: true,
            rows: 6,
        }
    }
}
impl HomeScreenProps {
    setters!(widgets: Vec<HomeWidgetPlacement>, apps: Vec<FrameSlot>, dock: Vec<FrameSlot>, search: bool, rows: usize);
}

/// Configuration for LockScreen.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LockScreenProps {
    /// The date.
    pub date: String,
    /// The time.
    pub time: String,
    /// The inline.
    pub inline: Option<FrameSlot>,
    /// The widgets.
    pub widgets: Vec<FrameSlot>,
    /// The controls.
    pub controls: bool,
}
impl Default for LockScreenProps {
    fn default() -> Self {
        Self {
            date: "Thursday, October 29".into(),
            time: "9:41".into(),
            inline: Default::default(),
            widgets: Default::default(),
            controls: true,
        }
    }
}
impl LockScreenProps {
    setters!(date: String, time: String, inline: Option<FrameSlot>, widgets: Vec<FrameSlot>, controls: bool);
}

/// Style a widget or a lock-screen slot.
pub fn home_widget(
    size: HomeWidgetSize,
    tone: HomeWidgetTone,
    label: impl Into<String>,
    announce: bool,
    content: impl IntoElement,
) -> Div {
    let c = use_chatcn();
    let (w, h) = size.size();
    col(5.0)
        .named("home-widget")
        .height(h)
        .when(w > 0.0, |d| d.width(w))
        .role(if announce { Role::Status } else { Role::Group })
        .aria_label(Some(label.into()))
        .padding(if size.lock() { 2.0 } else { 16.0 })
        .overflow(Overflow::Hidden)
        .when(!size.lock(), |d| {
            d.radius(24.0).background(move || {
                if tone == HomeWidgetTone::Tinted {
                    c.get().fill_active
                } else {
                    c.get().card
                }
            })
        })
        .child(content)
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placement {
    widget: HomeWidgetPlacement,
    x: usize,
    y: usize,
}
fn placements(widgets: &[HomeWidgetPlacement], rows: usize) -> (Vec<Placement>, Vec<(usize, usize)>) {
    let mut used = std::collections::BTreeSet::new();
    let mut output = Vec::new();
    for widget in widgets {
        let (w, h) = widget.size.span();
        let fits = |x: usize, y: usize| {
            x.saturating_add(w) <= 4
                && y.saturating_add(h) <= rows
                && (y..y.saturating_add(h)).all(|r| (x..x.saturating_add(w)).all(|c| !used.contains(&(c, r))))
        };
        let preferred = widget.col.zip(widget.row).filter(|&(x, y)| fits(x, y));
        let place = preferred.or_else(|| {
            (0..rows)
                .flat_map(|r| (0..4).map(move |c| (c, r)))
                .find(|&(x, y)| fits(x, y))
        });
        if let Some((x, y)) = place {
            used.extend((y..y.saturating_add(h)).flat_map(|r| (x..x.saturating_add(w)).map(move |c| (c, r))));
            output.push(Placement {
                widget: widget.clone(),
                x,
                y,
            });
        }
    }
    let free = (0..rows)
        .flat_map(|r| (0..4).map(move |c| (c, r)))
        .filter(|cell| !used.contains(cell))
        .collect();
    (output, free)
}
fn grid_px(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX)) * 95.0
}
/// Place widgets without overlap and fill remaining cells with decorative app icons.
pub fn home_screen<M>(props: impl IntoValue<HomeScreenProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let arranged = Computed::new(move || data.with(|p| placements(&p.widgets, p.rows.min(20))));
        let safe = inset();
        let c = use_chatcn();
        col(8.0)
            .named("home-screen")
            .height(pct(100.0))
            .padding_x(24.0)
            .padding_top(move || safe().top + 10.0)
            .padding_bottom(move || safe().bottom + 8.0)
            .background(move || c.get().inset)
            .child(
                div()
                    .position(Position::Relative)
                    .flex_grow(1.0)
                    .min_height(0.0)
                    .overflow(Overflow::Scroll)
                    .child(div().height(move || grid_px(data.with(|p| p.rows.min(20))).max(35.0) - 35.0))
                    .child(each(
                        move || arranged.with(|p| p.0.clone()),
                        |w| w.widget.id.clone(),
                        move |item| {
                            div()
                                .position(Position::Absolute)
                                .left(move || grid_px(item.with_item(|i| i.x)))
                                .top(move || grid_px(item.with_item(|i| i.y)))
                                .child(dynamic_view(
                                    move || item.with_item(|p| p.widget.clone()),
                                    move |widget| {
                                        home_widget(
                                            widget.size,
                                            widget.tone,
                                            widget.label.clone(),
                                            false,
                                            widget.content.render(),
                                        )
                                    },
                                ))
                        },
                    ))
                    .child(each(
                        move || {
                            arranged.with(|p| {
                                p.1.iter()
                                    .copied()
                                    .take(data.with(|d| d.apps.len()))
                                    .enumerate()
                                    .map(|(i, cell)| (i, cell))
                                    .collect()
                            })
                        },
                        |entry: &(usize, (usize, usize))| entry.0,
                        move |item| {
                            div()
                                .position(Position::Absolute)
                                .left(move || grid_px(item.with_item(|e| e.1.0)))
                                .top(move || grid_px(item.with_item(|e| e.1.1)))
                                .size(60.0)
                                .radius(14.0)
                                .aria_hidden(true)
                                .background(move || c.get().fill_active)
                                .child(slot(move || {
                                    item.with_item(|e| data.with(|p| p.apps.get(e.0).cloned()))
                                }))
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.search),
                move || muted(|| "⌕ Search".into()).align_self(Align::Center),
            ))
            .child(dynamic_view(
                move || data.with(|p| p.dock.clone()),
                move |items| {
                    row(10.0)
                        .justify_content(Justify::Center)
                        .padding(8.0)
                        .radius(40.0)
                        .background(move || c.get().fill_active)
                        .aria_hidden(true)
                        .children(items.iter().map(FrameSlot::render))
                },
            ))
    })
    .into_element()
}
/// A clock and up to four slots on a lock screen.
pub fn lock_screen<M>(props: impl IntoValue<LockScreenProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let safe = inset();
        let c = use_chatcn();
        col(12.0)
            .named("lock-screen")
            .height(pct(100.0))
            .align_items(Align::Center)
            .padding_top(move || safe().top + 42.0)
            .padding_bottom(move || safe().bottom + 10.0)
            .background(move || c.get().inset)
            .child(
                row(5.0)
                    .child(text_bound(move || data.with(|p| p.date.clone())).text_size(17.0))
                    .child(slot(move || data.with(|p| p.inline.clone()))),
            )
            .child(
                text_bound(move || data.with(|p| p.time.clone()))
                    .text_size(84.0)
                    .tabular_nums(true),
            )
            .child(dynamic_view(
                move || data.with(|p| p.widgets.iter().take(4).cloned().collect::<Vec<_>>()),
                move |widgets| row(16.0).children(widgets.iter().map(FrameSlot::render)),
            ))
            .child(div().flex_grow(1.0))
            .child(show(
                move || data.with(|p| p.controls),
                move || {
                    row(0.0)
                        .width(pct(80.0))
                        .justify_content(Justify::Between)
                        .aria_hidden(true)
                        .child(panel(0.0).radius(24.0).child(text("◉")))
                        .child(panel(0.0).radius(24.0).child(text("▣")))
                },
            ))
    })
    .into_element()
}
/// A labeled completion gauge with a stable footprint.
pub fn widget_gauge(
    value: impl Fn() -> f32 + Copy + 'static,
    label: impl Into<String>,
    size: f32,
    stroke: f32,
    caption: impl Into<String>,
) -> Div {
    let c = use_chatcn();
    col(3.0)
        .named("widget-gauge")
        .size(size)
        .justify_content(Justify::Center)
        .align_items(Align::Center)
        .position(Position::Relative)
        .child(dynamic_view(
            move || {
                (
                    (unit(value() / 100.0) * 100.0).round().to_bits(),
                    c.get().accent.to_rgba8(),
                    c.get().border.to_rgba8(),
                )
            },
            move |(bits, _, _)| {
                let share = f32::from_bits(*bits) / 100.0;
                let width = positive(stroke).min(size / 2.0);
                let center = size / 2.0;
                let radius = (size - width) / 2.0;
                let colors = gui::untrack(|| c.get());
                let mut figures = vec![gui::Path::circle(center, center, radius).stroke(colors.border, width)];
                if share > 0.0 {
                    figures.push(
                        crate::agents::parts::arc(center, center, radius, 0.0, share).stroke(colors.accent, width),
                    );
                }
                gui::figures(figures)
                    .position(Position::Absolute)
                    .inset(0.0)
                    .size(size)
                    .aria_hidden(true)
                    .pass_through()
            },
        ))
        .role(Role::ProgressIndicator)
        .aria_label(Some(label.into()))
        .aria_value_range(move || {
            gui::ValueRange::default()
                .min(0.0)
                .max(100.0)
                .now(Some(f64::from(unit(value() / 100.0) * 100.0)))
        })
        .child(
            text_bound(move || {
                if value() >= 100.0 {
                    "✓".into()
                } else {
                    format!("{:.0}%", unit(value() / 100.0) * 100.0)
                }
            })
            .tabular_nums(true),
        )
        .child(text(caption).text_size(10.0))
}
/// Progress in a multi-step task.
pub fn widget_progress(
    title: impl Into<String>,
    step: impl Fn() -> (u32, u32) + Copy + 'static,
    detail: impl Fn() -> String + 'static,
    value: Option<gui::Derive<(), f32>>,
    children: impl IntoElement,
) -> Div {
    let c = use_chatcn();
    let fill = move || {
        value.as_ref().map_or_else(
            || {
                let (done, total) = step();
                let total = f32::from(u16::try_from(total).unwrap_or(u16::MAX));
                f32::from(u16::try_from(done).unwrap_or(u16::MAX)) / total.max(1.0)
            },
            |value| value.call(()),
        )
    };
    col(5.0)
        .named("widget-progress")
        .child(text(title).font_weight(600))
        .child(children)
        .child(
            muted(move || {
                let (n, total) = step();
                format!("Step {n} of {total}")
            })
            .tabular_nums(true),
        )
        .child(muted(detail))
        .child(
            div()
                .height(4.0)
                .role(Role::ProgressIndicator)
                .aria_label("Task progress")
                .radius(2.0)
                .background(move || c.get().fill)
                .child(
                    div()
                        .height(4.0)
                        .width(move || Length::Fraction(unit(fill())))
                        .radius(2.0)
                        .background(move || c.get().accent),
                ),
        )
}
/// A checklist with a stable completed prefix.
pub fn widget_list(items: Vec<(String, String)>, done: impl Fn() -> usize + Copy + 'static) -> Div {
    col(6.0)
        .role(Role::List)
        .children(items.into_iter().enumerate().map(|(i, (id, label))| {
            row(7.0)
                .key(gui::key_of(&id))
                .role(Role::ListItem)
                .opacity(move || if i < done() { 0.55 } else { 1.0 })
                .child(text_bound(move || {
                    if i < done() {
                        "✓"
                    } else if i == done() {
                        "◐"
                    } else {
                        "○"
                    }
                    .into()
                }))
                .child(text(label))
        }))
}
/// Heading row for a widget.
pub fn widget_label(icon: impl IntoElement, label: impl Into<String>) -> Div {
    row(6.0).child(icon).child(text(label).font_weight(600))
}
/// Replace a widget line only when its identity changes.
pub fn widget_swap(id: impl Fn() -> String + 'static, render: impl Fn(&str) -> Div + 'static) -> Element {
    dynamic_view(id, move |id| render(id).animation(crate::motion::fade_in(0.15))).into_element()
}
