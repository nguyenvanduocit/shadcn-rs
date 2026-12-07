//! Actions for a message accessible by a hold or keyboard.

use super::shell_parts::reactive;
use super::shell_parts::{col, control};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::read;
use gui::component::dynamic_view;
use gui::component::once::component;
use gui::value::Value;
use gui::{Callback, DragPhase, Key, NamedKey, Signal};
use gui::{Element, IntoElement};
use shadcn::{MenuItem, MenuItemVariant};
use std::time::Duration;

/// A message action.
#[derive(Clone, Debug, PartialEq)]
pub struct LongPressAction {
    /// Stable id.
    pub id: String,
    /// Action label.
    pub label: String,
    /// Destructive styling.
    pub destructive: bool,
    /// Exclude the action from selection.
    pub disabled: bool,
    /// Action callback.
    pub on_action: Callback<()>,
}

/// A callback is equal only to itself (its identity), which is a full equivalence.
impl Eq for LongPressAction {}

/// Configuration for long press menu.
#[non_exhaustive]
#[derive(Clone)]
pub struct LongPressMenuProps {
    /// Message contents.
    pub children: Option<Element>,
    /// Menu actions.
    pub actions: Value<Vec<LongPressAction>>,
    /// Hold duration in milliseconds.
    pub delay: Value<u64>,
    /// Menu accessible name.
    pub label: Value<String>,
    /// Alignment against the trigger.
    pub align: gui::SideAlign,
    /// Disable menu access.
    pub disabled: Value<bool>,
}

impl Default for LongPressMenuProps {
    fn default() -> Self {
        Self {
            children: None,
            actions: Value::Fixed(Vec::new()),
            delay: Value::Fixed(450),
            label: Value::Fixed("Message actions".into()),
            align: gui::SideAlign::Start,
            disabled: Value::Fixed(false),
        }
    }
}

impl LongPressMenuProps {
    setters!(children: Option<Element>, align: gui::SideAlign);
    reactive!(actions: Vec<LongPressAction>, delay: u64, label: String, disabled: bool);
}

/// Actions for a message accessible by a hold or keyboard.
pub fn long_press_menu(props: LongPressMenuProps) -> Element {
    component(move || {
        let open = Signal::new(false);
        let timer = Signal::new(None);
        let origin = Signal::new(None::<(f32, f32)>);
        let stop = move || {
            if let Some(timer_id) = timer.get_untracked() {
                gui::clock::cancel(timer_id);
                timer.set(None);
            }
        };
        let disabled = props.disabled;
        let hold_disabled = disabled.clone();
        let actions = props.actions;
        let _disabled = gui::watch(
            move || read(&disabled),
            move |disabled, _| {
                if *disabled {
                    stop();
                    open.set(false);
                }
            },
        );
        dynamic_view(
            move || read(&actions),
            move |actions| {
                let hold_disabled = hold_disabled.clone();
                let delay = props.delay.clone();
                let trigger_disabled = hold_disabled.clone();
                let label = props.label.clone();
                let trigger = control("long-press-menu-trigger", move || read(&label))
                    .disabled(move || read(&trigger_disabled))
                    .on_key_down(move |e| {
                        if matches!(e.key, Key::Named(NamedKey::ContextMenu))
                            || e.modifiers.shift && e.key == Key::Named(NamedKey::F10)
                        {
                            open.set(true);
                            true
                        } else {
                            false
                        }
                    });
                col(4.0)
                    .named("long-press-menu")
                    .children(props.children.clone())
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start if !read(&hold_disabled) => {
                            stop();
                            origin.set(Some((e.x, e.y)));
                            timer.set(Some(gui::clock::after(
                                Duration::from_millis(read(&delay)),
                                move || {
                                    timer.set(None);
                                    open.set(true);
                                },
                            )));
                        }
                        DragPhase::Move
                            if origin
                                .get_untracked()
                                .is_some_and(|(x, y)| (e.x - x).hypot(e.y - y) > 8.0) =>
                        {
                            stop()
                        }
                        DragPhase::End | DragPhase::Cancel => {
                            stop();
                            origin.set(None);
                        }
                        _ => {}
                    })
                    .child(menu().open(open).child(menu_trigger(trigger)).child(
                        menu_content().align(props.align).children(actions.iter().map(|a| {
                            let f = a.on_action.clone();
                            let variant = if a.destructive {
                                MenuItemVariant::Destructive
                            } else {
                                MenuItemVariant::Default
                            };
                            menu_item(&a.label, MenuItem::default().disabled(a.disabled).variant(variant))
                                .on_select(move |_| {
                                    f.call(());
                                })
                                .child(a.label.clone())
                        })),
                    ))
            },
        )
    })
    .into_element()
}
