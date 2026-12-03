//! Mode switcher: the composer's tools menu (web search, deep research, canvas, image). [`mode_switcher`] is a menu
//! of checkbox items, so each mode's state is announced; [`mode_chips`] shows the active modes as chips in the
//! toolbar, each one button that turns its mode off ("Turn off web search") and gives focus back to the text.
//! [`mode_placeholder`] gives the composer the placeholder of the mode turned on last.
//!
//! With `exclusive`, turning one mode on turns the others off. A chip's icon crossfades into a cross on hover or
//! focus; chips enter from 0.97 and leave to 0.96 over 140 ms.

use std::rc::Rc;

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Element, Icon, Model, Role, Side, div, icon, text};

use super::glyphs;
use super::picker_parts::{chip_in, chip_out, quiet_trigger};
use super::prompt_input::use_prompt_input;
use crate::motion;
use crate::primitives::menu::{menu, menu_checkbox_item, menu_content, menu_trigger};
use crate::theme::use_chatcn;

/// A mode of the composer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ComposerMode {
    /// Its id, the value kept.
    pub id: String,
    /// Its name: Web search.
    pub label: String,
    /// Its glyph.
    pub icon: Icon,
    /// What it does, under its name in the menu.
    pub description: Option<String>,
    /// The composer's placeholder while it is on.
    pub placeholder: Option<String>,
}

impl ComposerMode {
    setters!(description: Option<String>, placeholder: Option<String>);

    /// Mode `id` named `label` with `icon`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Icon) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon,
            description: None,
            placeholder: None,
        }
    }
}

/// The usual four: web search, deep research, canvas and image.
#[must_use]
pub fn composer_modes() -> Vec<ComposerMode> {
    vec![
        ComposerMode::new("search", "Web search", Icon::Globe)
            .description(Some("Look things up on the web".to_owned()))
            .placeholder(Some("Search the web\u{2026}".to_owned())),
        ComposerMode::new("research", "Deep research", Icon::Telescope)
            .description(Some("A cited report in a few minutes".to_owned()))
            .placeholder(Some("What should I research?".to_owned())),
        ComposerMode::new("canvas", "Canvas", glyphs::pen_line())
            .description(Some("Write and code side by side".to_owned()))
            .placeholder(Some("What should we draft?".to_owned())),
        ComposerMode::new("image", "Create image", Icon::Image)
            .description(Some("Describe it, get a picture".to_owned()))
            .placeholder(Some("Describe an image\u{2026}".to_owned())),
    ]
}

/// The placeholder for `active` (ids, oldest first): the latest active mode's that has one, else `fallback`.
#[must_use]
pub fn mode_placeholder(modes: &[ComposerMode], active: &[String], fallback: &str) -> String {
    active
        .iter()
        .rev()
        .find_map(|id| modes.iter().find(|m| m.id == *id).and_then(|m| m.placeholder.clone()))
        .unwrap_or_else(|| fallback.to_owned())
}

/// What the tools menu lists.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModeSwitcherProps {
    /// The modes; [`composer_modes`] by default.
    pub modes: Vec<ComposerMode>,
    /// One mode at a time.
    pub exclusive: bool,
    /// The trigger's name and label: Tools.
    pub label: String,
    /// Only the glyph shows (narrow composers); the label stays its name.
    pub compact: bool,
    /// Where the menu opens.
    pub side: Side,
}

impl Default for ModeSwitcherProps {
    fn default() -> Self {
        Self {
            modes: composer_modes(),
            exclusive: false,
            label: "Tools".to_owned(),
            compact: false,
            side: Side::Bottom,
        }
    }
}

impl ModeSwitcherProps {
    setters!(
        modes: Vec<ComposerMode>,
        exclusive: bool,
        label: String,
        compact: bool,
        side: Side,
    );
}

/// The active mode ids, as each part keeps them.
fn binding() -> Bind<Vec<String>> {
    Bind::default_value(Vec::new())
}

macro_rules! modes_bind {
    ($t:ty) => {
        impl $t {
            /// The active modes are the caller's, both ways.
            pub fn model(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
                self.value = self.value.with_model(model);
                self
            }

            /// The active modes are the caller's value (a closure or a value); a change only calls `on_change`.
            pub fn value<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
                self.value = self.value.with_value(value);
                self
            }

            /// The modes active at first, kept by the part.
            pub fn default_value(mut self, ids: Vec<String>) -> Self {
                self.value = self.value.with_default(ids);
                self
            }

            /// Hears every change of the active modes.
            pub fn on_change(mut self, f: impl Into<gui::Callback<Vec<String>>>) -> Self {
                self.value = self.value.on_change(f);
                self
            }
        }
    };
}

/// A tools menu being built.
#[must_use]
pub struct ModeSwitcher {
    props: ModeSwitcherProps,
    value: Bind<Vec<String>>,
}

modes_bind!(ModeSwitcher);

/// The tools menu.
pub fn mode_switcher(props: ModeSwitcherProps) -> ModeSwitcher {
    ModeSwitcher {
        props,
        value: binding(),
    }
}

/// `active` with `id` turned `on` (alone when `exclusive`).
fn toggled(active: &[String], id: &str, on: bool, exclusive: bool) -> Vec<String> {
    let mut next: Vec<String> = if on && exclusive {
        Vec::new()
    } else {
        active.iter().filter(|a| *a != id).cloned().collect()
    };
    if on {
        next.push(id.to_owned());
    }
    next
}

