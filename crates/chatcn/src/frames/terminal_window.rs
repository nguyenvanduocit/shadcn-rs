//! A terminal window with active session tabs and a cell-shaped cursor.
use super::app_window::{
    ChromeTab, WindowControlStyle, WindowControlsProps, chrome_tabs, tab_selection, window_controls,
};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::Bind;
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, Role, div, text_bound};

/// A terminal session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalWindowTab {
    /// Stable session id.
    pub id: String,
    /// Label.
    pub title: String,
    /// Job still running.
    pub running: bool,
    /// Last job failed.
    pub failed: bool,
}
/// Shape of the terminal cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerminalCursorShape {
    /// Solid cell.
    #[default]
    Block,
    /// Thin upright bar.
    Bar,
    /// Baseline underscore.
    Underline,
}
/// Configuration for TerminalWindow.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TerminalWindowProps {
    /// The title.
    pub title: String,
    /// The title content.
    pub title_content: Option<FrameSlot>,
    /// The tabs.
    pub tabs: Vec<TerminalWindowTab>,
    /// The active tab.
    pub active_tab: Bind<Option<String>>,
    /// The dark.
    pub dark: bool,
    /// The controls.
    pub controls: WindowControlStyle,
    /// The height.
    pub height: Length,
    /// The width.
    pub width: Length,
}
impl Default for TerminalWindowProps {
    fn default() -> Self {
        Self {
            title: "Terminal".into(),
            title_content: Default::default(),
            tabs: Default::default(),
            active_tab: Default::default(),
            dark: Default::default(),
            controls: Default::default(),
            height: Length::Px(360.0),
            width: Length::Fraction(1.0),
        }
    }
}
impl TerminalWindowProps {
    setters!(title: String, title_content: Option<FrameSlot>, tabs: Vec<TerminalWindowTab>, active_tab: Bind<Option<String>>, dark: bool, controls: WindowControlStyle, height: Length, width: Length);
}

/// A terminal window around caller-provided live terminal content.
pub fn terminal_window<M>(props: impl IntoValue<TerminalWindowProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let data = Computed::new(move || read(&props));
        let selected = tab_selection(initial.active_tab);
        let tabs = Computed::new(move || {
            data.with(|p| {
                p.tabs
                    .iter()
                    .map(|t| ChromeTab {
                        id: t.id.clone(),
                        label: t.title.clone(),
                        spoken: format!(
                            "{}{}",
                            t.title,
                            if t.failed {
                                " · failed"
                            } else if t.running {
                                " · running"
                            } else {
                                ""
                            }
                        ),
                        icon: None,
                        running: t.running,
                        failed: t.failed,
                    })
                    .collect::<Vec<_>>()
            })
        });
        super::phone_frame::themed_screen(
            move || {
                if data.with(|p| p.dark) {
                    super::phone_frame::DeviceScreenTone::Dark
                } else {
                    super::phone_frame::DeviceScreenTone::Auto
                }
            },
            move || {
                let c = use_chatcn();
                panel(0.0)
                    .named("terminal-window")
                    .padding(0.0)
                    .width(move || data.with(|p| p.width))
                    .overflow(Overflow::Hidden)
                    .child(
                        row(5.0)
                            .height(36.0)
                            .padding_x(8.0)
                            .background(move || c.get().surface)
                            .child(window_controls(move || {
                                WindowControlsProps::default().controls(data.with(|p| p.controls))
                            }))
                            .child(
                                row(0.0)
                                    .flex_grow(1.0)
                                    .justify_content(Justify::Center)
                                    .child(show(
                                        move || data.with(|p| p.title_content.is_none()),
                                        move || text_bound(move || data.with(|p| p.title.clone())).truncate(true),
                                    ))
                                    .child(slot(move || data.with(|p| p.title_content.clone()))),
                            ),
                    )
                    .child(show(
                        move || tabs.with(|t| t.len() >= 2),
                        move || chrome_tabs(tabs, selected, || None, || false),
                    ))
                    .child(
                        col(0.0)
                            .named("terminal-window-content")
                            .role(Role::TabPanel)
                            .aria_label(move || {
                                selected.get().flatten().and_then(|id| {
                                    tabs.with(|tabs| tabs.iter().find(|t| t.id == id).map(|t| t.spoken.clone()))
                                })
                            })
                            .height(move || data.with(|p| p.height))
                            .overflow(Overflow::Scroll)
                            .padding(10.0)
                            .font_family(move || c.mono())
                            .text_size(13.0)
                            .line_height(LineHeight::Px(20.0))
                            .background(move || c.get().inset)
                            .child(content),
                    )
                    .into_element()
            },
        )
    })
    .into_element()
}
/// Decorative terminal cursor for the end of a prompt.
pub fn terminal_cursor(shape: TerminalCursorShape, blink: bool) -> Div {
    let c = use_chatcn();
    row(0.0)
        .named("terminal-cursor")
        .width(8.0)
        .height(20.0)
        .align_items(Align::End)
        .aria_hidden(true)
        .child(
            div()
                .width(if shape == TerminalCursorShape::Bar { 2.0 } else { 8.0 })
                .height(if shape == TerminalCursorShape::Underline {
                    2.0
                } else {
                    20.0
                })
                .background(move || c.get().fg)
                .when(blink && !crate::motion::reduced(), |cursor| {
                    cursor.animation(crate::motion::blink())
                }),
        )
}
