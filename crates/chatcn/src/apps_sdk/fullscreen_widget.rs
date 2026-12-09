//! A measured fullscreen frame with a docked composer and modal focus.
use super::b31_parts::AppWidgetSlot;
use super::widget_display_modes::{WidgetSafeArea, WidgetStrategy, floating_insets};
use super::widget_skeletons::{action, card, column, heading, row};
use gui::prelude::*;
use gui::{Element, FocusHandle, Signal};
/// Controlled fullscreen scene and safe-area policy.
#[derive(Clone)]
#[non_exhaustive]
pub struct FullscreenWidgetProps {
    /// Open.
    pub open: gui::Bind<bool>,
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
    /// Origin.
    pub origin: gui::value::Value<Option<gui::Bounds>>,
    /// Content width.
    pub content_width: Option<f32>,
    /// Safe area.
    pub safe_area: gui::value::Value<WidgetSafeArea>,
    /// Strategy.
    pub strategy: WidgetStrategy,
    /// Lock scroll.
    pub lock_scroll: bool,
    /// Initial focus.
    pub initial_focus: Option<FocusHandle>,
    /// Close label.
    pub close_label: String,
}
impl Default for FullscreenWidgetProps {
    fn default() -> Self {
        Self {
            open: Default::default(),
            title: "Widget".to_owned(),
            subtitle: "".to_owned(),
            icon: Default::default(),
            actions: Default::default(),
            composer: Default::default(),
            content: Default::default(),
            origin: gui::value::Value::Fixed(None),
            content_width: Some(768.0),
            safe_area: gui::value::Value::Fixed(WidgetSafeArea::default()),
            strategy: Default::default(),
            lock_scroll: true,
            initial_focus: Default::default(),
            close_label: "Close".to_owned(),
        }
    }
}
impl FullscreenWidgetProps {
    setters!(title: String, subtitle: String, icon: Option<AppWidgetSlot>, actions: Option<AppWidgetSlot>, composer: Option<AppWidgetSlot>, content: Option<AppWidgetSlot>, content_width: Option<f32>, strategy: WidgetStrategy, lock_scroll: bool, initial_focus: Option<FocusHandle>, close_label: String);
    /// Set the controlled or default open.
    pub fn open(mut self, v: impl Into<gui::Bind<bool>>) -> Self {
        self.open = v.into();
        self
    }
    /// Set the origin.
    pub fn origin<M>(mut self, v: impl gui::value::IntoValue<Option<gui::Bounds>, M>) -> Self {
        self.origin = v.into_value();
        self
    }
    /// Set the safe area.
    pub fn safe_area<M>(mut self, v: impl gui::value::IntoValue<WidgetSafeArea, M>) -> Self {
        self.safe_area = v.into_value();
        self
    }
}

/// Build a fullscreen region. The host controls when it is open.
pub fn fullscreen_widget(props: FullscreenWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let model = gui::use_model(p.open);
        let open = move || model.get() == Some(true);
        let origin = Signal::new(gui::Bounds::default());
        let handle = gui::LayerHandle::new();
        let c = crate::use_chatcn();
        let mut header = row().align_items(Align::Center).flex_wrap(false).flex_shrink(0.0);
        if let Some(icon) = p.icon {
            header = header.child(icon());
        }
        let label = p.title.clone();
        let close = p.close_label;
        header = header.child(
            column()
                .flex_grow(1.0)
                .min_width(0.0)
                .child(heading(move || label.clone()))
                .child(gui::text(p.subtitle)),
        );
        if let Some(actions) = p.actions {
            header = header.child(actions());
        }
        header = header.child(
            action("fullscreen-close", move || close.clone(), move || model.set(false))
                .flex_shrink(0.0)
                .height(44.0)
                .aria_keyshortcuts(Some("Escape".to_owned())),
        );
        let mut body = column()
            .max_width(p.content_width.unwrap_or(f32::MAX))
            .width(pct(100.0))
            .flex_grow(1.0)
            .min_height(0.0)
            .overflow_y(Overflow::Scroll);
        if let Some(content) = p.content {
            body = body.child(content());
        }
        let focus = p.initial_focus.map_or(gui::AutoFocus::Region, gui::AutoFocus::Node);
        let strategy = p.strategy;
        let target_origin = p.origin;
        let safe = p.safe_area;
        let mut frame = card("fullscreen-widget")
            .position(Position::Absolute)
            .display(move || if open() { Display::Flex } else { Display::None })
            .inert(move || !open())
            .inset(move || {
                floating_insets(
                    crate::read(&target_origin).unwrap_or_else(|| origin.get()),
                    gui::environment::window_size(),
                    crate::read(&safe),
                    None,
                    false,
                    strategy,
                    0.0,
                )
            })
            .role(gui::Role::Dialog)
            .aria_label(Some(p.title))
            .background(move || c.get().bg)
            .layer(
                gui::Layer::new()
                    .handle(handle)
                    .modal(true)
                    .dismiss(gui::DismissPolicy::NONE.escape(true))
                    .focus_scope(gui::FocusScope::new().trapped(true).auto_focus(focus))
                    .on_dismiss(move |_| {
                        model.set(false);
                        if open() {
                            gui::Dismiss::Veto
                        } else {
                            gui::Dismiss::Close
                        }
                    }),
            )
            .child(header)
            .child(body);
        if let Some(composer) = p.composer {
            frame = frame.child(column().flex_shrink(0.0).child(composer()));
        }
        gui::div()
            .position(Position::Relative)
            .width(pct(100.0))
            .height(pct(100.0))
            .on_measured(move |gui::Placed { bounds, .. }| origin.set(*bounds))
            .child(frame)
    })
    .into_element()
}