impl IntoElement for ModeSwitcher {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let compact = props.compact;
            let trigger = quiet_trigger(c, false, || false)
                .named("mode-switcher-trigger")
                .aria_label(props.label.clone())
                .icon_size(16.0)
                .text_size(14.0)
                .child(icon(glyphs::sliders()))
                .when(!compact, |d| d.child(text(props.label.clone())));
            let exclusive = props.exclusive;
            let content = props
                .modes
                .iter()
                .fold(menu_content().side(props.side).width(260.0), |m, mode| {
                    let (id, id_on) = (mode.id.clone(), mode.id.clone());
                    m.child(
                        menu_checkbox_item(&mode.label, false)
                            .checked(move || value.with(|a| a.contains(&id)).unwrap_or(false))
                            .on_change(move |on: bool| {
                                let active = value.get_untracked().unwrap_or_default();
                                value.set(toggled(&active, &id_on, on, exclusive));
                            })
                            .child(icon(mode.icon).aria_hidden(true))
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .min_width(0.0)
                                    .flex_grow(1.0)
                                    .child(text(mode.label.clone()))
                                    .when_some(mode.description.clone(), |d, t| {
                                        d.child(text(t).text_size(12.0).text_color(move || c.get().fg_subtle))
                                    }),
                            ),
                    )
                });
            div()
                .named("mode-switcher")
                .child(menu().child(menu_trigger(trigger)).child(content))
        })
        .into_element()
    }
}

/// What the chips show.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModeChipsProps {
    /// The modes; [`composer_modes`] by default.
    pub modes: Vec<ComposerMode>,
    /// The group's name: Active tools.
    pub label: String,
    /// Only the glyph shows (narrow composers); the name stays.
    pub compact: bool,
}

impl Default for ModeChipsProps {
    fn default() -> Self {
        Self {
            modes: composer_modes(),
            label: "Active tools".to_owned(),
            compact: false,
        }
    }
}

impl ModeChipsProps {
    setters!(modes: Vec<ComposerMode>, label: String, compact: bool);
}

/// The active-mode chips being built.
#[must_use]
pub struct ModeChips {
    props: ModeChipsProps,
    value: Bind<Vec<String>>,
}

modes_bind!(ModeChips);

/// The active modes as chips that turn themselves off.
pub fn mode_chips(props: ModeChipsProps) -> ModeChips {
    ModeChips {
        props,
        value: binding(),
    }
}

impl IntoElement for ModeChips {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let composer = use_prompt_input();
            let modes = Rc::new(props.modes.clone());
            let compact = props.compact;
            let listed = modes;
            div()
                .named("mode-chips")
                .role(Role::Group)
                .aria_label(props.label)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .min_width(0.0)
                .child(each(
                    move || {
                        value
                            .get()
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(|id| listed.iter().find(|m| m.id == id).cloned())
                            .collect::<Vec<_>>()
                    },
                    |m: &ComposerMode| m.id.clone(),
                    move |row| {
                        let i = Interaction::new();
                        let shows_cross = move || i.hovered() || i.focus_visible();
                        let (id, composer) = (row.key(), composer.clone());
                        let layer = |d: gui::Div, on: Rc<dyn Fn() -> bool>| {
                            let on2 = on.clone();
                            d.position(Position::Absolute)
                                .inset(0.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .opacity(move || if on() { 1.0 } else { 0.0 })
                                .scale(move || if on2() || motion::reduced() { 1.0 } else { 0.75 })
                                .transition(Properties::OPACITY | Properties::TRANSFORM)
                                .duration_ms(motion::FAST * 1000.0)
                                .ease(motion::EASE_OUT)
                        };
                        let el = div()
                            .named("mode-chip")
                            .interaction(i)
                            .focusable()
                            .role(Role::Button)
                            .aria_label(move || Some(format!("Turn off {}", row.with_item(|m| m.label.to_lowercase()))))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .flex_shrink(0.0)
                            .height(32.0)
                            .padding_left(8.0)
                            .padding_right(if compact { 8.0 } else { 12.0 })
                            .radius(999.0)
                            .text_size(13.0)
                            .font_weight(500)
                            .icon_size(16.0)
                            .cursor(Cursor::Pointer)
                            .text_color(move || c.get().fg)
                            .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .transition(Properties::COLORS)
                            .duration_ms(140.0)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .animation(chip_in())
                            .exit_animation(chip_out())
                            .on_click(move |_| {
                                let active = value.get_untracked().unwrap_or_default();
                                value.set(toggled(&active, &id, false, false));
                                if let Some(p) = &composer {
                                    p.field().focus.focus();
                                }
                            })
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .position(Position::Relative)
                                    .size(16.0)
                                    .flex_shrink(0.0)
                                    .child(layer(
                                        div().child(gui::component::dynamic_view(
                                            move || row.with_item(|m| m.icon),
                                            |g: &Icon| icon(*g),
                                        )),
                                        Rc::new(move || !shows_cross()),
                                    ))
                                    .child(layer(
                                        div().named("mode-chip-cross").child(icon(Icon::X)),
                                        Rc::new(shows_cross),
                                    )),
                            )
                            .when(!compact, |d| {
                                d.child(gui::text_bound(move || row.with_item(|m| m.label.clone())))
                            });
                        motion::pressable(el, i, motion::PRESS_SCALE)
                    },
                ))
        })
        .into_element()
    }
}
