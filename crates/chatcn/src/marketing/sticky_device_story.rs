//! A scroll story with a device synchronized to the centered step.
use super::section::{Slot, button, column, frame};
use gui::component::{
    dynamic_view,
    once::{component, use_model},
};
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::{Bind, Element, Signal, div, text};
use std::rc::Rc;

/// One keyed stop in the story.
#[derive(Clone)]
pub struct StickyDeviceStep {
    /// Stable identifier.
    pub id: String,
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Builds the screen for this step.
    pub screen: Slot,
}

/// The placement of the device relative to the story.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StickyDeviceSide {
    /// Put the preview before the steps.
    Start,
    #[default]
    /// Put the preview after the steps.
    End,
}

/// A device frame receives the freshly mounted screen and the compact state.
pub type StickyDeviceFrame = Rc<dyn Fn(Element, bool) -> Element>;

/// Steps and viewport configuration.
#[derive(Clone)]
#[non_exhaustive]
pub struct StickyDeviceStoryProps {
    /// Ordered steps.
    pub steps: Vec<StickyDeviceStep>,
    /// Optional custom device frame renderer.
    pub device: Option<StickyDeviceFrame>,
    /// Preferred side of the preview.
    pub side: StickyDeviceSide,
    /// Controlled or initial step index.
    pub active: Option<Bind<usize>>,
    /// Estimated height of one story row in logical pixels.
    pub step_height: Option<f32>,
    /// Width at which the layout stacks.
    pub compact_below: f32,
    /// Stage height in logical pixels.
    pub height: f32,
}
impl Default for StickyDeviceStoryProps {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            device: None,
            side: StickyDeviceSide::End,
            active: None,
            step_height: None,
            compact_below: 720.0,
            height: 600.0,
        }
    }
}
impl StickyDeviceStoryProps {
    setters!(steps: Vec<StickyDeviceStep>, device: Option<StickyDeviceFrame>, side: StickyDeviceSide,
        step_height: Option<f32>, compact_below: f32, height: f32);
    /// Set the active binding.
    pub fn active(mut self, value: impl Into<Bind<usize>>) -> Self {
        self.active = Some(value.into());
        self
    }
}

fn device(custom: Option<&StickyDeviceFrame>, screen: Element, compact: bool) -> Element {
    if let Some(custom) = custom {
        custom(screen, compact)
    } else {
        frame()
            .width(if compact { 232.0 } else { 300.0 })
            .aria_hidden(true)
            .inert(true)
            .child(screen)
            .into_element()
    }
}

/// Mount a story in its own scroll panel.
#[must_use]
pub fn sticky_device_story(props: StickyDeviceStoryProps) -> Element {
    component(move || {
        let p = props;
        let active = use_model(p.active.unwrap_or_default());
        let width = Signal::new(0.0);
        let threshold = p.compact_below;
        let compact = move || width.get() < threshold;
        let h = p.height;
        let step_height = p.step_height.unwrap_or(h * 0.7).max(1.0);
        let list = ListState::new(step_height);
        list.set_end_space(((h - step_height) * 0.5).max(0.0));
        let last_center = Signal::new(None::<usize>);
        list.on_layout(move |layout| {
            let middle = layout.viewport * 0.5;
            let nearest = layout
                .rows
                .iter()
                .min_by(|a, b| {
                    let distance = |top: f32, height: f32| (top + height * 0.5 - middle).abs();
                    distance(a.top, a.height).total_cmp(&distance(b.top, b.height))
                })
                .and_then(|row| usize::try_from(row.row).ok());
            if nearest == last_center.get_untracked() {
                return false;
            }
            last_center.set(nearest);
            if let Some(index) = nearest {
                active.set(index);
            }
            true
        });
        let steps = Rc::new(p.steps);
        let keys = steps.clone();
        let rows = steps.clone();
        let compact_device = p.device.clone();
        let list_view = virtual_each_in(
            &list,
            {
                let count = u64::try_from(steps.len()).unwrap_or(u64::MAX);
                move || count
            },
            move |index| {
                usize::try_from(index)
                    .ok()
                    .and_then(|index| keys.get(index))
                    .map_or(0, |step| gui::key_of(&step.id))
            },
            move |row| {
                let index = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
                let Some(step) = rows.get(index) else {
                    return div();
                };
                let title = step.title.clone();
                let screen = step.screen.clone();
                let custom = compact_device.clone();
                column(12.0)
                    .justify_content(Justify::Center)
                    .min_height(step_height)
                    .role(gui::Role::ListItem)
                    .aria_current(move || (active.get() == Some(index)).then_some(gui::AriaCurrent::Step))
                    .child(button(
                        "sticky-device-story-step",
                        move || title.clone(),
                        move || {
                            let row = row.index_untracked();
                            let half = (list.viewport_height() - list.row_height(row)) * 0.5;
                            list.scroll_to_row_bottom(row, half);
                        },
                    ))
                    .child(text(step.description.clone()))
                    .child(gui::component::show(compact, move || {
                        device(custom.as_ref(), screen(), true)
                    }))
            },
            |viewport| viewport.named("sticky-device-story-steps"),
        )
        .height(h)
        .flex_grow(1.0)
        .min_width(0.0);
        let custom = p.device;
        let screen = gui::component::show(
            move || !compact(),
            move || {
                let steps = steps.clone();
                let custom = custom.clone();
                column(0.0).justify_content(Justify::Center).child(dynamic_view(
                    move || active.get(),
                    move |index| {
                        index.and_then(|index| steps.get(index)).map_or_else(
                            || div().into_element(),
                            |step| device(custom.as_ref(), (step.screen)(), false),
                        )
                    },
                ))
            },
        );
        let root = column(24.0)
            .flex_direction(FlexDirection::Row)
            .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
            .named("sticky-device-story");
        if p.side == StickyDeviceSide::Start {
            root.child(screen).child(list_view)
        } else {
            root.child(list_view).child(screen)
        }
    })
    .into_element()
}
