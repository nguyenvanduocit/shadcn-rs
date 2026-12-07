//! Deterministic work counts for acting spans and cursor-only tokens.

use gui::geometry::PathSeg;
use gui::prelude::*;
use gui::{Color, Scenario, ScenarioError, Signal, div, span, text};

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
        let nodes = s.last().nodes.len();
        let ids: Vec<_> = s.last().nodes.iter().map(|n| n.id).collect();
        if tokens > 0 {
            assert_eq!(nodes, 2);
            assert_eq!(initial.bindings, 0);
            s.hover(4.0, 4.0);
        } else {
            assert_eq!(
                s.last()
                    .nodes
                    .iter()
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
        assert!(s.last().nodes.iter().map(|n| n.id).eq(ids));
        println!(
            "GUI-SPAN-MEASURE {case}: setups 0 unmounts 0 bindings {} layout_misses {} nodes {nodes}",
            report.bindings, report.layout.misses
        );
    }
    Ok(())
}
