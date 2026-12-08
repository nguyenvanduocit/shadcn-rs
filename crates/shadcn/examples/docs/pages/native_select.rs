use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, div, text};
use shadcn::{NativeSelectEntry, native_select, native_select_opt_group, native_select_option as option};

use crate::{Render, Shot, demo, page};

fn statuses() -> Vec<NativeSelectEntry> {
    vec![
        option("", "Select status"),
        option("todo", "Todo"),
        option("in-progress", "In Progress"),
        option("done", "Done"),
        option("cancelled", "Cancelled"),
    ]
}

fn departments() -> Vec<NativeSelectEntry> {
    vec![
        option("", "Select department"),
        native_select_opt_group(
            "Engineering",
            [
                option("frontend", "Frontend"),
                option("backend", "Backend"),
                option("devops", "DevOps"),
            ],
        ),
        native_select_opt_group(
            "Sales",
            [
                option("sales-rep", "Sales Rep"),
                option("account-manager", "Account Manager"),
                option("sales-director", "Sales Director"),
            ],
        ),
        native_select_opt_group(
            "Operations",
            [
                option("support", "Customer Support"),
                option("product-manager", "Product Manager"),
                option("ops-manager", "Operations Manager"),
            ],
        ),
    ]
}

fn fruits(placeholder: &'static str) -> Vec<NativeSelectEntry> {
    vec![
        option("", placeholder),
        option("apple", "Apple"),
        option("banana", "Banana"),
        option("blueberry", "Blueberry"),
    ]
}

pub fn render() -> Render {
    let status = Signal::labeled("native select status", String::new());
    let department = Signal::labeled("native select department", String::new());
    page(
        "Native Select",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(demo("NativeSelectDemo.vue", native_select(statuses()).model(status)))
            .child(demo(
                "NativeSelectGroupsDemo.vue",
                native_select(departments()).model(department),
            ))
            .child(demo(
                "NativeSelectDisabledDemo.vue",
                native_select(fruits("Disabled")).disabled(true),
            ))
            .child(demo(
                "NativeSelectInvalidDemo.vue",
                native_select(fruits("Error state")).invalid(true),
            ))
            // shadcn-vue has not written this one yet: its demo is the
            // line below, in the page's text.
            .child(demo("NativeSelectInputGroupDemo.vue", text("not yet ready")))
            .child(
                gui::text_bound(move || format!("Status: {:?}. Department: {:?}.", status.get(), department.get()))
                    .text_size(14.0)
                    .line_height(20.0)
                    .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)),
            ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Select status")?;
    s.click(x, y);
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.frame("arrow down twice")?;
    s.locate(r#"Status: "in-progress". Department: ""."#)?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.frame("tab, focus ring, next department")?;
    Ok(())
}

#[cfg(test)]
#[test]
fn verdict_forms_native_select_chevron_tracks_the_glyph_scale() -> Result<(), ScenarioError> {
    use super::form::verdict_bounds;

    let mut scene = Shot::measuring(render, 960, 640, 1.0)?;
    let design = shadcn::use_design();
    for (preset, size, end) in [(shadcn::VEGA, 16.0, 10.0), (shadcn::design::MIRA, 14.0, 6.0)] {
        scene.act("change native select style", || design.set(preset));
        scene.settle()?;
        let select = verdict_bounds(&scene, "native-select")?;
        let chevron = verdict_bounds(&scene, "native-select-icon")?;
        assert_eq!((chevron.width, chevron.height), (size, size));
        assert!((select.right() - chevron.right() - end).abs() < 0.01);
        assert_eq!(chevron.y + chevron.height / 2.0, select.y + select.height / 2.0);
    }
    Ok(())
}
