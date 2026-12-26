//! Deterministic work when content grows in place.

#[test]
fn a_mounted_tinted_bubble_follows_the_accent_across_schemes() -> Result<(), gui::ScenarioError> {
    use shadcn::theme::{Accent, Scheme};
    let handle = shadcn::use_theme();
    let original = handle.get();
    let mut scene = Scenario::measuring(
        || {
            once::component(|| bubble(BubbleProps::default().variant(shadcn::BubbleVariant::Tinted), "Reply"))
                .into_element()
        },
        180,
        64,
        1.0,
    )?;
    for (scheme, lightness) in [(Scheme::Light, 0.93), (Scheme::Dark, 0.3)] {
        scene.act("switch scheme", || {
            handle.update(|t| {
                *t = t.clone().accent(Accent::Blue);
                t.mode = scheme.into();
            })
        });
        scene.settle()?;
        let token = handle.palette().primary;
        let expected = gui::Color::from(token.with_lightness(lightness).with_chroma(|c| c * 0.4));
        let background = scene
            .last()
            .walk()
            .find(|n| n.name == Some("bubble-content"))
            .and_then(|n| n.look.background);
        assert_eq!(background, Some(expected));
        assert!(token.chroma() > 0.0);
    }
    scene.act("restore theme", || handle.set(original));
    Ok(())
}

