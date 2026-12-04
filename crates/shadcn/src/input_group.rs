//! Input group (`ui/input-group`): an input or textarea framed together with
//! addons (icons, text, buttons, keys) beside, above or below it.
//!
//! shadcn styles the frame by what it holds (`has-[>[data-align=…]]`,
//! `has-[>textarea]`, the control's `:focus-visible`) and orders addons with
//! `order-first`/`order-last`. [`InputGroup`] knows its control and addons,
//! so it lays them out in that order and applies those rules itself.

use gui::prelude::*;
use gui::{Color, Div, Element, FocusHandle, InputType, NamedKey, Style, TextField, div};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::design::use_design;
use crate::form::Prop;
use crate::input::{Input, input};
use crate::textarea::textarea;
use crate::theme::use_theme;
use gui::value::IntoValue;

/// Where an addon sits (`align`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum InputGroupAlign {
    /// Before the control, on its row.
    #[default]
    InlineStart,
    /// After the control, on its row.
    InlineEnd,
    /// Above the control, across the frame.
    BlockStart,
    /// Below the control, across the frame.
    BlockEnd,
}

impl InputGroupAlign {
    fn block(self) -> bool {
        matches!(self, Self::BlockStart | Self::BlockEnd)
    }
    fn order(self) -> u8 {
        match self {
            Self::BlockStart => 0,
            Self::InlineStart => 1,
            Self::InlineEnd => 3,
            Self::BlockEnd => 4,
        }
    }
}

/// The input or textarea of a group.
pub struct InputGroupControl {
    el: Input,
    focus: FocusHandle,
    multiline: bool,
    invalid: Prop<bool>,
    disabled: Prop<bool>,
    /// The padding it was made with: a side the caller changed since wins
    /// over the group's rules, as shadcn's demos do with `!pl-1`.
    made_with: Prop<gui::style::Edges<f32>>,
}

impl InputGroupControl {
    /// Sets the hint displayed while the input is empty.
    #[must_use]
    pub fn placeholder<M>(self, text: impl gui::value::IntoValue<String, M>) -> Self {
        Self {
            el: self.el.placeholder(text),
            ..self
        }
    }

    /// `aria-invalid`: the group's border turns destructive, and its focus
    /// ring with it (`has-[[data-slot][aria-invalid=true]]`).
    #[must_use]
    pub fn invalid<M>(self, invalid: impl IntoValue<bool, M>) -> Self {
        Self {
            invalid: Prop(invalid.into_value()),
            ..self
        }
    }

    /// Disable the editor. The active design determines the frame's disabled appearance.
    #[must_use]
    pub fn disabled<M>(self, disabled: impl IntoValue<bool, M>) -> Self {
        Self {
            disabled: Prop(disabled.into_value()),
            ..self
        }
    }

    /// Keep the control focusable and selectable while preventing edits.
    #[must_use]
    pub fn read_only<M>(self, value: impl IntoValue<bool, M>) -> Self {
        Self {
            el: self.el.read_only(value),
            ..self
        }
    }

    /// What the control holds (`<InputGroupInput type>`).
    #[must_use]
    pub fn input_type<M>(self, input_type: impl IntoValue<InputType, M>) -> Self {
        Self {
            el: self.el.input_type(input_type),
            ..self
        }
    }

    /// Enter (without Shift) calls `submit` instead of reaching the control,
    /// as the chat demos' `@keydown` does (`preventDefault`, then
    /// `requestSubmit`); Shift+Enter still breaks the line.
    #[must_use]
    pub fn on_submit(self, submit: impl Into<gui::Callback<()>>) -> Self {
        // Made here, so it runs as the caller's: the key handler below is
        // attached inside the input's own component.
        let submit: gui::Callback<()> = submit.into();
        let el = self.el.map(move |el| {
            let submit = submit.clone();
            el.on_key_down(move |ev| {
                let sends = ev.is(NamedKey::Enter) && !ev.modifiers.shift;
                if sends {
                    submit.call(());
                }
                sends
            })
        });
        Self { el, ..self }
    }
}

