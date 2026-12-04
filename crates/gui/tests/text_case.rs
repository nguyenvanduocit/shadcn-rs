use gui::prelude::*;
use gui::style::{ContentStyle, ResolvedText, TextCase};
use gui::text::{Step, TextSystem};
use gui::{Color, Scenario, Signal, div, text};

fn content(case: TextCase) -> ContentStyle {
    let mut style = ContentStyle::default();
    style.text.case = Some(case);
    style
}

#[test]
fn parent_case_reaches_app_text_and_preserves_source() -> Result<(), gui::ScenarioError> {
    let case = Signal::new(TextCase::None);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .provide_content(move || content(case.get()))
                        .tracking(0.1)
                        .child(div().child(text("Straße"))),
                )
                .child(text("unaffected"))
                .into_element()
        },
        300,
        100,
        1.0,
    )?;
    s.settle()?;
    let before = gui::component::stats();
    s.act("uppercase", || case.set(TextCase::Upper));
    let report = s.frame("case changed")?;
    assert_eq!(report.shaped, 1);
    assert!(report.setups.is_empty());
    assert_eq!(before, gui::component::stats());
    s.locate("Straße")?;
    let tree = gui::access::tree(s.last(), None, 1.0, "case", &mut TextSystem::new());
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Straße") || n.value() == Some("Straße"))
    );
    Ok(())
}

#[test]
fn expansion_geometry_and_caret_stops() {
    let mut system = TextSystem::new();
    let plain = ResolvedText::root(Color::BLACK);
    let upper = plain.provide(&content(TextCase::Upper));
    assert_eq!(
        system.measure("aßz", &upper, None),
        system.measure("ASSZ", &plain, None)
    );
    assert_eq!(
        system.selection("aßz", &upper, None, 1, 3),
        system.selection("ASSZ", &plain, None, 1, 3)
    );
    assert_eq!(
        system.caret("aßz", &upper, None, 3),
        system.caret("ASSZ", &plain, None, 3)
    );
    assert_eq!(system.step("aßz", &upper, None, 1, Step::Right), 3);
    for x in 0..50_u16 {
        assert!("aßz".is_char_boundary(system.hit("aßz", &upper, None, f32::from(x), 1.0)));
    }
    let runs = system.text_runs("aßz", &upper, None);
    assert_eq!(
        runs.iter().flat_map(|r| r.lengths.iter().copied()).collect::<Vec<_>>(),
        [1, 2, 1]
    );
}

#[test]
fn locale_neutral_case_on_words() {
    let mut system = TextSystem::new();
    let plain = ResolvedText::root(Color::BLACK);
    for (case, source, displayed) in [
        (TextCase::Lower, "ΟΣ İ", "ος i\u{307}"),
        (TextCase::Capitalize, "ǆungla don’t STOP", "ǅungla Don’t STOP"),
        (TextCase::Upper, "ﬃ", "FFI"),
    ] {
        let style = plain.provide(&content(case));
        assert_eq!(
            system.measure(source, &style, None),
            system.measure(displayed, &plain, None)
        );
    }
}

#[test]
fn expansion_keeps_the_combining_mark_with_its_source_grapheme() {
    let mut system = TextSystem::new();
    let plain = ResolvedText::root(Color::BLACK);
    let upper = plain.provide(&content(TextCase::Upper));
    let source = "ß\u{301}z";
    let end = system.step(source, &plain, None, 0, Step::DeleteForward);
    assert_eq!(end, "ß\u{301}".len());
    assert_eq!(system.step(source, &upper, None, 0, Step::DeleteForward), end);
    assert_eq!(system.step(source, &upper, None, 0, Step::Right), end);
    assert_eq!(system.step(source, &upper, None, end, Step::Left), 0);
    assert_eq!(
        system.step(source, &upper, None, end, Step::DeleteBack),
        system.step(source, &plain, None, end, Step::DeleteBack)
    );
    for x in 0..30_u16 {
        assert!([0, end, source.len()].contains(&system.hit(source, &upper, None, f32::from(x), 1.0)));
    }
    assert_eq!(
        system
            .text_runs(source, &upper, None)
            .into_iter()
            .flat_map(|run| run.lengths)
            .collect::<Vec<_>>(),
        [4, 1]
    );
}