use gui::component::once;
use gui::prelude::*;
use gui::{Scenario, ScenarioError, Signal, text_bound};
use shadcn::{BubbleProps, MessageProps, bubble, message, message_scroller, message_scroller_provider};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score.py records allocation counts")]
fn highlighted_siblings_share_grammar_assets() -> Result<(), ScenarioError> {
    fn mount(n: usize) -> Result<gui::heap::ThreadHeap, ScenarioError> {
        let before = gui::heap::thread().expect("counting allocator installed");
        let mut scene = Scenario::measuring(
            move || {
                gui::div()
                    .children((0..n).map(|_| {
                        shadcn::code_block(Default::default(), Default::default(), "let x = 1;").language("rust")
                    }))
                    .into_element()
            },
            320,
            180,
            1.0,
        )?;
        scene.settle()?;
        Ok(gui::heap::thread().expect("counting allocator installed").since(before))
    }
    mount(1)?;
    let one = mount(1)?;
    let four = mount(4)?;
    let alloc = four.allocations.saturating_sub(one.allocations);
    let bytes = four.allocated.saturating_sub(one.allocated);
    println!("CODE-MEASURE code/three_more_blocks: alloc {alloc} bytes {bytes}");
    assert!(
        alloc < 3_000 && bytes < 1_500_000,
        "three extra blocks allocated {alloc} times, {bytes} bytes"
    );
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score.py records the frame counts")]
fn code_stream_keeps_a_partially_written_line_mounted() -> Result<(), ScenarioError> {
    let source = Signal::new("let first = 0;\nlet middle = 1;\nlet tail = 2".to_owned());
    let mut scene = Scenario::measuring(
        move || {
            shadcn::code_block(Default::default(), Default::default(), source)
                .language("rust")
                .into_element()
        },
        360,
        120,
        1.0,
    )?;
    scene.settle()?;
    let row_ids = |s: &Scenario| {
        s.last()
            .walk()
            .filter(|n| n.name == Some("code-block-line"))
            .map(|n| n.id)
            .collect::<Vec<_>>()
    };
    let mut prior_rows = row_ids(&scene);
    assert_eq!(prior_rows.len(), 3);
    let mut previous_bindings = None;
    for (case, code, added) in [
        ("append_chunk", "let first = 0;\nlet middle = 1;\nlet tail = 23", 0),
        ("append_chunk", "let first = 0;\nlet middle = 1;\nlet tail = 234", 0),
        (
            "new_line_chunk",
            "let first = 0;\nlet middle = 1;\nlet tail = 234\nnext();",
            1,
        ),
        (
            "edit_middle",
            "let first = 0;\nlet middle = 3;\nlet tail = 234\nnext();",
            0,
        ),
    ] {
        let before = gui::component::stats();
        scene.act("edit code", || source.set(code.to_owned()));
        let frame = scene.frame("stream")?;
        let after = gui::component::stats();
        let setups = after.setups.saturating_sub(before.setups);
        let unmounts = after.unmounts.saturating_sub(before.unmounts);
        let bindings = frame.bindings;
        let shaped_lines = frame.shaped;
        let retokenized_lines = gui::reactive::probes()
            .into_iter()
            .find(|probe| probe.label == "code block lines retokenized")
            .expect("mounted code block counter")
            .value
            .parse::<usize>()
            .expect("line count");
        println!(
            "CODE-MEASURE code/{case}: setups {setups} unmounts {unmounts} bindings {bindings} retokenized_lines {retokenized_lines} shaped_lines {shaped_lines}"
        );
        let rows = row_ids(&scene);
        assert!(rows.starts_with(&prior_rows));
        assert_eq!(rows.len().saturating_sub(prior_rows.len()), added);
        prior_rows = rows;
        assert!(setups <= u64::try_from(added).expect("one row"));
        assert_eq!((unmounts, retokenized_lines), (0, 1), "{case}");
        assert!(shaped_lines <= 1, "{case} shaped {shaped_lines} paragraphs");
        if case == "append_chunk"
            && let Some(previous) = previous_bindings.replace(bindings)
        {
            assert_eq!(bindings, previous);
        }
        for line in code.lines() {
            assert!(
                scene.last().walk().any(|node| matches!(&node.content,
                gui::layout::Content::Text { content, .. } if content.as_ref() == line)),
                "missing {line}"
            );
        }
    }
    Ok(())
}

#[test]
fn code_block_truncation_reuses_the_surviving_rows() -> Result<(), ScenarioError> {
    let source = Signal::new("/*\ncomment\n*/\nvalue".to_owned());
    let marked = Signal::new(false);
    let mut scene = Scenario::measuring(
        move || {
            shadcn::code_block(Default::default(), Default::default(), source)
                .language("rust")
                .mark(move |i, _| {
                    if i == 1 && marked.get() {
                        shadcn::CodeBlockLineVariant::Added
                    } else {
                        Default::default()
                    }
                })
                .into_element()
        },
        320,
        180,
        1.0,
    )?;
    scene.settle()?;
    let rows = |s: &Scenario| {
        s.last()
            .walk()
            .filter(|n| n.name == Some("code-block-line"))
            .map(|n| n.id)
            .collect::<Vec<_>>()
    };
    let initial = rows(&scene);
    assert_eq!(initial.len(), 4);
    scene.act("change the marker", || marked.set(true));
    scene.settle()?;
    assert_eq!(rows(&scene), initial);
    let second = initial.get(1).expect("second row");
    assert!(
        scene
            .last()
            .walk()
            .any(|n| n.id == *second && n.look.background.is_some())
    );
    scene.act("truncate during a multiline token", || {
        source.set("/*\nstill open".to_owned())
    });
    scene.settle()?;
    assert_eq!(rows(&scene), initial.get(..2).expect("two surviving rows"));
    scene.act("close the comment", || source.set("/*\nstill open\n*/".to_owned()));
    scene.settle()?;
    let final_rows = rows(&scene);
    assert_eq!(final_rows.len(), 3);
    assert_eq!(final_rows.get(..2), initial.get(..2));
    Ok(())
}

fn resting_chart_pointer(resize: bool) -> Result<(), ScenarioError> {
    use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let width = Signal::new(if resize { 180_u16 } else { 420 });
    let count = Signal::new(2_u16);
    let chart = move || {
        ChartXy::new(
            if resize {
                ChartMark::Bar {
                    group_padding: 0.0,
                    bar_padding: 0.0,
                    radius: gui::Corners::all(0.0),
                }
            } else {
                ChartMark::Line
            },
            vec![ChartSeries::new("Series".into(), gui::Color::BLACK)],
            (0..count.get())
                .map(|i| ChartRow::new(f32::from(i), i.to_string(), format!("Group {i}"), vec![1.0]))
                .collect(),
        )
        .crosshair(Some(ChartCrosshair::default()))
    };
    let make = move || {
        gui::div()
            .child(gui::div().width(move || f32::from(width.get())).child(chart_xy(chart)))
            .into_element()
    };
    let hovered = |s: &Scenario| {
        s.last().walk().find_map(|n| match &n.content {
            gui::layout::Content::Text { content, .. } if content.starts_with("Group ") => Some(content.to_string()),
            _ => None,
        })
    };
    let mut scene = Scenario::measuring(make, 460, 260, 1.0)?;
    let x = if resize { 130.0 } else { 160.0 };
    scene.settle()?;
    scene.hover(x, 50.0);
    scene.settle()?;
    assert_eq!(
        hovered(&scene).as_deref(),
        Some(if resize { "Group 1" } else { "Group 0" })
    );
    scene.act("change plot under the resting pointer", || {
        if resize {
            width.set(420);
        } else {
            count.set(3);
        }
    });
    scene.frame("present changed plot")?;
    scene.settle()?;
    let stationary = hovered(&scene);
    let mut fresh = Scenario::measuring(make, 460, 260, 1.0)?;
    fresh.settle()?;
    fresh.hover(x, 50.0);
    fresh.settle()?;
    assert_eq!(
        hovered(&fresh).as_deref(),
        Some(if resize { "Group 0" } else { "Group 1" })
    );
    assert_eq!(stationary, hovered(&fresh));
    Ok(())
}

#[test]
fn signed_chart_bar_paints_and_hits_below_zero() -> Result<(), ScenarioError> {
    use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let mut scene = Scenario::measuring(
        || {
            chart_xy(
                ChartXy::new(
                    ChartMark::Bar {
                        group_padding: 0.2,
                        bar_padding: 0.0,
                        radius: gui::Corners::all(0.0),
                    },
                    vec![ChartSeries::new("Series".into(), gui::Color::hex(0xff0000))],
                    vec![
                        ChartRow::new(0.0, "A".into(), "A".into(), vec![10.0]),
                        ChartRow::new(1.0, "B".into(), "B".into(), vec![-10.0]),
                    ],
                )
                .crosshair(Some(ChartCrosshair::default())),
            )
            .width(200.0)
            .height(100.0)
            .into_element()
        },
        200,
        100,
        1.0,
    )?;
    scene.settle()?;
    let ink = Some([255, 0, 0, 255]);
    let picture = scene.shot(false)?;
    assert_eq!(picture.pixel(150, 75), ink, "B paints below zero");
    assert_ne!(picture.pixel(150, 25), ink, "B has no ink above zero");
    assert_eq!(picture.pixel(50, 25), ink, "A paints above zero");
    assert_ne!(picture.pixel(50, 75), ink, "A has no ink below zero");
    assert!(
        (49..=50).any(|y| picture.pixel(100, y) != picture.pixel(100, 25)),
        "zero line between the bars"
    );
    let has_tooltip = |s: &Scenario| s.last().walk().any(|n| n.name == Some("chart-tooltip"));
    scene.hover(150.0, 25.0);
    scene.settle()?;
    assert!(!has_tooltip(&scene), "the empty part of B does not hit");
    scene.hover(150.0, 75.0);
    scene.settle()?;
    assert!(has_tooltip(&scene));
    assert!(scene.last().walk().any(|n| matches!(&n.content,
        gui::layout::Content::Text { content, .. } if content.as_ref() == "-10")));
    Ok(())
}

#[test]
fn signed_chart_lines_and_areas_cross_zero() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    for mark in [ChartMark::Line, ChartMark::Area] {
        let mut scene = Scenario::measuring(
            move || {
                chart_xy(ChartXy::new(
                    mark,
                    vec![ChartSeries::new("Series".into(), gui::Color::hex(0xff0000))],
                    vec![
                        ChartRow::new(0.0, "A".into(), "A".into(), vec![10.0]),
                        ChartRow::new(1.0, "B".into(), "B".into(), vec![-10.0]),
                    ],
                ))
                .width(200.0)
                .height(100.0)
                .into_element()
            },
            200,
            100,
            1.0,
        )?;
        scene.settle()?;
        let picture = scene.shot(false)?;
        let red = |x, y| picture.pixel(x, y).is_some_and(|[r, g, b, _]| r > g && r > b);
        // The axis runs from -10 to 10: the line is at 6 and -6 there.
        assert!((17..24).any(|y| red(50, y)), "{mark:?} above zero");
        assert!((77..84).any(|y| red(150, y)), "{mark:?} below zero");
        assert_eq!(red(150, 65), mark == ChartMark::Area, "{mark:?} negative fill");
    }
    Ok(())
}

