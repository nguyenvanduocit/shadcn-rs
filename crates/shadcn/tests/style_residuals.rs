use gui::inspect::OUTSIDE;
use gui::layout::FrameNode;
use gui::prelude::*;
use gui::{Scenario, ScenarioError, div};
use shadcn::design::{Case, Corner};
use shadcn::theme::{ColorRole, Tone};

fn node<'a>(scene: &'a Scenario, name: &str) -> Result<&'a FrameNode, ScenarioError> {
    scene
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .ok_or_else(|| ScenarioError::TextNotFound(name.to_owned()))
}

#[test]
fn mounted_form_and_alert_parts_read_their_own_preset_values() -> Result<(), ScenarioError> {
    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            div()
                .child(shadcn::alert(shadcn::AlertVariant::Default, None, |p| {
                    p.description(|d| {
                        d.paragraphs([div().named("first").height(10.0), div().named("second").height(10.0)])
                    })
                }))
                .child(shadcn::checkbox())
                .child(shadcn::field_label_card(
                    shadcn::field(shadcn::FieldOrientation::Vertical, false).child(shadcn::field_title("Choice")),
                    true,
                ))
                .child(shadcn::sidebar_menu_button(shadcn::SidebarMenuButtonProps::default()))
                .into_element()
        },
        400,
        400,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    scene.act("change form and alert styling", || {
        let mut preset = shadcn::VEGA;
        preset.parts.alert.paragraph_gap = 9.0;
        preset.parts.check.off = Tone::role(ColorRole::Destructive);
        preset.parts.choice_card.checked_fill = Tone::role(ColorRole::Primary);
        preset.parts.field_layout.title.case = Case::Upper;
        preset.parts.sidebar.menu_button_corner = Corner::Px(3.0);
        design.set(preset);
    });
    scene.settle()?;
    let first = node(&scene, "first")?.bounds(OUTSIDE);
    assert_eq!(node(&scene, "second")?.bounds(OUTSIDE).y - first.y - first.height, 9.0);
    let theme = shadcn::use_theme();
    assert_eq!(
        node(&scene, "checkbox")?.look.background,
        Some(theme.color(ColorRole::Destructive))
    );
    assert_eq!(
        node(&scene, "field-label")?.look.background,
        Some(theme.color(ColorRole::Primary))
    );
    let title_case = scene.last().nodes.iter().find_map(|node| match &node.content {
        gui::layout::Content::Text { content, text, .. } if content.as_ref() == "Choice" => Some(text.case),
        _ => None,
    });
    assert_eq!(title_case, Some(gui::style::TextCase::Upper));
    assert_eq!(
        node(&scene, "sidebar-menu-button")?.look.shape,
        gui::Shape::Rounded(gui::style::Corners::all(3.0))
    );
    assert_eq!(gui::component::stats(), before);
    Ok(())
}

#[test]
fn table_cells_empty_state_and_caption_follow_the_size_step() -> Result<(), ScenarioError> {
    use shadcn::{table, table_body, table_caption, table_cell, table_empty, table_row};

    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            let columns = [gui::Track::Fr(1.0)];
            table()
                .child(table_body([
                    table_row(&columns, false).child(table_cell(gui::text("Invoice").named("invoice"))),
                    table_empty(&columns, gui::text("No results").named("no-results")),
                ]))
                .child(table_caption("Recent invoices"))
                .into_element()
        },
        320,
        240,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    for (preset, size, height) in [(shadcn::design::MIRA, 12.0, 16.0), (shadcn::VEGA, 14.0, 20.0)] {
        scene.act(preset.name, || design.set(preset));
        scene.settle()?;
        for name in ["invoice", "no-results", "table-caption"] {
            let part = node(&scene, name)?;
            assert_eq!(
                (part.look.text.size, part.bounds(OUTSIDE).height),
                (size, height),
                "{name}"
            );
        }
        assert_eq!(gui::component::stats(), before);
    }
    Ok(())
}

