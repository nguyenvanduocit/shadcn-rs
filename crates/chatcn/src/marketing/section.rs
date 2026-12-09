//! Layout and playback shared by the marketing sections.
use crate::use_chatcn;
use gui::prelude::*;
use gui::{Div, Element, Scope, Signal, clock, div, text_bound};
use std::{rc::Rc, time::Duration};

/// Builds an element inside the scope that displays it.
pub type Slot = Rc<dyn Fn() -> Element>;

pub(super) fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

pub(super) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(gap)
        .align_items(Align::Center)
}

pub(super) fn frame() -> Div {
    let theme = use_chatcn();
    column(12.0)
        .padding(16.0)
        .background(move || theme.get().inset)
        .border(1.0)
        .border_color(move || theme.get().border)
        .radius(move || theme.get().radius.xl)
}

pub(super) fn section(
    title: &str,
    description: &str,
    actions: Option<&Slot>,
    stage: impl IntoElement,
    hero: bool,
    split: bool,
    stage_first: bool,
) -> Div {
    let theme = use_chatcn();
    let width = Signal::new(0.0);
    let mut copy = column(16.0)
        .min_width(0.0)
        .flex_basis(move || {
            if split && width.get() >= 1024.0 {
                px(0.0)
            } else {
                Length::Auto
            }
        })
        .flex_grow(5.0);
    if !title.is_empty() {
        copy = copy.child(
            div()
                .role(gui::Role::Heading)
                .aria_level(if hero { 1 } else { 2 })
                .child(
                    gui::text(title)
                        .text_size(move || {
                            if hero && width.get() >= 1024.0 {
                                56.0
                            } else if hero {
                                40.0
                            } else {
                                32.0
                            }
                        })
                        .text_color(move || theme.get().fg)
                        .font_weight(600)
                        .text_wrap(WrapStyle::Balance),
                ),
        );
    }
    if !description.is_empty() {
        copy = copy.child(
            gui::text(description)
                .text_size(16.0)
                .text_color(move || theme.get().fg_muted),
        );
    }
    if let Some(actions) = actions {
        copy = copy.child(actions());
    }
    let stage = column(0.0)
        .min_width(0.0)
        .flex_grow(7.0)
        .flex_basis(move || {
            if split && width.get() >= 1024.0 {
                px(0.0)
            } else {
                Length::Auto
            }
        })
        .child(stage);
    let content = column(32.0)
        .align_items(move || {
            if split && width.get() >= 1024.0 {
                Align::Center
            } else {
                Align::Stretch
            }
        })
        .flex_direction(move || {
            if split && width.get() >= 1024.0 {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            }
        });
    let content = if stage_first {
        content.child(stage).child(copy)
    } else {
        content.child(copy).child(stage)
    };
    column(0.0)
        .width(pct(100.0))
        .max_width(1200.0)
        .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
        .padding_x(move || if width.get() >= 768.0 { 32.0 } else { 16.0 })
        .padding_y(32.0)
        .aria_label(Some(title.to_owned()))
        .child(content)
}

pub(super) fn button(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    action: impl Fn() + 'static,
) -> shadcn::Button {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Default)
        .named(name)
        .child(text_bound(label))
        .on_click(move |_| action())
}

pub(super) fn live(value: impl Fn() -> String + 'static) -> Div {
    div().aria_live(gui::Live::Polite).child(text_bound(value))
}

pub(super) fn after(scope: Scope, ms: u64, action: impl Fn() + 'static) -> clock::TimerId {
    scope.run(|| clock::after(Duration::from_millis(ms.max(1)), action))
}

pub(super) fn progress(spent: u64, duration: u64) -> f32 {
    Duration::from_millis(spent).as_secs_f32() / Duration::from_millis(duration.max(1)).as_secs_f32()
}

pub(super) fn aspect(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// The measured share of a section in the native window. Hosts with a
/// separate clipping surface may additionally gate playback with a prop.
#[derive(Clone, Copy)]
pub(super) struct Visibility(Signal<Option<gui::Bounds>>);

impl Visibility {
    pub(super) fn new() -> Self {
        Self(Signal::new(None))
    }

    pub(super) fn update(self, bounds: &gui::Bounds) {
        self.0.set(Some(*bounds));
    }

    pub(super) fn share(self) -> f32 {
        if !gui::environment::window_visible() {
            return 0.0;
        }
        let Some((width, height)) = gui::environment::window_size() else {
            return 1.0;
        };
        let Some(bounds) = self.0.get() else {
            return 0.0;
        };
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return 0.0;
        }
        let visible_x = (bounds.x + bounds.width).min(width) - bounds.x.max(0.0);
        let visible_y = (bounds.y + bounds.height).min(height) - bounds.y.max(0.0);
        (visible_x / bounds.width).clamp(0.0, 1.0) * (visible_y / bounds.height).clamp(0.0, 1.0)
    }
}