/// The smoothed curve rises past a sharp peak's own value; the axis' rounded top leaves room for it.
#[test]
fn a_curve_past_its_highest_value_is_not_cut_at_the_plots_top() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    for mark in [ChartMark::Line, ChartMark::Area] {
        let mut scene = Scenario::measuring(
            move || {
                chart_xy(ChartXy::new(
                    mark,
                    vec![ChartSeries::new("Series".into(), gui::Color::hex(0xff0000))],
                    [70.0, 82.0, 91.0, 52.0, 66.0]
                        .into_iter()
                        .zip([0.0, 1.0, 2.0, 3.0, 4.0])
                        .map(|(value, x)| ChartRow::new(x, String::new(), String::new(), vec![value]))
                        .collect(),
                ))
                .width(200.0)
                .height(200.0)
                .into_element()
            },
            200,
            200,
            1.0,
        )?;
        scene.settle()?;
        let picture = scene.shot(false)?;
        let red = |x, y| picture.pixel(x, y).is_some_and(|[r, g, b, _]| r > g && r > b);
        assert!((0..200).any(|x| red(x, 20)), "{mark:?} is drawn");
        assert!(!(0..200).any(|x| red(x, 0)), "{mark:?} is cut at the top");
    }
    Ok(())
}

#[test]
fn signed_chart_stacked_area_splits_at_its_zero_crossing() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let mut scene = Scenario::measuring(
        || {
            chart_xy(ChartXy::new(
                ChartMark::Area,
                vec![
                    ChartSeries::new("Lower".into(), gui::Color::hex(0xff0000)),
                    ChartSeries::new("Upper".into(), gui::Color::hex(0x0000ff)),
                ],
                vec![
                    ChartRow::new(0.0, "A".into(), "A".into(), vec![10.0, 5.0]),
                    ChartRow::new(1.0, "B".into(), "B".into(), vec![10.0, -5.0]),
                ],
            ))
            .height(100.0)
            .into_element()
        },
        200,
        100,
        1.0,
    )?;
    scene.settle()?;
    let picture = scene.shot(false)?;
    // The axis runs from -5 to 15: zero is at y 75 and the second area ends at 87.
    let pixels = (picture.pixel(142, 64), picture.pixel(142, 80));
    assert!(
        matches!(pixels, (Some([255, g1, b1, _]), Some([r2, g2, 255, _])) if g1 == b1 && g1 < 255 && r2 == g2 && r2 < 255),
        "at 75% of the segment, the first area remains red and the second fills below zero: {pixels:?}"
    );
    Ok(())
}

