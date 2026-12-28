//! Resizable (`ui/resizable`): panels in a row or column whose sizes the
//! user drags the handles between them to change.
//!
//! The behaviour is `primitives::splitter` (reka's `Splitter`): the layout
//! in percent, each panel's min, max and collapsed size (in percent, or in
//! pixels a panel keeps as the group resizes), the drag measured against
//! the group's box less its handles and taken within 5 px of a handle (15
//! for a finger), the keys (arrows, Home, End, Enter to collapse or expand,
//! F6 between handles), the cursors, the panels' callbacks, the layout
//! saved between runs, the hidden panels ([`PanelEvents::visible`]) and the
//! semantics. This file draws the line, its
//! grab area and its grip.

use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Div, FocusHandle, Icon, Shadow, Signal, div, icon};
use primitives::context_menu::ContextMenu;
use primitives::menu::MenuOptions;
pub use primitives::splitter::{
    Constraints as PanelConstraints, SplitterOptions as ResizableOptions, Unit as PanelUnit,
};
use primitives::splitter::{Panel, Splitter, Storage};
use primitives::{Availability, use_direction};

use crate::dropdown_menu::MenuPanel;
use crate::form::Prop;
use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, use_theme};

const GRAB: f32 = 2.0;
/// Brands children accepted by the resizable scope.
pub enum ResizableParent {}
/// A child accepted only by the matching resizable scope.
pub type ResizablePart<'s> = ScopedPart<'s, ResizableParent>;

/// Creates parts tied to one resizable instance.
pub struct ResizableCx<'s> {
    splitter: Splitter,
    brand: Brand<'s>,
}

/// Attaches an identity, whether it shows, and resize or collapse callbacks to one panel.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct PanelEvents {
    /// Identifies this panel to the group.
    pub id: Option<Rc<str>>,
    /// Whether the panel shows; always without one. Set it with [`Self::visible`].
    pub visible: Option<Rc<dyn Fn() -> bool>>,
    /// Reports the new panel size and its previous size when available: its size on screen, so it runs when the
    /// panel takes or gives the room of one hidden or shown.
    pub on_resize: Option<Callback<(f64, Option<f64>)>>,
    /// Runs when the panel enters its collapsed state.
    pub on_collapse: Option<Callback<()>>,
    /// Runs when the collapsed panel expands.
    pub on_expand: Option<Callback<()>>,
}

impl PanelEvents {
    setters!(
        id: Option<Rc<str>>,
        on_resize: Option<Callback<(f64, Option<f64>)>>,
        on_collapse: Option<Callback<()>>,
        on_expand: Option<Callback<()>>,
    );

    /// Show the panel while `visible` holds, a value or a bound read. Hidden, the panel and the handle beside it take
    /// no room and draw nothing, and the other panels fill the group. The panel stays mounted with its state, and the
    /// layout model keeps its size: shown again, the split is the one from before. Its own callbacks do not run for
    /// it; hidden is not collapsed.
    #[must_use]
    pub fn visible<M>(mut self, visible: impl IntoValue<bool, M>) -> Self {
        self.visible = Some(match visible.into_value() {
            Value::Fixed(visible) => Rc::new(move || visible),
            Value::Bound(read) => read,
        });
        self
    }
}

/// What a handle's user does with it besides dragging and its keys.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct HandleEvents {
    /// Runs on a double click of the handle (its second press in a run),
    /// anywhere the pointer reaches it to drag.
    pub on_double_click: Option<Callback<()>>,
}

impl HandleEvents {
    setters!(on_double_click: Option<Callback<()>>,);
}

/// A group with one layout model. Its panels and handles belong to this group alone.
pub fn resizable_panel_group<M>(
    layout: impl Into<Bind<Vec<f64>>>,
    options: impl IntoValue<ResizableOptions, M>,
    body: impl for<'s> FnOnce(ResizableCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let layout = layout.into();
    let options = Prop(options.into_value());
    once::component(move || {
        let splitter = Splitter::new(once::use_model(layout), move || options.get(), use_direction(None));
        body(ResizableCx {
            splitter,
            brand: Default::default(),
        })
    })
}

