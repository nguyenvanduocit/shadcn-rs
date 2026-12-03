//! A trigger and its floating hover card. The root owns the panel description.
use crate::motion::popper;
use crate::part::Brand;
use crate::theme::{ColorRole, use_theme};
use gui::prelude::*;
use gui::{Bind, Div, Element, Model, Side, SideAlign, div};
use primitives::hover_card::{CLOSE_DELAY, HoverCard, HoverCardOptions, OPEN_DELAY};
use primitives::popper::Popper;
use primitives::presence::Presence;
use std::time::Duration;

/// A card's panel can only be used by the root creating it.
pub struct HoverPanel<'s> {
    root: Div,
    side: Side,
    align: SideAlign,
    offset: f32,
    brand: Brand<'s>,
}

impl gui::Fluent for HoverPanel<'_> {}
impl gui::Styled for HoverPanel<'_> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl HoverPanel<'_> {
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
        self.side = side;
        self
    }
    /// Aligns the panel along the chosen side of its anchor.
    pub fn align(mut self, align: SideAlign) -> Self {
        self.align = align;
        self
    }
    /// Sets the gap in logical pixels between the panel and its anchor.
    pub fn side_offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }
}

/// Connects a hover trigger and floating panel with independently configurable open and close delays.
pub struct HoverCardRoot {
    trigger: Div,
    panel: Div,
    placement: Popper,
    open: Bind<bool>,
    open_delay: Duration,
    close_delay: Duration,
}

/// Builds the hover card with the supplied trigger. Reads `Popover`, `PopoverForeground`, `Border` from the theme.
pub fn hover_card(
    trigger: impl Into<Div>,
    build: impl for<'s> FnOnce(HoverPanel<'s>) -> HoverPanel<'s>,
) -> HoverCardRoot {
    let theme = use_theme();
    let design = crate::use_design();
    let root = popper(div(), gui::style::Origin::Anchor)
        .named("hover-card-content")
        .background(theme.bind_ink(crate::theme::Tone::role(ColorRole::Popover)))
        .text_color(theme.bind_ink(crate::theme::Tone::role(ColorRole::PopoverForeground)))
        .width(move || design.hover_card().width)
        .radius(move || theme.corner(design.hover_card().corner))
        .border(1.0)
        .border_color(theme.bind_ink(crate::theme::Tone::role(ColorRole::Border)))
        .padding(move || design.space().s4)
        .shadow(move || theme.shadow(design.elevation().popup.shadow));
    let panel = build(HoverPanel {
        root,
        side: Side::Bottom,
        align: SideAlign::Center,
        offset: 4.0,
        brand: Default::default(),
    });
    HoverCardRoot {
        trigger: trigger.into(),
        panel: panel.root,
        placement: Popper::DEFAULT
            .side(panel.side)
            .align(panel.align)
            .side_offset(panel.offset),
        open: Bind::default(),
        open_delay: OPEN_DELAY,
        close_delay: CLOSE_DELAY,
    }
}
impl HoverCardRoot {
    /// Binds whether the panel is open to the supplied model.
    pub fn open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(model);
        self
    }
    /// Sets the initial open state for an uncontrolled panel.
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = self.open.with_default(value);
        self
    }
    /// Reports the updated open state to the supplied callback.
    pub fn on_open_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
    /// Sets the delay before the hover panel appears.
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.open_delay = delay;
        self
    }
    /// Sets the delay before the hover panel disappears.
    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.close_delay = delay;
        self
    }
}

impl IntoElement for HoverCardRoot {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let card = HoverCard::new(gui::component::once::use_model(self.open), move || {
                HoverCardOptions::default()
                    .open_delay(self.open_delay)
                    .close_delay(self.close_delay)
            });
            div()
                .named("hover-card")
                .display(Display::Flex)
                .inline(true)
                .child(card.trigger(self.trigger))
                .child(gui::component::show(
                    move || card.presence() == Presence::Open,
                    move || card.floating(self.panel.clone(), &self.placement),
                ))
        })
        .into_element()
    }
}
