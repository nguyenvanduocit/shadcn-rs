//! A sidebar with a retained panel, inset, and menu controls.
use crate::button::{ButtonSize, ButtonVariant, button};
use crate::focus::StateLook;
use crate::form::Prop;
use crate::input::input;
use crate::part::{Brand, ScopedPart};
use crate::separator::{Orientation, separator};
use crate::skeleton::skeleton;
use crate::theme::{ColorRole, use_theme};
use crate::tooltip::tooltip;
use gui::component::once;
use gui::prelude::*;
use gui::value::{Bindings, IntoValue, Value};
use gui::{
    Bind, Color, Computed, Div, Element, Key, KeyEvent, Properties, Shadow, Side, Style, TextField, div, icon, px,
};

/// `--sidebar-width`: 16rem.
pub const SIDEBAR_WIDTH: f32 = 256.0;
/// `--sidebar-width-icon`: 3rem.
pub const SIDEBAR_WIDTH_ICON: f32 = 48.0;
/// With ⌘ or Ctrl, toggles the sidebar.
const SHORTCUT: &str = "b";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarSide {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarVariant {
    #[default]
    Sidebar,
    Floating,
    Inset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarCollapsible {
    #[default]
    Offcanvas,
    Icon,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidebarProps {
    pub side: SidebarSide,
    pub variant: SidebarVariant,
    pub collapsible: SidebarCollapsible,
}

#[derive(Clone, Copy)]
struct SidebarState {
    props: Computed<SidebarProps>,
    open: once::UseModel<bool>,
}
impl SidebarState {
    fn icons(self) -> bool {
        self.props.get().collapsible == SidebarCollapsible::Icon && self.open.get() == Some(false)
    }
    fn offcanvas(self) -> bool {
        self.props.get().collapsible == SidebarCollapsible::Offcanvas && self.open.get() == Some(false)
    }
    fn padded(self) -> bool {
        let p = self.props.get();
        p.collapsible != SidebarCollapsible::None && p.variant != SidebarVariant::Sidebar
    }
    fn floating(self) -> bool {
        self.padded() && self.props.get().variant == SidebarVariant::Floating
    }
    fn left(self) -> bool {
        self.props.get().side == SidebarSide::Left
    }
    fn toggle(self) {
        self.open.update(|open| *open = !*open);
    }
}

pub enum SidebarParent {}
pub type SidebarPart<'s> = ScopedPart<'s, SidebarParent>;

#[derive(Clone, Copy)]
pub struct SidebarCx<'s> {
    state: SidebarState,
    brand: Brand<'s>,
}

pub fn sidebar_provider<M>(
    open: impl Into<Bind<bool>>,
    props: impl IntoValue<SidebarProps, M>,
    build: impl for<'s> FnOnce(SidebarCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let open = open.into();
    let props = Prop(props.into_value());
    once::component(move || {
        let state = SidebarState {
            props: Computed::new(move || props.get()),
            open: once::use_model(open),
        };
        build(SidebarCx {
            state,
            brand: Default::default(),
        })
    })
}

fn is_shortcut(e: &KeyEvent) -> bool {
    (e.modifiers.command || e.modifiers.control)
        && matches!(&e.key, Key::Character(c) if c.eq_ignore_ascii_case(SHORTCUT))
}

/// A 1px outline drawn as a shadow (`shadow-[0_0_0_1px_<color>]`).
fn outline(color: gui::Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: 1.0,
        color,
    }
}

fn ring_on<S: Styled>(mut el: S, i: Interaction) -> S {
    let base = el.style_mut().ring;
    let t = use_theme();
    el.ring(move || {
        if i.focus_visible() {
            Some(Ring::new(2.0, t.color(ColorRole::SidebarRing)))
        } else {
            base
        }
    })
}
fn panel_shadow(on: bool) -> Shadows {
    if on {
        [
            Shadow {
                x: 0.0,
                y: 1.0,
                blur: 3.0,
                spread: 0.0,
                color: Color::BLACK.opacity(0.1),
            },
            Shadow {
                x: 0.0,
                y: 1.0,
                blur: 2.0,
                spread: -1.0,
                color: Color::BLACK.opacity(0.1),
            },
        ]
        .into()
    } else {
        Shadows::new()
    }
}

impl<'s> SidebarCx<'s> {
    pub fn layout(self, style: impl FnOnce(Div) -> Div, parts: impl IntoIterator<Item = SidebarPart<'s>>) -> Div {
        let state = self.state;
        let t = use_theme();
        style(
            div()
                .named("sidebar-wrapper")
                .size(pct(100.0))
                .display(Display::Flex)
                .flex_direction(move || {
                    if state.left() {
                        FlexDirection::Row
                    } else {
                        FlexDirection::RowReverse
                    }
                })
                .background(move || {
                    (state.props.get().variant == SidebarVariant::Inset).then(|| t.color(ColorRole::Sidebar))
                }),
        )
        .on_key_down(move |event| {
            let hit = is_shortcut(event);
            if hit {
                state.toggle();
            }
            hit
        })
        .children(parts.into_iter().map(ScopedPart::take))
    }
    pub fn panel(self, build: impl FnOnce(Div) -> Div) -> SidebarPart<'s> {
        let sb = self.state;
        let t = use_theme();
        let offset = move || if sb.offcanvas() { -SIDEBAR_WIDTH } else { 0.0 };
        let bordered = move || sb.props.get().collapsible != SidebarCollapsible::None && !sb.padded();
        let panel = build(
            div()
                .named("sidebar-inner")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .size(pct(100.0))
                .position(Position::Relative)
                .background(move || t.color(ColorRole::Sidebar))
                .border(move || if sb.floating() { 1.0 } else { 0.0 })
                .border_color(move || t.color(ColorRole::SidebarBorder))
                .radius(move || if sb.floating() { 10.0 } else { 0.0 })
                .shadow(move || panel_shadow(sb.floating())),
        );
        let container = div()
            .named("sidebar-container")
            .transition(Properties::INSET | Properties::WIDTH)
            .duration_ms(200.0)
            .ease(Easing::Linear)
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(move || {
                if sb.icons() {
                    SIDEBAR_WIDTH_ICON + if sb.padded() { 18.0 } else { 0.0 }
                } else {
                    SIDEBAR_WIDTH
                }
            })
            .display(Display::Flex)
            .left(move || if sb.left() { px(offset()) } else { Length::Auto })
            .right(move || if sb.left() { Length::Auto } else { px(offset()) })
            .padding(move || if sb.padded() { 8.0 } else { 0.0 })
            .border_right(move || if bordered() && sb.left() { 1.0 } else { 0.0 })
            .border_left(move || if bordered() && !sb.left() { 1.0 } else { 0.0 })
            .border_color(move || t.color(ColorRole::Border))
            .child(panel);
        ScopedPart::new(
            div()
                .named("sidebar")
                .transition(Properties::WIDTH)
                .duration_ms(200.0)
                .ease(Easing::Linear)
                .position(Position::Relative)
                .height(pct(100.0))
                .flex_shrink(0.0)
                .width(move || {
                    if sb.offcanvas() {
                        0.0
                    } else if sb.icons() {
                        SIDEBAR_WIDTH_ICON + if sb.padded() { 16.0 } else { 0.0 }
                    } else {
                        SIDEBAR_WIDTH
                    }
                })
                .text_color(move || t.color(ColorRole::SidebarForeground))
                .child(container),
        )
    }
    pub fn inset(self, build: impl FnOnce(Div) -> Div) -> SidebarPart<'s> {
        let sb = self.state;
        let t = use_theme();
        let inset = move || sb.props.get().variant == SidebarVariant::Inset;
        ScopedPart::new(build(
            div()
                .named("sidebar-inset")
                .background(move || t.color(ColorRole::Background))
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .flex(Flex::grow(1.0))
                .min_width(0.0)
                .margin(move || if inset() { 8.0 } else { 0.0 })
                .margin_left(move || {
                    if inset() && sb.open.get() == Some(false) {
                        8.0
                    } else {
                        0.0
                    }
                })
                .radius(move || if inset() { 14.0 } else { 0.0 })
                .shadow(move || panel_shadow(inset())),
        ))
    }
    pub fn trigger(self) -> Div {
        let sb = self.state;
        button(ButtonVariant::Ghost, ButtonSize::IconSm)
            .named("sidebar-trigger")
            .child(icon(gui::Icon::PanelLeft))
            .into_div()
            .on_click(move |_| sb.toggle())
    }
    pub fn rail(self) -> Div {
        let sb = self.state;
        let t = use_theme();
        let i = Interaction::new();
        let reach = move || px(if sb.padded() { -16.0 } else { -8.0 });
        let line = div()
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(2.0)
            .left(move || Length::Fraction(if sb.offcanvas() { 1.0 } else { 0.5 }))
            .background(move || i.hovered().then(|| t.color(ColorRole::SidebarBorder)));
        div()
            .named("sidebar-rail")
            .interaction(i)
            .transition(Properties::ALL)
            .ease(Easing::Linear)
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(16.0)
            .display(Display::Flex)
            .cursor(gui::Cursor::ResizeColumn)
            .right(move || if sb.left() { reach() } else { Length::Auto })
            .left(move || if sb.left() { Length::Auto } else { reach() })
            .background(move || (sb.offcanvas() && i.hovered()).then(|| t.color(ColorRole::Sidebar)))
            .on_click(move |_| sb.toggle())
            .child(line)
    }
    pub fn content(self) -> Div {
        let sb = self.state;
        div()
            .named("sidebar-content")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_height(0.0)
            .flex(Flex::grow(1.0))
            .gap(8.0)
            .overflow_x(Overflow::Hidden)
            .overflow_y(move || if sb.icons() { Overflow::Hidden } else { Overflow::Scroll })
    }
    pub fn group_label(self) -> Div {
        let sb = self.state;
        let t = use_theme();
        div()
            .named("sidebar-group-label")
            .transition(Properties::MARGIN | Properties::OPACITY)
            .duration_ms(200.0)
            .ease(Easing::Linear)
            .text_color(move || t.color(ColorRole::SidebarForeground).opacity(0.7))
            .display(Display::Flex)
            .height(32.0)
            .flex_shrink(0.0)
            .align_items(Align::Center)
            .radius(8.0)
            .padding_x(8.0)
            .text_size(12.0)
            .line_height(16.0)
            .font_weight(500)
            .with_interaction(ring_on)
            .margin_top(move || if sb.icons() { -32.0 } else { 0.0 })
            .opacity(move || if sb.icons() { 0.0 } else { 1.0 })
            .pass_through_all(move || sb.icons())
    }
    pub fn group_action(self) -> Div {
        let sb = self.state;
        let t = use_theme();
        div()
            .named("sidebar-group-action")
            .transition(Properties::TRANSFORM)
            .position(Position::Absolute)
            .top(14.0)
            .right(12.0)
            .display(move || if sb.icons() { Display::None } else { Display::Flex })
            .size(20.0)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .radius(8.0)
            .focusable()
            .with_interaction(|d, i| {
                ring_on(
                    d.background(move || i.hovered().then(|| t.color(ColorRole::SidebarAccent)))
                        .text_color(move || {
                            t.color(if i.hovered() {
                                ColorRole::SidebarAccentForeground
                            } else {
                                ColorRole::SidebarForeground
                            })
                        }),
                    i,
                )
            })
    }
    pub fn menu_sub(self) -> Div {
        let sb = self.state;
        let t = use_theme();
        div()
            .named("sidebar-menu-sub")
            .border_left(1.0)
            .border_color(move || t.color(ColorRole::SidebarBorder))
            .margin_x(14.0)
            .position(Position::Relative)
            .left(px(1.0))
            .display(move || if sb.icons() { Display::None } else { Display::Flex })
            .flex_direction(FlexDirection::Column)
            .min_width(0.0)
            .gap(4.0)
            .padding_x(10.0)
            .padding_y(2.0)
    }
    pub fn menu_item(self) -> SidebarMenuItem {
        let i = Interaction::new();
        SidebarMenuItem {
            root: div()
                .named("sidebar-menu-item")
                .position(Position::Relative)
                .interaction(i),
            item: i,
            state: self.state,
        }
    }
    pub fn menu_button<M>(self, props: impl IntoValue<SidebarMenuButtonProps, M>) -> SidebarMenuButton {
        menu_button(Some(self.state), props.into_value())
    }
}
#[must_use]
pub fn sidebar_header() -> Div {
    div()
        .named("sidebar-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(8.0)
}

#[must_use]
pub fn sidebar_footer() -> Div {
    div()
        .named("sidebar-footer")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(8.0)
}

#[must_use]
pub fn sidebar_separator() -> Div {
    let t = use_theme();
    separator(Orientation::Horizontal)
        .named("sidebar-separator")
        .background(move || t.color(ColorRole::SidebarBorder))
        .margin_x(8.0)
        .width(Length::Auto)
}

/// A search field sized for the sidebar.
#[must_use]
pub fn sidebar_input(field: &TextField) -> crate::input::Input {
    let t = use_theme();
    input()
        .field(*field)
        .named("sidebar-input")
        .background(move || t.color(ColorRole::Background))
        .height(32.0)
        .width(pct(100.0))
        .shadow(Shadows::new())
}

#[must_use]
pub fn sidebar_group() -> Div {
    div()
        .named("sidebar-group")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .padding(8.0)
}

#[must_use]
pub fn sidebar_group_content() -> Div {
    div()
        .named("sidebar-group-content")
        .width(pct(100.0))
        .text_size(14.0)
        .line_height(20.0)
}

#[must_use]
pub fn sidebar_menu() -> Div {
    div()
        .named("sidebar-menu")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(4.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarMenuButtonVariant {
    #[default]
    Default,
    Outline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarMenuButtonSize {
    #[default]
    Default,
    Sm,
    Lg,
}

impl SidebarMenuButtonSize {
    /// How far below the item's top its action and badge sit, in pixels (`top-1` … `top-2.5`).
    fn inner_top(self) -> f32 {
        match self {
            Self::Sm => 4.0,
            Self::Default => 6.0,
            Self::Lg => 10.0,
        }
    }
}

/// The props of [`sidebar_menu_button`] beyond its item.
#[derive(Clone, Default)]
pub struct SidebarMenuButtonProps {
    pub variant: SidebarMenuButtonVariant,
    pub size: SidebarMenuButtonSize,
    pub active: Option<gui::value::Value<bool>>,
    /// Shown to the right while the sidebar is collapsed and the pointer is on the item.
    pub tooltip: Option<String>,
}

impl SidebarMenuButtonProps {
    #[must_use]
    pub fn is_active<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.active = Some(value.into_value());
        self
    }
}

pub struct SidebarMenuItem {
    root: Div,
    item: Interaction,
    state: SidebarState,
}
impl SidebarMenuItem {
    pub fn child(mut self, node: impl IntoElement) -> Self {
        self.root = self.root.child(node);
        self
    }
    pub fn action<S, H>(
        self,
        size: impl IntoValue<SidebarMenuButtonSize, S>,
        hover: impl IntoValue<bool, H>,
        content: impl IntoElement,
    ) -> Self {
        let size = Prop(size.into_value());
        let hover = Prop(hover.into_value());
        let t = use_theme();
        let i = self.item;
        let sb = self.state;
        self.child(
            div()
                .named("sidebar-menu-action")
                .transition(Properties::TRANSFORM)
                .position(Position::Absolute)
                .top(move || size.get().inner_top())
                .right(4.0)
                .display(move || if sb.icons() { Display::None } else { Display::Flex })
                .size(20.0)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(8.0)
                .focusable()
                .with_interaction(|d, own| {
                    ring_on(
                        d.background(move || own.hovered().then(|| t.color(ColorRole::SidebarAccent)))
                            .text_color(move || {
                                t.color(if own.hovered() || i.hovered() {
                                    ColorRole::SidebarAccentForeground
                                } else {
                                    ColorRole::SidebarForeground
                                })
                            }),
                        own,
                    )
                })
                .opacity(move || if hover.get() && !i.hovered() { 0.0 } else { 1.0 })
                .child(content),
        )
    }
    pub fn badge<S>(self, size: impl IntoValue<SidebarMenuButtonSize, S>, content: impl IntoElement) -> Self {
        let size = Prop(size.into_value());
        let sb = self.state;
        let i = self.item;
        let t = use_theme();
        self.child(
            div()
                .named("sidebar-menu-badge")
                .pass_through()
                .position(Position::Absolute)
                .top(move || size.get().inner_top())
                .right(4.0)
                .display(move || if sb.icons() { Display::None } else { Display::Flex })
                .height(20.0)
                .min_width(20.0)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(8.0)
                .padding_x(4.0)
                .text_size(12.0)
                .line_height(16.0)
                .font_weight(500)
                .text_color(move || {
                    t.color(if i.hovered() {
                        ColorRole::SidebarAccentForeground
                    } else {
                        ColorRole::SidebarForeground
                    })
                })
                .child(content),
        )
    }
}
impl Fluent for SidebarMenuItem {}
impl IntoElement for SidebarMenuItem {
    fn into_element(self) -> Element {
        self.root.into_element()
    }
}

pub struct SidebarMenuButton {
    root: Div,
    tooltip: Option<Prop<SidebarMenuButtonProps>>,
    state: Option<SidebarState>,
}
impl SidebarMenuButton {
    pub fn named(mut self, name: &'static str) -> Self {
        self.root = self.root.named(name);
        self
    }
    pub fn child(mut self, node: impl IntoElement) -> Self {
        self.root = self.root.child(node);
        self
    }
    pub fn on_click(mut self, f: impl Fn(&gui::ClickEvent) + 'static) -> Self {
        self.root = self.root.on_click(f);
        self
    }
}
impl Fluent for SidebarMenuButton {}
impl Styled for SidebarMenuButton {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut Bindings>) {
        self.root.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<Interaction> {
        self.root.node_interaction()
    }
}
impl IntoElement for SidebarMenuButton {
    fn into_element(self) -> Element {
        let Some(props) = self.tooltip else {
            return self.root.into_element();
        };
        let label = props.clone();
        let sb = self.state;
        tooltip(
            self.root,
            gui::text_bound(move || label.get().tooltip.unwrap_or_default()),
        )
        .width(pct(100.0))
        .side(Side::Right)
        .enabled_when(move || sb.is_some_and(|s| s.open.get() == Some(false)) && props.get().tooltip.is_some())
        .into_element()
    }
}
pub fn sidebar_menu_button<M>(props: impl IntoValue<SidebarMenuButtonProps, M>) -> SidebarMenuButton {
    menu_button(None, props.into_value())
}
fn menu_button(sb: Option<SidebarState>, value: Value<SidebarMenuButtonProps>) -> SidebarMenuButton {
    let has_tooltip = !matches!(&value,Value::Fixed(v) if v.tooltip.is_none());
    let props = Prop(value);
    let t = use_theme();
    let i = Interaction::new();
    let icons = move || sb.is_some_and(SidebarState::icons);
    let size = {
        let props = props.clone();
        move || props.get().size
    };
    let height = size.clone();
    let small = size.clone();
    let active = {
        let props = props.clone();
        move || props.get().active.is_some_and(|v| Prop(v).get())
    };
    let outline_variant = {
        let props = props.clone();
        move || props.get().variant == SidebarMenuButtonVariant::Outline
    };
    let accent = {
        let active = active.clone();
        move || active() || i.hovered() || i.pressed()
    };
    let bg = accent.clone();
    let outlined = outline_variant.clone();
    let root = div()
        .named("sidebar-menu-button")
        .interaction(i)
        .transition(Properties::WIDTH | Properties::HEIGHT | Properties::PADDING)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .overflow(Overflow::Hidden)
        .radius(8.0)
        .text_align(TextAlign::Left)
        .focusable()
        .width(move || if icons() { px(32.0) } else { pct(100.0) })
        .height(move || {
            if icons() {
                32.0
            } else {
                match height() {
                    SidebarMenuButtonSize::Lg => 48.0,
                    SidebarMenuButtonSize::Sm => 28.0,
                    SidebarMenuButtonSize::Default => 32.0,
                }
            }
        })
        .padding(move || {
            if icons() && size() == SidebarMenuButtonSize::Lg {
                0.0
            } else {
                8.0
            }
        })
        .text_size({
            let small = small.clone();
            move || {
                if small() == SidebarMenuButtonSize::Sm {
                    12.0
                } else {
                    14.0
                }
            }
        })
        .line_height(move || {
            if small() == SidebarMenuButtonSize::Sm {
                16.0
            } else {
                20.0
            }
        })
        .font_weight(move || if active() { 500 } else { 400 })
        .background(move || {
            if bg() {
                t.color(ColorRole::SidebarAccent)
            } else if outlined() {
                t.color(ColorRole::Background)
            } else {
                Color::TRANSPARENT
            }
        })
        .text_color(move || accent().then(|| t.color(ColorRole::SidebarAccentForeground)))
        .shadow(move || {
            if outline_variant() {
                [outline(t.color(if i.hovered() {
                    ColorRole::SidebarAccent
                } else {
                    ColorRole::SidebarBorder
                }))]
                .into()
            } else {
                Shadows::new()
            }
        });
    SidebarMenuButton {
        root: ring_on(root, i).dim_disabled(i, 0.5),
        tooltip: has_tooltip.then_some(props),
        state: sb,
    }
}
/// A placeholder menu item while the menu loads; `id` picks its width (50–90%).
#[must_use]
pub fn sidebar_menu_skeleton<I, S>(id: impl IntoValue<String, I>, show_icon: impl IntoValue<bool, S>) -> Div {
    let id = Prop(id.into_value());
    let show_icon = Prop(show_icon.into_value());
    div()
        .named("sidebar-menu-skeleton")
        .display(Display::Flex)
        .height(32.0)
        .align_items(Align::Center)
        .gap(8.0)
        .radius(8.0)
        .padding_x(8.0)
        .child(gui::component::show(move || show_icon.get(), || skeleton().size(16.0)))
        .child(
            skeleton()
                .height(16.0)
                .width(move || Length::Fraction(skeleton_width(&id.get())))
                .min_width(0.0),
        )
}

/// shadcn's id hash, giving a stable width between 50% and 90%.
fn skeleton_width(id: &str) -> f32 {
    let mut hash: u32 = 0;
    for c in id.chars() {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(c));
    }
    hash = (hash ^ (hash >> 16)).wrapping_mul(0x045D_9F3B);
    hash ^= hash >> 16;
    let step = u8::try_from(hash.checked_rem(40).unwrap_or(0)).unwrap_or(0);
    (50.0 + f32::from(step)) / 100.0
}

#[must_use]
pub fn sidebar_menu_sub_item() -> Div {
    div().named("sidebar-menu-sub-item").position(Position::Relative)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarMenuSubButtonSize {
    Sm,
    #[default]
    Md,
}

pub fn sidebar_menu_sub_button<S, A>(
    size: impl IntoValue<SidebarMenuSubButtonSize, S>,
    active: impl IntoValue<bool, A>,
) -> Div {
    let t = use_theme();
    let size = Prop(size.into_value());
    let height = size.clone();
    let active = Prop(active.into_value());
    div()
        .named("sidebar-menu-sub-button")
        .display(Display::Flex)
        .height(28.0)
        .min_width(0.0)
        .position(Position::Relative)
        .left(px(-1.0))
        .align_items(Align::Center)
        .gap(8.0)
        .overflow(Overflow::Hidden)
        .radius(8.0)
        .padding_x(8.0)
        .focusable()
        .with_interaction(|d, i| {
            let accent = move || active.get() || i.hovered() || i.pressed();
            let bg = accent.clone();
            ring_on(
                d.background(move || bg().then(|| t.color(ColorRole::SidebarAccent)))
                    .text_color(move || {
                        t.color(if accent() {
                            ColorRole::SidebarAccentForeground
                        } else {
                            ColorRole::SidebarForeground
                        })
                    }),
                i,
            )
            .dim_disabled(i, 0.5)
        })
        .text_size(move || {
            if size.get() == SidebarMenuSubButtonSize::Sm {
                12.0
            } else {
                14.0
            }
        })
        .line_height(move || {
            if height.get() == SidebarMenuSubButtonSize::Sm {
                16.0
            } else {
                20.0
            }
        })
}
