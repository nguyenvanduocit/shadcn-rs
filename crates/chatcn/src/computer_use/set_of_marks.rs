//! Numbered boxes over every element the agent extracted from a page, the way the model sees it, with a list
//! that spotlights one and the mark the model chose.

use std::collections::HashMap;

use gui::access::NodeRef;
use gui::component::{
    each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, Signal, div, text, text_bound};

use super::parts::{col, panel, row};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// One element the agent's extraction found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    /// Stable id.
    pub id: String,
    /// Left edge, a fraction of the screen's width.
    pub x: f32,
    /// Top edge, a fraction of the screen's height.
    pub y: f32,
    /// Width, a fraction of the screen's width.
    pub w: f32,
    /// Height, a fraction of the screen's height.
    pub h: f32,
    /// Its accessible role (`button`, `link`).
    pub role: String,
    /// Its accessible name.
    pub name: String,
    /// The selector the agent would use.
    pub selector: Option<String>,
}

impl Mark {
    /// A mark `id` of `role` named `name` at the box `(x, y, w, h)`.
    #[must_use]
    pub fn new(id: impl Into<String>, role: impl Into<String>, name: impl Into<String>, at: [f32; 4]) -> Self {
        let [x, y, w, h] = at;
        Self {
            id: id.into(),
            x,
            y,
            w,
            h,
            role: role.into(),
            name: name.into(),
            selector: None,
        }
    }
}

// A mark is compared field by field; a box with a NaN edge only counts as changed on every commit (the row's
// bindings rerun), never as a wrong match.
impl Eq for Mark {}

/// Whether the page has been read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarksStatus {
    /// The marks are in.
    #[default]
    Ready,
    /// The page is being labelled.
    Loading,
    /// The page could not be read.
    Error,
}

/// Where the mark list goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarksList {
    /// Beside the screen.
    #[default]
    Side,
    /// No list.
    None,
}

/// The marks' props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SetOfMarksProps {
    /// The marks in reading order; their numbers follow it.
    pub marks: Vec<Mark>,
    /// The page under them.
    pub screen: Option<super::Screen>,
    /// The mark the model picked.
    pub chosen: Option<String>,
    /// Ready, labelling or unreadable.
    pub status: MarksStatus,
    /// The list beside the screen, or none.
    pub list: MarksList,
    /// What the model was asked to do.
    pub task: Option<String>,
    /// The heading.
    pub title: String,
    /// Hears a mark chosen from the list or the screen.
    pub on_choose: Option<Callback<String>>,
}

impl Default for SetOfMarksProps {
    fn default() -> Self {
        Self {
            marks: Vec::new(),
            screen: None,
            chosen: None,
            status: MarksStatus::Ready,
            list: MarksList::Side,
            task: None,
            title: "What the model sees".to_owned(),
            on_choose: None,
        }
    }
}

impl SetOfMarksProps {
    setters!(
        marks: Vec<Mark>,
        screen: Option<super::Screen>,
        chosen: Option<String>,
        status: MarksStatus,
        list: MarksList,
        task: Option<String>,
        title: String
    );

    /// Hear the mark chosen.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_choose = Some(Callback::new(f));
        self
    }
}

/// The time between boxes drawn in reading order, milliseconds.
pub const STAGGER_MS: f32 = 18.0;
/// The chosen mark's corners closing in, milliseconds.
pub const CHOSEN_MS: f32 = 240.0;

/// A builder for the marks.
#[must_use]
pub struct SetOfMarks {
    props: Value<SetOfMarksProps>,
    visible: Bind<bool>,
}

/// Numbered boxes over `props.screen`.
pub fn set_of_marks<M>(props: impl IntoValue<SetOfMarksProps, M>) -> SetOfMarks {
    SetOfMarks {
        props: props.into_value(),
        visible: Bind::default().with_default(true),
    }
}

impl SetOfMarks {
    bind_setters!(visible: bool, visible_model, visible, default_visible, on_visible_change);
}

fn box_pct(v: f32) -> Length {
    pct(if v.is_finite() { v.clamp(0.0, 1.0) * 100.0 } else { 0.0 })
}

