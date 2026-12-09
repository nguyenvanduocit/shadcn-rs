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

/// Selects the window edge occupied by the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarSide {
    /// Places the surface along the left edge.
    #[default]
    Left,
    /// Places the surface along the right edge.
    Right,
}

/// Selects the visual treatment applied to the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarVariant {
    /// Lays out the navigation as an edge panel.
    #[default]
    Sidebar,
    /// Insets the navigation panel from the window edges.
    Floating,
    /// Uses the inset layout for the adjacent content.
    Inset,
}

/// Chooses how the sidebar presents its collapsed state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarCollapsible {
    /// Moves the panel offscreen when collapsed.
    #[default]
    Offcanvas,
    /// Collapses the panel to an icon-only rail.
    Icon,
    /// Keeps the panel expanded.
    None,
}

/// Configures the sidebar’s placement, appearance and collapse behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SidebarProps {
    /// Window edge occupied by the navigation panel.
    pub side: SidebarSide,
    /// Visual treatment applied to the sidebar.
    pub variant: SidebarVariant,
    /// Presentation to use when the panel collapses.
    pub collapsible: SidebarCollapsible,
}

impl SidebarProps {
    setters!(const
        side: SidebarSide,
        variant: SidebarVariant,
        collapsible: SidebarCollapsible,
    );
}

#[derive(Clone, Copy)]
struct SidebarState {
    props: Computed<SidebarProps>,
    open: once::UseModel<bool>,
    /// The sidebar's claim on the window's automatic page (D315), held by
    /// the provider's scope: the active menu button labels it.
    page: gui::Signal<std::rc::Rc<PageClaim>>,
}

/// The provider's claim on the page, and which menu button labelled it last
/// (`0`: none), so a button that stops being active clears only its own
/// label, whatever order the buttons' effects run in.
struct PageClaim {
    claim: std::rc::Weak<gui::profile::AutoPage>,
    holder: gui::engine::WorldCell<u32>,
    issued: gui::engine::WorldCell<u32>,
    /// Bumped when the holder unmounts: the active buttons label again.
    epoch: gui::Signal<u32>,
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

/// Brands children accepted by the sidebar scope.
pub enum SidebarParent {}
/// A child accepted only by the matching sidebar scope.
pub type SidebarPart<'s> = ScopedPart<'s, SidebarParent>;

/// Creates parts tied to one sidebar instance.
#[derive(Clone, Copy)]
pub struct SidebarCx<'s> {
    state: SidebarState,
    brand: Brand<'s>,
}

/// The sidebar's claim on the automatic page, held by the calling scope.
fn claim_page() -> gui::Signal<std::rc::Rc<PageClaim>> {
    let claim = std::rc::Rc::new(gui::profile::auto_page());
    let page = gui::Signal::new(std::rc::Rc::new(PageClaim {
        claim: std::rc::Rc::downgrade(&claim),
        holder: gui::engine::WorldCell::new("the sidebar's page label", 0),
        issued: gui::engine::WorldCell::new("the sidebar's menu buttons", 0),
        epoch: gui::Signal::new(0),
    }));
    gui::on_cleanup(move || drop(claim));
    page
}

