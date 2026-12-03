//! Navigation with roving triggers, inline panels or one shared viewport.
//! A root accepts lists, a list accepts items, and each item supplies the
//! scope for its trigger, links and content. Panel links may be laid out in
//! arbitrary caller-provided grids through [`NavigationContent::body`].
//!
//! By default panels open below the whole menu. Use `.viewport(false)` to
//! anchor them below their own triggers. Directional keys move between
//! triggers and links. Escape, an outside press or focus leaving the menu
//! closes the active panel. The primitive owns hover timing and dismissal.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::style::Calc;
use gui::{
    Animation, Bind, Dismiss, Div, Element, FocusHandle, Icon, Model, Positioning, Properties, Side, SideAlign, div,
    icon,
};
use primitives::Availability;
use primitives::navigation_menu::{Motion, NavOptions, NavigationMenu, NavigationMenuItem};

use crate::focus::StateLook;
use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, Scheme, use_theme};

type PanelView = Rc<dyn Fn(NavigationMenuItem, bool) -> Element>;
type Panels = BTreeMap<String, (NavigationMenuItem, PanelView)>;

/// Owns the active navigation item and the optional shared content viewport.
#[derive(Clone)]
pub struct NavigationRoot {
    value: Bind<Option<String>>,
    viewport: bool,
    lists: Vec<NavigationList>,
}

/// The navigation landmark. Its value is the open item's value, or `None`.
#[must_use]
pub fn navigation_menu() -> NavigationRoot {
    NavigationRoot {
        value: Bind::default(),
        viewport: true,
        lists: Vec::new(),
    }
}

impl NavigationRoot {
    /// Install the list of items controlled by this root.
    pub fn child(mut self, list: NavigationList) -> Self {
        self.lists.push(list);
        self
    }
    /// Choose whether item panels share the root's viewport.
    pub fn viewport(mut self, enabled: bool) -> Self {
        self.viewport = enabled;
        self
    }
    /// Bind the active item's value to the caller's model.
    pub fn model(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Set the initially active value for an uncontrolled navigation menu.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(Some(value.into()));
        self
    }
    /// Notify the caller when an item opens or the navigation closes.
    pub fn on_change(mut self, change: impl Into<gui::Callback<Option<String>>>) -> Self {
        self.value = self.value.on_change(change);
        self
    }
}

impl IntoElement for NavigationRoot {
    fn into_element(self) -> Element {
        once::component(move || {
            let value = once::use_model(self.value);
            let nav = NavigationMenu::new(value, NavOptions::DEFAULT);
            let mut panels = Panels::new();
            let root = gui::row(|lay| {
                for list in self.lists {
                    lay.hug(list.build(nav, self.viewport, &mut panels));
                }
            })
            .named("navigation-menu")
            .position(Position::Relative)
            .flex(Flex::grow(1.0))
            .align_items(Align::Center)
            .justify_content(Justify::Center);
            let root = nav.root(root);
            if self.viewport {
                root.child(viewport(nav, value, panels))
            } else {
                root
            }
        })
        .into_element()
    }
}

/// Container for the top-level items in keyboard navigation order.
#[derive(Clone, Default)]
pub struct NavigationList {
    items: Vec<NavigationItem>,
}

/// Vega's navigation list has zero gap.
#[must_use]
pub fn navigation_menu_list() -> NavigationList {
    NavigationList::default()
}

impl NavigationList {
    /// Append a top-level item to this list.
    pub fn child(mut self, item: NavigationItem) -> Self {
        self.items.push(item);
        self
    }
    fn build(self, nav: NavigationMenu, viewport: bool, panels: &mut Panels) -> Div {
        nav.list(gui::row(|lay| {
            for item in self.items {
                lay.hug(item.build(nav, viewport, panels));
            }
        }))
        .named("navigation-menu-list")
        .flex(Flex::grow(1.0))
        .align_items(Align::Center)
        .justify_content(Justify::Center)
    }
}

/// Groups a top-level navigation link or trigger with its panel.
#[derive(Clone)]
pub struct NavigationItem {
    value: String,
    parts: Vec<NavigationItemPart>,
}

/// A list item identified by its model value. Supply a trigger and panel, or
/// a link that participates in the list's keyboard navigation.
#[must_use]
pub fn navigation_menu_item(value: &str) -> NavigationItem {
    NavigationItem {
        value: value.to_owned(),
        parts: Vec::new(),
    }
}

/// A part that can be placed directly in a navigation item.
#[derive(Clone)]
pub struct NavigationItemPart(ItemPart);

