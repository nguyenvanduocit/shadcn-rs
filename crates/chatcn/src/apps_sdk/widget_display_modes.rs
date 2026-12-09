//! One retained widget frame with native inline, carousel and floating layouts.
use super::b31_parts::AppWidgetSlot;
use super::widget_skeletons::{action, card, column, heading, line, row};
use gui::prelude::*;
use gui::{Element, FocusHandle, LayerHandle, NamedKey, Signal};

/// A layout the host offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetDisplayMode {
    /// In the conversation flow.
    #[default]
    Inline,
    /// Horizontal card strip.
    Carousel,
    /// Modal scene.
    Fullscreen,
    /// Floating corner window.
    Pip,
}
impl WidgetDisplayMode {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Inline => "Inline",
            Self::Carousel => "Carousel",
            Self::Fullscreen => "Full screen",
            Self::Pip => "Picture in picture",
        }
    }
}
/// A logical window corner. Start and end follow text direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PipCorner {
    /// Top left in LTR.
    TopStart,
    /// Top right in LTR.
    TopEnd,
    /// Bottom left in LTR.
    BottomStart,
    /// Bottom right in LTR.
    #[default]
    BottomEnd,
}
impl PipCorner {
    pub(super) fn end(self) -> bool {
        matches!(self, Self::TopEnd | Self::BottomEnd)
    }
    pub(super) fn bottom(self) -> bool {
        matches!(self, Self::BottomStart | Self::BottomEnd)
    }
    pub(super) fn from_edges(end: bool, bottom: bool) -> Self {
        match (end, bottom) {
            (false, false) => Self::TopStart,
            (true, false) => Self::TopEnd,
            (false, true) => Self::BottomStart,
            (true, true) => Self::BottomEnd,
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::TopStart => "top start",
            Self::TopEnd => "top end",
            Self::BottomStart => "bottom start",
            Self::BottomEnd => "bottom end",
        }
    }
}
/// Space the host reserves for window chrome, notches or the composer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WidgetSafeArea {
    /// Top inset.
    pub top: f32,
    /// Right inset.
    pub right: f32,
    /// Bottom inset.
    pub bottom: f32,
    /// Left inset.
    pub left: f32,
}
/// Coordinate space for floating regions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetStrategy {
    /// Place relative to the measured window.
    #[default]
    Fixed,
    /// Place relative to the containing host.
    Absolute,
}
/// Read the current display mode from a child widget's setup.
#[derive(Clone, Copy)]
pub struct WidgetModeContext(gui::Computed<WidgetDisplayMode>);
impl WidgetModeContext {
    /// The effective mode, tracked by the caller.
    #[must_use]
    pub fn get(self) -> WidgetDisplayMode {
        self.0.get()
    }
}
/// Current mode inside a display-mode frame.
#[must_use]
pub fn use_widget_display_mode() -> Option<WidgetModeContext> {
    gui::use_context::<WidgetModeContext>()
}

