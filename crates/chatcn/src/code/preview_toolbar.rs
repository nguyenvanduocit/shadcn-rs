//! Preview toolbar: the tools over a live preview (select an element, edit text, draw, comment) floating at the
//! bottom center of its parent. It owns the tool and its shortcuts; the caller owns what each tool does.
//! [`preview_selection`] draws the outline and the name-and-size chip of a box the caller measured.
//!
//! The toolbar is one tab stop (`toolbar`, roving focus by Left, Right, Home and End); each tool is a toggle
//! button heard with its key. S, T, D and C pick a tool from anywhere in the window, the same key again or Esc
//! drops it; the window hears them only when the focused node did not take the key, so a text field or a
//! composition never loses its letters, and never with a modifier held. The indicator slides over 200 ms when a
//! tool is clicked and jumps when a key picks it.

use std::rc::Rc;

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound,
};

use crate::code::glyphs;
use crate::code::parts::{is_letter, pressed};
use crate::motion;
use crate::theme::use_chatcn;

/// A preview tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewTool {
    /// Select an element.
    Select,
    /// Edit text in place.
    Edit,
    /// Draw over the preview.
    Draw,
    /// Leave a comment.
    Comment,
}

impl PreviewTool {
    /// All four, in their order.
    pub const ALL: [Self; 4] = [Self::Select, Self::Edit, Self::Draw, Self::Comment];

    /// Its key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Select => "S",
            Self::Edit => "T",
            Self::Draw => "D",
            Self::Comment => "C",
        }
    }

    /// Its name.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Select => "Select element",
            Self::Edit => "Edit text",
            Self::Draw => "Draw",
            Self::Comment => "Comment",
        }
    }

    /// What to do with it, shown while it is active.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Select => "Click an element to select it",
            Self::Edit => "Click text to edit it",
            Self::Draw => "Drag to draw on the page",
            Self::Comment => "Click where the comment goes",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Select => glyphs::mouse_pointer(),
            Self::Edit => glyphs::type_glyph(),
            Self::Draw => glyphs::pen_line(),
            Self::Comment => glyphs::message_square(),
        }
    }
}

/// Where the toolbar floats in its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolbarPosition {
    /// Bottom center.
    #[default]
    Bottom,
    /// Top center.
    Top,
    /// In the flow, where the caller puts it.
    None,
}

/// What a preview toolbar shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PreviewToolbarProps {
    /// Which tools, in order. All four by default.
    pub tools: Vec<PreviewTool>,
    /// S, T, D, C and Esc from the window. On by default.
    pub shortcuts: bool,
    /// Where it floats.
    pub position: ToolbarPosition,
    /// Words beside the tools while one is active; the tool's own hint by default.
    pub hint: Option<String>,
    /// No hint at all.
    pub hide_hint: bool,
}

impl Default for PreviewToolbarProps {
    fn default() -> Self {
        Self {
            tools: PreviewTool::ALL.to_vec(),
            shortcuts: true,
            position: ToolbarPosition::Bottom,
            hint: None,
            hide_hint: false,
        }
    }
}

impl PreviewToolbarProps {
    setters!(
        tools: Vec<PreviewTool>,
        shortcuts: bool,
        position: ToolbarPosition,
        hint: Option<String>,
        hide_hint: bool,
    );
}

/// A preview toolbar being built.
#[must_use]
pub struct PreviewToolbar {
    props: Value<PreviewToolbarProps>,
    tool: Bind<Option<PreviewTool>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A preview toolbar showing `props`.
pub fn preview_toolbar<M>(props: impl IntoValue<PreviewToolbarProps, M>) -> PreviewToolbar {
    PreviewToolbar {
        props: props.into_value(),
        tool: Bind::default_value(None),
        actions: None,
    }
}

impl PreviewToolbar {
    /// The tool is the caller's, both ways; `None` interacts with the preview.
    pub fn tool(mut self, model: impl Into<Model<Option<PreviewTool>>>) -> Self {
        self.tool = self.tool.with_model(model);
        self
    }

    /// The tool it starts with.
    pub fn default_tool(mut self, tool: Option<PreviewTool>) -> Self {
        self.tool = self.tool.with_default(tool);
        self
    }

    /// Hears the tool change.
    pub fn on_tool_change(mut self, f: impl Into<Callback<Option<PreviewTool>>>) -> Self {
        self.tool = self.tool.on_change(f);
        self
    }

