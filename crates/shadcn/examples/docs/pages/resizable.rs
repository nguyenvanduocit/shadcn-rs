use gui::prelude::*;
use gui::{ScenarioError, Signal, div, text};
use shadcn::{
    ButtonSize, ButtonVariant, PanelConstraints, PanelEvents, ResizableOptions, button, resizable_panel_group,
};

use crate::{Render, Shot, page, section_heading};

fn label(s: &str) -> gui::Div {
    div()
        .display(Display::Flex)
        .height(pct(100.0))
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .padding(24.0)
        .child(text(s.to_owned()).font_weight(600))
}

pub fn render() -> Render {
    // The page shows three groups' sizes, so it keeps them; the inner group keeps its own.
    let outer = Signal::labeled("resizable sizes", vec![50.0_f64, 50.0]);
    let grip = Signal::labeled("resizable sizes", vec![25.0_f64, 75.0]);
    let grip_v = Signal::labeled("resizable sizes", vec![25.0_f64, 75.0]);
    let horizontal = ResizableOptions::default();
    let down = horizontal.orientation(Axis::Vertical);
    let frame = move |root: gui::Div| {
        root.radius(10.0)
            .border(1.0)
            .border_color(crate::palette_color(shadcn::theme::ColorRole::Border))
    };
    let demo = resizable_panel_group(outer, horizontal, move |cx| {
        let nested = resizable_panel_group(gui::Bind::default_value(vec![25.0, 75.0]), down, |inner| {
            inner.group(
                |d| d,
                [
                    inner.panel(0, PanelConstraints::default(), label("Two")),
                    inner.handle(0, false, false),
                    inner.panel(1, PanelConstraints::default(), label("Three")),
                ],
            )
        });
        cx.group(
            |d| frame(d).max_width(384.0),
            [
                cx.panel(0, PanelConstraints::default(), label("One").height(200.0)),
                cx.handle(0, false, false),
                cx.panel(1, PanelConstraints::default(), nested),
            ],
        )
    });
    let handle = resizable_panel_group(grip, horizontal, move |cx| {
        cx.group(
            |d| frame(d).min_height(200.0).max_width(448.0).min_width(450.0),
            [
                cx.panel(0, PanelConstraints::default(), label("Sidebar")),
                cx.handle(0, true, false),
                cx.panel(1, PanelConstraints::default(), label("Content")),
            ],
        )
    });
    let vertical = resizable_panel_group(grip_v, down, move |cx| {
        cx.group(
            |d| frame(d).height(200.0).width(400.0),
            [
                cx.panel(0, PanelConstraints::default(), label("Header")),
                cx.handle(0, true, false),
                cx.panel(1, PanelConstraints::default(), label("Content")),
            ],
        )
    });
    // The switch hides the sidebar, and the handle with it; shown again, it has the size it had.
    let sidebar = Signal::labeled("resizable sidebar", true);
    let hidden = resizable_panel_group(gui::Bind::default_value(vec![30.0, 70.0]), horizontal, move |cx| {
        let shows = PanelEvents::default().visible(sidebar);
        cx.group(
            |d| frame(d).height(120.0).width(400.0),
            [
                cx.panel_with(0, PanelConstraints::default().min(20.0), shows, label("Sidebar")),
                cx.handle(0, true, false),
                cx.panel(1, PanelConstraints::default(), label("Content")),
            ],
        )
    });
    let hidden = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .gap(12.0)
        .child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .on_click(move |_| sidebar.update(|on| *on = !*on))
                .child("Toggle sidebar"),
        )
        .child(hidden);
    let sizes = |s: &Signal<Vec<f64>>| {
        s.get()
            .iter()
            .map(|v| format!("{v:.0}"))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    page(
        "Resizable",
        div()
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(32.0)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(section_heading(
                        gui::text_bound(move || format!("Demo ({})", sizes(&outer))),
                        crate::demo("ResizableDemo.vue", demo),
                    ))
                    .child(section_heading(
                        gui::text_bound(move || format!("Handle ({})", sizes(&grip))),
                        handle,
                    ))
                    .child(section_heading(text("Hidden panel"), hidden)),
            )
            .child(section_heading(
                gui::text_bound(move || format!("Vertical ({})", sizes(&grip_v))),
                vertical,
            )),
    )
}

/// The centre of the `nth` handle in the last frame.
fn handle(s: &Shot, nth: usize) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .walk()
        .filter(|n| n.name == Some("resizable-handle"))
        .nth(nth)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
        .ok_or_else(|| ScenarioError::TextNotFound(format!("resizable-handle #{nth}")))
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = handle(s, 0)?;
    s.drag((x, y), (x - 100.0, y));
    s.frame("demo handle dragged left 100")?;
    let (x, y) = handle(s, 1)?;
    s.drag((x, y), (x, y + 60.0));
    s.frame("inner handle dragged down 60")?;
    let (x, y) = handle(s, 2)?;
    s.hover(x, y);
    s.drag((x, y + 40.0), (x + 150.0, y + 40.0));
    s.frame("grip dragged right 150")?;
    let (x, y) = handle(s, 3)?;
    s.drag((x, y), (x, y + 50.0));
    s.frame("vertical grip dragged down 50")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.frame("tab to first handle")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("arrow right 10")?;
    Ok(())
}