/// Content, available modes and measured host constraints.
#[derive(Clone)]
#[non_exhaustive]
pub struct WidgetDisplayModesProps {
    /// Mode.
    pub mode: gui::Bind<WidgetDisplayMode>,
    /// Modes.
    pub modes: Vec<WidgetDisplayMode>,
    /// Title.
    pub title: String,
    /// Subtitle.
    pub subtitle: String,
    /// Icon.
    pub icon: Option<AppWidgetSlot>,
    /// Actions.
    pub actions: Option<AppWidgetSlot>,
    /// Composer.
    pub composer: Option<AppWidgetSlot>,
    /// Content.
    pub content: Option<AppWidgetSlot>,
    /// Max height.
    pub max_height: gui::value::Value<f32>,
    /// Content width.
    pub content_width: Option<f32>,
    /// Safe area.
    pub safe_area: gui::value::Value<WidgetSafeArea>,
    /// Strategy.
    pub strategy: WidgetStrategy,
    /// Pip corner.
    pub pip_corner: gui::Bind<PipCorner>,
    /// Pip width.
    pub pip_width: f32,
    /// Summary.
    pub summary: gui::value::Value<String>,
    /// Coerce pip.
    pub coerce_pip: bool,
}
impl Default for WidgetDisplayModesProps {
    fn default() -> Self {
        Self {
            mode: Default::default(),
            modes: vec![
                WidgetDisplayMode::Inline,
                WidgetDisplayMode::Fullscreen,
                WidgetDisplayMode::Pip,
            ],
            title: "Widget".to_owned(),
            subtitle: "".to_owned(),
            icon: Default::default(),
            actions: Default::default(),
            composer: Default::default(),
            content: Default::default(),
            max_height: gui::value::Value::Fixed(480.0),
            content_width: Some(768.0),
            safe_area: gui::value::Value::Fixed(WidgetSafeArea::default()),
            strategy: Default::default(),
            pip_corner: Default::default(),
            pip_width: 360.0,
            summary: gui::value::Value::Fixed(String::new()),
            coerce_pip: true,
        }
    }
}
impl WidgetDisplayModesProps {
    setters!(modes: Vec<WidgetDisplayMode>, title: String, subtitle: String, icon: Option<AppWidgetSlot>, actions: Option<AppWidgetSlot>, composer: Option<AppWidgetSlot>, content: Option<AppWidgetSlot>, content_width: Option<f32>, strategy: WidgetStrategy, pip_width: f32, coerce_pip: bool);
    /// Set the controlled or default mode.
    pub fn mode(mut self, v: impl Into<gui::Bind<WidgetDisplayMode>>) -> Self {
        self.mode = v.into();
        self
    }
    /// Set the max height.
    pub fn max_height<M>(mut self, v: impl gui::value::IntoValue<f32, M>) -> Self {
        self.max_height = v.into_value();
        self
    }
    /// Set the safe area.
    pub fn safe_area<M>(mut self, v: impl gui::value::IntoValue<WidgetSafeArea, M>) -> Self {
        self.safe_area = v.into_value();
        self
    }
    /// Set the controlled or default pip corner.
    pub fn pip_corner(mut self, v: impl Into<gui::Bind<PipCorner>>) -> Self {
        self.pip_corner = v.into();
        self
    }
    /// Set the summary.
    pub fn summary<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.summary = v.into_value();
        self
    }
}

pub(super) fn floating_insets(
    origin: gui::Bounds,
    window: Option<(f32, f32)>,
    safe: WidgetSafeArea,
    corner: Option<PipCorner>,
    rtl: bool,
    strategy: WidgetStrategy,
    margin: f32,
) -> Edges<Length> {
    let (left, top, width, height) = if strategy == WidgetStrategy::Fixed {
        let (w, h) = window.unwrap_or((origin.width, origin.height));
        (-origin.x, -origin.y, w, h)
    } else {
        (0.0, 0.0, origin.width, origin.height)
    };
    if let Some(corner) = corner {
        let right = corner.end() != rtl;
        Edges {
            top: if corner.bottom() {
                Length::Auto
            } else {
                px(top + safe.top + margin)
            },
            left: if right {
                Length::Auto
            } else {
                px(left + safe.left + margin)
            },
            right: if right {
                px(origin.width - left - width + safe.right + margin)
            } else {
                Length::Auto
            },
            bottom: if corner.bottom() {
                px(origin.height - top - height + safe.bottom + margin)
            } else {
                Length::Auto
            },
        }
    } else {
        Edges {
            left: px(left + safe.left),
            top: px(top + safe.top),
            right: px(origin.width - left - width + safe.right),
            bottom: px(origin.height - top - height + safe.bottom),
        }
    }
}

