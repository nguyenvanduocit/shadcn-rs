//! Windowed table and retained tabs composition scenarios.

use std::cell::Cell;

use gui::component::once;
use gui::list::{Columns, ListState, Width};
use gui::prelude::*;
use gui::{Scenario, Signal, div};
use shadcn::{dialog, table_body_virtual, table_cell, table_row, table_row_on, tabs};

#[test]
fn clearing_selection_restores_the_native_table_row_semantics() -> Result<(), gui::ScenarioError> {
    let selected = Signal::new(true);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                shadcn::table().child(shadcn::table_body([table_row(selected).child(table_cell("Invoice"))]))
            })
            .into_element()
        },
        240,
        80,
        1.0,
    )?;
    let row = |s: &mut Scenario| {
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "Table", &mut gui::text::TextSystem::new());
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == accesskit::Role::Row)
            .map(|(id, node)| (*id, node.is_selected()))
    };
    scene.settle()?;
    let (before, value) = row(&mut scene).expect("table row");
    assert_eq!(value, Some(true));
    scene.act("clear selection", || selected.set(false));
    scene.settle()?;
    assert_eq!(row(&mut scene), Some((before, None)));
    Ok(())
}

#[test]
fn navigating_updates_the_crumb_and_keeps_menu_buttons() -> Result<(), gui::ScenarioError> {
    let next = Signal::new(false);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                let button = shadcn::sidebar_menu_button(shadcn::SidebarMenuButtonProps::default().is_active(next))
                    .on_click(move |_| next.set(true))
                    .child("Navigate");
                div().child(button).child(shadcn::breadcrumb_page(
                    move || if next.get() { "Invoices" } else { "Home" },
                ))
            })
            .into_element()
        },
        320,
        240,
        1.0,
    )?;
    scene.settle()?;
    scene.locate("Home")?;
    let button = |scene: &Scenario| {
        let node = scene
            .last()
            .walk()
            .find(|n| n.name == Some("sidebar-menu-button"))
            .expect("menu button");
        (node.id, node.look.background)
    };
    let before = button(&scene);
    scene.click_text("Navigate")?;
    scene.hover(310.0, 220.0);
    scene.settle()?;
    scene.locate("Invoices")?;
    let after = button(&scene);
    assert_eq!(before.0, after.0);
    assert_ne!(before.1, after.1);
    Ok(())
}

gui::engine_local! {
    [Fork] static TABLE_KEY_READS: Cell<u64> = Cell::new(0);
    [Fork] static TABLE_ROW_VIEWS: Cell<u64> = Cell::new(0);
}

