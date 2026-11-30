//! Resizable (`ui/resizable`): panels in a row or column whose sizes the
//! user drags the handles between them to change.
//!
//! The behaviour is `primitives::splitter` (reka's `Splitter`): the layout
//! in percent, each panel's min, max and collapsed size (in percent, or in
//! pixels a panel keeps as the group resizes), the drag measured against
//! the group's box less its handles and taken within 5 px of a handle (15
//! for a finger), the keys (arrows, Home, End, Enter to collapse or expand,
//! F6 between handles), the cursors, the panels' callbacks, the layout
//! saved between runs and the semantics. This file draws the line, its
//! grab area and its grip.

use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Div, FocusHandle, Icon, Shadow, div, icon};
pub use primitives::splitter::{Constraints as PanelConstraints, SplitterOptions as ResizableOptions};
use primitives::splitter::{Panel, Splitter, Storage};
use primitives::{Availability, use_direction};

use crate::form::Prop;
use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, use_theme};

const GRAB: f32 = 2.0;
pub enum ResizableParent {}
pub type ResizablePart<'s> = ScopedPart<'s, ResizableParent>;

pub struct ResizableCx<'s> {
    splitter: Splitter,
    brand: Brand<'s>,
}

#[derive(Clone, Default)]
pub struct PanelEvents {
    pub id: Option<Rc<str>>,
    pub on_resize: Option<Callback<(f64, Option<f64>)>>,
    pub on_collapse: Option<Callback<()>>,
    pub on_expand: Option<Callback<()>>,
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
    pub fn save_layout(&mut self, id: impl Into<String>, storage: Rc<dyn Storage>) {
        self.splitter = self.splitter.persist(id, storage);
    }
    pub fn on_layout(&mut self, f: impl Into<Callback<Vec<f64>>>) {
        self.splitter = self.splitter.on_layout(f);
    }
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
    pub fn panel<M>(
        &self,
        index: usize,
        constraints: impl IntoValue<PanelConstraints, M>,
        body: impl IntoElement,
    ) -> ResizablePart<'s> {
        self.panel_with(index, constraints, PanelEvents::default(), body)
    }
    pub fn panel_with<M>(
        &self,
        index: usize,
        constraints: impl IntoValue<PanelConstraints, M>,
        events: PanelEvents,
        body: impl IntoElement,
    ) -> ResizablePart<'s> {
        let splitter = self.splitter;
        let constraints = Prop(constraints.into_value());
        let node = splitter.register(
            index,
            Panel {
                constraints: gui::untracked(|| constraints.get()),
                id: events.id,
                on_resize: events.on_resize,
                on_collapse: events.on_collapse,
                on_expand: events.on_expand,
            },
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
        ScopedPart::new(splitter.panel(panel, index).node_ref(node))
    }

    pub fn handle<G, D>(
        &self,
        index: usize,
        grip: impl IntoValue<bool, G>,
        disabled: impl IntoValue<bool, D>,
    ) -> ResizablePart<'s> {
        let splitter = self.splitter;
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
                        Shadow {
                            x: 0.0,
                            y: 0.0,
                            blur: 0.0,
                            spread: 2.0,
                            color: theme.color(ColorRole::Ring),
                        },
                        Shadow {
                            x: 0.0,
                            y: 0.0,
                            blur: 0.0,
                            spread: 1.0,
                            color: theme.color(ColorRole::Background),
                        },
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
        ScopedPart::new(splitter.handle(control, index, availability, FocusHandle::new()))
    }
}