impl<'s> ResizableCx<'s> {
    /// Associates the panel group with a storage key for layout persistence.
    pub fn save_layout(&mut self, id: impl Into<String>, storage: Rc<dyn Storage>) {
        self.splitter = self.splitter.persist(id, storage);
    }
    /// Reports the panel sizes after a layout change: the split of all the panels, a hidden one's size in it, so not
    /// as one is hidden or shown.
    pub fn on_layout(&mut self, f: impl Into<Callback<Vec<f64>>>) {
        self.splitter = self.splitter.on_layout(f);
    }
    /// Styles a group container and places its scoped parts in order.
    pub fn group(&self, style: impl FnOnce(Div) -> Div, parts: impl IntoIterator<Item = ResizablePart<'s>>) -> Div {
        let splitter = self.splitter;
        // CSS flex uses each panel's bound grow factor as the drag changes its share.
        splitter.group(
            style(
                div()
                    .named("resizable-panel-group")
                    .size(pct(100.0))
                    .display(Display::Flex)
                    .flex_direction(move || {
                        if splitter.options().orientation == Axis::Vertical {
                            FlexDirection::Column
                        } else {
                            FlexDirection::Row
                        }
                    }),
            )
            .children(parts.into_iter().map(ScopedPart::take)),
        )
    }
    /// Builds the resizable panel for the supplied slot index.
    pub fn panel<M>(
        &self,
        index: usize,
        constraints: impl IntoValue<PanelConstraints, M>,
        body: impl IntoElement,
    ) -> ResizablePart<'s> {
        self.panel_with(index, constraints, PanelEvents::default(), body)
    }
    /// Creates an indexed panel with its size constraints and lifecycle callbacks.
    pub fn panel_with<M>(
        &self,
        index: usize,
        constraints: impl IntoValue<PanelConstraints, M>,
        events: PanelEvents,
        body: impl IntoElement,
    ) -> ResizablePart<'s> {
        let splitter = self.splitter;
        let constraints = Prop(constraints.into_value());
        splitter.register(
            index,
            Panel::default()
                .constraints(gui::untracked(|| constraints.get()))
                .id(events.id)
                .visible(events.visible)
                .on_resize(events.on_resize)
                .on_collapse(events.on_collapse)
                .on_expand(events.on_expand),
        );
        if let Value::Bound(read) = constraints.0 {
            gui::watch(move || read(), move |new, _| splitter.set_constraints(index, *new));
        }
        let panel = div()
            .named("resizable-panel")
            .overflow(Overflow::Hidden)
            .min_width(0.0)
            .min_height(0.0)
            .flex(Flex::grow(1.0))
            .child(body);
        ScopedPart::new(splitter.panel(panel, index))
    }

    /// Builds the resizable handle for the supplied slot index. Reads `Border` from the theme.
    pub fn handle<G, D>(
        &self,
        index: usize,
        grip: impl IntoValue<bool, G>,
        disabled: impl IntoValue<bool, D>,
    ) -> ResizablePart<'s> {
        self.handle_with(index, grip, disabled, HandleEvents::default())
    }
    /// Creates an indexed handle with the callbacks of what is done with it.
    pub fn handle_with<G, D>(
        &self,
        index: usize,
        grip: impl IntoValue<bool, G>,
        disabled: impl IntoValue<bool, D>,
        events: HandleEvents,
    ) -> ResizablePart<'s> {
        ScopedPart::new(self.control(index, grip, disabled, events))
    }
    /// Creates an indexed handle as [`Self::handle_with`] does, with `menu` opened at the pointer by a right click
    /// anywhere the pointer reaches the handle to drag it, before the menus of the panels beside it. The
    /// context-menu key and Shift+F10 open it with focus on the handle.
    pub fn handle_menu<G, D>(
        &self,
        index: usize,
        grip: impl IntoValue<bool, G>,
        disabled: impl IntoValue<bool, D>,
        events: HandleEvents,
        menu: MenuPanel<ContextMenu>,
    ) -> ResizablePart<'s> {
        let context = ContextMenu::new(Signal::labeled("resizable handle menu", false), MenuOptions::DEFAULT);
        let splitter = self.splitter;
        splitter.on_secondary_click(index, Callback::new(move |(x, y)| context.open_at(x, y)));
        // The menu goes with its handle, and stays closed when that shows again.
        gui::watch(
            move || splitter.handle_shown(index),
            move |shown, _| {
                if !shown {
                    context.menu().close();
                }
            },
        );
        let control = self.control(index, grip, disabled, events);
        ScopedPart::new(context.keys(control).child(menu.build(context)))
    }

    fn control<G, D>(
        &self,
        index: usize,
        grip: impl IntoValue<bool, G>,
        disabled: impl IntoValue<bool, D>,
        events: HandleEvents,
    ) -> Div {
        let splitter = self.splitter;
        if let Some(f) = events.on_double_click {
            splitter.on_double_click(index, f);
        }
        let disabled = Prop(disabled.into_value());
        let availability = move || Availability::from_disabled(disabled.get());
        let cursor = {
            let availability = availability.clone();
            move || availability().actionable().then(|| splitter.cursor(index))
        };
        let vertical = move || splitter.options().orientation == Axis::Vertical;
        let theme = use_theme();
        let grip = Prop(grip.into_value());
        let grab = div()
            .position(Position::Absolute)
            .cursor(cursor.clone())
            .top(move || if vertical() { -GRAB } else { 0.0 })
            .left(move || if vertical() { 0.0 } else { 0.5 - GRAB })
            .width(move || if vertical() { pct(100.0) } else { gui::px(4.0) })
            .height(move || if vertical() { gui::px(4.0) } else { pct(100.0) });
        let control = div()
            .named("resizable-handle")
            .background(move || theme.color(ColorRole::Border))
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .flex_shrink(0.0)
            .focusable()
            .cursor(cursor)
            .width(move || if vertical() { pct(100.0) } else { gui::px(1.0) })
            .height(move || if vertical() { gui::px(1.0) } else { Length::Auto })
            .with_interaction(|d, i| {
                d.shadow(move || -> Shadows {
                    if !i.focus_visible() {
                        return Shadows::default();
                    }
                    [
                        Shadow::default()
                            .x(0.0)
                            .y(0.0)
                            .blur(0.0)
                            .spread(2.0)
                            .color(theme.color(ColorRole::Ring)),
                        Shadow::default()
                            .x(0.0)
                            .y(0.0)
                            .blur(0.0)
                            .spread(1.0)
                            .color(theme.color(ColorRole::Background)),
                    ]
                    .into()
                })
            })
            .child(grab)
            .child(gui::component::show(
                move || grip.get(),
                move || {
                    div()
                        .named("resizable-grip")
                        .background(move || theme.color(ColorRole::Border))
                        .display(Display::Flex)
                        .height(16.0)
                        .width(12.0)
                        .flex_shrink(0.0)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .radius(2.0)
                        .border(1.0)
                        .border_color(move || theme.color(ColorRole::Border))
                        .rotate(move || if vertical() { 90.0 } else { 0.0 })
                        .child(icon(Icon::GripVertical).size(10.0))
                },
            ));
        splitter.handle(control, index, availability, FocusHandle::new())
    }
}