#[test]
fn signed_chart_stacked_area_hover_uses_the_original_row() -> Result<(), ScenarioError> {
    use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let mut scene = Scenario::measuring(
        || {
            chart_xy(
                ChartXy::new(
                    ChartMark::Area,
                    vec![
                        ChartSeries::new("Positive".into(), gui::Color::hex(0xff0000)),
                        ChartSeries::new("Crossing".into(), gui::Color::hex(0x0000ff)),
                    ],
                    vec![
                        ChartRow::new(0.0, "A".into(), "A".into(), vec![10.0, 5.0]),
                        ChartRow::new(1.0, "B".into(), "B".into(), vec![10.0, -5.0]),
                    ],
                )
                .crosshair(Some(ChartCrosshair::default())),
            )
            .height(100.0)
            .into_element()
        },
        200,
        100,
        1.0,
    )?;
    scene.settle()?;
    scene.hover(120.0, 79.0);
    scene.settle()?;
    assert!(scene.last().walk().any(|n| n.name == Some("chart-tooltip")));
    let labels: Vec<_> = scene
        .last()
        .walk()
        .filter_map(|n| match &n.content {
            gui::layout::Content::Text { content, .. } => Some(content.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["B", "Positive", "10", "Crossing", "-5"]);
    Ok(())
}

#[test]
fn chart_nonfinite_values_leave_a_line_gap_and_stay_out_of_hover() -> Result<(), ScenarioError> {
    use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let mut scene = Scenario::measuring(
        || {
            chart_xy(
                ChartXy::new(
                    ChartMark::Line,
                    vec![ChartSeries::new("Series".into(), gui::Color::hex(0xff0000))],
                    [10.0, 5.0, f32::NEG_INFINITY, 15.0, 5.0]
                        .into_iter()
                        .zip(["A", "B", "Gap", "D", "E"])
                        .zip([0.0, 1.0, 2.0, 3.0, 4.0])
                        .map(|((value, label), x)| ChartRow::new(x, label.into(), label.into(), vec![value]))
                        .collect(),
                )
                .crosshair(Some(ChartCrosshair::default())),
            )
            .height(100.0)
            .into_element()
        },
        200,
        100,
        1.0,
    )?;
    scene.settle()?;
    let picture = scene.shot(false)?;
    let red_at = |x| (0..100).any(|y| picture.pixel(x, y).is_some_and(|[r, g, b, _]| r > g && r > b));
    assert!(
        red_at(37) && !red_at(100) && red_at(163),
        "finite runs paint on either side of the gap"
    );
    scene.hover(100.0, 50.0);
    scene.settle()?;
    assert!(scene.last().walk().any(|n| n.name == Some("chart-tooltip")));
    assert!(!scene.last().walk().any(|n| matches!(&n.content,
        gui::layout::Content::Text { content, .. } if matches!(content.as_ref(), "Gap" | "-inf"))));
    Ok(())
}

#[test]
fn resting_pointer_tracks_chart_resize() -> Result<(), ScenarioError> {
    resting_chart_pointer(true)
}

#[test]
fn resting_pointer_tracks_chart_append() -> Result<(), ScenarioError> {
    resting_chart_pointer(false)
}

#[test]
fn code_block_body_padding_survives_header_and_footer() -> Result<(), ScenarioError> {
    use shadcn::code_block;
    let bottom = Signal::new(32_u16);
    let mut scene = Scenario::measuring(
        move || {
            let mut root = gui::div();
            for order in 0..3 {
                let block = code_block(Default::default(), Default::default(), "one");
                fn parts(b: shadcn::CodeBlock<'_>) -> shadcn::CodeBlock<'_> {
                    b.header(None, "Title", Vec::<gui::Div>::new())
                        .footer(|p| p.child("Footer"))
                }
                let style = |d: gui::Div| d.padding_top(40.0).padding_bottom(move || f32::from(bottom.get()));
                let block = match order {
                    0 => parts(block),
                    1 => parts(block.content_style(style)),
                    _ => parts(block).content_style(style),
                };
                root = root.child(block);
            }
            root.into_element()
        },
        240,
        600,
        1.0,
    )?;
    for pad in [32, 36] {
        scene.act("update caller padding", || bottom.set(pad));
        scene.settle()?;
        let pads: Vec<_> = scene
            .last()
            .walk()
            .filter(|n| n.name == Some("code-block-content"))
            .map(|n| {
                let b = n.bounds(gui::inspect::OUTSIDE);
                let c = n.content_box(gui::inspect::OUTSIDE);
                (c.y - b.y, (b.y + b.height) - (c.y + c.height))
            })
            .collect();
        assert_eq!(pads, [(8.0, 8.0), (40.0, f32::from(pad)), (40.0, f32::from(pad))]);
    }
    Ok(())
}

#[test]
fn floating_code_actions_keep_the_callers_fill_and_ring() -> Result<(), ScenarioError> {
    let ink = Signal::new(gui::Color::hex(0x123456));
    let mut scene = Scenario::measuring(
        move || {
            shadcn::code_block(Default::default(), Default::default(), "one")
                .floating_actions(|actions| {
                    [actions
                        .copy_button("one")
                        .background(move || ink.get())
                        .ring(gui::Ring::new(4.0, gui::Color::BLACK))]
                })
                .into_element()
        },
        220,
        100,
        1.0,
    )?;
    for color in [gui::Color::hex(0x123456), gui::Color::hex(0xabcdef)] {
        scene.act("recolor action", || ink.set(color));
        scene.settle()?;
        let action = scene
            .last()
            .walk()
            .find(|n| n.name == Some("code-block-copy-button"))
            .unwrap();
        assert_eq!(action.look.background, Some(color));
        assert_eq!(action.look.ring, Some(gui::Ring::new(4.0, gui::Color::BLACK)));
    }
    Ok(())
}

#[test]
fn attachment_trigger_keeps_the_callers_fill_and_ring() -> Result<(), ScenarioError> {
    let ink = Signal::new(gui::Color::hex(0x123456));
    let mut scene = Scenario::measuring(
        move || {
            shadcn::attachment_trigger(Default::default())
                .content("File", None)
                .build()
                .background(move || ink.get())
                .ring(move || gui::Ring::new(4.0, ink.get()))
                .into_element()
        },
        220,
        100,
        1.0,
    )?;
    for color in [gui::Color::hex(0x123456), gui::Color::hex(0xabcdef)] {
        scene.act("recolor file card", || ink.set(color));
        scene.settle()?;
        let card = scene
            .last()
            .walk()
            .find(|n| n.name == Some("attachment"))
            .expect("file card");
        assert_eq!(card.look.background, Some(color));
        assert_eq!(card.look.ring, Some(gui::Ring::new(4.0, color)));
    }
    Ok(())
}

#[test]
fn active_question_keeps_its_callers_display() -> Result<(), ScenarioError> {
    use shadcn::{QuestionnaireItem, questionnaire};
    let hide = Signal::new(true);
    let active = Signal::new("first".to_owned());
    let mut scene = Scenario::measuring(
        move || {
            questionnaire(vec![
                QuestionnaireItem::new("first", &[]),
                QuestionnaireItem::new("second", &[]),
            ])
            .item(active.into())
            .compose(|root, form| {
                root.child(form.item("first").compose(|item, parts| {
                    item.display(move || if hide.get() { Display::None } else { Display::Grid })
                        .child(parts.title("First question"))
                }))
                .child(
                    form.item("second")
                        .compose(|item, parts| item.child(parts.title("Second question"))),
                )
            })
            .into_element()
        },
        220,
        120,
        1.0,
    )?;
    for (which, hidden, shows_first, shows_second) in [
        ("first", true, false, false),
        ("first", false, true, false),
        ("second", false, false, true),
        ("first", false, true, false),
    ] {
        scene.act("change item or caller display", || {
            active.set(which.to_owned());
            hide.set(hidden);
        });
        scene.settle()?;
        let visible = |label: &str| {
            scene.last().walk().any(|n| {
                matches!(&n.content, gui::layout::Content::Text { content, .. } if content.as_ref() == label)
                    && n.bounds(gui::inspect::OUTSIDE).height > 0.0
            })
        };
        assert_eq!(
            (visible("First question"), visible("Second question")),
            (shows_first, shows_second)
        );
    }
    Ok(())
}

#[test]
fn grouped_bars_fill_their_slot_and_keep_the_plot_when_data_changes() -> Result<(), ScenarioError> {
    use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let width = Signal::new(180_u16);
    let count = Signal::new(2_u16);
    let first_color = Signal::new(gui::Color::hex(0xff0000));
    let chart = move || {
        ChartXy::new(
            ChartMark::Bar {
                group_padding: 0.0,
                bar_padding: 0.0,
                radius: gui::Corners::all(0.0),
            },
            [("Left", first_color.get()), ("Right", gui::Color::BLACK)]
                .map(|(label, color)| ChartSeries::new(label.into(), color))
                .to_vec(),
            (0..count.get())
                .map(|i| {
                    ChartRow::new(
                        f32::from(i).powi(3),
                        i.to_string(),
                        format!("Group {i}"),
                        vec![1.0, 1.0],
                    )
                })
                .collect(),
        )
        .crosshair(Some(ChartCrosshair::default()))
    };
    let make = move || {
        gui::div()
            .child(gui::div().width(move || f32::from(width.get())).child(chart_xy(chart)))
            .into_element()
    };
    let mut scene = Scenario::measuring(make, 360, 200, 1.0)?;
    scene.settle()?;
    let plot = |s: &Scenario| s.last().walk().find(|n| n.name == Some("chart-plot")).map(|n| n.id);
    let original = plot(&scene).expect("mounted plot");
    for (w, n) in [(180_u16, 2_u16), (300, 2), (300, 3)] {
        scene.hover(350.0, 190.0);
        scene.act("resize the card or append a group", || {
            width.set(w);
            count.set(n);
        });
        scene.settle()?;
        assert_eq!(plot(&scene), Some(original));
        let picture = scene.shot(false)?;
        let mut fresh = Scenario::measuring(make, 360, 200, 1.0)?;
        fresh.settle()?;
        let reference = fresh.shot(false)?;
        let first_difference = picture.data().iter().zip(reference.data()).position(|(a, b)| a != b);
        let edges = |picture: &gui::Pixels| {
            (1..360)
                .filter(|&x| picture.pixel(x, 50) != picture.pixel(x - 1, 50))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            first_difference,
            None,
            "slot {w}, groups {n}, painted edges {:?} and {:?}",
            edges(&picture),
            edges(&reference)
        );
        let group = w / n;
        let left = w - group * 3 / 4;
        let right = w - group / 4;
        assert_eq!(picture.pixel(left.into(), 50), Some([255, 0, 0, 255]));
        assert_eq!(picture.pixel(right.into(), 50), Some([0, 0, 0, 255]));
        scene.hover(f32::from(right), 50.0);
        scene.settle()?;
        let expected = format!("Group {}", n - 1);
        assert!(scene.last().walk().any(|node| matches!(&node.content,
            gui::layout::Content::Text {content, ..} if content.as_ref() == expected)));
    }
    scene.hover(350.0, 190.0);
    scene.act("change the series palette", || {
        first_color.set(gui::Color::hex(0x0000ff))
    });
    scene.settle()?;
    assert_eq!(plot(&scene), Some(original));
    assert_eq!(scene.shot(false)?.pixel(240, 50), Some([0, 0, 255, 255]));
    Ok(())
}

#[test]
fn bar_tick_margin_keeps_the_label_inside_the_chart() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let margin = Signal::new(40_u16);
    let mut scene = Scenario::measuring(
        move || {
            chart_xy(move || {
                ChartXy::new(
                    ChartMark::Bar {
                        group_padding: 0.2,
                        bar_padding: 4.0,
                        radius: gui::Corners::all(0.0),
                    },
                    vec![ChartSeries::new("Series".into(), gui::Color::BLACK)],
                    vec![ChartRow::new(0.0, "Jan".into(), "January".into(), vec![1.0])],
                )
                .x_tick_margin(Some(f32::from(margin.get())))
            })
            .width(200.0)
            .height(100.0)
        },
        200,
        100,
        1.0,
    )?;
    for px in [40_u16, 10, 0] {
        scene.act("set the category tick margin", || margin.set(px));
        scene.settle()?;
        let bounds = |name| {
            scene
                .last()
                .walk()
                .find(|n| n.name == Some(name))
                .expect("named chart node")
                .bounds(gui::inspect::OUTSIDE)
        };
        let chart = bounds("chart-xy");
        let tick = bounds("chart-tick");
        let plot = bounds("chart-plot");
        assert_eq!((chart.width, chart.height), (200.0, 100.0));
        assert!(
            tick.y < chart.bottom(),
            "category label starts below chart with margin {px}: tick top {}, chart bottom {}",
            tick.y,
            chart.bottom(),
        );
        assert!(tick.bottom() <= chart.bottom());
        assert!((tick.y - plot.bottom() - f32::from(px) - 2.5).abs() <= 0.01);
        if px <= 10 {
            assert_eq!(chart.bottom() - plot.bottom(), 30.0);
        }
    }
    Ok(())
}

#[test]
fn chart_ticks_keep_their_data_positions_through_resize() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let width = Signal::new(300_u16);
    let mut scene = Scenario::measuring(
        move || {
            gui::div()
                .child(
                    chart_xy(
                        ChartXy::new(
                            ChartMark::Line,
                            vec![ChartSeries::new("Series".into(), gui::Color::BLACK)],
                            [(0.0, "A"), (1.0, "B"), (4.0, "C")]
                                .map(|(x, tick)| ChartRow::new(x, tick.into(), tick.into(), vec![1.0]))
                                .to_vec(),
                        )
                        .x_tick_margin(Some(12.0))
                        .y_axis(true)
                        .horizontal_grid(true)
                        .crosshair(None),
                    )
                    .width(move || f32::from(width.get()))
                    .height(100.0),
                )
                .into_element()
        },
        320,
        140,
        1.0,
    )?;
    for w in [300_u16, 20, 200] {
        scene.act("resize the axis", || width.set(w));
        scene.settle()?;
        for (label, fraction) in [("A", 0.0), ("B", 0.25), ("C", 1.0)] {
            let node = scene
                .last()
                .walk()
                .find(|n| {
                    matches!(&n.content,
                gui::layout::Content::Text {content, ..} if content.as_ref() == label)
                })
                .expect("tick label");
            let bounds = node.bounds(gui::inspect::OUTSIDE);
            let center = bounds.x + bounds.width / 2.0;
            let expected = 22.5 + fraction * (f32::from(w) - 16.0 - 22.5);
            assert!(
                (center - expected).abs() <= 1.5,
                "{label} at {center}, expected {expected} at width {w}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score.py records the frame counts")]
fn streaming_one_token_updates_one_visible_bubble() -> Result<(), ScenarioError> {
    let token = Signal::new(String::new());
    let mut scene = Scenario::measuring(
        move || {
            message_scroller_provider(shadcn::MessageScrollerProps::default(), move |state| {
                let list = state.viewport(
                    (0..32).map(|i| i.to_string()).collect::<Vec<_>>(),
                    |key: &String| (key.as_str(), false),
                    move |i, key| {
                        let i = i.index_untracked();
                        let label = key;
                        let text = text_bound(move || if i == 31 { token.get() } else { label.get() });
                        let props = BubbleProps::default();
                        message(MessageProps::default(), |root| {
                            root.height(40.0).child(bubble(props, text))
                        })
                    },
                );
                message_scroller().child(list)
            })
            .into_element()
        },
        360,
        320,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    scene.act("stream one token", || token.set("hello".into()));
    let frame = scene.frame("stream")?;
    let after = gui::component::stats();
    let setups = after.setups - before.setups;
    let unmounts = after.unmounts - before.unmounts;
    let bindings = frame.bindings;
    println!("\nCONTENT-MEASURE stream: setups {setups} unmounts {unmounts} bindings {bindings}");
    assert_eq!((setups, unmounts, bindings), (0, 0, 1));
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score.py records the frame counts")]
fn adding_a_chart_point() -> Result<(), ScenarioError> {
    use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
    let point = |x: f32| ChartRow::new(x, x.to_string(), x.to_string(), vec![x + 1.0]);
    let rows = Signal::new(vec![point(0.0), point(1.0)]);
    let mut scene = Scenario::measuring(
        move || {
            chart_xy(move || {
                ChartXy::new(
                    ChartMark::Line,
                    vec![ChartSeries::new("Sales".into(), shadcn::theme().primary)],
                    rows.get(),
                )
                .x_tick_margin(Some(12.0))
                .y_axis(true)
                .horizontal_grid(true)
                .crosshair(None)
            })
            .height(180.0)
            .into_element()
        },
        300,
        180,
        1.0,
    )?;
    scene.settle()?;
    let ticks = |scene: &Scenario| {
        scene
            .last()
            .walk()
            .filter(|n| n.name == Some("chart-tick"))
            .map(|n| {
                let b = n.bounds(gui::inspect::OUTSIDE);
                (n.id, b.x + b.width / 2.0)
            })
            .collect::<Vec<_>>()
    };
    let previous = ticks(&scene);
    // Five evenly spaced ticks over a 150 px plot, whatever the values: 0 to 2, then 0 to 3.
    let has_rule =
        |pixels: &gui::Pixels, y: u32| (y - 1..=y + 1).any(|row| pixels.pixel(10, row) != pixels.pixel(10, 10));
    let has_the_rules = |pixels: &gui::Pixels| {
        [38, 75, 113].into_iter().all(|y| has_rule(pixels, y))
            && [25, 56, 94, 130].into_iter().all(|y| !has_rule(pixels, y))
    };
    assert!(has_the_rules(&scene.shot(false)?));
    let before = gui::component::stats();
    scene.act("append a point", || rows.update(|r| r.push(point(2.0))));
    let frame = scene.frame("point")?;
    let after = gui::component::stats();
    let setups = after.setups - before.setups;
    let unmounts = after.unmounts - before.unmounts;
    let bindings = frame.bindings;
    println!("\nCONTENT-MEASURE point: setups {setups} unmounts {unmounts} bindings {bindings}");
    // This append moves the existing x ticks and adds the third x label.
    assert_eq!((setups, unmounts, bindings), (0, 0, 1));
    let now = ticks(&scene);
    assert_eq!(previous.len(), 2);
    assert_eq!(now.len(), 3);
    assert!(
        previous.iter().zip(&now).all(|(a, b)| a.0 == b.0),
        "existing tick identities"
    );
    for ((_, x), expected) in now.iter().zip([22.5, 153.25, 284.0]) {
        assert!((x - expected).abs() <= 1.0, "tick at {x}, expected {expected}");
    }
    assert!(has_the_rules(&scene.shot(false)?));
    assert!(scene.last().walk().any(|node| matches!(&node.content,
        gui::layout::Content::Text {content, ..} if content.as_ref() == "2")));
    Ok(())
}