#[test]
fn a_windowed_table_sorts_filters_and_opens_the_selected_record() -> Result<(), gui::ScenarioError> {
    const ROWS: u64 = 100_000;
    let reversed = Signal::new(false);
    let even = Signal::new(false);
    let selected = Signal::new(None);
    let open = Signal::new(false);
    let list = ListState::new(24.0);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                let count = move || if even.get() { ROWS / 2 } else { ROWS };
                // A virtual row lays out only on a column model (D468 A5).
                let columns = Columns::new([Width::Fr(1.0)]);
                let body = table_body_virtual(
                    &list,
                    count,
                    move |index| {
                        TABLE_KEY_READS.with(|n| n.set(n.get().saturating_add(1)));
                        let rank = if reversed.get() { count() - 1 - index } else { index };
                        if even.get() { rank * 2 } else { rank }
                    },
                    move |item| {
                        TABLE_ROW_VIEWS.with(|n| n.set(n.get().saturating_add(1)));
                        let key = item.key();
                        table_row_on(&columns, false, [table_cell(format!("Record {key}")).padding(0.0)])
                            .height(24.0)
                            .on_click(move |_| {
                                selected.set(Some(key));
                                open.set(true);
                            })
                    },
                );
                div().child(body.width(320.0).height(240.0)).child(
                    dialog("Record details", move |panel| {
                        panel.child(gui::text_bound(move || format!("ID {:?}", selected.get())))
                    })
                    .open(open),
                )
            })
            .into_element()
        },
        320,
        240,
        1.0,
    )?;
    scene.settle()?;
    scene.locate("Record 0")?;
    for (label, trigger, expected) in [("reverse", reversed, "Record 99999"), ("filter", even, "Record 99998")] {
        TABLE_KEY_READS.with(|n| n.set(0));
        TABLE_ROW_VIEWS.with(|n| n.set(0));
        scene.take_reports();
        let before = gui::component::stats();
        scene.act(label, || trigger.set(true));
        scene.frame(label)?;
        scene.settle()?;
        scene.locate(expected)?;
        let window = (list.window().end - list.window().start).max(1);
        let views = TABLE_ROW_VIEWS.with(Cell::get);
        assert!(views <= window * 8, "{label} row views: {views}");
        assert!(gui::component::stats().setups.abs_diff(before.setups) <= window * 8);
        let bindings: u64 = scene.take_reports().iter().map(|frame| frame.bindings).sum();
        assert!(bindings <= window * 100, "{label} bindings: {bindings}");
        // D033 checks all keys in debug when a data source changes.
        #[cfg(not(debug_assertions))]
        {
            let keys = TABLE_KEY_READS.with(Cell::get);
            assert!(keys < window * 128, "{label} keys: {keys}");
        }
    }
    scene.click_text("Record 99998")?;
    scene.settle()?;
    scene.locate("Record details")?;
    scene.locate("ID Some(99998)")?;
    Ok(())
}

#[test]
fn kept_tab_restores_the_same_local_counter() -> Result<(), gui::ScenarioError> {
    let mut scene = Scenario::measuring(
        || {
            tabs(gui::Bind::default_value("edit"), |cx| {
                let editor = once::component(|| {
                    let count = Signal::new(0_u32);
                    div()
                        .on_click(move |_| count.update(|n| *n += 1))
                        .child(gui::text_bound(move || format!("Edits {}", count.get())))
                });
                vec![
                    cx.list(|l| vec![l.trigger("edit", "Edit"), l.trigger("preview", "Preview")]),
                    cx.content("edit").child(editor).finish(),
                    cx.content("preview").child("Preview panel").finish(),
                ]
            })
            .keep_mounted(true)
            .into_element()
        },
        400,
        240,
        1.0,
    )?;
    scene.settle()?;
    scene.click_text("Edits 0")?;
    scene.settle()?;
    scene.locate("Edits 1")?;
    scene.click_text("Preview")?;
    scene.settle()?;
    scene.locate("Preview panel")?;
    scene.click_text("Edit")?;
    scene.settle()?;
    scene.locate("Edits 1")?;
    Ok(())
}

gui::engine_local! {
    [Fork] static OPTION_READS: Cell<usize> = Cell::new(0);
}

