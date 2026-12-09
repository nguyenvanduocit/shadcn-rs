//! Application chrome, grouped window controls and shared tab navigation.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, NamedKey, Signal};
use gui::{Computed, Div, Element, Role, div, text, text_bound};

/// Window control presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowControlStyle {
    /// Omit controls.
    None,
    /// Quiet gray indicators.
    #[default]
    Dots,
    /// Individual control glyphs.
    Glyphs,
}
/// Configuration for WindowControls.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct WindowControlsProps {
    /// The controls.
    pub controls: WindowControlStyle,
    /// The on minimize.
    pub on_minimize: Option<Callback<()>>,
    /// The on maximize.
    pub on_maximize: Option<Callback<()>>,
    /// The on close.
    pub on_close: Option<Callback<()>>,
}
impl Default for WindowControlsProps {
    fn default() -> Self {
        Self {
            controls: Default::default(),
            on_minimize: Default::default(),
            on_maximize: Default::default(),
            on_close: Default::default(),
        }
    }
}
impl WindowControlsProps {
    setters!(controls: WindowControlStyle, on_minimize: Option<Callback<()>>, on_maximize: Option<Callback<()>>, on_close: Option<Callback<()>>);
}

/// Configuration for AppWindow.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AppWindowProps {
    /// The title.
    pub title: String,
    /// The title content.
    pub title_content: Option<FrameSlot>,
    /// The sidebar.
    pub sidebar: Option<FrameSlot>,
    /// The sidebar width.
    pub sidebar_width: f32,
    /// The toolbar.
    pub toolbar: Option<FrameSlot>,
    /// The window controls.
    pub window_controls: WindowControlsProps,
    /// The inactive.
    pub inactive: bool,
    /// The width.
    pub width: Length,
    /// The height.
    pub height: Length,
}
impl Default for AppWindowProps {
    fn default() -> Self {
        Self {
            title: Default::default(),
            title_content: Default::default(),
            sidebar: Default::default(),
            sidebar_width: 232.0,
            toolbar: Default::default(),
            window_controls: Default::default(),
            inactive: Default::default(),
            width: Length::Fraction(1.0),
            height: Length::Px(480.0),
        }
    }
}
impl AppWindowProps {
    setters!(title: String, title_content: Option<FrameSlot>, sidebar: Option<FrameSlot>, sidebar_width: f32, toolbar: Option<FrameSlot>, window_controls: WindowControlsProps, inactive: bool, width: Length, height: Length);
}

