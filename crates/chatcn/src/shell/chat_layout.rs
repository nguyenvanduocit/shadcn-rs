//! Responsive framing for the thread, sidebar and companion panel.

use super::shell_parts::{action, col, control, modal, row, shortcut};
use super::shell_parts::{binding, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{Computed, DragPhase, FocusHandle, Key, NamedKey, Role, Signal, text_bound};
use shadcn::SheetSide;

/// Responsive layout override.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatLayoutMode {
    /// Switch at 768 logical pixels.
    #[default]
    Auto,
    /// Keep the sidebar next to the thread.
    Desktop,
    /// Show the sidebar in a drawer.
    Mobile,
}
/// Configuration for chat layout.
#[non_exhaustive]
#[derive(Clone)]
pub struct ChatLayoutProps {
    /// The thread.
    pub children: Option<Element>,
    /// The sidebar.
    pub sidebar: Option<Element>,
    /// Desktop rail state.
    pub sidebar_collapsed: Bind<bool>,
    /// Mobile drawer state.
    pub sidebar_open: Bind<bool>,
    /// Companion panel.
    pub panel: Option<Element>,
    /// Whether the companion panel is shown.
    pub panel_open: Bind<bool>,
    /// Companion panel label.
    pub panel_label: Value<String>,
    /// Initial panel width in percent.
    pub panel_default_size: f32,
    /// Minimum panel width in pixels.
    pub panel_min_size: Value<f32>,
    /// Maximum panel width in percent.
    pub panel_max_size: Value<f32>,
    /// Minimum desktop thread width.
    pub thread_min_size: Value<f32>,
    /// Application persistence key for the split.
    pub auto_save_id: Option<String>,
    /// Storage supplied by the application for split persistence.
    pub storage: Option<std::rc::Rc<dyn primitives::splitter::Storage>>,
    /// Responsive mode.
    pub layout: Value<ChatLayoutMode>,
    /// Use window height.
    pub full_height: Value<bool>,
    /// Listen for the sidebar shortcut.
    pub hotkeys: Value<bool>,
    /// Primary modifier shortcut.
    pub sidebar_hotkey: Value<char>,
    /// Allow opening the drawer from the edge.
    pub edge_swipe: Value<bool>,
    /// Skip button label.
    pub skip_label: Value<String>,
    /// The skip target.
    pub composer_focus: Option<FocusHandle>,
}

impl Default for ChatLayoutProps {
    fn default() -> Self {
        Self {
            children: None,
            sidebar: None,
            sidebar_collapsed: Bind::default_value(false),
            sidebar_open: Bind::default_value(false),
            panel: None,
            panel_open: Bind::default_value(false),
            panel_label: Value::Fixed("Panel".into()),
            panel_default_size: 45.0,
            panel_min_size: Value::Fixed(320.0),
            panel_max_size: Value::Fixed(70.0),
            thread_min_size: Value::Fixed(360.0),
            auto_save_id: None,
            storage: None,
            layout: Value::Fixed(ChatLayoutMode::Auto),
            full_height: Value::Fixed(false),
            hotkeys: Value::Fixed(true),
            sidebar_hotkey: Value::Fixed('b'),
            edge_swipe: Value::Fixed(true),
            skip_label: Value::Fixed("Skip to chat".into()),
            composer_focus: None,
        }
    }
}

impl ChatLayoutProps {
    setters!(children: Option<Element>, sidebar: Option<Element>, panel: Option<Element>, panel_default_size: f32, auto_save_id: Option<String>, storage: Option<std::rc::Rc<dyn primitives::splitter::Storage>>, composer_focus: Option<FocusHandle>);
    reactive!(panel_label: String, panel_min_size: f32, panel_max_size: f32, thread_min_size: f32, layout: ChatLayoutMode, full_height: bool, hotkeys: bool, sidebar_hotkey: char, edge_swipe: bool, skip_label: String);
    binding!(
        sidebar_collapsed,
        bool,
        sidebar_collapsed_model,
        default_sidebar_collapsed,
        on_sidebar_collapsed_change
    );
    binding!(
        sidebar_open,
        bool,
        sidebar_open_model,
        default_sidebar_open,
        on_sidebar_open_change
    );
    binding!(
        panel_open,
        bool,
        panel_open_model,
        default_panel_open,
        on_panel_open_change
    );
}