#[test]
fn native_select_keeps_its_field_and_translates_retained_year_options() -> Result<(), gui::ScenarioError> {
    let localized = Signal::new(false);
    let picked = Signal::new(String::from("2026"));
    let unrelated = Signal::new(false);
    let focus = gui::FocusHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                div()
                    .child(
                        shadcn::native_select(move || {
                            OPTION_READS.with(|reads| reads.set(reads.get().saturating_add(1)));
                            let french = localized.get();
                            vec![
                                shadcn::native_select_option("2026", if french { "Année 2026" } else { "Year 2026" }),
                                shadcn::native_select_option(
                                    if french { "2028" } else { "2027" },
                                    if french { "Année 2028" } else { "Year 2027" },
                                ),
                            ]
                        })
                        .model(picked)
                        .focus(focus),
                    )
                    .child(gui::text_bound(move || unrelated.get().to_string()))
            })
            .into_element()
        },
        320,
        120,
        1.0,
    )?;
    scene.settle()?;
    let field = scene
        .last()
        .walk()
        .find(|n| n.name == Some("native-select"))
        .ok_or_else(|| gui::ScenarioError::TextNotFound("native-select".to_owned()))?
        .bounds(gui::inspect::OUTSIDE);
    scene.click(field.x + field.width / 2.0, field.y + field.height / 2.0);
    scene.settle()?;
    let row = |scene: &Scenario, name: &str| {
        scene
            .last()
            .walk()
            .find(|n| matches!(&n.content, gui::layout::Content::Text { content, .. } if &**content == name))
            .map(|n| n.id)
    };
    let kept = row(&scene, "Year 2026").expect("mounted current year");
    scene.act("French year range", || localized.set(true));
    scene.settle()?;
    assert_eq!(row(&scene, "Année 2026"), Some(kept));
    assert!(scene.read(|| focus.is_focused()));
    let before = OPTION_READS.with(Cell::get);
    scene.take_reports();
    let stats = gui::component::stats();
    scene.act("unrelated text", || unrelated.set(true));
    scene.frame("unrelated text")?;
    scene.settle()?;
    assert_eq!(OPTION_READS.with(Cell::get), before);
    let after = gui::component::stats();
    assert_eq!(after.setups, stats.setups);
    assert_eq!(after.unmounts, stats.unmounts);
    let bindings: u64 = scene.take_reports().iter().map(|frame| frame.bindings).sum();
    assert_eq!(bindings, 1, "only the unrelated text binding should run");
    scene.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    scene.settle()?;
    assert_eq!(picked.get_untracked(), "2028");
    scene.locate("Année 2028")?;
    Ok(())
}

#[test]
fn a_mounted_panel_follows_its_new_minimum_and_maximum() -> Result<(), gui::ScenarioError> {
    let limits = Signal::new(shadcn::PanelConstraints::default());
    let layout = Signal::new(vec![50.0, 50.0]);
    let mut scene = Scenario::measuring(
        move || {
            shadcn::resizable_panel_group(layout, shadcn::ResizableOptions::default(), move |cx| {
                cx.group(
                    |d| d.width(401.0).height(80.0),
                    [
                        cx.panel(0, limits, "Left"),
                        cx.handle(0, false, false),
                        cx.panel(1, shadcn::PanelConstraints::default(), "Right"),
                    ],
                )
            })
            .into_element()
        },
        401,
        80,
        1.0,
    )?;
    scene.settle()?;
    let panel = |scene: &Scenario| {
        scene
            .last()
            .walk()
            .find(|n| n.name == Some("resizable-panel"))
            .map(|n| (n.id, n.bounds(gui::inspect::OUTSIDE).width))
            .ok_or_else(|| gui::ScenarioError::TextNotFound("left panel".to_owned()))
    };
    let (id, original_width) = panel(&scene)?;
    assert!((original_width - 200.0).abs() <= 1.0);
    for (name, min, max, width) in [
        ("raise minimum", 75.0, 100.0, 300.0),
        ("lower maximum", 0.0, 25.0, 100.0),
    ] {
        scene.act(name, || {
            limits.set(shadcn::PanelConstraints::default().min(min).max(Some(max)))
        });
        scene.settle()?;
        let (after, measured) = panel(&scene)?;
        assert_eq!(after, id);
        assert!(
            (measured - width).abs() <= 1.0,
            "{name}: expected {width}, got {measured}"
        );
    }
    Ok(())
}

