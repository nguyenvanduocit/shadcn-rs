//! A floating panel opened by its trigger. The root owns the panel and its anchor.
use crate::dialog::Veto;
use crate::motion::popper;
use crate::part::Brand;
use crate::theme::{ColorRole, use_theme};
use gui::prelude::*;
use gui::{Bind, Div, Element, Model, Side, SideAlign, div};
use primitives::popover::{Popover, PopoverOptions};
use primitives::popper::Popper;

/// The content slot of a single popover root.
pub struct PopoverPanel<'s> {
    root: Div,
    placement: Popper,
    auto_focus: bool,
    force_mount: bool,
    brand: Brand<'s>,
}

impl Fluent for PopoverPanel<'_> {}
impl Styled for PopoverPanel<'_> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl PopoverPanel<'_> {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }

    /// Appends the supplied children in iterator order.
    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(children);
        self
    }

    /// Chooses the side of the anchor on which the panel opens.
    pub fn side(mut self, side: Side) -> Self {
        self.placement = self.placement.side(side);
        self
    }

    /// Aligns the panel along the chosen side of its anchor.
    pub fn align(mut self, align: SideAlign) -> Self {
        self.placement = self.placement.align(align);
        self
    }

    /// Controls whether opening the panel moves focus into it.
    pub fn open_auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// Keeps the panel mounted while it is closed.
    pub fn force_mount(mut self) -> Self {
        self.force_mount = true;
        self
    }

    /// Adds a control that dismisses the enclosing panel.
    pub fn close(self, button: impl Into<Div>) -> Self {
        let button = button.into();
        self.child(gui::component::once::component(move || {
            match gui::use_context::<Popover>() {
                Some(p) => p.close(button),
                None => button,
            }
        }))
    }
}

/// Connects the trigger and anchored panel to an open-state binding and dismissal policy.
pub struct PopoverRoot {
    root: Div,
    trigger: Div,
    wrap: Option<std::rc::Rc<dyn Fn(Div) -> Element>>,
    anchor: Option<Element>,
    panel: Div,
    placement: Popper,
    options: PopoverOptions,
    open: Bind<bool>,
}

/// Builds the popover with the supplied trigger. Reads `Popover`, `PopoverForeground`, `Border` from the theme.
pub fn popover(
    trigger: impl Into<Div>,
    build: impl for<'s> FnOnce(PopoverPanel<'s>) -> PopoverPanel<'s>,
) -> PopoverRoot {
    let t = use_theme();
    let design = crate::use_design();
    let root = popper(div(), gui::style::Origin::Anchor)
        .named("popover-content")
        .background(t.bind_ink(crate::theme::Tone::role(ColorRole::Popover)))
        .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::PopoverForeground)))
        .width(move || design.popover().width)
        .radius(move || t.corner(design.popover().corner))
        .border(1.0)
        .border_color(t.bind_ink(crate::theme::Tone::role(ColorRole::Border)))
        .padding(16.0)
        .shadow(move || t.shadow(design.elevation().popup.shadow));
    let panel = build(PopoverPanel {
        root,
        placement: Popper::DEFAULT.side_offset(4.0),
        auto_focus: true,
        force_mount: false,
        brand: Default::default(),
    });
    PopoverRoot {
        root: div().named("popover").display(Display::Flex).inline(true),
        trigger: trigger.into(),
        wrap: None,
        anchor: None,
        panel: panel.root,
        placement: panel.placement,
        options: PopoverOptions::default()
            .keep_mounted(panel.force_mount)
            .open_auto_focus(panel.auto_focus),
        open: Bind::default(),
    }
}

impl Fluent for PopoverRoot {}
impl Styled for PopoverRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl PopoverRoot {
    /// Lay the trigger inside another control, such as a tags input.
    pub fn wrap_trigger<E: IntoElement>(mut self, wrap: impl Fn(Div) -> E + 'static) -> Self {
        self.wrap = Some(std::rc::Rc::new(move |trigger| wrap(trigger).into_element()));
        self
    }

    /// Supplies the node used to position the popover.
    pub fn anchor(mut self, anchor: Div) -> Self {
        self.anchor = Some(anchor.key(primitives::popover::ANCHOR_KEY).into_element());
        self
    }

    /// Replace the explicit anchor when its key changes while retaining the panel.
    pub fn anchor_by<K: Clone + Eq + std::fmt::Debug + 'static>(
        mut self,
        key: impl Fn() -> K + 'static,
        anchor: impl Fn(&K) -> Div + 'static,
    ) -> Self {
        self.anchor = Some(
            gui::component::dynamic_view(key, move |k| anchor(k).key(primitives::popover::ANCHOR_KEY)).into_element(),
        );
        self
    }

    /// Binds whether the panel is open to the supplied model.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// Sets the initial open state for an uncontrolled panel.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Reports the updated open state to the supplied callback.
    pub fn on_open_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Controls whether the open panel restricts interaction with the rest of the app.
    pub fn modal(mut self, modal: bool) -> Self {
        self.options.modal = modal;
        self
    }

    /// Installs a callback that can veto dismissal.
    pub fn on_dismiss(mut self, f: impl Into<Veto>) -> Self {
        self.options.veto = Some(f.into());
        self
    }
}

