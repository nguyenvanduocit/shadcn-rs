use std::cell::Cell;
use std::rc::Rc;

use gui::{Element, Scenario, prelude::*};

#[derive(Debug, PartialEq)]
struct Paint {
    border: Option<gui::Color>,
    background: Option<gui::Color>,
    ink: gui::Color,
}

pub fn assert_scheme_switch(fixture: fn() -> Element, names: &[&str]) {
    use shadcn::theme::Scheme;
    let live = scheme_frame(Scheme::Light, fixture, true, names);
    let cold = scheme_frame(Scheme::Dark, fixture, false, names);
    for ((name, live), cold) in names.iter().zip(live).zip(cold) {
        assert_eq!(
            live.border, cold.border,
            "fresh-scenario cold mismatch on {name} border"
        );
        assert_eq!(
            live.background, cold.background,
            "fresh-scenario cold mismatch on {name} background"
        );
        assert_eq!(live.ink, cold.ink, "fresh-scenario cold mismatch on {name} ink");
    }
}

/// Compare actual painted output after a scheme switch with an independent mount
/// in the target scheme. Each mount owns its models and its theme (D118).
fn scheme_frame(scheme: shadcn::theme::Scheme, fixture: fn() -> Element, switch: bool, names: &[&str]) -> Vec<Paint> {
    use shadcn::theme::{Scheme, Theme, install};
    let handle = Rc::new(Cell::new(None));
    let keep = handle.clone();
    let mut s = Scenario::measuring(
        move || {
            let keep = keep.clone();
            gui::component((), move |_| {
                let (t, _) = install(Theme::default().scheme(scheme), shadcn::design::VEGA);
                keep.set(Some(t));
                let root = fixture();
                move || root.clone()
            })
            .into_element()
        },
        800,
        400,
        1.0,
    )
    .expect("scheme scenario");
    s.check_cold(true);
    s.settle().expect("initial scheme");
    if switch {
        s.act("switch scheme", || {
            handle
                .get()
                .expect("theme installed")
                .update(|t| t.scheme = Scheme::Dark);
        });
        s.settle().expect("switched scheme");
    }
    names
        .iter()
        .map(|name| {
            let n = s.last().nodes.iter().find(|n| n.name == Some(*name)).expect(name);
            let ink = match &n.content {
                gui::layout::Content::Icon { color, .. } => *color,
                gui::layout::Content::Text { text, .. } => text.color,
                _ => n.look.text.color,
            };
            Paint {
                border: n.look.border_color,
                background: n.look.background,
                ink,
            }
        })
        .collect()
}