    /// Extra actions after a divider.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// A tool button's width and the gap between two.
const STEP: f32 = 34.0;

/// `px` when `on`, else auto.
fn inset(on: bool, px: f32) -> gui::Length {
    if on { gui::Length::Px(px) } else { gui::Length::Auto }
}

/// A handle's inset on a side it sits on.
fn edge(on: bool) -> gui::Length {
    inset(on, -3.5)
}

impl IntoElement for PreviewToolbar {
    fn into_element(self) -> Element {
        let Self { props, tool, actions } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let tool = once::use_model(tool);
            let current = move || tool.get().flatten();
            // Where focus sits in the toolbar (its one tab stop), and whether the last pick came from a key.
            let at = Signal::new(0_usize);
            let by_key = Signal::new(false);
            let want = Signal::new(None::<usize>);
            let tools = move || data.with(|p| p.tools.clone());
            let index_of = move |t: PreviewTool| data.with(|p| p.tools.iter().position(|x| *x == t));
            let pick = move |t: PreviewTool, key: bool| {
                by_key.set(key);
                tool.set(if current() == Some(t) { None } else { Some(t) });
            };
            let move_focus = move |to: usize| {
                at.set(to);
                want.set(Some(to));
            };
            let window_key = move |ev: &gui::KeyEvent| {
                if !data.with(|p| p.shortcuts) {
                    return false;
                }
                if ev.is(NamedKey::Escape) && current().is_some() {
                    by_key.set(true);
                    tool.set(None);
                    return true;
                }
                let m = ev.modifiers;
                if m.shift {
                    return false;
                }
                match tools().into_iter().find(|t| is_letter(ev, t.key())) {
                    Some(t) => {
                        pick(t, true);
                        true
                    }
                    None => false,
                }
            };
            let tool_button = move |row: Row<PreviewTool, PreviewTool>| {
                let t = row.key();
                let focus = FocusHandle::new();
                let mine = move || index_of(t).unwrap_or(0);
                let _w = gui::watch(
                    move || want.get() == Some(mine()),
                    move |hit, _| {
                        if *hit {
                            focus.focus();
                            want.set(None);
                        }
                    },
                );
                let i = Interaction::new();
                let on = move || current() == Some(t);
                let button = div()
                    .named("preview-tool")
                    .role(Role::Button)
                    .interaction(i)
                    .track_focus(focus)
                    .focusable()
                    .tab_stop(move || at.get() == mine())
                    .aria_pressed(move || pressed(on()))
                    .aria_label(t.word())
                    .aria_keyshortcuts(move || data.with(|p| p.shortcuts).then(|| t.key().to_owned()))
                    .position(Position::Relative)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .size(32.0)
                    .radius(move || c.get().radius.md)
                    .cursor(Cursor::Pointer)
                    .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                    .background(move || (i.hovered() && !on()).then(|| c.get().fill))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        at.set(mine());
                        pick(t, false);
                    })
                    .on_key_down(move |ev| {
                        let n = tools().len();
                        let here = mine();
                        let to = if ev.is(NamedKey::ArrowRight) {
                            Some(here.saturating_add(1).checked_rem(n.max(1)).unwrap_or(0))
                        } else if ev.is(NamedKey::ArrowLeft) {
                            Some(if here == 0 {
                                n.saturating_sub(1)
                            } else {
                                here.saturating_sub(1)
                            })
                        } else if ev.is(NamedKey::Home) {
                            Some(0)
                        } else if ev.is(NamedKey::End) {
                            Some(n.saturating_sub(1))
                        } else {
                            None
                        };
                        if let Some(to) = to {
                            move_focus(to);
                            return true;
                        }
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            pick(t, true);
                            return true;
                        }
                        false
                    })
                    .child(icon(t.glyph()).size(16.0).aria_hidden(true));
                // The tooltip tracks its trigger's focus with its own handle, so it wraps the button, which keeps
                // the handle roving focus moves.
                shadcn::tooltip(div().child(button), text(format!("{}  {}", t.word(), t.key())))
            };
            let hint = move || {
                let (own, hide) = data.with(|p| (p.hint.clone(), p.hide_hint));
                if hide {
                    return None;
                }
                current().map(|t| own.unwrap_or_else(|| format!("{}. Esc to exit", t.hint())))
            };
            let bar = div()
                .named("preview-toolbar")
                .role(Role::Toolbar)
                .aria_label("Preview tools")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .padding(4.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().surface)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                .on_window_key(window_key)
                .child(
                    div()
                        .position(Position::Relative)
                        .display(Display::Flex)
                        .gap(STEP - 32.0)
                        .child(show(
                            move || current().is_some(),
                            move || {
                                div()
                                    .named("preview-toolbar-indicator")
                                    .aria_hidden(true)
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .size(32.0)
                                    .radius(move || c.get().radius.md)
                                    .background(move || c.get().fill_active)
                                    .left(move || {
                                        let i = current().and_then(index_of).unwrap_or(0);
                                        f32::from(u16::try_from(i).unwrap_or(0)) * STEP
                                    })
                                    .transition(Properties::ALL)
                                    .duration_ms(move || if by_key.get() { 0.0 } else { motion::DISCLOSE * 1000.0 })
                                    .ease(motion::EASE_OUT)
                                    .pass_through()
                            },
                        ))
                        .child(each(tools, |t| *t, tool_button)),
                )
                .child(show(
                    move || hint().is_some(),
                    move || {
                        text_bound(move || hint().unwrap_or_default())
                            .named("preview-toolbar-hint")
                            .role(Role::Status)
                            .text_size(12.0)
                            .padding_right(6.0)
                            .nowrap(true)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(actions.map(|more| {
                    div()
                        .named("preview-toolbar-actions")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(div().width(1.0).height(20.0).background(move || c.get().border))
                        .child(more())
                }));
            div()
                .named("preview-toolbar-dock")
                .position(move || match data.with(|p| p.position) {
                    ToolbarPosition::None => Position::Relative,
                    _ => Position::Absolute,
                })
                .left(0.0)
                .right(0.0)
                .bottom(move || inset(data.with(|p| p.position) == ToolbarPosition::Bottom, 12.0))
                .top(move || inset(data.with(|p| p.position) == ToolbarPosition::Top, 12.0))
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .pass_through()
                .child(bar)
        })
        .into_element()
    }
}