#[test]
fn a_code_block_title_uses_its_size_steps_line_height() -> Result<(), ScenarioError> {
    use shadcn::design::{LYRA, MAIA, MIRA, NOVA, VEGA};

    let design = shadcn::use_design();
    design.set(VEGA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::code_block(Default::default(), Default::default(), "value")
                .header(None, "File", Vec::<gui::Div>::new())
                .into_element()
        },
        240,
        100,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    for (preset, size, leading) in [
        (MIRA, 12.0, 16.0),
        (LYRA, 12.0, 16.0),
        (MAIA, 14.0, 20.0),
        (NOVA, 14.0, 20.0),
        (VEGA, 14.0, 20.0),
    ] {
        scene.act(preset.name, || design.set(preset));
        scene.settle()?;
        let title = node(&scene, "code-block-title")?;
        assert_eq!((title.look.text.size, title.bounds(OUTSIDE).height), (size, leading));
        assert_eq!(gui::component::stats(), before);
    }
    Ok(())
}

#[test]
fn an_open_dropdown_updates_its_minimum_width_and_separator() -> Result<(), ScenarioError> {
    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::dropdown_menu()
                .default_open(true)
                .child(shadcn::dropdown_menu_trigger(div().child("Open")))
                .child(shadcn::dropdown_menu_content().child(shadcn::dropdown_menu_separator()))
                .into_element()
        },
        400,
        400,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    scene.act("change menu styling", || {
        let mut preset = shadcn::VEGA;
        preset.parts.menu.min_width = 177.0;
        preset.parts.menu.separator = Tone::role(ColorRole::Destructive);
        design.set(preset);
    });
    scene.settle()?;
    assert_eq!(node(&scene, "dropdown-menu-content")?.bounds(OUTSIDE).width, 177.0);
    assert_eq!(
        node(&scene, "dropdown-menu-separator")?.look.background,
        Some(shadcn::use_theme().color(ColorRole::Destructive))
    );
    assert_eq!(gui::component::stats(), before);
    Ok(())
}

#[test]
fn an_open_sheet_tracks_its_close_inset() -> Result<(), ScenarioError> {
    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::sheet(shadcn::SheetSide::Right, "Settings", |p| p)
                .default_open(true)
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    for inset in [7.0, 19.0] {
        scene.act("move sheet close", || {
            let mut preset = shadcn::VEGA;
            preset.parts.sheet.close_offset = inset;
            design.set(preset);
        });
        scene.settle()?;
        let panel = node(&scene, "sheet-content")?.bounds(OUTSIDE);
        let close = node(&scene, "dialog-close")?.bounds(OUTSIDE);
        assert_eq!(close.y - panel.y, inset);
        assert_eq!(panel.x + panel.width - close.x - close.width, inset);
        assert_eq!(gui::component::stats(), before);
    }
    Ok(())
}

#[test]
fn a_command_in_an_open_dialog_uses_the_dialog_item_corner() -> Result<(), ScenarioError> {
    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::dialog("Commands", |p| {
                let sections = std::sync::Arc::new(vec![shadcn::CommandSection::group(
                    None,
                    [shadcn::CommandItem::new("Pick")],
                )]);
                let choices =
                    shadcn::combobox_items(sections.clone(), |_, row, indicator| row.child("Pick").child(indicator));
                p.child(shadcn::command().child(shadcn::command_list(sections, |_, row| row.child("Pick"))))
                    .child(
                        shadcn::combobox_input::<Option<String>>(shadcn::combobox_list("Choose", choices))
                            .open(gui::Signal::new(true)),
                    )
            })
            .default_open(true)
            .into_element()
        },
        640,
        480,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    scene.act("change command corners", || {
        let mut preset = shadcn::VEGA;
        preset.parts.command.item = Corner::Px(2.0);
        preset.parts.command.item_in_dialog = Corner::Px(7.0);
        design.set(preset);
    });
    scene.settle()?;
    assert_eq!(
        node(&scene, "command-item")?.look.shape,
        gui::Shape::Rounded(gui::style::Corners::all(7.0))
    );
    assert_eq!(
        node(&scene, "combobox-item")?.look.shape,
        gui::Shape::Rounded(gui::style::Corners::all(2.0))
    );
    assert_eq!(gui::component::stats(), before);
    Ok(())
}
