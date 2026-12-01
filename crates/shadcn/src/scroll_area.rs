//! A scrollable viewport with bars that follow its overflow and visibility policy.

use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::{ColorRole, use_theme};
use gui::component::once;
use gui::prelude::*;
use gui::value::{Bindings, IntoValue};
use gui::{Axis, Color, Div, Element, Properties, Style, div};
use primitives::direction::use_direction;
use primitives::scroll_area::{Bars, HIDE_DELAY, Policy, ScrollArea, ScrollAreaOptions};
use std::time::Duration;

/// Collects viewport content and controls which scrollbars appear and when they hide.
#[derive(Clone)]
pub struct ScrollAreaRoot {
    root: Div,
    content: Vec<Element>,
    bars: Prop<Bars>,
    policy: Prop<Policy>,
    delay: Prop<Duration>,
}

impl ScrollAreaRoot {
    /// Selects the scrollbar axes exposed by the area.
    pub fn bars<M>(mut self, bars: impl IntoValue<Bars, M>) -> Self {
        self.bars = Prop(bars.into_value());
        self
    }

    /// Chooses when scrollbars are displayed.
    pub fn policy<M>(mut self, policy: impl IntoValue<Policy, M>) -> Self {
        self.policy = Prop(policy.into_value());
        self
    }
    /// Sets how long the scrollbar stays visible after interaction.
    pub fn hide_delay<M>(mut self, delay: impl IntoValue<Duration, M>) -> Self {
        self.delay = Prop(delay.into_value());
        self
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.content.push(child.into_element());
        self
    }
    /// Appends the supplied children in iterator order.
    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.content.extend(children.into_iter().map(IntoElement::into_element));
        self
    }
}

impl Fluent for ScrollAreaRoot {}
impl Styled for ScrollAreaRoot {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for ScrollAreaRoot {
    fn into_element(self) -> Element {
        once::component(move || {
            let Self {
                mut root,
                content,
                bars,
                policy,
                delay,
            } = self;
            let area = ScrollArea::new(
                move || {
                    ScrollAreaOptions::default()
                        .bars(bars.get())
                        .policy(policy.get())
                        .hide_delay(delay.get())
                },
                use_direction(None),
            );
            let shape = root.style_mut().shape;
            let viewport = area.viewport(
                div()
                    .named("scroll-area-viewport")
                    .size(pct(100.0))
                    .shape(shape)
                    .transition(Properties::COLOR | Properties::SHADOW)
                    .with_interaction(|d, i| d.bound_focus_ring(i, || Color::TRANSPARENT))
                    .children(content),
            );
            area.root(root)
                .child(viewport)
                .child(scroll_bar(area, Axis::Vertical))
                .child(scroll_bar(area, Axis::Horizontal))
                .child(area.corner(div().named("scroll-area-corner")))
        })
        .named("scroll-area")
        .into_element()
    }
}

fn scroll_bar(area: ScrollArea, axis: Axis) -> impl IntoElement {
    let theme = use_theme();
    let bar = div()
        .named("scroll-area-scrollbar")
        .display(Display::Flex)
        .padding(1.0)
        .transition(Properties::COLOR)
        .border_color(Color::TRANSPARENT);
    let bar = match axis {
        Axis::Vertical => bar.width(10.0).border_left(1.0),
        Axis::Horizontal => bar.height(10.0).flex_direction(FlexDirection::Column).border_top(1.0),
    };
    let thumb = area.thumb(
        div()
            .named("scroll-area-thumb")
            .position(Position::Relative)
            .flex_grow(1.0)
            .flex_basis(Length::Px(0.0))
            .background(move || theme.color(ColorRole::Border))
            .radius(9999.0),
        axis,
    );
    area.scrollbar(bar.child(thumb), axis)
}

fn area(bars: Bars) -> ScrollAreaRoot {
    ScrollAreaRoot {
        root: div().named("scroll-area").position(Position::Relative),
        content: Vec::new(),
        bars: Prop::fixed(bars),
        policy: Prop::fixed(Policy::Hover),
        delay: Prop::fixed(HIDE_DELAY),
    }
}

/// Starts a scroll viewport with a vertical scrollbar.
#[must_use]
pub fn scroll_area() -> ScrollAreaRoot {
    area(Bars::Vertical)
}

/// Starts a scroll viewport with both scrollbar axes enabled.
#[must_use]
pub fn scroll_area_horizontal() -> ScrollAreaRoot {
    area(Bars::Both)
}