impl Fluent for InputGroupControl {}

impl Styled for InputGroupControl {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }
}

/// A one-line input that is the group's control: frameless, as the group
/// draws the frame and its focus ring.
#[must_use]
pub fn input_group_input(field: &TextField) -> InputGroupControl {
    control(
        frameless(input().field(*field).named("input-group-control")),
        field.focus,
        false,
    )
}

/// A textarea that is the group's control.
#[must_use]
pub fn input_group_textarea(field: &TextField) -> InputGroupControl {
    let design = use_design();
    control(
        frameless(textarea().field(*field).named("input-group-control"))
            .padding_y(move || design.input_group().textarea_y),
        field.focus,
        true,
    )
}

fn control(mut el: Input, focus: FocusHandle, multiline: bool) -> InputGroupControl {
    let (style, bindings) = el.style_and_bindings();
    let base = style.clone();
    let bindings = bindings.cloned().unwrap_or_default();
    let made_with = Prop(gui::value::Value::Bound(std::rc::Rc::new(move || {
        let mut style = base.clone();
        bindings.apply_to(&mut style);
        style.padding
    })));
    InputGroupControl {
        el,
        focus,
        multiline,
        invalid: Prop::fixed(false),
        disabled: Prop::fixed(false),
        made_with,
    }
}

/// `flex-1 rounded-none border-0 bg-transparent shadow-none focus-visible:ring-0`.
fn frameless(mut el: Input) -> Input {
    el.framed = false;
    el.flex(Flex::grow(1.0))
        .radius(0.0)
        .border(0.0)
        .background(Color::TRANSPARENT)
        .shadow(Shadows::new())
        // No focus ring: the border colour and ring stay as the input
        // writes them, focused or not (the frame shows focus instead).
        .map(|mut el| {
            let (border, ring) = (el.style_mut().border_color, el.style_mut().ring);
            el.border_color(border).ring(ring).edge_bar(None)
        })
}

/// One addon; fill it with `.child`, and add a button or a key with
/// `.button` / `.kbd` so the addon tucks it towards the frame's edge.
pub struct InputGroupAddon {
    align: Prop<InputGroupAlign>,
    el: Div,
    has_button: bool,
    has_kbd: bool,
}

impl InputGroupAddon {
    /// Adds the supplied child at this position in the component.
    #[must_use]
    pub fn child(self, child: impl IntoElement) -> Self {
        Self {
            el: self.el.child(child),
            ..self
        }
    }

    /// A button (`has-[>button]`: pulled 0.45rem towards the edge).
    #[must_use]
    pub fn button(self, button: impl IntoElement) -> Self {
        Self {
            el: self.el.child(button),
            has_button: true,
            ..self
        }
    }

    /// A key styled for the addon and pulled towards the frame's edge.
    #[must_use]
    pub fn kbd(self, kbd: Div) -> Self {
        let design = use_design();
        let t = use_theme();
        Self {
            el: self.el.child(
                kbd.radius(move || t.corner(design.input_group().kbd_corner))
                    .background(move || t.ink(design.input_group().addon_key.fill))
                    .padding_x(move || design.input_group().addon_key.padding_x),
            ),
            has_kbd: true,
            ..self
        }
    }
}

impl Fluent for InputGroupAddon {}

impl Styled for InputGroupAddon {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }
}