/// Responsive framing for the thread, sidebar and companion panel.
pub fn chat_layout(props: ChatLayoutProps) -> Element {
    component(move || {
        let collapsed = use_model(props.sidebar_collapsed);
        let drawer_open = use_model(props.sidebar_open);
        let panel_open = use_model(props.panel_open);
        let layout = props.layout;
        let mobile = Computed::new(move || match read(&layout) {
            ChatLayoutMode::Mobile => true,
            ChatLayoutMode::Desktop => false,
            ChatLayoutMode::Auto => gui::environment::window_size().is_some_and(|(width, _)| width < 768.0),
        });
        let mobile = move || mobile.get();
        let c = crate::use_chatcn();
        let panel = props.panel;
        let sheet_panel = panel.clone();
        let sidebar = props.sidebar;
        let drawer_sidebar = sidebar.clone();
        let has_sidebar = sidebar.is_some();
        let persistence = props.auto_save_id.zip(props.storage);
        let initial_split = persistence
            .as_ref()
            .and_then(|(key, storage)| storage.load(key))
            .and_then(|saved| saved.layout.first().copied())
            .map(crate::observability::parts::narrow)
            .filter(|size| size.is_finite())
            .unwrap_or(props.panel_default_size);
        let split = Signal::new(initial_split);
        let _save = gui::watch(
            move || split.get(),
            move |size, _| {
                if let Some((key, storage)) = &persistence {
                    storage.save(
                        key,
                        primitives::splitter::SavedLayout::default().layout(vec![f64::from(*size)]),
                    );
                }
            },
        );
        let (thread_min, panel_max, panel_min) = (props.thread_min_size, props.panel_max_size, props.panel_min_size);
        let width = Computed::new(move || {
            let window = gui::environment::window_size().map_or(1024.0, |(w, _)| w);
            let max = (window - read(&thread_min))
                .min(window * read(&panel_max) * 0.01)
                .max(0.0);
            (window * split.get() * 0.01).clamp(read(&panel_min).max(0.0).min(max), max)
        });
        let width = move || width.get();
        let set_split = move |px: f32| {
            if let Some((w, _)) = gui::environment::window_size() {
                split.set((100.0 * px / w.max(1.0)).clamp(0.0, 100.0));
            }
        };
        let drag_start = Signal::new(None::<(f32, f32)>);
        let swipe_start = Signal::new(None::<f32>);
        let divider = action("chat-layout-divider", "Resize panel", move || panel_open.set(false))
            .role(Role::Splitter)
            .width(12.0)
            .on_key_down(move |e| match e.key {
                Key::Named(NamedKey::ArrowLeft) => {
                    set_split(gui::untrack(width) + 8.0);
                    true
                }
                Key::Named(NamedKey::ArrowRight) => {
                    set_split(gui::untrack(width) - 8.0);
                    true
                }
                _ => false,
            })
            .on_drag(move |e| match e.phase {
                DragPhase::Start => drag_start.set(Some((e.x, gui::untrack(width)))),
                DragPhase::Move => {
                    if let Some((x, w)) = drag_start.get_untracked() {
                        set_split(w + x - e.x);
                    }
                }
                DragPhase::End | DragPhase::Cancel => drag_start.set(None),
            });
        let sheet_label = props.panel_label.clone();
        let panel_label = props.panel_label;
        col(0.0)
            .named("chat-layout")
            .height(move || {
                if read(&props.full_height) {
                    gui::environment::window_size().map_or(Length::Auto, |(_, h)| Length::Px(h))
                } else {
                    Length::Auto
                }
            })
            .background(move || c.get().bg)
            .on_window_key(move |e| {
                if read(&props.hotkeys) && shortcut(e, read(&props.sidebar_hotkey), false) {
                    let state = if gui::untrack(mobile) { drawer_open } else { collapsed };
                    state.set(!state.get_untracked().unwrap_or_default());
                    true
                } else {
                    false
                }
            })
            .on_drag(move |e| match e.phase {
                DragPhase::Start => swipe_start
                    .set((gui::untrack(mobile) && read(&props.edge_swipe) && e.x - e.bounds.x <= 24.0).then_some(e.x)),
                DragPhase::End => {
                    if swipe_start.get_untracked().is_some_and(|x| e.x - x > 48.0) {
                        drawer_open.set(true);
                    }
                    swipe_start.set(None);
                }
                DragPhase::Cancel => swipe_start.set(None),
                DragPhase::Move => {}
            })
            .child(
                control("chat-layout-skip", move || read(&props.skip_label)).on_click(move |_| {
                    if let Some(focus) = props.composer_focus {
                        focus.focus();
                    }
                }),
            )
            .child(
                row(0.0)
                    .flex_grow(1.0)
                    .child(show(
                        move || !mobile() && has_sidebar,
                        move || {
                            col(0.0)
                                .role(Role::Navigation)
                                .width(move || {
                                    if collapsed.get().unwrap_or_default() {
                                        52.0
                                    } else {
                                        260.0
                                    }
                                })
                                .overflow(Overflow::Hidden)
                                .children(drawer_sidebar.clone())
                        },
                    ))
                    .child(
                        col(0.0)
                            .named("chat-layout-thread")
                            .role(Role::Main)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .children(props.children),
                    )
                    .child(show(
                        move || !mobile() && panel_open.get().unwrap_or_default(),
                        move || {
                            let label = panel_label.clone();
                            row(0.0).child(divider.clone()).child(
                                col(0.0)
                                    .named("chat-layout-panel")
                                    .width(width)
                                    .role(Role::Complementary)
                                    .aria_label(move || Some(read(&label)))
                                    .children(panel.clone()),
                            )
                        },
                    )),
            )
            .child(show(mobile, move || {
                let label = sheet_label.clone();
                let drawer = shadcn::sheet(SheetSide::Left, "Chats", |p| {
                    p.named("chat-layout-drawer").child(col(0.0).children(sidebar.clone()))
                })
                .trigger(control("chat-layout-sidebar-toggle", || "Chats".into()));
                let panel = shadcn::sheet(SheetSide::Right, text_bound(move || read(&label)), |p| {
                    p.named("chat-layout-panel-sheet")
                        .child(col(0.0).children(sheet_panel.clone()))
                });
                col(0.0)
                    .child(modal(drawer, drawer_open))
                    .child(modal(panel, panel_open))
            }))
    })
    .into_element()
}
