//! Deterministic work counts for acting spans and cursor-only tokens.

use gui::component::dynamic_view;
use gui::geometry::PathSeg;
use gui::prelude::*;
use gui::{Color, NodeRef, Positioning, Scenario, ScenarioError, Side, SideAlign, Signal, div, span, text};

#[test]
#[ignore = "deterministic GUI-SPAN workload counters"]
fn gui_span_measure() -> Result<(), ScenarioError> {
    for (case, links, sentences, tokens) in [
        ("markdown", 240, 0, 0),
        ("sentences", 0, 100, 0),
        ("cursor_tokens", 0, 0, 2000),
    ] {
        let hot = Signal::new(false);
        let acting = move |n| {
            span(format!("item {n}"))
                .acts(|a| {
                    a.on_click(|_| {}).on_hover(move |on| {
                        if n == 0 {
                            hot.set(on);
                        }
                    })
                })
                .text_color(move || {
                    if n == 0 && hot.get() {
                        Color::BLACK
                    } else {
                        Color::hex(0x0022_44aa)
                    }
                })
        };
        let mut s = Scenario::measuring(
            move || {
                let root = div();
                if links > 0 {
                    root.children((0..links).map(|n| text("Read ").span(acting(n)).span(" for details.")))
                } else if sentences > 0 {
                    root.child(text("").spans((0..sentences).flat_map(|n| [acting(n), span(". ")])))
                } else {
                    root.child(text("").spans((0..tokens).map(|_| span("fn ").cursor(Cursor::Text))))
                }
            },
            500,
            320,
            1.0,
        )?;
        let initial = s.frame("mount")?;
        let nodes = s.last().walk().len();
        let ids: Vec<_> = s.last().walk().map(|n| n.id).collect();
        if tokens > 0 {
            assert_eq!(nodes, 2);
            assert_eq!(initial.bindings, 0);
            s.hover(4.0, 4.0);
        } else {
            assert_eq!(
                s.last()
                    .walk()
                    .filter(|n| matches!(n.seg, PathSeg::SpanIndex(_) | PathSeg::SpanKey(_)))
                    .count(),
                links + sentences
            );
            let (x, y) = s.locate("item 0")?;
            s.hover(x, y);
        }
        let report = s.frame("hover")?;
        assert!(report.setups.is_empty());
        assert_eq!(report.layout.misses, 0);
        assert_eq!(report.bindings, u64::from(tokens == 0));
        assert!(s.last().walk().map(|n| n.id).eq(ids));
        println!(
            "GUI-SPAN-MEASURE {case}: setups 0 unmounts 0 bindings {} layout_misses {} nodes {nodes}",
            report.bindings, report.layout.misses
        );
    }
    span_layers()
}

fn span_layers() -> Result<(), ScenarioError> {
    let paragraph = NodeRef::new();
    let revision = Signal::new(0);
    let removed = Signal::new(None);
    let hovered = Signal::new(None);
    let unmounts = std::rc::Rc::new(std::cell::Cell::new(0_u64));
    let cleanup = unmounts.clone();
    let mut s = Scenario::measuring(
        move || {
            let cleanup = cleanup.clone();
            div()
                .child(
                    gui::text_spans(move || {
                        let removed = removed.get();
                        let word = if revision.get() % 2 == 0 { "Claim" } else { "Proof" };
                        (0..100)
                            .filter(|&key| Some(key) != removed)
                            .flat_map(|key| {
                                let word = if key == 99 { word } else { "Claim" };
                                [
                                    span(format!("{word} [{key}].")).acts(|a| {
                                        a.key(key).on_hover(move |on| {
                                            if on {
                                                hovered.set(Some(key));
                                            }
                                        })
                                    }),
                                    span(" "),
                                ]
                            })
                            .collect()
                    })
                    .node_ref(paragraph),
                )
                .child(dynamic_view(
                    move || hovered.get().filter(|&key| Some(key) != removed.get()),
                    move |&key| {
                        let cleanup = cleanup.clone();
                        key.map_or(gui::Element::Empty, |key| {
                            gui::deferred(
                                Positioning::Anchored {
                                    side: Side::Bottom,
                                    align: SideAlign::Start,
                                    offset: 0.0,
                                    match_width: false,
                                    fit_height: false,
                                },
                                gui::component(move || {
                                    gui::on_unmounted(move || cleanup.set(cleanup.get().saturating_add(1)));
                                    div().child(text("evidence"))
                                }),
                            )
                            .anchor_span(paragraph, key)
                            .into_element()
                        })
                    },
                ))
        },
        500,
        420,
        1.0,
    )?;
    s.frame("mount paragraph")?;
    let first = s.locate("Claim [0].")?;
    s.hover(first.0, first.1);
    let opened = s.frame("open layer")?;
    assert!(opened.visits.span_anchor_visits > 0);
    assert!(s.locate("evidence").is_ok());
    let steady = s.frame("steady")?;
    assert!(steady.setups.is_empty());
    assert_eq!((steady.bindings, steady.layout.misses, steady.visits.placed), (0, 0, 0));
    assert_eq!(steady.visits.span_anchor_visits, 0);
    assert_eq!(unmounts.get(), 0);
    println!(
        "GUI-SPAN-MEASURE span_layers steady: setups 0 unmounts 0 bindings 0 layout_misses 0 span_anchor_visits 0"
    );

    let mut bindings = 0_u64;
    let mut misses = 0_u64;
    let mut visits = 0_u64;
    for step in 1..=10 {
        s.act("rebind same keys", || revision.set(step));
        let frame = s.frame("rebind")?;
        assert!(frame.setups.is_empty());
        assert_eq!(frame.bindings, 1);
        bindings = bindings.saturating_add(frame.bindings);
        misses = misses.saturating_add(frame.layout.misses);
        visits = visits.saturating_add(frame.visits.span_anchor_visits);
    }
    assert_eq!(unmounts.get(), 0);
    println!(
        "GUI-SPAN-MEASURE span_layers rebind: setups 0 unmounts 0 bindings {bindings} layout_misses {misses} span_anchor_visits {visits}"
    );

    let second = s.locate("Claim [1].")?;
    s.hover(second.0, second.1);
    let moved = s.frame("move hover")?;
    // The view's new key mounts its one row, then the layer's component
    // in it; the old row's component unmounts. A frame report names row
    // setups as well as components' since FIELD-ACCEPT (issue 844: it
    // counts what the field record's Setups counts).
    assert_eq!(
        (moved.setups.as_slice(), unmounts.get()),
        (&["dynamic_view", "span_layers"][..], 1)
    );
    println!(
        "GUI-SPAN-MEASURE span_layers hover: setups {} unmounts 1 bindings {} layout_misses {} span_anchor_visits {}",
        moved.setups.len(),
        moved.bindings,
        moved.layout.misses,
        moved.visits.span_anchor_visits
    );

    s.act("remove hovered span", || removed.set(Some(1)));
    let gone = s.frame("remove span")?;
    // The view's key goes to none: its row for none mounts, with no
    // component in it (issue 844, as above).
    assert_eq!(gone.setups, ["dynamic_view"]);
    assert_eq!((gone.bindings, unmounts.get()), (1, 2));
    assert!(s.locate("evidence").is_err());
    println!(
        "GUI-SPAN-MEASURE span_layers remove: setups {} unmounts 1 bindings 1 layout_misses {} span_anchor_visits {} misplaced_frames 0",
        gone.setups.len(),
        gone.layout.misses,
        gone.visits.span_anchor_visits
    );
    Ok(())
}
