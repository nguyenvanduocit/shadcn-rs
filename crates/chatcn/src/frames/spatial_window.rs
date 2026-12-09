//! A draggable spatial window with pointer lean and floating ornaments.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, Signal, div};
/// Position relative to the center of a stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpatialOffset {
    /// Horizontal offset in pixels.
    pub x: f32,
    /// Vertical offset in pixels.
    pub y: f32,
}
/// Configuration for SpatialWindow.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpatialWindowProps {
    /// The label.
    pub label: String,
    /// The environment.
    pub environment: Option<FrameSlot>,
    /// The window width.
    pub window_width: f32,
    /// The window height.
    pub window_height: f32,
    /// The width.
    pub width: Length,
    /// The height.
    pub height: Length,
    /// The tilt.
    pub tilt: bool,
    /// The movable.
    pub movable: bool,
    /// The offset.
    pub offset: Bind<SpatialOffset>,
    /// The on close.
    pub on_close: Option<Callback<()>>,
    /// The active.
    pub active: bool,
    /// The tabs.
    pub tabs: Option<FrameSlot>,
    /// The toolbar.
    pub toolbar: Option<FrameSlot>,
    /// The rtl.
    pub rtl: bool,
}
impl Default for SpatialWindowProps {
    fn default() -> Self {
        Self {
            label: "Assistant".into(),
            environment: Default::default(),
            window_width: 560.0,
            window_height: 360.0,
            width: Length::Fraction(1.0),
            height: Length::Px(560.0),
            tilt: true,
            movable: true,
            offset: Default::default(),
            on_close: Default::default(),
            active: true,
            tabs: Default::default(),
            toolbar: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl SpatialWindowProps {
    setters!(label: String, environment: Option<FrameSlot>, window_width: f32, window_height: f32, width: Length, height: Length, tilt: bool, movable: bool, offset: Bind<SpatialOffset>, on_close: Option<Callback<()>>, active: bool, tabs: Option<FrameSlot>, toolbar: Option<FrameSlot>, rtl: bool);
}

/// An accessible text control for an ornament.
pub fn spatial_ornament_button(name: impl Into<String>, action: impl Fn() + 'static) -> Element {
    let name = name.into();
    button("spatial-ornament-button", move || name.clone(), || false, action)
}
/// Draw a spatial window whose movement is expressed in stage coordinates.
pub fn spatial_window<M>(props: impl IntoValue<SpatialWindowProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let offset = use_model(initial.offset);
        let c = use_chatcn();
        let pointer = Signal::new(0.0_f32);
        let stage = Signal::new((0.0_f32, 0.0_f32));
        let drag = Signal::new(None::<(f32, f32, SpatialOffset)>);
        let set = move |x: f32, y: f32| {
            if !latest.now(|p| p.movable && p.active) {
                return;
            }
            let (w, h) = stage.get_untracked();
            let (ww, wh) = latest.now(|p| (p.window_width, p.window_height));
            let dx = positive((w - positive(ww)) * 0.5);
            let dy = positive((h - positive(wh)) * 0.5);
            offset.set(SpatialOffset {
                x: if x.is_finite() { x.clamp(-dx, dx) } else { 0.0 },
                y: if y.is_finite() { y.clamp(-dy, dy) } else { 0.0 },
            });
        };
        let reduce = crate::motion::reduced();
        div()
            .named("spatial-stage")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .width(move || data.with(|p| p.width))
            .height(move || data.with(|p| p.height))
            .on_measured(move |gui::Placed { bounds: b, .. }| stage.set((b.width, b.height)))
            .on_pointer_move(move |e| {
                if !reduce && e.bounds.width > 0.0 {
                    pointer.set((unit((e.x - e.bounds.x) / e.bounds.width) - 0.5) * 2.0);
                }
            })
            .on_hover(move |in_view| {
                if !in_view {
                    pointer.set(0.0);
                }
            })
            .background(move || c.get().inset)
            .child(
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .child(slot(move || data.with(|p| p.environment.clone()))),
            )
            .child(
                panel(5.0)
                    .named("spatial-window")
                    .role(Role::Group)
                    .aria_role_description("window")
                    .aria_label(move || Some(data.with(|p| p.label.clone())))
                    .position(Position::Absolute)
                    .left(Length::Fraction(0.5))
                    .top(Length::Fraction(0.5))
                    .width(move || data.with(|p| positive(p.window_width)))
                    .height(move || data.with(|p| positive(p.window_height)))
                    .translate_x(move || Calc {
                        fraction: -0.5,
                        px: offset.with(|p| p.x).unwrap_or_default(),
                        ch: 0.0,
                    })
                    .translate_y(move || Calc {
                        fraction: -0.5,
                        px: offset.with(|p| p.y).unwrap_or_default(),
                        ch: 0.0,
                    })
                    .rotate(move || {
                        if !reduce && drag.with(Option::is_none) && data.with(|p| p.tilt && p.active) {
                            pointer.get() * 3.5
                        } else {
                            0.0
                        }
                    })
                    .opacity(move || if data.with(|p| p.active) { 1.0 } else { 0.7 })
                    .child(
                        row(6.0)
                            .justify_content(Justify::Between)
                            .child(muted(move || data.with(|p| p.label.clone())))
                            .child(show(
                                move || data.with(|p| p.on_close.is_some()),
                                move || {
                                    button(
                                        "spatial-window-close",
                                        || "Close".into(),
                                        || false,
                                        move || {
                                            if let Some(cb) = latest.now(|p| p.on_close.clone()) {
                                                cb.call(());
                                            }
                                        },
                                    )
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex_grow(1.0)
                            .min_height(0.0)
                            .overflow(Overflow::Scroll)
                            .child(content),
                    )
                    .child(show(
                        move || data.with(|p| p.movable),
                        move || {
                            let c = use_chatcn();
                            row(0.0)
                                .named("spatial-window-grabber")
                                .role(Role::Button)
                                .focusable()
                                .aria_label("Move window")
                                .height(16.0)
                                .width(56.0)
                                .align_self(Align::Center)
                                .radius(8.0)
                                .hit_slop(Edges::all(14.0))
                                .background(move || c.get().fill_active)
                                .on_key_down(move |ev| {
                                    let mut at = offset.get_untracked().unwrap_or_default();
                                    let d = if ev.modifiers.shift { 32.0 } else { 8.0 };
                                    let rtl = latest.now(|p| p.rtl);
                                    if ev.is(NamedKey::Home) {
                                        at = SpatialOffset::default();
                                    } else if ev.is(NamedKey::ArrowLeft) {
                                        at.x += if rtl { d } else { -d };
                                    } else if ev.is(NamedKey::ArrowRight) {
                                        at.x += if rtl { -d } else { d };
                                    } else if ev.is(NamedKey::ArrowUp) {
                                        at.y -= d;
                                    } else if ev.is(NamedKey::ArrowDown) {
                                        at.y += d;
                                    } else {
                                        return false;
                                    }
                                    set(at.x, at.y);
                                    true
                                })
                                .on_drag(move |event| match event.phase {
                                    gui::DragPhase::Start => {
                                        drag.set(Some((event.x, event.y, offset.get_untracked().unwrap_or_default())))
                                    }
                                    gui::DragPhase::Move => {
                                        if let Some((x, y, from)) = drag.get_untracked() {
                                            if (event.x - x).hypot(event.y - y) >= primitives::carousel::CLICK_SLOP {
                                                gui::interact::claim_press();
                                                set(from.x + event.x - x, from.y + event.y - y);
                                            }
                                        }
                                    }
                                    _ => drag.set(None),
                                })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.tabs.is_some()),
                        move || {
                            panel(4.0)
                                .role(Role::Navigation)
                                .aria_label("Window tabs")
                                .position(Position::Absolute)
                                .top(28.0)
                                .left(move || {
                                    if data.with(|p| p.rtl) {
                                        Length::Auto
                                    } else {
                                        Length::Px(-54.0)
                                    }
                                })
                                .right(move || {
                                    if data.with(|p| p.rtl) {
                                        Length::Px(-54.0)
                                    } else {
                                        Length::Auto
                                    }
                                })
                                .child(slot(move || data.with(|p| p.tabs.clone())))
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.toolbar.is_some()),
                        move || {
                            panel(4.0)
                                .role(Role::Toolbar)
                                .aria_label("Window tools")
                                .position(Position::Absolute)
                                .bottom(-40.0)
                                .left(Length::Fraction(0.5))
                                .translate_x(Calc::fraction(-0.5))
                                .child(slot(move || data.with(|p| p.toolbar.clone())))
                        },
                    )),
            )
    })
    .into_element()
}