/// Window indicators or real controls when actions are supplied.
pub fn window_controls<M>(props: impl IntoValue<WindowControlsProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        dynamic_view(
            move || data.with(|p| p.controls),
            move |style| match style {
                WindowControlStyle::None => Element::Empty,
                WindowControlStyle::Dots => row(6.0)
                    .aria_hidden(true)
                    .children((0..3).map(|_| {
                        div()
                            .size(8.0)
                            .radius(4.0)
                            .border(1.0)
                            .border_color(move || c.get().border_strong)
                            .background(move || c.get().fill_active)
                    }))
                    .into_element(),
                WindowControlStyle::Glyphs => row(4.0)
                    .children(
                        ["Minimize", "Maximize", "Close"]
                            .into_iter()
                            .enumerate()
                            .map(|(n, label)| {
                                let callback = move |p: &WindowControlsProps| match n {
                                    0 => p.on_minimize.clone(),
                                    1 => p.on_maximize.clone(),
                                    _ => p.on_close.clone(),
                                };
                                let glyph = match n {
                                    0 => "−",
                                    1 => "□",
                                    _ => "×",
                                };
                                row(0.0)
                                    .child(show(
                                        move || data.with(|p| callback(p).is_some()),
                                        move || {
                                            let i = gui::Interaction::new();
                                            crate::motion::pressable(
                                                row(0.0)
                                                    .named("window-control")
                                                    .role(Role::Button)
                                                    .aria_label(label)
                                                    .focusable()
                                                    .interaction(i)
                                                    .justify_content(Justify::Center)
                                                    .size(26.0)
                                                    .hit_slop(Edges::all(5.0))
                                                    .radius(5.0)
                                                    .background(move || i.hovered().then(|| c.get().fill_hover))
                                                    .ring(move || i.focused().then(|| Ring::new(1.0, c.get().accent)))
                                                    .on_click(move |_| {
                                                        if let Some(cb) = latest.now(callback) {
                                                            cb.call(());
                                                        }
                                                    })
                                                    .child(text(glyph)),
                                                i,
                                                0.94,
                                            )
                                        },
                                    ))
                                    .child(show(
                                        move || data.with(|p| callback(p).is_none()),
                                        move || text(glyph).aria_hidden(true).width(26.0),
                                    ))
                            }),
                    )
                    .into_element(),
            },
        )
    })
    .into_element()
}
/// A desktop application window with optional inset sidebar.
pub fn app_window<M>(props: impl IntoValue<AppWindowProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let side = move || data.with(|p| p.sidebar.is_some());
        panel(0.0)
            .named("app-window")
            .padding(0.0)
            .overflow(Overflow::Hidden)
            .width(move || data.with(|p| p.width))
            .height(move || data.with(|p| p.height))
            .role(Role::Group)
            .aria_role_description("window")
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .child(
                row(10.0)
                    .named("app-window-titlebar")
                    .padding_x(10.0)
                    .height(40.0)
                    .flex_shrink(0.0)
                    .background(move || c.get().surface)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(window_controls(move || data.with(|p| p.window_controls.clone())))
                    .child(
                        row(0.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .justify_content(move || if side() { Justify::Start } else { Justify::Center })
                            .text_color(move || {
                                if data.with(|p| p.inactive) {
                                    c.get().fg_muted
                                } else {
                                    c.get().fg
                                }
                            })
                            .child(show(
                                move || data.with(|p| p.title_content.is_none()),
                                move || {
                                    text_bound(move || data.with(|p| p.title.clone()))
                                        .truncate(true)
                                        .font_weight(600)
                                },
                            ))
                            .child(slot(move || data.with(|p| p.title_content.clone()))),
                    )
                    .child(slot(move || data.with(|p| p.toolbar.clone()))),
            )
            .child(
                row(0.0)
                    .align_items(Align::Stretch)
                    .min_height(0.0)
                    .flex_grow(1.0)
                    .child(show(side, move || {
                        col(0.0)
                            .named("app-window-sidebar")
                            .role(Role::Complementary)
                            .width(move || data.with(|p| positive(p.sidebar_width)))
                            .flex_shrink(0.0)
                            .padding(8.0)
                            .background(move || c.get().inset)
                            .child(slot(move || data.with(|p| p.sidebar.clone())))
                    }))
                    .child(
                        col(0.0)
                            .named("app-window-content")
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .min_height(0.0)
                            .child(content),
                    ),
            )
    })
    .into_element()
}