/// Shares the open state and sidebar options with the parts created by the layout builder.
pub fn sidebar_provider<M>(
    open: impl Into<Bind<bool>>,
    props: impl IntoValue<SidebarProps, M>,
    build: impl for<'s> FnOnce(SidebarCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let open = open.into();
    let props = Prop(props.into_value());
    once::component(move || {
        let page = claim_page();
        let state = SidebarState {
            props: Computed::new(move || props.get()),
            open: once::use_model(open),
            page,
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
    Shadow::default().x(0.0).y(0.0).blur(0.0).spread(1.0).color(color)
}

fn ring_on<S: Styled>(mut el: S, i: Interaction) -> S {
    let design = crate::use_design();
    let base = el.style_mut().ring;
    let t = use_theme();
    el.ring(move || {
        if i.focus_visible() {
            Some(Ring::new(design.sidebar().focus_ring, t.color(ColorRole::SidebarRing)))
        } else {
            base
        }
    })
}
fn panel_shadow(on: bool) -> Shadows {
    if on {
        [
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(3.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(-1.0)
                .color(Color::BLACK.opacity(0.1)),
        ]
        .into()
    } else {
        Shadows::new()
    }
}

impl<'s> SidebarCx<'s> {
    /// Places the scoped sidebar and inset content in the styled layout root.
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
    /// Places the navigation surface at the configured edge using the sidebar fill and border tokens.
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
    /// Places application content beside the sidebar on the theme’s background surface.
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
    /// Builds a control that toggles the sidebar’s expanded state.
    pub fn trigger(self) -> Div {
        let sb = self.state;
        button(ButtonVariant::Ghost, ButtonSize::IconSm)
            .named("sidebar-trigger")
            .child(icon(gui::Icon::PanelLeft))
            .into_div()
            .on_click(move |_| sb.toggle())
    }
    /// Adds a clickable edge that toggles the panel and highlights its border on hover.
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
    /// Creates the scrolling region between the header and footer.
    pub fn content(self) -> Div {
        let design = crate::use_design();
        let sb = self.state;
        div()
            .named("sidebar-content")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_height(0.0)
            .flex(Flex::grow(1.0))
            .gap(move || design.sidebar().content_gap)
            .overflow_x(Overflow::Hidden)
            .overflow_y(move || if sb.icons() { Overflow::Hidden } else { Overflow::Scroll })
    }
    /// Builds the sidebar group label. Reads `SidebarForeground` from the theme.
    pub fn group_label(self) -> Div {
        let design = crate::use_design();
        let sb = self.state;
        let t = use_theme();
        div()
            .named("sidebar-group-label")
            .provide_content(t.bind_text(move || design.sidebar().group_label))
            .transition(Properties::MARGIN | Properties::OPACITY)
            .duration_ms(200.0)
            .ease(Easing::Linear)
            .text_color(move || t.color(ColorRole::SidebarForeground).opacity(0.7))
            .display(Display::Flex)
            .height(32.0)
            .flex_shrink(0.0)
            .align_items(Align::Center)
            .radius(8.0)
            .padding_x(move || design.sidebar().row_padding_x)
            .with_interaction(ring_on)
            .margin_top(move || if sb.icons() { -32.0 } else { 0.0 })
            .opacity(move || if sb.icons() { 0.0 } else { 1.0 })
            .pass_through_all(move || sb.icons())
    }
    /// Builds the sidebar group action. Reads `SidebarAccent`, `SidebarAccentForeground`, `SidebarForeground` from the theme.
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
    /// Groups nested navigation entries alongside a rule in the sidebar border colour.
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
    /// Starts a menu entry that can include a button, action and badge.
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
    /// Creates a navigation control whose size, variant and active state follow the supplied props.
    pub fn menu_button<M>(self, props: impl IntoValue<SidebarMenuButtonProps, M>) -> SidebarMenuButton {
        menu_button(Some(self.state), props.into_value())
    }
}
/// Creates a container for content above the sidebar’s scrolling region.
#[must_use]
pub fn sidebar_header() -> Div {
    div()
        .named("sidebar-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(8.0)
}

/// Creates a container for content below the sidebar’s scrolling region.
#[must_use]
pub fn sidebar_footer() -> Div {
    div()
        .named("sidebar-footer")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(8.0)
}

/// Draws a dividing line between sidebar regions in the sidebar border colour.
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

/// Starts a section for related navigation entries and their group label.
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

/// Creates the body underneath a sidebar group label.
#[must_use]
pub fn sidebar_group_content() -> Div {
    let (theme, design) = (use_theme(), crate::use_design());
    div()
        .named("sidebar-group-content")
        .width(pct(100.0))
        .provide_content(theme.bind_text(move || design.text().body))
}

/// Creates a vertical list for sidebar navigation entries.
#[must_use]
pub fn sidebar_menu() -> Div {
    let design = crate::use_design();
    div()
        .named("sidebar-menu")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(move || design.sidebar().menu_gap)
}

/// Selects the visual treatment applied to the sidebar menu button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarMenuButtonVariant {
    /// Uses the preset’s standard sidebar menu button treatment.
    #[default]
    Default,
    /// Draws an outlined surface.
    Outline,
}

/// Selects the dimensions used to lay out the sidebar menu button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarMenuButtonSize {
    /// Uses the standard control dimensions.
    #[default]
    Default,
    /// Uses the small size from the component’s scale.
    Sm,
    /// Uses the large size from the component’s scale.
    Lg,
}

impl SidebarMenuButtonSize {
    /// How far below the item's top its action and badge sit, in pixels (`top-1` … `top-2.5`).
    fn inner_top(self, offsets: [f32; 3]) -> f32 {
        match self {
            Self::Sm => offsets[0],
            Self::Default => offsets[1],
            Self::Lg => offsets[2],
        }
    }
}

/// The props of [`sidebar_menu_button`] beyond its item.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct SidebarMenuButtonProps {
    /// Visual treatment applied to the sidebar menu button.
    pub variant: SidebarMenuButtonVariant,
    /// Size used to lay out the sidebar menu button.
    pub size: SidebarMenuButtonSize,
    /// Optional binding for the highlighted navigation state.
    pub active: Option<gui::value::Value<bool>>,
    /// Shown to the right while the sidebar is collapsed and the pointer is on the item.
    pub tooltip: Option<String>,
}

impl SidebarMenuButtonProps {
    setters!(
        variant: SidebarMenuButtonVariant,
        size: SidebarMenuButtonSize,
        active: Option<gui::value::Value<bool>>,
        tooltip: Option<String>,
    );
}

impl SidebarMenuButtonProps {
    /// Controls the active appearance of the sidebar menu entry.
    #[must_use]
    pub fn is_active<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.active = Some(value.into_value());
        self
    }
}

/// Groups a sidebar entry with optional auxiliary actions and a badge.
pub struct SidebarMenuItem {
    root: Div,
    item: Interaction,
    state: SidebarState,
}
impl SidebarMenuItem {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, node: impl IntoElement) -> Self {
        self.root = self.root.child(node);
        self
    }
    /// Builds the sidebar action around the supplied content. Reads `SidebarAccent`, `SidebarAccentForeground`, `SidebarForeground` from the theme.
    pub fn action<S, H>(
        self,
        size: impl IntoValue<SidebarMenuButtonSize, S>,
        hover: impl IntoValue<bool, H>,
        content: impl IntoElement,
    ) -> Self {
        let design = crate::use_design();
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
                .top(move || size.get().inner_top(design.sidebar().adornment_top))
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
    /// Builds the sidebar badge around the supplied content. Reads `SidebarAccentForeground`, `SidebarForeground` from the theme.
    pub fn badge<S>(self, size: impl IntoValue<SidebarMenuButtonSize, S>, content: impl IntoElement) -> Self {
        let design = crate::use_design();
        let size = Prop(size.into_value());
        let sb = self.state;
        let i = self.item;
        let t = use_theme();
        self.child(
            div()
                .named("sidebar-menu-badge")
                .pass_through()
                .position(Position::Absolute)
                .top(move || size.get().inner_top(design.sidebar().adornment_top))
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

/// A styled navigation control that accepts content and click handling.
pub struct SidebarMenuButton {
    root: Div,
    tooltip: Option<Prop<SidebarMenuButtonProps>>,
    state: Option<SidebarState>,
    /// While active, the page it names (D315): its `named(..)`, else its site.
    page: Option<ActivePage>,
}

/// What an active menu button tells the sidebar's page claim.
struct ActivePage {
    active: std::rc::Rc<dyn Fn() -> bool>,
    name: Option<&'static str>,
    site: gui::profile::PageSite,
}
impl SidebarMenuButton {
    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.root = self.root.named(name);
        if let Some(page) = &mut self.page {
            page.name = Some(name);
        }
        self
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, node: impl IntoElement) -> Self {
        self.root = self.root.child(node);
        self
    }
    /// Attaches a click handler to the underlying node.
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
        if let (Some(state), Some(page)) = (self.state, self.page) {
            let id = state.page.with_untracked(|c| {
                let id = c.issued.get().saturating_add(1);
                c.issued.set(id);
                id
            });
            // A label must not outlive what set it: as the labelling button
            // unmounts, its label goes, and the epoch makes every remaining
            // active button label again (so the result has no effect order).
            gui::on_cleanup(move || {
                if !state.page.is_alive() {
                    return;
                }
                state.page.with_untracked(|c| {
                    if c.holder.get() == id {
                        c.holder.set(0);
                        if let Some(claim) = c.claim.upgrade() {
                            claim.clear();
                        }
                        if c.epoch.is_alive() {
                            c.epoch.update(|e| *e = e.wrapping_add(1));
                        }
                    }
                });
            });
            let epoch = state.page.with_untracked(|c| c.epoch);
            gui::Effect::new(move || {
                epoch.get();
                let active = page.active.as_ref()();
                state.page.with_untracked(|c| {
                    let Some(claim) = c.claim.upgrade() else { return };
                    if active {
                        c.holder.set(id);
                        match page.name {
                            Some(name) => claim.name(name),
                            None => claim.site(page.site),
                        }
                    } else if c.holder.get() == id {
                        c.holder.set(0);
                        claim.clear();
                    }
                });
            });
        }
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
/// Creates a navigation control whose size, variant and active state follow the supplied props.
pub fn sidebar_menu_button<M>(props: impl IntoValue<SidebarMenuButtonProps, M>) -> SidebarMenuButton {
    menu_button(None, props.into_value())
}
fn menu_button(sb: Option<SidebarState>, value: Value<SidebarMenuButtonProps>) -> SidebarMenuButton {
    let design = crate::use_design();
    let has_tooltip = !matches!(&value,Value::Fixed(v) if v.tooltip.is_none());
    let value_fixed_inactive = matches!(&value, Value::Fixed(v) if v.active.is_none());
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
        .radius(move || t.corner(design.sidebar().menu_button_corner))
        .text_align(TextAlign::Left)
        .focusable()
        .width(move || if icons() { px(32.0) } else { pct(100.0) })
        .height(move || {
            if icons() {
                32.0
            } else {
                match height() {
                    SidebarMenuButtonSize::Lg => design.sidebar().menu_button_lg,
                    SidebarMenuButtonSize::Sm => design.sidebar().menu_button_sm,
                    SidebarMenuButtonSize::Default => design.sidebar().menu_button,
                }
            }
        })
        .padding(move || {
            use gui::style::Edges;
            if icons() {
                Edges::all(if size() == SidebarMenuButtonSize::Lg { 0.0 } else { 8.0 })
            } else {
                let x = design.sidebar().row_padding_x;
                Edges {
                    left: x,
                    right: x,
                    ..Edges::all(8.0)
                }
            }
        })
        .text_size({
            let small = small.clone();
            move || {
                if small() == SidebarMenuButtonSize::Sm {
                    12.0
                } else {
                    t.text(design.text().body).size
                }
            }
        })
        .line_height(move || {
            if small() == SidebarMenuButtonSize::Sm {
                16.0
            } else {
                t.text(design.text().body).line_height
            }
        })
        .font_weight({
            let active = active.clone();
            move || if active() { 500 } else { 400 }
        })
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
    let labels = sb.is_some() && !value_fixed_inactive;
    SidebarMenuButton {
        root: ring_on(root, i).dim_disabled(i, 0.5),
        tooltip: has_tooltip.then_some(props),
        page: labels.then(|| ActivePage {
            active: std::rc::Rc::new(active),
            name: None,
            site: gui::profile::page_site(),
        }),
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

/// Creates a nested entry beneath a sidebar navigation item.
#[must_use]
pub fn sidebar_menu_sub_item() -> Div {
    div().named("sidebar-menu-sub-item").position(Position::Relative)
}

/// Selects the dimensions used to lay out the sidebar menu sub button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SidebarMenuSubButtonSize {
    /// Uses the small size from the component’s scale.
    Sm,
    /// Uses the medium size from the component’s scale.
    #[default]
    Md,
}

/// Builds the sidebar menu sub button from the supplied value. Reads `SidebarAccent`, `SidebarAccentForeground`, `SidebarForeground` from the theme.
pub fn sidebar_menu_sub_button<S, A>(
    size: impl IntoValue<SidebarMenuSubButtonSize, S>,
    active: impl IntoValue<bool, A>,
) -> Div {
    let t = use_theme();
    let design = crate::use_design();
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
                t.text(design.text().body).size
            }
        })
        .line_height(move || {
            if height.get() == SidebarMenuSubButtonSize::Sm {
                16.0
            } else {
                t.text(design.text().body).line_height
            }
        })
}