impl IntoElement for SetOfMarks {
    fn into_element(self) -> Element {
        let Self { props, visible } = self;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let visible = use_model(visible);
            let shown =
                Computed::new(move || visible.get().unwrap_or(true) && data.with(|p| p.status == MarksStatus::Ready));
            let spot = Signal::new(None::<String>);
            // Boxes drawn by a pointer turn-on come in reading order; the keyboard shows them at once.
            let stagger = Signal::new(false);
            let ids = Computed::new(move || data.with(|p| p.marks.iter().map(|m| m.id.clone()).collect::<Vec<_>>()));
            let refs = Signal::new(
                ids.get_untracked()
                    .into_iter()
                    .map(|id| (id, NodeRef::new()))
                    .collect::<HashMap<_, _>>(),
            );
            let _refs = gui::watch(
                move || ids.get(),
                move |ids, _| {
                    refs.update(|refs| {
                        refs.retain(|id, _| ids.contains(id));
                        for id in ids {
                            refs.entry(id.clone()).or_insert_with(NodeRef::new);
                        }
                    });
                    spot.update(|s| {
                        if s.as_ref().is_some_and(|id| !ids.contains(id)) {
                            *s = None;
                        }
                    });
                },
            );
            // Hidden, loading or unreadable marks are not there to choose.
            let choose = move |id: String| {
                if !shown.get_untracked() {
                    return;
                }
                let f = gui::untrack(|| read(&live).on_choose);
                if let Some(f) = f {
                    f.call(id);
                }
            };
            let toggle = move |by_pointer: bool| {
                stagger.set(by_pointer);
                visible.set(!visible.get_untracked().unwrap_or(true));
            };
            let move_spot = move |to: &dyn Fn(Option<usize>, usize) -> usize| {
                let ids = ids.get_untracked();
                if ids.is_empty() {
                    return;
                }
                let at = spot.with_untracked(|s| s.as_ref().and_then(|id| ids.iter().position(|i| i == id)));
                let next = to(at, ids.len()).min(ids.len().saturating_sub(1));
                spot.set(ids.get(next).cloned());
            };
            let choose_key = choose.clone();
            let keys = move |e: &gui::KeyEvent| {
                let moves = [
                    NamedKey::ArrowDown,
                    NamedKey::ArrowUp,
                    NamedKey::Home,
                    NamedKey::End,
                    NamedKey::Enter,
                ]
                .into_iter()
                .any(|k| e.is(k))
                    || e.text.as_deref() == Some(" ");
                // The spotlight walks only marks that are there to see; M still turns them back on.
                if moves && !shown.get_untracked() {
                    return false;
                }
                if e.is(NamedKey::ArrowDown) {
                    move_spot(&|at, _| at.map_or(0, |i| i.saturating_add(1)));
                } else if e.is(NamedKey::ArrowUp) {
                    move_spot(&|at, n| at.map_or(n.saturating_sub(1), |i| i.saturating_sub(1)));
                } else if e.is(NamedKey::Home) {
                    move_spot(&|_, _| 0);
                } else if e.is(NamedKey::End) {
                    move_spot(&|_, n| n.saturating_sub(1));
                } else if e.is(NamedKey::Escape) {
                    if spot.get_untracked().is_none() {
                        return false;
                    }
                    spot.set(None);
                } else if e.is(NamedKey::Enter) || e.text.as_deref() == Some(" ") {
                    match spot.get_untracked() {
                        Some(id) => choose_key(id),
                        None => return false,
                    }
                } else if e.text.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("m"))
                    && !e.modifiers.control
                    && !e.modifiers.command
                    && !e.modifiers.alt
                {
                    toggle(false);
                } else {
                    return false;
                }
                true
            };
            let choose_box = choose.clone();
            panel(c, "set-of-marks")
                .on_key_down(keys)
                .child(
                    col(6.0)
                        .padding(14.0)
                        .border_bottom(1.0)
                        .border_color(move || Some(c.get().border))
                        .child(
                            row(8.0)
                                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                                .child(
                                    text_bound(move || {
                                        data.with(|p| match p.status {
                                            MarksStatus::Ready => format!("{} elements", p.marks.len()),
                                            MarksStatus::Loading => "Labeling".to_owned(),
                                            MarksStatus::Error => "Unreadable".to_owned(),
                                        })
                                    })
                                    .text_color(move || c.get().fg_muted),
                                )
                                .child(div().flex_grow(1.0))
                                .child(
                                    shadcn::switch()
                                        .checked(move || visible.get().unwrap_or(true))
                                        .on_change(Callback::new(move |on: bool| {
                                            stagger.set(true);
                                            visible.set(on);
                                        }))
                                        .class(|d| {
                                            d.named("set-of-marks-toggle")
                                                .aria_label("Show marks")
                                                .aria_description("Shortcut: M")
                                        }),
                                )
                                .child(text("Show marks").text_color(move || c.get().fg_muted)),
                        )
                        .child(show(
                            move || data.with(|p| p.task.is_some()),
                            move || {
                                text_bound(move || {
                                    format!("Task: {}", data.with(|p| p.task.clone()).unwrap_or_default())
                                })
                                .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .min_width(0.0)
                        .child(
                            div()
                                .named("set-of-marks-screen")
                                .position(Position::Relative)
                                .flex_grow(3.0)
                                .flex_basis(Length::Px(320.0))
                                .aspect_ratio(1.6)
                                .overflow(Overflow::Hidden)
                                .on_hover(move |on| {
                                    if !on {
                                        spot.set(None);
                                    }
                                })
                                .child(gui::component::dynamic_view(
                                    move || data.with(|p| p.screen.clone()),
                                    |screen| match screen {
                                        Some(s) => div().size(pct(100.0)).child(s.render()),
                                        None => div().size(pct(100.0)),
                                    },
                                ))
                                .child(show(
                                    move || shown.get(),
                                    move || {
                                        let choose_box = choose_box.clone();
                                        div()
                                            .position(Position::Absolute)
                                            .inset(Edges::all(Length::Px(0.0)))
                                            .child(each(
                                                move || data.with(|p| p.marks.clone()),
                                                |m: &Mark| m.id.clone(),
                                                move |item| {
                                                    let choose_box = choose_box.clone();
                                                    let id = item.key();
                                                    mark_box(c, data, item, spot, stagger, id, choose_box)
                                                },
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || data.with(|p| p.status != MarksStatus::Ready),
                                    move || {
                                        div()
                                            .named("set-of-marks-status")
                                            .role(Role::Status)
                                            .position(Position::Absolute)
                                            .inset(Edges::all(Length::Px(0.0)))
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Center)
                                            .background(move || Some(c.get().scrim))
                                            .child(
                                                text_bound(move || {
                                                    if data.with(|p| p.status == MarksStatus::Loading) {
                                                        "Labeling the page…".to_owned()
                                                    } else {
                                                        "This page could not be read".to_owned()
                                                    }
                                                })
                                                .padding_x(12.0)
                                                .padding_y(6.0)
                                                .radius(999.0)
                                                .background(move || Some(c.get().surface))
                                                .font_weight(500),
                                            )
                                    },
                                )),
                        )
                        .child(show(
                            move || data.with(|p| p.list == MarksList::Side),
                            move || list(c, data, spot, refs, choose.clone()),
                        )),
                )
        })
        .into_element()
    }
}

fn mark_box(
    c: ChatcnHandle,
    data: Computed<SetOfMarksProps>,
    item: gui::component::Row<Mark, String>,
    spot: Signal<Option<String>>,
    stagger: Signal<bool>,
    id: String,
    choose: impl Fn(String) + Clone + 'static,
) -> gui::Div {
    let chosen_id = id.clone();
    let chosen = Computed::new(move || data.with(|p| p.chosen.as_deref() == Some(chosen_id.as_str())));
    let lit_id = id.clone();
    let washed = move || spot.with(|s| s.as_ref().is_some_and(|s| *s != lit_id));
    let hover_id = id.clone();
    let delay = if stagger.get_untracked() {
        STAGGER_MS * f32::from(u16::try_from(item.index()).unwrap_or(u16::MAX))
    } else {
        0.0
    };
    let number = move || item.index().saturating_add(1).to_string();
    div()
        .named("set-of-marks-box")
        .position(Position::Absolute)
        .left(move || box_pct(item.with_item(|m| m.x)))
        .top(move || box_pct(item.with_item(|m| m.y)))
        .width(move || box_pct(item.with_item(|m| m.w)))
        .height(move || box_pct(item.with_item(|m| m.h)))
        .aria_hidden(true)
        .border(move || if chosen.get() { 2.0 } else { 1.0 })
        .border_color(move || {
            Some(if chosen.get() {
                c.get().primary
            } else {
                c.get().fg_muted
            })
        })
        .radius(3.0)
        .opacity(move || if washed() { 0.2 } else { 1.0 })
        .transition(Properties::OPACITY)
        .duration_ms(motion::FAST * 1000.0)
        .animation(motion::fade_in(motion::FAST))
        .delay_ms(delay)
        .on_hover(move |on| {
            if on {
                spot.set(Some(hover_id.clone()));
            }
        })
        .on_click(move |_| choose(id.clone()))
        .child(show(
            move || chosen.get(),
            move || {
                let from = gui::motion::Pose::default().scale(Some(1.25)).opacity(Some(0.0));
                let from = if gui::environment::reduced_motion() {
                    gui::motion::Pose::default().opacity(Some(0.0))
                } else {
                    from
                };
                div()
                    .named("set-of-marks-chosen")
                    .position(Position::Absolute)
                    .inset(Edges::all(Length::Px(-5.0)))
                    .border(2.0)
                    .radius(4.0)
                    .border_color(move || Some(c.get().primary))
                    .animation(gui::Animation::new(
                        vec![gui::motion::Keyframe::new(0.0, from)],
                        CHOSEN_MS / 1000.0,
                        motion::EASE_OUT,
                    ))
            },
        ))
        .child(
            text_bound(number)
                .position(Position::Absolute)
                .left(Length::Px(-1.0))
                .top(Length::Px(-15.0))
                .padding_x(3.0)
                .radius(2.0)
                .text_size(9.0)
                .font_weight(700)
                .tabular_nums(true)
                .background(move || {
                    Some(if chosen.get() {
                        c.get().primary
                    } else {
                        c.get().fg_muted
                    })
                })
                .text_color(move || if chosen.get() { c.get().primary_fg } else { c.get().bg }),
        )
}

fn list(
    c: ChatcnHandle,
    data: Computed<SetOfMarksProps>,
    spot: Signal<Option<String>>,
    refs: Signal<HashMap<String, NodeRef>>,
    choose: impl Fn(String) + Clone + 'static,
) -> gui::Div {
    let chosen = Computed::new(move || {
        data.with(|p| {
            let id = p.chosen.as_ref()?;
            let i = p.marks.iter().position(|m| &m.id == id)?;
            p.marks.get(i).map(|m| (i.saturating_add(1), m.name.clone()))
        })
    });
    col(0.0)
        .flex_grow(1.0)
        .flex_basis(Length::Px(200.0))
        .border_left(1.0)
        .border_color(move || Some(c.get().border))
        .child(show(
            move || chosen.with(Option::is_some),
            move || {
                row(8.0)
                    .named("set-of-marks-chose")
                    .padding(12.0)
                    .border_bottom(1.0)
                    .border_color(move || Some(c.get().border))
                    .child(text("Chose").text_color(move || c.get().fg_muted))
                    .child(
                        text_bound(move || chosen.get().map(|(n, _)| n.to_string()).unwrap_or_default())
                            .padding_x(4.0)
                            .radius(3.0)
                            .text_size(10.0)
                            .font_weight(700)
                            .background(move || Some(c.get().fg))
                            .text_color(move || c.get().bg),
                    )
                    .child(text_bound(move || chosen.get().map(|(_, n)| n).unwrap_or_default()).font_weight(600))
            },
        ))
        .child(
            col(0.0)
                .named("set-of-marks-list")
                .role(Role::ListBox)
                .aria_label("Marks")
                .focusable()
                .padding(6.0)
                .max_height(Length::Px(320.0))
                .overflow_y(Overflow::Scroll)
                .active_descendant(move || {
                    let id = spot.get()?;
                    refs.with(|r| r.get(&id).copied())
                })
                .child(each(
                    move || data.with(|p| p.marks.clone()),
                    |m: &Mark| m.id.clone(),
                    move |item| {
                        let id = item.key();
                        let (ref_id, lit_id, hover_id, pick_id) = (id.clone(), id.clone(), id.clone(), id);
                        let lit = move || spot.with(|s| s.as_deref() == Some(lit_id.as_str()));
                        let lit_bg = lit.clone();
                        let choose = choose.clone();
                        row(10.0)
                            .named("set-of-marks-item")
                            .role(Role::ListBoxOption)
                            .node_ref(move || refs.with(|r| r.get(&ref_id).copied()))
                            .aria_label(move || item.with_item(|m| format!("{}, {}", m.name, m.role)))
                            .aria_selected(move || Some(lit()))
                            .padding_x(8.0)
                            .height(30.0)
                            .radius(move || c.get().radius.md)
                            .background(move || lit_bg().then(|| c.get().fill))
                            .on_hover(move |on| {
                                if on {
                                    spot.set(Some(hover_id.clone()));
                                }
                            })
                            .on_click(move |_| choose(pick_id.clone()))
                            .child(
                                text_bound(move || item.index().saturating_add(1).to_string())
                                    .min_width(Length::Px(18.0))
                                    .text_align(TextAlign::Center)
                                    .radius(3.0)
                                    .text_size(10.0)
                                    .font_weight(700)
                                    .tabular_nums(true)
                                    .background(move || Some(c.get().fill_active)),
                            )
                            .child(
                                text_bound(move || item.with_item(|m| m.name.clone()))
                                    .flex_grow(1.0)
                                    .truncate(true),
                            )
                            .child(
                                text_bound(move || item.with_item(|m| m.role.clone()))
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle),
                            )
                    },
                )),
        )
}