#[derive(Clone)]
enum ItemPart {
    Trigger(String),
    Link(Box<NavigationLink>),
    Content(PanelView),
}

impl NavigationItem {
    /// Add an item part in display order.
    pub fn child(mut self, part: impl Into<NavigationItemPart>) -> Self {
        self.parts.push(part.into());
        self
    }

    /// Replace this item's complete panel when its content key changes.
    pub fn content_view<K: Clone + Eq + Debug + 'static>(
        self,
        which: impl Fn() -> K + Clone + 'static,
        content: impl Fn(&K) -> NavigationContent + Clone + 'static,
    ) -> Self {
        self.child(NavigationItemPart(ItemPart::Content(Rc::new(move |item, shared| {
            let content = content.clone();
            dynamic_view(which.clone(), move |key| content(key).build(item, shared)).into_element()
        }))))
    }

    fn build(self, nav: NavigationMenu, shared: bool, panels: &mut Panels) -> Div {
        let item = NavigationMenuItem::new(nav, self.value.as_str());
        let mut root = item.root(div().named("navigation-menu-item").position(Position::Relative));
        for part in self.parts {
            match part.0 {
                ItemPart::Trigger(label) => root = root.child(trigger(item, label)),
                ItemPart::Link(link) => root = root.child(link.build(item, false)),
                ItemPart::Content(content) if shared => {
                    panels.entry(self.value.clone()).or_insert((item, content));
                }
                ItemPart::Content(content) => {
                    root = root.child(show(
                        move || item.is_open(),
                        move || gui::deferred(placement(), content(item, false)),
                    ));
                }
            }
        }
        root
    }
}

/// The labelled, focusable trigger of an item with a panel.
#[must_use]
pub fn navigation_menu_trigger(label: &str) -> NavigationItemPart {
    NavigationItemPart(ItemPart::Trigger(label.to_owned()))
}

/// Return the standard navigation trigger styling for its current open state.
#[must_use]
pub fn navigation_menu_trigger_style(open: bool) -> Div {
    trigger_look(div(), move || open)
}

fn trigger_look(d: Div, open: impl Fn() -> bool + Copy + 'static) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    d.provide_content(t.bind_text(move || design.nav().trigger_text))
        .display(Display::Flex)
        .inline(true)
        // The base navigation trigger sets h-9 in every style.
        .height(36.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || t.corner(design.corners().popup))
        .padding_x(move || design.nav().trigger_padding[0])
        .padding_y(move || design.nav().trigger_padding[1])
        .transition(Properties::COLOR | Properties::SHADOW)
        .focusable()
        .with_interaction(|d, i| {
            d.background(move || {
                if i.hovered() || i.focused() {
                    t.color(ColorRole::Accent)
                } else if open() {
                    t.color(ColorRole::Accent).opacity(0.5)
                } else {
                    t.color(ColorRole::Background)
                }
            })
            .text_color(move || (i.hovered() || i.focused() || open()).then(|| t.color(ColorRole::AccentForeground)))
            .ring(move || {
                i.focus_visible().then(|| {
                    let focus = design.focus();
                    Ring::new(focus.ring, t.color(ColorRole::Ring).opacity(focus.ring_alpha))
                })
            })
            .dim_disabled(i, 0.5)
        })
}

fn trigger(item: NavigationMenuItem, label: String) -> Div {
    let design = crate::use_design();
    let label = crate::theme::handle::role_label(label, move || design.nav().trigger_text);
    let root = trigger_look(
        div().named("navigation-menu-trigger").child(label.nowrap(true)),
        move || item.is_open(),
    );
    item.trigger(root, Availability::Enabled).child(
        icon(Icon::ChevronDown)
            .position(Position::Relative)
            .top(gui::px(1.0))
            .margin_left(4.0)
            .size(12.0)
            .transition(Properties::DEFAULT)
            .duration_ms(300.0)
            .rotate(move || if item.is_open() { 180.0 } else { 0.0 }),
    )
}

fn placement() -> Positioning {
    Positioning::Anchored {
        side: Side::Bottom,
        align: SideAlign::Start,
        offset: 6.0,
        match_width: false,
        fit_height: false,
    }
}

fn surface(root: Div, shared: bool) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    root.overflow(Overflow::Hidden)
        .background(move || t.color(ColorRole::Popover))
        .text_color(move || t.color(ColorRole::PopoverForeground))
        .radius(move || {
            if shared {
                t.corner(design.nav().viewport)
            } else {
                t.corner(design.corners().popup)
            }
        })
        .border(1.0)
        .border_color(move || t.color(ColorRole::Border))
        .shadow(move || t.shadow(design.nav().shadow))
}

