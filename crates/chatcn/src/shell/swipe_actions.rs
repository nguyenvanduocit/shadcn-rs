//! Reveal row actions with a swipe or an accessible menu.

use super::shell_parts::reactive;
use super::shell_parts::{col, control, row};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::read;
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, DragPhase, Signal};
use gui::{Element, IntoElement};

/// A row action available from gestures and the keyboard menu.
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeAction {
    /// Stable action id.
    pub id: String,
    /// Visible label.
    pub label: String,
    /// Prevent activation.
    pub disabled: bool,
    /// Called when the action runs.
    pub on_action: Callback<()>,
}
impl Eq for SwipeAction {}

/// Configuration for swipe actions.
#[non_exhaustive]
#[derive(Clone)]
pub struct SwipeActionsProps {
    /// Content that slides over the actions.
    pub children: Option<Element>,
    /// Actions revealed by a rightward swipe.
    pub leading: Value<Vec<SwipeAction>>,
    /// Actions revealed by a leftward swipe.
    pub trailing: Value<Vec<SwipeAction>>,
    /// Provide a keyboard action menu.
    pub menu: Value<bool>,
    /// Disable gestures and actions.
    pub disabled: Value<bool>,
    /// Keyboard menu label.
    pub more_label: Value<String>,
}

impl Default for SwipeActionsProps {
    fn default() -> Self {
        Self {
            children: None,
            leading: Value::Fixed(Vec::new()),
            trailing: Value::Fixed(Vec::new()),
            menu: Value::Fixed(true),
            disabled: Value::Fixed(false),
            more_label: Value::Fixed("More actions".into()),
        }
    }
}

impl SwipeActionsProps {
    setters!(children: Option<Element>);
    reactive!(leading: Vec<SwipeAction>, trailing: Vec<SwipeAction>, menu: bool, disabled: bool, more_label: String);
}

/// Reveal row actions with a swipe or an accessible menu.
pub fn swipe_actions(props: SwipeActionsProps) -> Element {
    component(move || {
        let offset = Signal::new(0.0_f32);
        let start = Signal::new(None::<f32>);
        let leading = props.leading;
        let trailing = props.trailing;
        let left = leading.clone();
        let right = trailing.clone();
        let menus_left = leading.clone();
        let menus_right = trailing.clone();
        let disabled = props.disabled;
        let can_menu = disabled.clone();
        let c = crate::use_chatcn();
        let shown = move || if offset.get() > 0.0 { read(&left) } else { read(&right) };
        let label = props.more_label;
        col(0.0)
            .named("swipe-actions")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .on_drag(move |e| {
                if read(&disabled) {
                    offset.set(0.0);
                    start.set(None);
                    return;
                }
                match e.phase {
                    DragPhase::Start => start.set((!e.on_control).then_some(e.x)),
                    DragPhase::Move => {
                        if let Some(x) = start.get_untracked() {
                            let dx = e.x - x;
                            let side = if dx >= 0.0 { &leading } else { &trailing };
                            if !read(side).is_empty() {
                                offset.set(dx.clamp(-e.bounds.width, e.bounds.width));
                            }
                        }
                    }
                    DragPhase::End => {
                        if let Some(x) = start.get_untracked() {
                            let dx = e.x - x;
                            let side = if dx > 0.0 { read(&leading) } else { read(&trailing) };
                            if dx.abs() > e.bounds.width * 0.55 {
                                if let Some(a) = if dx > 0.0 { side.first() } else { side.last() }
                                    && !a.disabled
                                {
                                    a.on_action.call(());
                                }
                                offset.set(0.0);
                            } else {
                                offset.set(if dx.abs() > 40.0 && !side.is_empty() {
                                    dx.signum() * 96.0
                                } else {
                                    0.0
                                });
                            }
                        }
                        start.set(None);
                    }
                    DragPhase::Cancel => {
                        offset.set(0.0);
                        start.set(None);
                    }
                }
            })
            .child(show(
                move || offset.get() != 0.0,
                move || {
                    row(4.0)
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .left(move || {
                            if offset.get() > 0.0 {
                                Length::Px(0.0)
                            } else {
                                Length::Auto
                            }
                        })
                        .right(move || {
                            if offset.get() < 0.0 {
                                Length::Px(0.0)
                            } else {
                                Length::Auto
                            }
                        })
                        .child(each(
                            shown.clone(),
                            |a| a.id.clone(),
                            move |item| {
                                control("swipe-actions-action", move || item.with_item(|a| a.label.clone()))
                                    .disabled(move || item.with_item(|a| a.disabled))
                                    .on_click(move |_| {
                                        offset.set(0.0);
                                        let callback = item.with_item(|a| a.on_action.clone());
                                        callback.call(());
                                    })
                            },
                        ))
                },
            ))
            .child(
                row(4.0)
                    .position(Position::Relative)
                    .left(move || offset.get())
                    .background(move || c.get().card)
                    .children(props.children)
                    .child(show(
                        move || read(&props.menu) && !read(&can_menu),
                        move || {
                            let l = menus_left.clone();
                            let r = menus_right.clone();
                            let label = label.clone();
                            dynamic_view(
                                move || (read(&l), read(&r)),
                                move |(l, r)| {
                                    let label = label.clone();
                                    menu()
                                        .child(menu_trigger(control("swipe-actions-menu", move || read(&label))))
                                        .child(menu_content().children(l.iter().chain(r).map(|a| {
                                            let callback = a.on_action.clone();
                                            menu_item(&a.label, shadcn::MenuItem::default().disabled(a.disabled))
                                                .on_select(move |_| {
                                                    offset.set(0.0);
                                                    callback.call(());
                                                })
                                                .child(a.label.clone())
                                        })))
                                },
                            )
                        },
                    )),
            )
    })
    .into_element()
}