#[test]
fn expansion_keeps_its_full_width_at_the_accessibility_run_limit() {
    let mut system = TextSystem::new();
    let upper = ResolvedText::root(Color::BLACK).provide(&content(TextCase::Upper));
    let source = format!("{}ß", "x".repeat(254));
    let width = |system: &mut TextSystem, s: &str| {
        system
            .text_runs(s, &upper, None)
            .last()
            .and_then(|run| run.widths.last().copied())
    };
    assert_eq!(width(&mut system, &source), width(&mut system, "ß"));
}

#[test]
fn seeded_graphemes_near_accessibility_run_splits() {
    let mut live = TextSystem::new();
    let plain = ResolvedText::root(Color::BLACK);
    let upper = plain.provide(&content(TextCase::Upper));
    gui::testing::run_seeded(12, &[], |seed| {
        let mut rng = gui::testing::Rng::new(seed);
        let limit: usize = if rng.chance(0.5) { 255 } else { 510 };
        for start in limit.saturating_sub(2)..=limit {
            let (letter, upper_letter) = if rng.chance(0.5) { ("ß", "SS") } else { ("ﬃ", "FFI") };
            let marks = "\u{301}".repeat(rng.index(4));
            let source = format!("{}{letter}{marks} z", "x".repeat(start));
            let literal = format!("{}{upper_letter}{marks} Z", "X".repeat(start));
            let end = start.saturating_add(letter.len()).saturating_add(marks.len());
            let display_end = start.saturating_add(upper_letter.len()).saturating_add(marks.len());
            let mut cold = TextSystem::new();
            let runs = live.text_runs(&source, &upper, None);
            assert_eq!(runs, cold.text_runs(&source, &upper, None));
            assert_eq!(live.step(&source, &upper, None, start, Step::Right), end);
            assert_eq!(
                live.step(&source, &upper, None, start, Step::DeleteForward),
                cold.step(&source, &plain, None, start, Step::DeleteForward)
            );
            let extent = |runs: &[gui::text::TextRun], end| {
                let mut rect: Option<(f32, f32)> = None;
                for run in runs {
                    assert!(run.lengths.len() <= 255);
                    let mut at = run.range.start;
                    for ((len, pos), width) in run.lengths.iter().zip(&run.positions).zip(&run.widths) {
                        if (start..end).contains(&at) {
                            let x = run.bounds.x + pos;
                            rect = Some((rect.map_or(x, |r| r.0.min(x)), x + width));
                        }
                        at = at.saturating_add(usize::from(*len));
                    }
                    assert_eq!(at, run.range.end);
                }
                rect
            };
            let literal_runs = cold.text_runs(&literal, &plain, None);
            let expected = extent(&literal_runs, display_end);
            let actual = extent(&runs, end);
            assert!(
                actual
                    .zip(expected)
                    .is_some_and(|((a, b), (x0, x1))| (a - x0).abs() < 0.002 && (b - x1).abs() < 0.002),
                "seed {seed}, source at {start}..{end}, display bounds {actual:?}, expected {expected:?}"
            );
        }
    });
}

#[test]
fn selected_text_for_copy_uses_source_after_keyboard_motion() -> Result<(), gui::ScenarioError> {
    let field = gui::TextField::new("ßa");
    let mut s = Scenario::measuring(
        move || {
            div()
                .provide_content(content(TextCase::Upper))
                .child(gui::text_input(&field))
                .into_element()
        },
        200,
        80,
        1.0,
    )?;
    s.settle()?;
    s.act("focus", || field.focus.focus());
    s.press(gui::events::NamedKey::Home, Default::default());
    s.press(
        gui::events::NamedKey::ArrowRight,
        gui::events::Modifiers::default().shift(true),
    );
    assert_eq!(s.read(|| field.edit.with(|e| e.selected_text().to_owned())), "ß");
    s.compose("ﬃ");
    s.settle()?;
    s.commit("ﬃ");
    assert_eq!(s.read(|| field.text()), "ﬃa");
    Ok(())
}