/// An addon at `align`.
#[must_use]
pub fn input_group_addon<M>(align: impl IntoValue<InputGroupAlign, M>) -> InputGroupAddon {
    let align = Prop(align.into_value());
    let design = use_design();
    let left = align.clone();
    let right = align.clone();
    let t = use_theme();
    let el = div()
        .named("input-group-addon")
        .text_color(move || t.colors().muted_foreground)
        .display(Display::Flex)
        .height(Length::Auto)
        .cursor(Cursor::Text)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(8.0)
        .padding_y(move || design.input_group().addon_y)
        .text_size(move || t.text(design.text().body).size)
        .line_height(move || t.text(design.text().body).line_height)
        .font_weight(500);
    let el = el
        .width(align.map(|a| if a.block() { pct(100.0) } else { Length::Auto }))
        .justify_content(align.map(|a| if a.block() { Justify::Start } else { Justify::Center }))
        .padding_left(move || match left.get() {
            InputGroupAlign::InlineStart => design.input_group().inline_x,
            InputGroupAlign::InlineEnd => 0.0,
            _ => design.input_group().block_x,
        })
        .padding_right(move || match right.get() {
            InputGroupAlign::InlineEnd => design.input_group().inline_x,
            InputGroupAlign::InlineStart => 0.0,
            _ => design.input_group().block_x,
        });
    InputGroupAddon {
        align,
        el,
        has_button: false,
        has_kbd: false,
    }
}

/// The frame around a control and its addons.
pub struct InputGroup {
    root: Div,
    body: Body,
    addons: Vec<InputGroupAddon>,
    disabled: Prop<bool>,
}

/// What a group frames besides its addons.
enum Body {
    Control(Box<InputGroupControl>),
    /// Anything that is not an input (a plain `<div>` in Vue's group).
    Content(Box<Div>),
}

/// A group framing `control`; add addons with `.addon`.
#[must_use]
pub fn input_group(control: InputGroupControl) -> InputGroup {
    frame(Body::Control(Box::new(control)))
}

/// A group framing `content` that is not an input (text the group shows):
/// no control takes focus, and only the block addons' rules apply.
#[must_use]
pub fn input_group_content(content: Div) -> InputGroup {
    frame(Body::Content(Box::new(content)))
}

fn frame(body: Body) -> InputGroup {
    let look = crate::input::FieldLook::new();
    let design = use_design();
    let control_disabled = match &body {
        Body::Control(control) => control.disabled.clone(),
        Body::Content(_) => Prop::fixed(false),
    };
    InputGroup {
        root: look
            .surface(div())
            .edge_bar(move || look.edge(false, false))
            .background(move || look.fill(control_disabled.get(), false))
            .named("input-group")
            .position(Position::Relative)
            .display(Display::Flex)
            .width(pct(100.0))
            .align_items(Align::Center)
            .height(move || design.size().default_size)
            .min_width(0.0),
        body,
        addons: Vec::new(),
        disabled: Prop::fixed(false),
    }
}

impl InputGroup {
    /// Appends a configured adornment alongside the group’s input.
    #[must_use]
    pub fn addon(mut self, addon: InputGroupAddon) -> Self {
        self.addons.push(addon);
        self
    }

    /// Disable the control and dim the addons (`data-disabled="true"`).
    #[must_use]
    pub fn disabled<M>(self, disabled: impl IntoValue<bool, M>) -> Self {
        let disabled = Prop(disabled.into_value());
        let group_off = disabled.clone();
        let control_off = match &self.body {
            Body::Control(control) => control.disabled.clone(),
            Body::Content(_) => Prop::fixed(false),
        };
        let look = crate::input::FieldLook::new();
        Self {
            root: self
                .root
                .background(move || look.fill(group_off.get() || control_off.get(), false)),
            disabled,
            ..self
        }
    }
}

impl Fluent for InputGroup {}