fn viewport(nav: NavigationMenu, value: once::UseModel<Option<String>>, panels: Panels) -> Element {
    nav.use_viewport();
    let panels = Rc::new(panels);
    let opened = {
        let panels = Rc::clone(&panels);
        move || value.with(|v| v.as_ref().is_some_and(|key| panels.contains_key(key))) == Some(true)
    };
    let surface = show(opened, {
        let panels = Rc::clone(&panels);
        move || {
            let panels = Rc::clone(&panels);
            let panel = dynamic_view(
                move || value.get().flatten(),
                move |key| {
                    key.as_ref()
                        .and_then(|k| panels.get(k))
                        .map_or(Element::Empty, |(item, view)| view(*item, true))
                },
            );
            nav.viewport(surface(
                div().named("navigation-menu-viewport").position(Position::Relative),
                true,
            ))
            .animation(Animation::enter().zoom(0.9))
            .exit_animation(Animation::exit().zoom(0.9))
            .duration_ms(100.0)
            .child(panel)
        }
    });
    gui::deferred(placement(), surface)
        .tab_after(move || {
            value
                .with(|v| {
                    v.as_ref()
                        .and_then(|key| panels.get(key))
                        .map(|(item, _)| item.trigger_ref())
                })
                .flatten()
        })
        .into_element()
}

/// Supplies the current item's link behaviour to a custom panel layout.
#[derive(Clone, Copy)]
pub struct NavigationPanel<'s> {
    item: NavigationMenuItem,
    brand: Brand<'s>,
}

/// A link or layout ready for placement in its originating navigation panel.
pub type NavigationPanelPart<'s> = ScopedPart<'s, NavigationMenuItem>;

impl<'s> NavigationPanel<'s> {
    /// Build a link with this panel's inset, then apply the caller's content and styling.
    pub fn link(
        self,
        active: bool,
        on_click: impl Into<gui::Callback<()>>,
        customize: impl FnOnce(NavigationLink) -> NavigationLink,
    ) -> NavigationPanelPart<'s> {
        let design = crate::use_design();
        let root = link_look(div(), active)
            .transition(Properties::COLOR | Properties::SHADOW)
            .named("navigation-menu-link")
            .padding(move || design.spacing().inset);
        ScopedPart::new(
            customize(NavigationLink {
                root,
                active,
                on_click: on_click.into(),
            })
            .build(self.item, true),
        )
    }

    /// Place scoped links or nested groups in a caller-styled container.
    pub fn group(
        self,
        container: Div,
        children: impl IntoIterator<Item = NavigationPanelPart<'s>>,
    ) -> NavigationPanelPart<'s> {
        ScopedPart::new(container.children(children.into_iter().map(ScopedPart::take)))
    }
}

type PanelChild = Rc<dyn Fn(NavigationMenuItem) -> Element>;

/// Content displayed for the active navigation item.
#[derive(Clone)]
pub struct NavigationContent {
    root: Div,
    children: Vec<PanelChild>,
}

/// A panel built when its item is open. Use `.body(|panel| ...)` to place
/// links in a custom layout and `.child(...)` for ordinary content.
#[must_use]
pub fn navigation_menu_content() -> NavigationContent {
    let design = crate::use_design();
    NavigationContent {
        root: div()
            .named("navigation-menu-content")
            .padding(move || design.nav().padding)
            .padding_right(move || design.nav().padding_right),
        children: Vec::new(),
    }
}

impl NavigationContent {
    /// Append content to this navigation panel.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        let child = child.into_element();
        self.children.push(Rc::new(move |_| child.clone()));
        self
    }
    /// Build the panel using its scoped part constructors.
    pub fn body(mut self, build: impl for<'s> Fn(NavigationPanel<'s>) -> NavigationPanelPart<'s> + 'static) -> Self {
        self.children.push(Rc::new(move |item| {
            build(NavigationPanel {
                item,
                brand: Default::default(),
            })
            .take()
        }));
        self
    }
    fn build(&self, item: NavigationMenuItem, shared: bool) -> Div {
        let root = self
            .root
            .clone()
            .children(self.children.iter().map(|child| child(item)));
        let root = if shared {
            root.exit_animation(Animation::exit().fade(0.0)).duration_ms(300.0)
        } else {
            surface(root, false)
                .exit_animation(Animation::exit().fade(0.0).zoom(0.95))
                .duration_ms(200.0)
        };
        // This panel keeps the direction of its own entrance when selection moves to the next panel.
        item.content(root.animation(opening(gui::untracked(|| item.motion()))))
    }
}

