//! A menu-bar app presented over a desktop with an anchored dialog.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, div, text, text_bound};

/// Configuration for MenubarPopover.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MenubarPopoverProps {
    /// The icon.
    pub icon: Option<FrameSlot>,
    /// The label.
    pub label: String,
    /// The open.
    pub open: Option<gui::Model<bool>>,
    /// The default open.
    pub default_open: bool,
    /// The on open change.
    pub on_open_change: Option<Callback<bool>>,
    /// The app name.
    pub app_name: String,
    /// The menus.
    pub menus: Vec<String>,
    /// The clock.
    pub clock: String,
    /// The status items.
    pub status_items: Option<FrameSlot>,
    /// The popover width.
    pub popover_width: f32,
    /// The desktop.
    pub desktop: Option<FrameSlot>,
    /// The width.
    pub width: Length,
    /// The height.
    pub height: Length,
}
impl Default for MenubarPopoverProps {
    fn default() -> Self {
        Self {
            icon: Default::default(),
            label: "Agent".into(),
            open: Default::default(),
            default_open: true,
            on_open_change: Default::default(),
            app_name: "Workspace".into(),
            menus: ["File", "View", "Window"].map(str::to_owned).to_vec(),
            clock: "Thu 29 Oct 9:41".into(),
            status_items: Default::default(),
            popover_width: 340.0,
            desktop: Default::default(),
            width: Length::Fraction(1.0),
            height: Length::Px(520.0),
        }
    }
}
impl MenubarPopoverProps {
    setters!(icon: Option<FrameSlot>, label: String, open: Option<gui::Model<bool>>, default_open: bool, on_open_change: Option<Callback<bool>>, app_name: String, menus: Vec<String>, clock: String, status_items: Option<FrameSlot>, popover_width: f32, desktop: Option<FrameSlot>, width: Length, height: Length);
}

/// Draw an anchored menubar dialog, reusing shadcn dismissal and focus return.
pub fn menubar_popover<M>(props: impl IntoValue<MenubarPopoverProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let init = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let trigger = row(0.0)
            .named("menubar-popover-trigger")
            .padding_x(8.0)
            .height(26.0)
            .hit_slop(Edges::all(4.0))
            .aria_label(move || Some(data.with(|p| p.label.clone())))
            .child(slot(move || data.with(|p| p.icon.clone())))
            .child(gui::component::show(
                move || data.with(|p| p.icon.is_none()),
                || text("◇"),
            ));
        let pop = crate::primitives::popover::popover(trigger, move |p| {
            p.width(move || data.with(|p| p.popover_width)).padding(10.0).child(
                div()
                    .named("menubar-popover-panel")
                    .role(gui::Role::Group)
                    .aria_label(move || Some(data.with(|p| p.label.clone())))
                    .child(content),
            )
        })
        .default_open(init.default_open)
        .on_open_change(move |open| {
            if let Some(cb) = latest.now(|p| p.on_open_change.clone()) {
                cb.call(open);
            }
        });
        let pop = if let Some(model) = init.open {
            pop.open(model)
        } else {
            pop
        };
        div()
            .named("menubar-popover")
            .position(Position::Relative)
            .width(move || data.with(|p| p.width))
            .height(move || data.with(|p| p.height))
            .radius(12.0)
            .background(move || c.get().inset)
            .overflow(Overflow::Hidden)
            .child(
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .child(slot(move || data.with(|p| p.desktop.clone()))),
            )
            .child(
                row(10.0)
                    .position(Position::Relative)
                    .height(30.0)
                    .padding_x(10.0)
                    .background(move || c.get().surface.opacity(0.9))
                    .child(
                        text_bound(move || data.with(|p| p.app_name.clone()))
                            .font_weight(650)
                            .aria_hidden(true),
                    )
                    .child(muted(move || data.with(|p| p.menus.join("    "))).aria_hidden(true))
                    .child(div().flex_grow(1.0))
                    .child(pop)
                    .child(
                        row(6.0)
                            .aria_hidden(true)
                            .child(slot(move || data.with(|p| p.status_items.clone())))
                            .child(muted(move || data.with(|p| p.clock.clone())).tabular_nums(true)),
                    ),
            )
    })
    .into_element()
}