impl Styled for InputGroup {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for InputGroup {
    fn into_element(self) -> Element {
        let look = crate::input::FieldLook::new();
        let Self {
            root,
            body,
            addons,
            disabled,
        } = self;
        let positions: Vec<_> = addons.iter().map(|addon| addon.align.clone()).collect();
        let fixed = positions.iter().all(|p| matches!(p.0, gui::value::Value::Fixed(_)));
        let read = move || positions.iter().map(Prop::get).collect::<Vec<_>>();
        let positions = if fixed {
            Prop::fixed(read())
        } else {
            Prop(gui::value::Value::Bound(std::rc::Rc::new(read)))
        };
        let multiline = matches!(&body, Body::Control(c) if c.multiline);
        let (focus, control_off) = match &body {
            Body::Control(c) => (Some(c.focus), c.disabled.clone()),
            Body::Content(_) => (None, Prop::fixed(false)),
        };
        let design = use_design();
        let group_off = disabled.clone();
        let dim = move || (group_off.get() || control_off.get()) && design.field().dims_disabled_group();
        let mut children: Vec<Element> = addons
            .into_iter()
            .map(|a| {
                let disabled = disabled.clone();
                place(a, focus, focus.is_some() && !multiline, disabled)
            })
            .collect();
        let control = match body {
            Body::Control(control) => *control,
            Body::Content(content) => {
                children.push((*content).into_element());
                return ordered(root, children, positions, true, false, dim);
            }
        };
        let one_line = !control.multiline;
        // The control's `:focus-visible` (a text control shows focus however
        // it came), bound to the frame's border and ring: focus moving
        // reruns those bindings, not this render.
        let focus = control.focus;
        let invalid = control.invalid;
        let aria = invalid.clone();
        let border = invalid.clone();
        let edge = invalid.clone();
        let theme = use_theme();
        let root = root
            .border_color(move || {
                if border.get() && !look.underline() {
                    theme.color(crate::theme::ColorRole::Destructive)
                } else {
                    look.border(focus.is_focused(), false)
                }
            })
            .edge_bar(move || look.edge(focus.is_focused(), edge.get()))
            .ring(move || look.ring(focus.is_focused(), invalid.get()));
        let InputGroupControl { el, made_with, .. } = control;
        let placement = positions.clone();
        let group_disabled = disabled;
        let field = el
            .disabled(move || group_disabled.get() || control.disabled.get())
            .map(move |el| el.aria_invalid(aria.clone()))
            .into_element();
        let field = if one_line {
            field.restyle(move |style| {
                let a = placement.get();
                let own = style.padding;
                let made_with = made_with.get();
                let beside = design.input_group().control_beside;
                style
                    .when(
                        own.left == made_with.left && a.contains(&InputGroupAlign::InlineStart),
                        |s| s.padding_left(beside),
                    )
                    .when(
                        own.right == made_with.right && a.contains(&InputGroupAlign::InlineEnd),
                        |s| s.padding_right(beside),
                    )
                    .when(
                        own.bottom == made_with.bottom && a.contains(&InputGroupAlign::BlockStart),
                        |s| s.padding_bottom(12.0),
                    )
                    .when(
                        own.top == made_with.top && a.contains(&InputGroupAlign::BlockEnd),
                        |s| s.padding_top(12.0),
                    )
                    .when(a.iter().any(|p| p.block()), |s| {
                        s.height(Length::Auto).line_height(17.0)
                    })
            })
        } else {
            field
        };
        children.push(field);
        ordered(root, children, positions, false, multiline, dim)
    }
}

/// Keep the control and its addons mounted as their visual and focus order changes.
fn ordered(
    root: Div,
    children: Vec<Element>,
    positions: Prop<Vec<InputGroupAlign>>,
    content: bool,
    multiline: bool,
    dim: impl Fn() -> bool + 'static,
) -> Element {
    let order = move |positions: &[InputGroupAlign]| {
        let mut ids: Vec<_> = (0..=positions.len()).collect();
        ids.sort_by_key(|&id| {
            positions.get(id).map_or(2, |a| {
                if content && *a != InputGroupAlign::BlockStart {
                    3
                } else {
                    a.order()
                }
            })
        });
        ids
    };
    let frame = positions.clone();
    let root = match positions.0 {
        gui::value::Value::Fixed(positions) => root
            .children(order(&positions).into_iter().filter_map(|id| children.get(id).cloned()))
            .into_element(),
        gui::value::Value::Bound(read) => root
            .child(gui::component::each(
                move || order(&read()),
                |id| *id,
                move |row| children.get(row.key()).cloned(),
            ))
            .into_element(),
    };
    root.restyle(move |style| {
        let block = frame.get().iter().any(|a| a.block());
        style
            .when(dim(), |s| s.opacity(0.5))
            .when(block || multiline, |s| s.height(Length::Auto))
            .when(block, |s| s.flex_direction(FlexDirection::Column))
    })
}

/// An addon's spacing by its place and content; a click on it focuses the control.
fn place(addon: InputGroupAddon, focus: Option<FocusHandle>, direct_input: bool, disabled: Prop<bool>) -> Element {
    let InputGroupAddon {
        align,
        el,
        has_button,
        has_kbd,
    } = addon;
    let design = use_design();
    let el = match focus {
        Some(focus) => el.on_click(move |_| focus.focus()),
        None => el,
    };
    el.into_element().restyle(move |s| {
        let parts = design.input_group();
        let pull = if has_button {
            parts.pull_button
        } else if has_kbd {
            parts.pull_kbd
        } else {
            0.0
        };
        let s = s.when(disabled.get(), |s| s.opacity(0.5));
        let borders = s.border_widths;
        match align.get() {
            InputGroupAlign::InlineStart => s.margin_left(pull),
            InputGroupAlign::InlineEnd => s.margin_right(pull),
            InputGroupAlign::BlockStart => s
                .padding_top(if direct_input {
                    parts.block_edge
                } else {
                    design.spacing().inset
                })
                .when(borders.bottom > 0.0, |s| s.padding_bottom(parts.block_edge)),
            InputGroupAlign::BlockEnd => s
                .padding_bottom(if direct_input {
                    parts.block_edge
                } else {
                    design.spacing().inset
                })
                .when(borders.top > 0.0, |s| s.padding_top(parts.block_edge)),
        }
    })
}

/// A button's size inside a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum InputGroupButtonSize {
    /// Uses the extra-small size from the component’s scale.
    #[default]
    Xs,
    /// Uses the small size from the component’s scale.
    Sm,
    /// Uses the extra-small square icon control from the component’s scale.
    IconXs,
    /// Uses the small square icon control from the component’s scale.
    IconSm,
}