/// Build all display modes around one mounted child.
pub fn widget_display_modes(props: WidgetDisplayModesProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let mode = gui::use_model(p.mode);
        let corner = gui::use_model(p.pip_corner);
        let origin = Signal::new(gui::Bounds::default());
        let allowed = std::rc::Rc::new(p.modes);
        let modes = allowed.clone();
        let coerce = p.coerce_pip;
        let current = gui::Computed::new(move || {
            let mode = mode
                .get()
                .filter(|mode| modes.contains(mode))
                .unwrap_or(WidgetDisplayMode::Inline);
            if mode == WidgetDisplayMode::Pip
                && coerce
                && gui::environment::window_size().is_some_and(|(width, _)| width < 480.0)
            {
                WidgetDisplayMode::Fullscreen
            } else {
                mode
            }
        });
        gui::provide(WidgetModeContext(current));
        let launcher = Signal::new(None::<gui::FocusHandle>);
        let grip = FocusHandle::new();
        let close = FocusHandle::new();
        let _focus = gui::watch(
            move || current.get(),
            move |next, old| match next {
                WidgetDisplayMode::Fullscreen => gui::after_layout(move || close.focus()),
                WidgetDisplayMode::Pip => gui::after_layout(move || grip.focus()),
                _ if matches!(old, WidgetDisplayMode::Fullscreen | WidgetDisplayMode::Pip) => {
                    if let Some(return_to) = launcher.get_untracked() {
                        gui::after_layout(move || return_to.focus());
                    }
                }
                _ => {}
            },
        );
        let direction = primitives::use_direction(None);
        let c = crate::use_chatcn();
        let mut header = row().align_items(Align::Center);
        if let Some(icon) = p.icon {
            header = header.child(icon());
        }
        let label = p.title.clone();
        header = header.child(
            column()
                .min_width(0.0)
                .flex_grow(1.0)
                .child(heading(move || label.clone()))
                .child(gui::text(p.subtitle)),
        );
        if let Some(actions) = p.actions {
            header = header.child(actions());
        }
        for choice in allowed.iter().copied() {
            let opener = FocusHandle::new();
            header = header.child(
                action(
                    match choice {
                        WidgetDisplayMode::Inline => "widget-mode-inline",
                        WidgetDisplayMode::Carousel => "widget-mode-carousel",
                        WidgetDisplayMode::Fullscreen => "widget-mode-fullscreen",
                        WidgetDisplayMode::Pip => "widget-mode-pip",
                    },
                    move || choice.title().to_owned(),
                    move || {
                        launcher.set(Some(opener));
                        mode.set(choice);
                    },
                )
                .track_focus(opener)
                .aria_pressed(move || {
                    Some(if current.get() == choice {
                        gui::Toggled::True
                    } else {
                        gui::Toggled::False
                    })
                }),
            );
        }
        header = header.child(
            action(
                "widget-return",
                || "Return".to_owned(),
                move || mode.set(WidgetDisplayMode::Inline),
            )
            .display(move || {
                if matches!(current.get(), WidgetDisplayMode::Fullscreen | WidgetDisplayMode::Pip) {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .track_focus(close),
        );
        let width = p.pip_width.max(140.0);
        let strategy = p.strategy;
        let handle = LayerHandle::new();
        let full = move || current.get() == WidgetDisplayMode::Fullscreen;
        let floating = move || matches!(current.get(), WidgetDisplayMode::Fullscreen | WidgetDisplayMode::Pip);
        let safe = gui::Computed::new(move || crate::read(&p.safe_area));
        let max = gui::Computed::new(move || crate::read(&p.max_height));
        let title = p.title;
        let carousel_scroll = gui::ScrollHandle::new();
        let swipe = carousel_scroll;
        let carousel_focus = gui::FocusHandle::new();
        let minimized = Signal::new(false);
        let summary = p.summary;
        let compact = move || current.get() == WidgetDisplayMode::Pip && minimized.get();
        let mut content = column()
            .track_scroll(&carousel_scroll)
            .track_focus(carousel_focus)
            .tab_stop(move || current.get() == WidgetDisplayMode::Carousel)
            .display(move || if compact() { Display::None } else { Display::Flex })
            .inert(compact)
            .on_key_down(move |event| {
                if current.get() != WidgetDisplayMode::Carousel || !carousel_focus.is_focused() {
                    return false;
                }
                let before = event.is(NamedKey::ArrowLeft);
                if !before && !event.is(NamedKey::ArrowRight) {
                    return false;
                }
                let Some(layout) = swipe.layout() else {
                    return false;
                };
                let reverse = before != (direction.get() == Direction::Rtl);
                let advance = if reverse {
                    -layout.bounds.width
                } else {
                    layout.bounds.width
                };
                swipe.scroll_to(((layout.offset.0 + advance).max(0.0), layout.offset.1));
                true
            })
            .width(pct(100.0))
            .max_width(move || {
                if full() {
                    p.content_width.unwrap_or(f32::MAX)
                } else {
                    f32::MAX
                }
            })
            .max_height(move || if full() { f32::MAX } else { max.get().max(0.0) })
            .overflow_y(Overflow::Scroll)
            .overflow_x(move || {
                if current.get() == WidgetDisplayMode::Carousel {
                    Overflow::Scroll
                } else {
                    Overflow::Hidden
                }
            });
        if let Some(build) = p.content {
            content = content.child(build());
        }
        let mut surface = card("widget-display-surface")
            .position(move || {
                if floating() {
                    Position::Absolute
                } else {
                    Position::Relative
                }
            })
            .inset(move || {
                if floating() {
                    floating_insets(
                        origin.get(),
                        gui::environment::window_size(),
                        safe.get(),
                        (current.get() == WidgetDisplayMode::Pip).then(|| corner.get().unwrap_or_default()),
                        direction.tracked() == Direction::Rtl,
                        strategy,
                        16.0,
                    )
                } else {
                    Edges::all(Length::Auto)
                }
            })
            .width(move || {
                if current.get() == WidgetDisplayMode::Pip {
                    px(width)
                } else if full() {
                    Length::Auto
                } else {
                    pct(100.0)
                }
            })
            .background(move || c.get().bg)
            .align_items(Align::Center)
            .role(move || if full() { gui::Role::Dialog } else { gui::Role::Region })
            .aria_label(Some(title))
            .layer(move || {
                let layer = gui::Layer::new().handle(handle);
                if !floating() {
                    return layer.dismiss(gui::DismissPolicy::NONE);
                }
                let layer = layer
                    .modal(full())
                    .dismiss(gui::DismissPolicy::NONE.escape(true))
                    .on_dismiss(move |_| {
                        mode.set(WidgetDisplayMode::Inline);
                        if floating() {
                            gui::Dismiss::Veto
                        } else {
                            gui::Dismiss::Close
                        }
                    });
                if full() {
                    layer.focus_scope(gui::FocusScope::new().trapped(true).auto_focus(gui::AutoFocus::Region))
                } else {
                    layer
                }
            })
            .child(header)
            .child(
                action("widget-pip-grip", || "Move window".to_owned(), || {})
                    .display(move || {
                        if current.get() == WidgetDisplayMode::Pip {
                            Display::Flex
                        } else {
                            Display::None
                        }
                    })
                    .track_focus(grip)
                    .aria_description(move || {
                        format!(
                            "{} corner. Use arrow keys to move.",
                            corner.get().unwrap_or_default().label()
                        )
                    })
                    .on_key_down(move |event| {
                        if let Some(next) = corner_key(
                            corner.get().unwrap_or_default(),
                            event,
                            direction.get() == Direction::Rtl,
                        ) {
                            corner.set(next);
                            true
                        } else {
                            false
                        }
                    }),
            )
            .child(
                action(
                    "widget-pip-minimize",
                    move || if compact() { "Restore" } else { "Minimize" }.to_owned(),
                    move || minimized.set(!minimized.get_untracked()),
                )
                .display(move || {
                    if current.get() == WidgetDisplayMode::Pip {
                        Display::Flex
                    } else {
                        Display::None
                    }
                }),
            )
            .child(gui::component::show(compact, move || {
                line({
                    let summary = summary.clone();
                    move || crate::read(&summary)
                })
            }))
            .child(content);
        if let Some(composer) = p.composer {
            surface = surface.child(
                column()
                    .display(move || if full() { Display::Flex } else { Display::None })
                    .child(composer()),
            );
        }
        column()
            .named("widget-display-modes")
            .position(Position::Relative)
            .on_measured(move |gui::Placed { bounds, .. }| origin.set(*bounds))
            .child(gui::component::show(floating, move || {
                row()
                    .child(line(move || format!("Widget is in {}", current.get().title())))
                    .child(action(
                        "widget-placeholder-return",
                        || "Bring back".to_owned(),
                        move || mode.set(WidgetDisplayMode::Inline),
                    ))
            }))
            .child(surface)
    })
    .into_element()
}
pub(super) fn corner_key(current: PipCorner, event: &gui::KeyEvent, rtl: bool) -> Option<PipCorner> {
    if event.is(NamedKey::ArrowLeft) || event.is(NamedKey::ArrowRight) {
        Some(PipCorner::from_edges(
            event.is(NamedKey::ArrowRight) != rtl,
            current.bottom(),
        ))
    } else if event.is(NamedKey::ArrowUp) || event.is(NamedKey::ArrowDown) {
        Some(PipCorner::from_edges(current.end(), event.is(NamedKey::ArrowDown)))
    } else {
        None
    }
}