impl From<NavigationContent> for NavigationItemPart {
    fn from(content: NavigationContent) -> Self {
        Self(ItemPart::Content(Rc::new(move |item, shared| {
            content.build(item, shared).into_element()
        })))
    }
}

fn opening(motion: Option<Motion>) -> Animation {
    let enter = Animation::enter().fade(0.0).zoom(0.95);
    match motion {
        Some(Motion::FromEnd) => enter.slide(Slide::X(Calc::px(208.0))),
        Some(Motion::FromStart) => enter.slide(Slide::X(Calc::px(-208.0))),
        _ => enter,
    }
}

/// A styled navigation link that participates in the menu.
#[derive(Clone)]
pub struct NavigationLink {
    root: Div,
    active: bool,
    on_click: gui::Callback<()>,
}

/// A navigation link. An active link is announced as the current page.
#[must_use]
pub fn navigation_menu_link(active: bool, on_click: impl Into<gui::Callback<()>>) -> NavigationLink {
    navigation_menu_link_as(
        link_look(div(), active).transition(Properties::COLOR | Properties::SHADOW),
        active,
        on_click,
    )
}

/// Apply top-level navigation link behaviour and padding to a supplied look.
#[must_use]
pub fn navigation_menu_link_as(
    look: impl Into<Div>,
    active: bool,
    on_click: impl Into<gui::Callback<()>>,
) -> NavigationLink {
    let design = crate::use_design();
    NavigationLink {
        root: look.into().named("navigation-menu-link").padding(move || {
            let [x, y] = design.nav().link_padding;
            gui::style::Edges {
                left: x,
                right: x,
                top: y,
                bottom: y,
            }
        }),
        active,
        on_click: on_click.into(),
    }
}

impl NavigationLink {
    /// Append visible content to this link.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }
    /// Customize the root div while retaining the link's navigation behaviour.
    pub fn map_root(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.root = f(self.root);
        self
    }
    fn build(self, item: NavigationMenuItem, in_panel: bool) -> Div {
        let focus = FocusHandle::new();
        let select = move |()| {
            self.on_click.call(());
            Dismiss::Close
        };
        if in_panel {
            item.link(self.root, focus, self.active, select)
        } else {
            item.menu().link(self.root, focus, self.active, select)
        }
    }
}

impl Fluent for NavigationLink {}
impl Styled for NavigationLink {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<Interaction> {
        self.root.node_interaction()
    }
}
impl From<NavigationLink> for NavigationItemPart {
    fn from(link: NavigationLink) -> Self {
        Self(ItemPart::Link(Box::new(link)))
    }
}