/// A small button for an addon (ghost, `xs` by default in shadcn).
#[must_use]
pub fn input_group_button<V, S>(
    variant: impl IntoValue<ButtonVariant, V>,
    size: impl IntoValue<InputGroupButtonSize, S>,
) -> Div {
    // The button's own box (its 1 px clear border included), each size's
    // metrics over it; an icon child narrows nothing (no `data-icon`).
    let mut b = button(variant, ButtonSize::Default)
        .into_div()
        .named("input-group-button")
        .shadow(Shadows::new())
        .display(Display::Flex)
        .gap(8.0)
        .align_items(Align::Center);
    let size = Prop(size.into_value());
    let theme = use_theme();
    let design = use_design();
    let (style, bindings) = b.style_and_bindings();
    let base = style.clone();
    let bindings = bindings.cloned().unwrap_or_default();
    let sizes = gui::Computed::new(move || {
        let mut base = base.clone();
        bindings.apply_to(&mut base);
        let style = size_button(base, size.get(), theme, design);
        (style.width, style.height, style.padding, style.row_gap, style.shape)
    });
    b.width(move || sizes.with(|v| v.0))
        .height(move || sizes.with(|v| v.1))
        .padding(move || sizes.with(|v| v.2))
        .gap(move || sizes.with(|v| v.3))
        .shape(move || sizes.with(|v| v.4))
}

