//! A nonmodal corner window with a retained minimized body.
use super::b31_parts::AppWidgetSlot;
use super::widget_display_modes::{PipCorner, WidgetSafeArea, WidgetStrategy, corner_key, floating_insets};
use super::widget_skeletons::{action, card, column, heading, line, row, status};
use gui::prelude::*;
use gui::{Element, Signal};
/// Floating widget, corner, minimized state and host actions.
#[derive(Clone)]
#[non_exhaustive]
pub struct PipWidgetProps {
    /// Title.
    pub title: String,
    /// Subtitle.
    pub subtitle: String,
    /// Icon.
    pub icon: Option<AppWidgetSlot>,
    /// Summary.
    pub summary: gui::value::Value<String>,
    /// Corner.
    pub corner: gui::Bind<PipCorner>,
    /// Minimized.
    pub minimized: gui::Bind<bool>,
    /// On return.
    pub on_return: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// On close.
    pub on_close: Option<gui::Callback<()>>,
    /// Actions.
    pub actions: Option<AppWidgetSlot>,
    /// Content.
    pub content: Option<AppWidgetSlot>,
    /// Width.
    pub width: f32,
    /// Max height.
    pub max_height: f32,
    /// Strategy.
    pub strategy: WidgetStrategy,
    /// Margin.
    pub margin: f32,
    /// Safe area.
    pub safe_area: gui::value::Value<WidgetSafeArea>,
    /// Animate in.
    pub animate_in: bool,
    /// Minimizable.
    pub minimizable: bool,
}
impl Default for PipWidgetProps {
    fn default() -> Self {
        Self {
            title: "Picture in picture".to_owned(),
            subtitle: "".to_owned(),
            icon: Default::default(),
            summary: gui::value::Value::Fixed(String::new()),
            corner: Default::default(),
            minimized: Default::default(),
            on_return: None,
            on_expand: None,
            on_close: None,
            actions: Default::default(),
            content: Default::default(),
            width: 360.0,
            max_height: 420.0,
            strategy: Default::default(),
            margin: 16.0,
            safe_area: gui::value::Value::Fixed(WidgetSafeArea::default()),
            animate_in: true,
            minimizable: true,
        }
    }
}
impl PipWidgetProps {
    setters!(title: String, subtitle: String, icon: Option<AppWidgetSlot>, actions: Option<AppWidgetSlot>, content: Option<AppWidgetSlot>, width: f32, max_height: f32, strategy: WidgetStrategy, margin: f32, animate_in: bool, minimizable: bool);
    /// Set the summary.
    pub fn summary<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.summary = v.into_value();
        self
    }
    /// Set the controlled or default corner.
    pub fn corner(mut self, v: impl Into<gui::Bind<PipCorner>>) -> Self {
        self.corner = v.into();
        self
    }
    /// Set the controlled or default minimized.
    pub fn minimized(mut self, v: impl Into<gui::Bind<bool>>) -> Self {
        self.minimized = v.into();
        self
    }
    /// Set the on return callback.
    pub fn on_return(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_return = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
    /// Set the on close callback.
    pub fn on_close(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_close = Some(gui::Callback::new(f));
        self
    }
    /// Set the safe area.
    pub fn safe_area<M>(mut self, v: impl gui::value::IntoValue<WidgetSafeArea, M>) -> Self {
        self.safe_area = v.into_value();
        self
    }
}