/// How a selection outline looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SelectionVariant {
    /// A light outline that follows the pointer.
    Hover,
    /// The outline with handles and the chip.
    #[default]
    Selected,
}

/// A box in the preview, in px relative to the positioned parent.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PreviewSelectionProps {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
    /// The chip's words: a tag or a component name.
    pub label: Option<String>,
    /// Hover or selected.
    pub variant: SelectionVariant,
    /// No width by height in the chip.
    pub hide_size: bool,
}

impl PreviewSelectionProps {
    setters!(x: f32, y: f32, width: f32, height: f32, label: Option<String>, variant: SelectionVariant, hide_size: bool);

    /// The box at `x`, `y`, `width` by `height`.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            ..Self::default()
        }
    }

    /// The chip: the label, then the size in whole pixels.
    #[must_use]
    pub fn chip(&self) -> String {
        let size = format!("{} × {}", self.width.round(), self.height.round());
        match (&self.label, self.hide_size) {
            (Some(l), true) => l.clone(),
            (Some(l), false) => format!("{l}  {size}"),
            (None, _) => size,
        }
    }
}

/// An outline around a box of the preview; selected, it carries corner handles and the chip, fading in over
/// 120 ms; hover is a light outline that follows the pointer without easing.
pub fn preview_selection<M>(props: impl IntoValue<PreviewSelectionProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let selected = move || data.with(|p| p.variant == SelectionVariant::Selected);
        let handle = move |left: bool, top: bool| {
            div()
                .aria_hidden(true)
                .position(Position::Absolute)
                .size(6.0)
                .left(edge(left))
                .right(edge(!left))
                .top(edge(top))
                .bottom(edge(!top))
                .border(1.0)
                .border_color(move || c.get().accent)
                .background(move || c.get().bg)
        };
        div()
            .named("preview-selection")
            .aria_hidden(true)
            .pass_through()
            .position(Position::Absolute)
            .left(move || data.with(|p| p.x))
            .top(move || data.with(|p| p.y))
            .width(move || data.with(|p| p.width))
            .height(move || data.with(|p| p.height))
            .border(move || if selected() { 2.0 } else { 1.0 })
            .border_color(move || {
                let a = c.get().accent;
                if selected() { a } else { a.opacity(0.6) }
            })
            .child(show(selected, move || {
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .animation(motion::fade_in(0.12))
                    .child(handle(true, true))
                    .child(handle(false, true))
                    .child(handle(true, false))
                    .child(handle(false, false))
                    .child(
                        text_bound(move || data.with(PreviewSelectionProps::chip))
                            .named("preview-selection-chip")
                            .position(Position::Absolute)
                            .left(-2.0)
                            .bottom(move || data.with(|p| p.height) + 4.0)
                            .padding_x(6.0)
                            .height(20.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || c.get().accent)
                            .text_color(move || c.get().accent_fg)
                            .font_family(move || c.mono())
                            .text_size(11.0)
                            .tabular_nums(true)
                            .nowrap(true),
                    )
            }))
    })
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_names_the_box_then_its_size() {
        let p = PreviewSelectionProps::new(10.0, 20.0, 119.6, 40.2).label(Some("Button".to_owned()));
        assert_eq!(p.chip(), "Button  120 × 40");
        assert_eq!(p.clone().hide_size(true).chip(), "Button");
        assert_eq!(p.label(None).chip(), "120 × 40");
    }
}