fn size_button(b: Style, size: InputGroupButtonSize, th: crate::ThemeHandle, design: crate::DesignHandle) -> Style {
    let parts = design.input_group();
    match size {
        InputGroupButtonSize::Xs => b
            .height(parts.button_xs_height)
            .gap(4.0)
            .padding_x(design.spacing().gap.default_size)
            .radius(th.corner(parts.button_xs_corner)),
        InputGroupButtonSize::Sm => match parts.button_sm {
            Some(sm) => b
                .height(sm.height)
                .padding_x(sm.padding_x)
                .gap(4.0)
                .radius(th.corner(sm.corner)),
            None => b,
        },
        InputGroupButtonSize::IconXs => b.size(24.0).radius(th.corner(parts.icon_xs_corner)).padding(0.0),
        InputGroupButtonSize::IconSm => b.size(parts.icon_sm_size).padding(0.0),
    }
}

/// Muted text in an addon (a unit, a prefix); icons in it are `size-4`.
#[must_use]
pub fn input_group_text() -> Div {
    let t = use_theme();
    let design = use_design();
    div()
        .named("input-group-text")
        .text_color(move || t.colors().muted_foreground)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .text_size(move || t.text(design.text().body).size)
        .line_height(move || t.text(design.text().body).line_height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{LYRA, MAIA, NOVA, VEGA};
    use gui::{Scenario, Signal};

    #[test]
    fn xs_button_padding_tracks_the_default_gap_on_the_mounted_button() -> Result<(), gui::ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::Xs)
                    .child(gui::text("Add"))
                    .into_element()
            },
            180,
            48,
            1.0,
        )?;
        let geometry = |scene: &Scenario| {
            let button = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("input-group-button"))
                .expect("mounted button");
            let bounds = button.bounds(gui::inspect::OUTSIDE);
            let content = button.content_box(gui::inspect::OUTSIDE);
            (
                button.id,
                content.x - bounds.x,
                bounds.x + bounds.width - content.x - content.width,
            )
        };
        scene.act("set Vega", || use_design().set(VEGA));
        scene.settle()?;
        let (id, start, end) = geometry(&scene);
        scene.act("increase the default gap", || {
            use_design().update(|d| d.spacing.gap.default_size += 4.0);
        });
        scene.settle()?;
        assert_eq!(geometry(&scene), (id, start + 4.0, end + 4.0));
        Ok(())
    }

    #[test]
    fn block_addon_edges_follow_the_control_and_facing_border() -> Result<(), gui::ScenarioError> {
        for start in [true, false] {
            for (kind, outer) in [("input", 14.0), ("textarea", 12.0), ("content", 12.0)] {
                let mut scene = Scenario::measuring(
                    move || {
                        let field = TextField::new("");
                        let group = match kind {
                            "input" => input_group(input_group_input(&field)),
                            "textarea" => input_group(input_group_textarea(&field)),
                            _ => input_group_content(div().height(20.0)),
                        };
                        let addon = if start {
                            input_group_addon(InputGroupAlign::BlockStart).border_bottom(1.0)
                        } else {
                            input_group_addon(InputGroupAlign::BlockEnd).border_top(1.0)
                        };
                        group.addon(addon.child(div().height(10.0))).into_element()
                    },
                    280,
                    240,
                    1.0,
                )?;
                scene.act("Luma and Sera block edges", || {
                    crate::use_design().update(|d| {
                        d.spacing.inset = 12.0;
                        d.parts.input_group.block_edge = 14.0;
                    })
                });
                scene.settle()?;
                let addon = scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some("input-group-addon"))
                    .expect("addon");
                let b = addon.bounds(gui::inspect::OUTSIDE);
                let c = addon.content_box(gui::inspect::OUTSIDE);
                let edges = (c.y - b.y, (b.y + b.height) - (c.y + c.height));
                assert_eq!(
                    edges,
                    if start { (outer, 15.0) } else { (15.0, outer) },
                    "{kind}, start={start}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn readonly_group_controls_allow_selection_and_follow_bound_mode() {
        for multiline in [false, true] {
            let field = TextField::new("copy");
            let locked = Signal::new(true);
            let mut scene = Scenario::measuring(
                move || {
                    let control = if multiline {
                        input_group_textarea(&field)
                    } else {
                        input_group_input(&field)
                    };
                    input_group(control.read_only(locked)).into_element()
                },
                280,
                100,
                1.0,
            )
            .expect("mount");
            scene.settle().expect("mount controls");
            scene.press(NamedKey::Tab, gui::Modifiers::default());
            scene.settle().expect("focus");
            assert!(
                scene.read(|| field.focus.is_focused()),
                "Tab focuses the read-only control"
            );
            scene.press(NamedKey::End, gui::Modifiers::default());
            scene.press(NamedKey::ArrowLeft, gui::Modifiers::default().shift(true));
            scene.settle().expect("selection");
            assert_eq!(field.edit.with_untracked(|e| e.selected_text().to_owned()), "y");
            scene.type_text("!");
            scene.press(NamedKey::Backspace, gui::Modifiers::default());
            scene.settle().expect("read only");
            assert_eq!(field.text(), "copy");
            scene.act("allow edits", || locked.set(false));
            scene.settle().expect("editable");
            scene.type_text("!");
            scene.settle().expect("replace selection");
            assert_eq!(field.text(), "cop!");
        }
    }

    #[test]
    fn addon_key_tracks_design_and_theme_without_remounting() {
        use crate::theme::{ColorRole, Scheme};

        let mut scene = Scenario::measuring(
            || {
                input_group(input_group_input(&TextField::new("")))
                    .addon(input_group_addon(InputGroupAlign::InlineEnd).kbd(crate::kbd().child(div().width(30.0))))
                    .into_element()
            },
            280,
            72,
            1.0,
        )
        .expect("mount");
        let design = use_design();
        let theme = use_theme();
        let mut id = None;
        for (style, scheme, role, alpha, width) in [
            (VEGA, Scheme::Light, ColorRole::Muted, 1.0, 38.0),
            (MAIA, Scheme::Light, ColorRole::MutedForeground, 0.1, 42.0),
            (MAIA, Scheme::Dark, ColorRole::MutedForeground, 0.1, 42.0),
            (NOVA, Scheme::Dark, ColorRole::Muted, 1.0, 38.0),
            (LYRA, Scheme::Light, ColorRole::Muted, 1.0, 38.0),
        ] {
            scene.act("set key design and palette", || {
                design.set(style);
                theme.update(|theme| theme.scheme = scheme);
            });
            scene.settle().expect("settled");
            let key = scene.last().nodes.iter().find(|n| n.name == Some("kbd")).expect("key");
            assert_eq!(key.id, *id.get_or_insert(key.id));
            assert_eq!(key.bounds(gui::inspect::OUTSIDE).width, width);
            assert_eq!(key.look.background, Some(theme.color(role).opacity(alpha)));
        }
    }

    #[test]
    fn disabled_editor_and_group_follow_the_live_design() {
        let group_off = Signal::new(false);
        let editor_off = Signal::new(false);
        let mut scene = Scenario::measuring(
            move || {
                input_group(input_group_input(&TextField::new("")).disabled(editor_off))
                    .disabled(group_off)
                    .addon(
                        input_group_addon(InputGroupAlign::InlineEnd)
                            .button(input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::Xs).disabled(true)),
                    )
                    .into_element()
            },
            280,
            72,
            1.0,
        )
        .expect("mount");
        let design = use_design();
        let mut id = None;
        for (style, group, editor, opacity) in [
            (NOVA, false, false, 1.0),
            (NOVA, false, true, 0.5),
            (VEGA, false, true, 1.0),
            (LYRA, true, false, 0.5),
            (MAIA, true, false, 1.0),
            (LYRA, false, false, 1.0),
        ] {
            scene.act("set disabled state and style", || {
                design.set(style);
                group_off.set(group);
                editor_off.set(editor);
            });
            scene.settle().expect("settled");
            let root = scene
                .last()
                .nodes
                .iter()
                .find(|node| node.name == Some("input-group"))
                .expect("group");
            assert_eq!(root.id, *id.get_or_insert(root.id));
            assert_eq!(root.look.opacity, opacity);
        }
    }
}