/// Build the corner window. Its containing node needs the host's available bounds.
pub fn pip_widget(props: PipWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let corner = gui::use_model(p.corner);
        let minimized = gui::use_model(p.minimized);
        let compact = move || minimized.get() == Some(true);
        let position = move || corner.get().unwrap_or_default();
        let direction = primitives::use_direction(None);
        let origin = Signal::new(gui::Bounds::default());
        let grab = Signal::new(None::<(f32, f32)>);
        let movement = Signal::new((0.0_f32, 0.0_f32));
        let claimed = Signal::new(false);
        let notice = Signal::new(None::<String>);
        let choose = move |next: PipCorner| {
            corner.set(next);
            if position() == next {
                notice.set(Some(format!("Moved to {} corner", next.label())));
            }
        };
        let grip = action("pip-grip", || "Move".to_owned(), || {})
            .aria_description(move || format!("{} corner. Use arrows to move.", position().label()))
            .on_key_down(move |event| {
                if let Some(next) = corner_key(position(), event, direction.get() == Direction::Rtl) {
                    choose(next);
                    true
                } else {
                    false
                }
            })
            .on_drag(move |event| match event.phase {
                gui::DragPhase::Start => {
                    grab.set(Some((event.x, event.y)));
                    claimed.set(false);
                }
                gui::DragPhase::Move => {
                    if let Some((x, y)) = grab.get_untracked() {
                        let (x, y) = (event.x - x, event.y - y);
                        if claimed.get_untracked() || x.hypot(y) > primitives::carousel::CLICK_SLOP {
                            gui::interact::claim_press();
                            claimed.set(true);
                            movement.set((x, y));
                        }
                    }
                }
                gui::DragPhase::End => {
                    if claimed.get_untracked() {
                        let bounds = origin.get_untracked();
                        let (width, height) = gui::environment::window_size().unwrap_or((bounds.width, bounds.height));
                        let (x, y) = if p.strategy == WidgetStrategy::Fixed {
                            (event.x, event.y)
                        } else {
                            (event.x - bounds.x, event.y - bounds.y)
                        };
                        choose(PipCorner::from_edges(
                            (x >= width * 0.5) != (direction.get() == Direction::Rtl),
                            y >= height * 0.5,
                        ));
                    }
                    grab.set(None);
                    claimed.set(false);
                    movement.set((0.0, 0.0));
                }
                gui::DragPhase::Cancel => {
                    grab.set(None);
                    claimed.set(false);
                    movement.set((0.0, 0.0));
                }
            });
        let mut header = row().align_items(Align::Center).child(grip);
        if let Some(icon) = p.icon {
            header = header.child(icon());
        }
        let title = p.title.clone();
        header = header.child(
            column()
                .flex_grow(1.0)
                .child(heading(move || title.clone()))
                .child(gui::text(p.subtitle)),
        );
        if p.minimizable {
            header = header.child(
                action(
                    "pip-minimize",
                    move || if compact() { "Restore" } else { "Minimize" }.to_owned(),
                    move || minimized.set(!compact()),
                )
                .aria_expanded(move || Some(!compact())),
            );
        }
        if p.on_expand.is_some() {
            header = header.child(super::b31_parts::unit_action("pip-expand", "Full screen", p.on_expand));
        }
        if p.on_return.is_some() {
            header = header.child(super::b31_parts::unit_action(
                "pip-return",
                "Back to conversation",
                p.on_return.clone(),
            ));
        }
        if p.on_close.is_some() {
            header = header.child(super::b31_parts::unit_action("pip-close", "Close", p.on_close));
        }
        let back = p.on_return;
        let has_back = back.is_some();
        let layer = gui::Layer::new()
            .dismiss(gui::DismissPolicy::NONE.escape(has_back))
            .on_dismiss(move |_| {
                if let Some(back) = &back {
                    back.call(());
                    gui::Dismiss::Close
                } else {
                    gui::Dismiss::Veto
                }
            });
        let theme = crate::use_chatcn();
        let strategy = p.strategy;
        let mut body = column()
            .display(move || if compact() { Display::None } else { Display::Flex })
            .inert(compact);
        if let Some(content) = p.content {
            body = body.child(content());
        }
        if let Some(actions) = p.actions {
            body = body.child(actions());
        }
        let mut surface = card("pip-widget")
            .position(Position::Absolute)
            .width(p.width.max(140.0))
            .max_height(p.max_height.max(60.0))
            .overflow_y(Overflow::Scroll)
            .translate_x(move || Calc::px(movement.get().0))
            .translate_y(move || Calc::px(movement.get().1))
            .inset(move || {
                floating_insets(
                    origin.get(),
                    gui::environment::window_size(),
                    crate::read(&p.safe_area),
                    Some(position()),
                    direction.tracked() == Direction::Rtl,
                    strategy,
                    p.margin,
                )
            })
            .role(gui::Role::Region)
            .aria_label(Some(p.title))
            .layer(layer)
            .background(move || theme.get().card)
            .child(header)
            .child(body)
            .child(
                gui::div()
                    .display(move || if compact() { Display::Block } else { Display::None })
                    .child(line(move || crate::read(&p.summary))),
            )
            .child(status("pip-status", move || notice.get()));
        if p.animate_in {
            surface = surface.animation(crate::motion::enter(0.18));
        }
        gui::div()
            .named("pip-host")
            .position(Position::Relative)
            .width(pct(100.0))
            .height(pct(100.0))
            .on_measured(move |gui::Placed { bounds, .. }| origin.set(*bounds))
            .child(surface)
    })
    .into_element()
}