fn link_look(d: Div, active: bool) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    d.display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(move || design.nav().link_gap)
        .radius(move || t.corner(design.corners().item))
        .provide_content(t.bind_text(move || design.text().item))
        .focusable()
        .with_interaction(|d, i| {
            d.background(move || {
                if i.hovered() || i.focused() {
                    Some(t.color(ColorRole::Accent))
                } else {
                    active.then(|| t.color(ColorRole::Accent).opacity(0.5))
                }
            })
            .text_color(move || (active || i.hovered() || i.focused()).then(|| t.color(ColorRole::AccentForeground)))
            .ring(move || {
                i.focus_visible().then(|| {
                    Ring::new(
                        4.0,
                        t.color(ColorRole::Ring)
                            .opacity(if t.scheme() == Scheme::Dark { 0.2 } else { 0.1 }),
                    )
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Scenario, Signal, text};

    #[test]
    fn rhea_link_axes() -> Result<(), gui::ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                navigation_menu()
                    .child(
                        navigation_menu_list().child(
                            navigation_menu_item("link")
                                .child(navigation_menu_link(false, |()| {}).child(div().width(20.0).height(20.0))),
                        ),
                    )
                    .into_element()
            },
            400,
            200,
            1.0,
        )?;
        scene.act("Rhea link padding", || {
            crate::use_design().update(|d| d.parts.nav.link_padding = [10.0, 6.0])
        });
        scene.settle()?;
        let link = scene
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some("navigation-menu-link"))
            .expect("link");
        let b = link.bounds(gui::inspect::OUTSIDE);
        assert_eq!((b.width, b.height), (40.0, 32.0));
        Ok(())
    }

    #[test]
    fn rhea_panel_link_uses_the_panel_inset_before_author_padding() -> Result<(), gui::ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                navigation_menu()
                    .default_value("open")
                    .child(
                        navigation_menu_list().child(
                            navigation_menu_item("open")
                                .child(navigation_menu_trigger("Open"))
                                .child(navigation_menu_content().body(|panel| {
                                    panel.group(
                                        div(),
                                        [
                                            panel.link(
                                                false,
                                                |()| {},
                                                |link| link.child("Default").map_root(|d| d.named("panel-default")),
                                            ),
                                            panel.link(
                                                false,
                                                |()| {},
                                                |link| {
                                                    link.child("Custom")
                                                        .map_root(|d| d.named("panel-custom"))
                                                        .padding(3.0)
                                                },
                                            ),
                                        ],
                                    )
                                })),
                        ),
                    )
                    .into_element()
            },
            400,
            200,
            1.0,
        )?;
        scene.act("Rhea top level and panel", || {
            crate::use_design().update(|d| {
                d.parts.nav.link_padding = [10.0, 6.0];
                d.spacing.inset = 8.0;
            })
        });
        scene.settle()?;
        for (name, inset) in [("panel-default", 8.0), ("panel-custom", 3.0)] {
            let link = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .expect("panel link");
            let b = link.bounds(gui::inspect::OUTSIDE);
            let c = link.content_box(gui::inspect::OUTSIDE);
            assert_eq!((c.x - b.x, c.y - b.y), (inset, inset), "{name}");
        }
        Ok(())
    }

    fn shows(s: &Scenario, what: &str) -> bool {
        s.last().nodes.iter().any(|n| match &n.content {
            gui::layout::Content::Text { content, .. } => &**content == what,
            _ => false,
        })
    }

    #[test]
    fn the_shared_viewport_stays_mounted_and_tabs_after_the_new_trigger() -> Result<(), gui::ScenarioError> {
        let open = Signal::new(Some(String::from("One")));
        let picked = Signal::new(None);
        let mut s = Scenario::measuring(
            move || {
                let item = |name: &'static str| {
                    navigation_menu_item(name).child(navigation_menu_trigger(name)).child(
                        navigation_menu_content().body(move |panel| {
                            panel.link(
                                false,
                                move |()| picked.set(Some(name)),
                                |link| link.child(format!("Visit {name}")),
                            )
                        }),
                    )
                };
                navigation_menu()
                    .model(open)
                    .child(navigation_menu_list().child(item("One")).child(item("Two")))
                    .into_element()
            },
            600,
            400,
            1.0,
        )?;
        s.settle()?;
        let viewport = |s: &Scenario| {
            let node = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("navigation-menu-viewport"))
                .expect("open viewport");
            let target = s
                .last()
                .layers
                .iter()
                .find_map(|layer| layer.tab_after)
                .expect("open trigger");
            (node.id, target)
        };
        let (id, first) = viewport(&s);
        s.press(gui::NamedKey::Tab, gui::Modifiers::default());
        s.settle()?;
        s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
        s.settle()?;
        s.act("open the second item", || open.set(Some(String::from("Two"))));
        s.settle()?;
        let (next_id, second) = viewport(&s);
        assert_eq!(id, next_id);
        assert_ne!(first, second);
        s.press(gui::NamedKey::Tab, gui::Modifiers::default());
        s.settle()?;
        s.press(gui::NamedKey::Enter, gui::Modifiers::default());
        s.settle()?;
        assert_eq!(picked.get_untracked(), Some("Two"));
        Ok(())
    }

    /// A replacement content key changes the visible panel while its trigger
    /// and the viewport stay mounted.
    #[test]
    fn a_content_replaced_in_one_update_is_the_panel_the_viewport_draws() {
        let which = Signal::new(false);
        let mut s = Scenario::measuring(
            move || {
                navigation_menu()
                    .default_value("one")
                    .child(
                        navigation_menu_list().child(
                            navigation_menu_item("one")
                                .child(navigation_menu_trigger("One"))
                                .content_view(
                                    move || which.get(),
                                    |second| {
                                        navigation_menu_content().child(text(if *second {
                                            "second panel"
                                        } else {
                                            "first panel"
                                        }))
                                    },
                                ),
                        ),
                    )
                    .into_element()
            },
            600,
            400,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        assert!(shows(&s, "first panel"));
        let retained = |s: &Scenario| {
            ["navigation-menu-trigger", "navigation-menu-viewport"].map(|name| {
                s.last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("mounted part")
                    .id
            })
        };
        let before = retained(&s);
        s.act("replace the content", || which.set(true));
        s.settle().expect("settled");
        assert!(shows(&s, "second panel"), "the viewport draws the new content's panel");
        assert_eq!(retained(&s), before);
    }
}