#[test]
fn a_static_row_keeps_its_identity_and_repaints_when_the_scheme_changes() -> Result<(), gui::ScenarioError> {
    let reverse = Signal::new(false);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                let (theme, _) = shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let rows = shadcn::table_body_each(
                    move || if reverse.get() { vec![2, 1] } else { vec![1, 2] },
                    |id| *id,
                    |row| {
                        let id = row.key();
                        table_row(id == 1)
                            .named(if id == 1 { "first-record" } else { "second-record" })
                            .child(table_cell(id.to_string()))
                    },
                );
                div()
                    .child(
                        div()
                            .on_click(move |_| theme.update(|t| t.mode = t.mode.toggled()))
                            .child("Switch scheme"),
                    )
                    .child(shadcn::table().child(rows))
            })
            .into_element()
        },
        320,
        240,
        1.0,
    )?;
    scene.settle()?;
    let row = |s: &Scenario| {
        let row = s
            .last()
            .walk()
            .find(|n| n.name == Some("first-record"))
            .expect("first row");
        (row.id, row.look.background, row.bounds(gui::inspect::OUTSIDE).y)
    };
    let before = row(&scene);
    scene.act("reverse the records", || reverse.set(true));
    scene.settle()?;
    let moved = row(&scene);
    assert_eq!(before.0, moved.0);
    assert!(moved.2 > before.2);
    scene.click_text("Switch scheme")?;
    scene.settle()?;
    let dark = row(&scene);
    assert_eq!(moved.0, dark.0);
    assert_ne!(moved.1, dark.1);
    Ok(())
}

fn styled_node<'a>(scene: &'a Scenario, name: &str) -> Result<&'a gui::layout::FrameNode, gui::ScenarioError> {
    scene
        .last()
        .walk()
        .find(|n| n.name == Some(name))
        .ok_or_else(|| gui::ScenarioError::TextNotFound(name.to_owned()))
}

#[test]
fn a_hidden_resizable_panel_takes_its_handle_and_that_handles_menu_with_it() -> Result<(), gui::ScenarioError> {
    let full = Signal::new(false);
    let layout = Signal::new(vec![70.0, 30.0]);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                shadcn::resizable_panel_group(layout, shadcn::ResizableOptions::default(), move |cx| {
                    let main = shadcn::PanelEvents::default().visible(move || !full.get());
                    let limits = shadcn::PanelConstraints::default().min(20.0);
                    let menu = shadcn::context_menu_content()
                        .child(shadcn::context_menu_item("half", shadcn::MenuItem::default()).child("Half"));
                    cx.group(
                        |d| d.width(401.0).height(80.0),
                        [
                            cx.panel_with(0, limits, main, "Main"),
                            cx.handle_menu(0, true, false, shadcn::HandleEvents::default(), menu),
                            cx.panel(1, limits.max(Some(60.0)), "Side"),
                        ],
                    )
                })
            })
            .into_element()
        },
        401,
        300,
        1.0,
    )?;
    scene.settle()?;
    let widths = |scene: &Scenario, name: &str| -> Vec<f32> {
        scene
            .last()
            .walk()
            .filter(|n| n.name == Some(name))
            .map(|n| n.bounds(gui::inspect::OUTSIDE).width.round())
            .collect()
    };
    assert_eq!(widths(&scene, "resizable-panel"), [280.0, 120.0]);
    scene.secondary_click(280.5, 40.0);
    scene.settle()?;
    assert!(scene.locate("Half").is_ok(), "the handle's menu is open");
    scene.act("the side panel takes the group", || full.set(true));
    scene.at(1.0);
    scene.settle()?;
    assert_eq!(
        widths(&scene, "resizable-panel"),
        [401.0],
        "past its max: nothing else shows"
    );
    assert_eq!(widths(&scene, "resizable-handle"), [0.0; 0], "no line beside it");
    assert!(scene.locate("Half").is_err(), "its menu went with it");
    scene.act("both show", || full.set(false));
    scene.at(2.0);
    scene.settle()?;
    assert_eq!(
        widths(&scene, "resizable-panel"),
        [280.0, 120.0],
        "the split from before"
    );
    assert_eq!(widths(&scene, "resizable-handle"), [1.0]);
    assert!(scene.locate("Half").is_err(), "and the menu stays closed");
    assert_eq!(layout.get_untracked(), [70.0, 30.0]);
    Ok(())
}