impl IntoElement for PopoverRoot {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let options = self.options;
            let keep = options.keep_mounted;
            let p = Popover::new(gui::component::once::use_model(self.open), move || options.clone());
            gui::provide(p);
            let trigger = p.trigger(self.trigger);
            let trigger = match self.wrap {
                Some(wrap) => wrap(trigger),
                None => trigger.into_element(),
            };
            let placement = self.placement.positioning();
            let panel = self.panel;
            let layer = if keep {
                gui::deferred_at(
                    move || {
                        if p.is_open() {
                            placement
                        } else {
                            gui::Positioning::InFlow
                        }
                    },
                    div()
                        .display(move || if p.is_open() { Display::Block } else { Display::None })
                        .inline(true)
                        .child(p.content(panel)),
                )
                .anchor_part(primitives::popover::ANCHOR_KEY)
                .into_element()
            } else {
                gui::component::show(
                    move || p.is_open(),
                    move || {
                        gui::deferred(placement, p.content(panel.clone())).anchor_part(primitives::popover::ANCHOR_KEY)
                    },
                )
                .into_element()
            };
            self.root.child(trigger).child(self.anchor).child(layer)
        })
        .into_element()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Scenario, Signal};

    /// A component counting the bumps it hears.
    fn counter(bump: Signal<u32>) -> Element {
        gui::component::once::component(move || {
            let n = Signal::new(0_u32);
            let _bumps = gui::watch(move || bump.get(), move |_, _| n.update(|v| *v = v.saturating_add(1)));
            gui::text_bound(move || format!("n {}", n.get()))
        })
        .into_element()
    }

    fn shown(s: &Scenario) -> Vec<String> {
        s.last()
            .nodes
            .iter()
            .filter_map(|n| match &n.content {
                gui::layout::Content::Text { content, .. } if content.starts_with("n ") => Some(content.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn content_kept_mounted_keeps_its_state_across_open_and_close() {
        let open = Signal::new(true);
        let bump = Signal::new(0_u32);
        let mut s = Scenario::measuring(
            move || {
                popover(div().child("Open"), |p| p.force_mount().child(counter(bump)))
                    .open(open)
                    .into_element()
            },
            400,
            400,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        s.act("bump", || bump.set(1));
        s.settle().expect("settled");
        assert_eq!(shown(&s), ["n 1"]);
        let setups = gui::component::stats().setups;
        s.act("close", || open.set(false));
        s.settle().expect("settled");
        assert!(shown(&s).is_empty(), "closed, nothing shows");
        assert!(s.open_layers().is_empty(), "a kept panel releases its focus scope");
        s.act("open", || open.set(true));
        s.settle().expect("settled");
        assert_eq!(shown(&s), ["n 1"], "the same counter, its count kept");
        assert_eq!(gui::component::stats().setups, setups, "nothing set up again");
    }

    fn bounds_of(s: &Scenario, name: &str) -> gui::Bounds {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .expect("the node on screen")
    }

    /// An initially open panel resolves its explicit anchor in the first frame.
    #[test]
    fn an_explicit_anchor_mounts_and_places_the_content_below_it() {
        let open = Signal::new(true);
        let mut s = Scenario::measuring(
            move || {
                popover(div().child("Open"), |p| p.child("Inside"))
                    .open(open)
                    .anchor(div().named("the-anchor").margin_top(200.0).width(40.0).height(20.0))
                    .into_element()
            },
            400,
            400,
            1.0,
        )
        .expect("a scenario");
        s.frame("first").expect("a frame");
        let anchor = bounds_of(&s, "the-anchor");
        let content = bounds_of(&s, "popover-content");
        assert!(
            content.y >= anchor.y + anchor.height,
            "the content below the anchor: {content:?} against {anchor:?}"
        );
    }

    /// Moving a keyed anchor repositions the retained content independently of its trigger.
    #[test]
    fn an_anchor_replaced_in_one_update_keeps_the_content_below_it() {
        let open = Signal::new(true);
        let which = Signal::new(false);
        let mut s = Scenario::measuring(
            move || {
                popover(div().child("Open"), |p| p.child("Inside"))
                    .open(open)
                    .anchor_by(
                        move || which.get(),
                        |second| {
                            div()
                                .named("the-anchor")
                                .margin_top(if *second { 200.0 } else { 120.0 })
                                .width(40.0)
                                .height(20.0)
                        },
                    )
                    .wrap_trigger(|trigger| div().height(320.0).child(trigger))
                    .into_element()
            },
            400,
            400,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        let first = bounds_of(&s, "the-anchor");
        s.act("replace the anchor", || which.set(true));
        s.settle().expect("settled");
        let anchor = bounds_of(&s, "the-anchor");
        let content = bounds_of(&s, "popover-content");
        assert_ne!(anchor.y, first.y, "the replacement anchor moved");
        let gap = content.y - (anchor.y + anchor.height);
        assert!(
            (0.0..50.0).contains(&gap),
            "the content just below the new anchor: {content:?} against {anchor:?}"
        );
    }
}