/// Chrome tab for this component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChromeTab {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// The spoken for this record.
    pub spoken: String,
    /// The icon for this record.
    pub icon: Option<FrameSlot>,
    /// The running for this record.
    pub running: bool,
    /// The failed for this record.
    pub failed: bool,
}
/// Provide chrome tabs handling for chrome tab.
pub(super) fn chrome_tabs(
    items: Computed<Vec<ChromeTab>>,
    selected: gui::UseModel<Option<String>>,
    on_close: impl Fn() -> Option<Callback<String>> + Copy + 'static,
    rtl: impl Fn() -> bool + Copy + 'static,
) -> Div {
    let c = use_chatcn();
    let handles = gui::Keyed::<String, gui::FocusHandle>::new();
    let focus = Signal::new(None::<String>);
    let active = move || {
        let requested = selected.get().flatten();
        items.with(|items| {
            requested
                .filter(|id| items.iter().any(|t| &t.id == id))
                .or_else(|| items.first().map(|t| t.id.clone()))
        })
    };
    row(3.0)
        .named("window-tablist")
        .role(Role::TabList)
        .aria_label("Open tabs")
        .overflow(Overflow::Scroll)
        .child(gui::component::each(
            move || items.with(|tabs| tabs.iter().map(|tab| tab.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |entry| {
                let id = entry.key();
                let handle = handles.hold(&id, gui::FocusHandle::new);
                let live_id = id.clone();
                let lookup = Computed::new(move || items.with(|tabs| tabs.iter().find(|t| t.id == live_id).cloned()));
                let slot_id = Signal::new(id.clone());
                let key_id = id.clone();
                let click_id = id.clone();
                let x_id = id.clone();
                let selected_here = move || slot_id.with(|slot| active().as_ref() == Some(slot));
                let i = gui::Interaction::new();
                row(2.0)
                    .flex_shrink(0.0)
                    .child(
                        row(5.0)
                            .named("window-tab")
                            .role(Role::Tab)
                            .interaction(i)
                            .track_focus(handle)
                            .focusable()
                            .tab_stop(move || {
                                focus.with(|focus| {
                                    focus
                                        .as_ref()
                                        .filter(|focus| items.with(|tabs| tabs.iter().any(|tab| &tab.id == *focus)))
                                        .map_or_else(selected_here, |focus| focus == &id)
                                })
                            })
                            .aria_selected(move || Some(selected_here()))
                            .aria_label(move || lookup.with(|v| v.as_ref().map(|t| t.spoken.clone())))
                            .aria_keyshortcuts(move || on_close().is_some().then(|| "Delete Backspace".to_owned()))
                            .padding_x(8.0)
                            .height(32.0)
                            .radius(5.0)
                            .background(move || (selected_here() || i.hovered()).then(|| c.get().fill_active))
                            .ring(move || i.focus_visible().then(|| Ring::new(1.0, c.get().accent)))
                            .on_click(move |_| {
                                focus.set(Some(click_id.clone()));
                                selected.set(Some(click_id.clone()));
                            })
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Delete) || ev.is(NamedKey::Backspace) {
                                    if let Some(cb) = on_close() {
                                        cb.call(key_id.clone());
                                        return true;
                                    }
                                    return false;
                                }
                                let direction = if ev.is(NamedKey::ArrowRight) {
                                    if rtl() { -1 } else { 1 }
                                } else if ev.is(NamedKey::ArrowLeft) {
                                    if rtl() { 1 } else { -1 }
                                } else {
                                    0
                                };
                                let target = items.with_untracked(|tabs| {
                                    if ev.is(NamedKey::Home) {
                                        return tabs.first().map(|t| t.id.clone());
                                    }
                                    if ev.is(NamedKey::End) {
                                        return tabs.last().map(|t| t.id.clone());
                                    }
                                    if direction == 0 {
                                        return None;
                                    }
                                    let at = tabs.iter().position(|t| t.id == key_id)?;
                                    let next = if direction > 0 {
                                        tabs.get(at.saturating_add(1)).or_else(|| tabs.first())
                                    } else {
                                        at.checked_sub(1).and_then(|i| tabs.get(i)).or_else(|| tabs.last())
                                    };
                                    next.map(|t| t.id.clone())
                                });
                                if let Some(target) = target {
                                    focus.set(Some(target.clone()));
                                    selected.set(Some(target.clone()));
                                    if let Some(handle) = handles.peek(&target) {
                                        handle.focus();
                                    }
                                    return true;
                                }
                                false
                            })
                            .child(slot(move || lookup.with(|v| v.as_ref().and_then(|t| t.icon.clone()))))
                            .child(show(
                                move || lookup.with(|t| t.as_ref().is_some_and(|t| t.running)),
                                || shadcn::spinner().size(11.0).aria_hidden(true),
                            ))
                            .child(show(
                                move || lookup.with(|t| t.as_ref().is_some_and(|t| t.failed)),
                                move || text("×").text_color(move || c.get().status.red.fg).aria_hidden(true),
                            ))
                            .child(
                                text_bound(move || {
                                    lookup.with(|t| t.as_ref().map_or_else(String::new, |t| t.label.clone()))
                                })
                                .truncate(true)
                                .max_width(130.0),
                            ),
                    )
                    .child(show(
                        move || on_close().is_some(),
                        move || {
                            let id = x_id.clone();
                            row(0.0)
                                .size(22.0)
                                .justify_content(Justify::Center)
                                .aria_hidden(true)
                                .tab_stop(false)
                                .on_click(move |_| {
                                    if let Some(cb) = on_close() {
                                        cb.call(id.clone());
                                    }
                                })
                                .child(text("×"))
                        },
                    ))
            },
        ))
}

/// Provide tab selection handling for chrome tab.
pub(super) fn tab_selection(binding: Bind<Option<String>>) -> gui::UseModel<Option<String>> {
    gui::component::once::use_model(binding)
}
