//! Regression scenarios for Item geometry, design switches and Kbd icon inheritance.

use gui::prelude::*;
use gui::{Bounds, Scenario, ScenarioError};
use shadcn::{ItemMediaVariant, ItemSize, ItemVariant, item};

#[expect(clippy::expect_used, reason = "the named item part must be mounted in this scenario")]
fn bounds(scene: &Scenario, name: &str) -> Bounds {
    scene
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .expect("named part")
        .bounds(gui::inspect::OUTSIDE)
}

#[test]
fn small_item_derives_horizontal_padding_from_its_vertical_inset() -> Result<(), ScenarioError> {
    let mut design = shadcn::design::MAIA;
    design.parts.item.small_padding = 7.0;
    shadcn::use_design().set(design);
    let mut scene = Scenario::measuring(
        || {
            gui::column(|lay| {
                lay.hug(item(ItemVariant::Default, ItemSize::Sm, |i| {
                    i.content(|c| c.title("Title"))
                }));
            })
            .into_element()
        },
        180,
        80,
        1.0,
    )?;
    scene.settle()?;
    let row = bounds(&scene, "item");
    let content = bounds(&scene, "item-content");
    assert_eq!((content.x - row.x, content.y - row.y), (10.0, 8.0));
    Ok(())
}

#[test]
#[expect(clippy::print_stdout, reason = "the measure harness records both list sizes")]
fn item_switch_work_is_independent_of_row_count() -> Result<(), ScenarioError> {
    fn switch(count: usize) -> Result<u64, ScenarioError> {
        let design = shadcn::use_design();
        design.set(shadcn::VEGA);
        let mut scene = Scenario::measuring(
            move || {
                gui::div()
                    .children((0..count).map(|_| {
                        item(ItemVariant::Outline, ItemSize::Xs, |i| {
                            i.media(ItemMediaVariant::Image, |m| m)
                                .content(|c| c.title("Title").description("Description"))
                        })
                    }))
                    .into_element()
            },
            300,
            240,
            1.0,
        )?;
        scene.settle()?;
        let before = bounds(&scene, "item-content");
        scene.take_reports();
        let work = gui::component::stats();
        scene.act("switch to Maia", || design.set(shadcn::design::MAIA));
        scene.settle()?;
        let bindings = scene.take_reports().iter().map(|r| r.bindings).sum::<u64>();
        let after = gui::component::stats();
        let setups = after.setups.abs_diff(work.setups);
        let unmounts = after.unmounts.abs_diff(work.unmounts);
        println!("ITEM-MEASURE item/switch_{count}: setups {setups} unmounts {unmounts} bindings {bindings}");
        assert_eq!((setups, unmounts), (0, 0));
        assert!(bounds(&scene, "item-content").x > before.x);
        Ok(bindings)
    }
    let one = switch(1)?;
    let many = switch(32)?;
    assert_eq!(one, many);
    Ok(())
}

#[test]
fn dropdown_xs_item_content_starts_inside_the_border() -> Result<(), ScenarioError> {
    shadcn::use_design().set(shadcn::design::MAIA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::dropdown_menu()
                .default_open(true)
                .child(shadcn::dropdown_menu_trigger(gui::div().child("Open")))
                .child(
                    shadcn::dropdown_menu_content()
                        .child(shadcn::dropdown_menu_item("Profile", Default::default()).item(
                            ItemVariant::Default,
                            ItemSize::Xs,
                            |i| i.content(|c| c.title("Profile")),
                        ))
                        .child(shadcn::dropdown_menu_item("Decorated", Default::default()).item(
                            ItemVariant::Default,
                            ItemSize::Xs,
                            |i| {
                                i.named("decorated")
                                    .padding(8.0)
                                    .content(|c| c.named("decorated-content").title("Decorated"))
                            },
                        ))
                        .child(shadcn::dropdown_menu_item("Standalone", Default::default()).child(item(
                            ItemVariant::Default,
                            ItemSize::Xs,
                            |i| {
                                i.named("standalone")
                                    .content(|c| c.named("standalone-content").title("Standalone"))
                            },
                        ))),
                )
                .into_element()
        },
        380,
        240,
        1.0,
    )?;
    scene.settle()?;
    for (name, child, inset) in [
        ("item", "item-content", (1.0, 1.0)),
        ("decorated", "decorated-content", (9.0, 9.0)),
        ("standalone", "standalone-content", (13.0, 11.0)),
    ] {
        let row = bounds(&scene, name);
        let content = bounds(&scene, child);
        assert_eq!((content.x - row.x, content.y - row.y), inset, "{name}");
    }
    Ok(())
}

#[test]
fn kbd_supplies_the_unsized_icon_and_preserves_an_explicit_size() -> Result<(), ScenarioError> {
    shadcn::use_design().set(shadcn::design::MAIA);
    let mut scene = Scenario::measuring(
        || {
            shadcn::kbd()
                .child(gui::icon(gui::Icon::Check).named("unsized"))
                .child(gui::icon(gui::Icon::Check).size(18.0).named("sized"))
                .into_element()
        },
        120,
        60,
        1.0,
    )?;
    scene.settle()?;
    for (name, size) in [("unsized", 12.0), ("sized", 18.0)] {
        let glyph = bounds(&scene, name);
        assert_eq!((glyph.width, glyph.height), (size, size));
    }
    Ok(())
}

#[test]
fn item_description_presets_follow_the_nearest_theme() -> Result<(), ScenarioError> {
    fn row(name: &'static str) -> gui::Div {
        item(ItemVariant::Default, ItemSize::Xs, |i| {
            i.content(|c| c.description_with("Description", |t| t.named(name).width(140.0)))
        })
    }
    let mut scene = Scenario::measuring(
        || {
            gui::component::once::component(|| {
                shadcn::install(shadcn::Theme::default(), shadcn::design::MAIA);
                gui::column(|lay| {
                    lay.hug(row("outer"));
                    lay.hug(shadcn::with_theme(
                        |t| t.type_scale.sm.line_height = 40.0,
                        || row("inner"),
                    ));
                })
            })
            .into_element()
        },
        300,
        200,
        1.0,
    )?;
    scene.settle()?;
    let outer = bounds(&scene, "outer");
    let inner = bounds(&scene, "inner");
    assert_eq!((outer.width, inner.width), (140.0, 140.0));
    assert!(inner.height > outer.height);
    Ok(())
}