#[test]
fn style_defaults_resizable_fills_both_axes_and_respects_caller_size() -> Result<(), gui::ScenarioError> {
    for axis in [gui::Axis::Vertical, gui::Axis::Horizontal] {
        for custom in [false, true] {
            let height = Signal::new(120.0);
            let mut scene = Scenario::measuring(
                move || {
                    let group = shadcn::resizable_panel_group(
                        gui::Bind::default_value(vec![50.0, 50.0]),
                        shadcn::ResizableOptions::default().orientation(axis),
                        move |cx| {
                            cx.group(
                                |d| d.when(custom, |d| d.width(160.0).height(height)),
                                [
                                    cx.panel(0, shadcn::PanelConstraints::default(), div()),
                                    cx.handle(0, false, false),
                                    cx.panel(1, shadcn::PanelConstraints::default(), div()),
                                ],
                            )
                        },
                    );
                    div().size(pct(100.0)).child(group).into_element()
                },
                200,
                200,
                1.0,
            )?;
            for h in [120.0, 150.0] {
                scene.act("size", || height.set(h));
                scene.settle()?;
                let b = styled_node(&scene, "resizable-panel-group")?.bounds(gui::inspect::OUTSIDE);
                let (w, h) = if custom { (160.0, h) } else { (200.0, 200.0) };
                assert_eq!((b.width, b.height), (w, h), "{axis:?}, custom={custom}");
                let panels: Vec<_> = scene
                    .last()
                    .walk()
                    .filter(|n| n.name == Some("resizable-panel"))
                    .collect();
                assert_eq!(panels.len(), 2);
                for p in panels {
                    let b = p.bounds(gui::inspect::OUTSIDE);
                    let (size, group) = if axis == gui::Axis::Vertical {
                        (b.height, h)
                    } else {
                        (b.width, w)
                    };
                    assert!((size - (group - 1.0) / 2.0).abs() <= 1.0, "{axis:?} panel: {size}");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn style_defaults_row_background_returns_to_the_caller_after_selection_and_hover() -> Result<(), gui::ScenarioError> {
    for live_background in [false, true] {
        let selected = Signal::new(false);
        let color = Signal::new(gui::Color::WHITE);
        let mut scene = Scenario::measuring(
            move || {
                shadcn::table()
                    .child(shadcn::table_body([table_row(selected)
                        .background(gui::Color::WHITE)
                        .when(live_background, |row| row.background(color))
                        .transition(gui::Properties::NONE)
                        .child(table_cell("Invoice"))]))
                    .into_element()
            },
            240,
            100,
            1.0,
        )?;
        scene.hover(220.0, 96.0);
        scene.settle()?;
        let background = |scene: &Scenario| styled_node(scene, "table-row").map(|row| row.look.background);
        let muted = shadcn::theme().muted;
        assert_eq!(background(&scene)?, Some(gui::Color::WHITE));
        scene.act("select", || selected.set(true));
        scene.settle()?;
        assert_eq!(background(&scene)?, Some(muted));
        scene.act("deselect", || selected.set(false));
        scene.settle()?;
        assert_eq!(background(&scene)?, Some(gui::Color::WHITE));
        scene.hover(10.0, 10.0);
        scene.settle()?;
        assert_eq!(background(&scene)?, Some(muted.opacity(0.5)));
        scene.act("update base while hovered", || color.set(gui::Color::BLACK));
        scene.settle()?;
        assert_eq!(background(&scene)?, Some(muted.opacity(0.5)));
        scene.hover(220.0, 96.0);
        scene.settle()?;
        let base = if live_background {
            gui::Color::BLACK
        } else {
            gui::Color::WHITE
        };
        assert_eq!(background(&scene)?, Some(base));
    }
    Ok(())
}

#[test]
fn style_defaults_sidebar_fills_its_parent_and_keeps_the_callers_background() -> Result<(), gui::ScenarioError> {
    let mut scene = Scenario::measuring(
        || {
            div()
                .size(pct(100.0))
                .child(shadcn::sidebar_provider(
                    gui::Bind::default_value(true),
                    shadcn::SidebarProps::default(),
                    |cx| cx.layout(|d| d.background(gui::Color::WHITE), []),
                ))
                .into_element()
        },
        220,
        130,
        1.0,
    )?;
    scene.settle()?;
    let root = styled_node(&scene, "sidebar-wrapper")?;
    let b = root.bounds(gui::inspect::OUTSIDE);
    assert_eq!(
        (b.width, b.height, root.look.background),
        (220.0, 130.0, Some(gui::Color::WHITE))
    );
    Ok(())
}

#[test]
fn style_defaults_stepper_items_align_and_space_their_children() -> Result<(), gui::ScenarioError> {
    let mut scene = Scenario::measuring(
        || {
            shadcn::stepper(gui::Bind::default_value(1), shadcn::StepperOptions::default(), |cx| {
                cx.group([cx.item(
                    1,
                    shadcn::StepOptions::default(),
                    |d| d,
                    |p| {
                        p.child(div().named("short").size(10.0));
                        p.child(div().named("tall").size(20.0));
                    },
                )])
            })
            .into_element()
        },
        240,
        100,
        1.0,
    )?;
    scene.settle()?;
    let short = styled_node(&scene, "short")?.bounds(gui::inspect::OUTSIDE);
    let tall = styled_node(&scene, "tall")?.bounds(gui::inspect::OUTSIDE);
    assert_eq!((tall.x - short.x - short.width, short.y - tall.y), (8.0, 5.0));
    Ok(())
}

#[test]
fn style_defaults_carousel_accepts_absolute_position_on_its_region() -> Result<(), gui::ScenarioError> {
    let mut scene = Scenario::measuring(
        || {
            div()
                .position(Position::Relative)
                .child(div().height(40.0))
                .child(shadcn::carousel(
                    gui::Bind::default_value(0),
                    shadcn::CarouselProps::default(),
                    |cx| cx.region(|d| d.position(Position::Absolute).top(0.0).size(20.0), []),
                ))
                .into_element()
        },
        160,
        120,
        1.0,
    )?;
    scene.settle()?;
    assert_eq!(styled_node(&scene, "carousel")?.bounds(gui::inspect::OUTSIDE).y, 0.0);
    Ok(())
}

#[test]
fn style_defaults_table_only_removes_the_last_bottom_border() -> Result<(), gui::ScenarioError> {
    let reverse = Signal::new(false);
    let mut scene = Scenario::measuring(
        move || {
            once::component(move || {
                let row = |name| {
                    table_row(false)
                        .named(name)
                        .border_left(3.0)
                        .border_bottom(4.0)
                        .child(table_cell(name))
                };
                div()
                    .child(shadcn::table_body([row("static-last")]))
                    .child(shadcn::table_body_each(
                        move || if reverse.get() { vec![2, 1] } else { vec![1, 2] },
                        |id| *id,
                        move |r| row(if r.key() == 1 { "record-one" } else { "record-two" }),
                    ))
            })
            .into_element()
        },
        200,
        160,
        1.0,
    )?;
    let border = |s: &Scenario, name| styled_node(s, name).map(|row| (row.look.border.left, row.look.border.bottom));
    scene.settle()?;
    assert_eq!(border(&scene, "static-last")?, (3.0, 0.0));
    assert_eq!(border(&scene, "record-one")?, (3.0, 4.0));
    assert_eq!(border(&scene, "record-two")?, (3.0, 0.0));
    scene.act("reverse rows", || reverse.set(true));
    scene.settle()?;
    assert_eq!(border(&scene, "record-one")?, (3.0, 0.0));
    assert_eq!(border(&scene, "record-two")?, (3.0, 4.0));
    Ok(())
}
