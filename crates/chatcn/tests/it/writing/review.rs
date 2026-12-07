//! Reviewing text against another: side by side translate and suggest changes.

use chatcn::writing::*;

use super::support::*;
use super::{Log, rig};

// --- side by side translate --------------------------------------------------------------------------------------

fn pairs(translated: usize) -> Vec<Vec<TranslatePair>> {
    let all = [
        ("s1", "Eins.", "One."),
        ("s2", "Zwei.", "Two."),
        ("s3", "Drei.", "Three."),
    ];
    let mut out = vec![Vec::new(), Vec::new()];
    for (n, (id, src, tgt)) in all.iter().enumerate() {
        let mut p = TranslatePair::new(*id, *src);
        if n < translated {
            p = p.target(*tgt);
        }
        if let Some(para) = out.get_mut(usize::from(n >= 2)) {
            para.push(p);
        }
    }
    out
}

fn langs() -> (TranslateLanguage, TranslateLanguage) {
    (
        TranslateLanguage::new("German", "de"),
        TranslateLanguage::new("English", "en"),
    )
}

#[test]
fn side_by_side_translate_names_each_source_sentence_and_lights_its_pair_on_focus() {
    let lit: Log<Option<String>> = Log::default();
    let log = lit.clone();
    let (mut s, _) = rig(900, 400, (), move |_| {
        let (de, en) = langs();
        let log = log.clone();
        side_by_side_translate(SideBySideTranslateProps::new(de, en, pairs(3)))
            .on_active_id_change(move |a| log.borrow_mut().push(a))
    });
    assert_eq!(
        count(&s, "side-by-side-translate-sentence"),
        3,
        "one focus stop per source sentence"
    );
    assert_eq!(
        count(&s, "side-by-side-translate-paragraph"),
        2,
        "paragraphs line up row by row"
    );
    let names: Vec<_> = with_role(&mut s, "Mark").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(names, ["Eins.", "Zwei.", "Drei."]);
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(
        lit.borrow().last(),
        Some(&Some("s1".to_owned())),
        "Tab to a sentence lights its pair"
    );
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(lit.borrow().last(), Some(&Some("s2".to_owned())));
    assert!(shows(&s, "3 sentences"));
}

#[test]
fn side_by_side_translate_holds_the_place_of_a_sentence_still_streaming() {
    let (mut s, n) = rig(900, 400, 1_usize, |n| {
        side_by_side_translate(move || {
            let (de, en) = langs();
            SideBySideTranslateProps::new(de, en, pairs(n.get())).status(TranslateStatus::Streaming)
        })
    });
    assert!(shows(&s, "1 sentence"));
    assert!(has(&s, "side-by-side-translate-streaming"));
    let before = text_in(&s, "side-by-side-translate-target").unwrap_or_default();
    assert!(before.contains("One.") && !before.contains("Two."));
    act(&mut s, || n.set(3));
    assert!(shows(&s, "3 sentences"));
    let after = texts(&s).join(" ");
    assert!(after.contains("Two.") && after.contains("Three."));
}

#[test]
fn side_by_side_translate_follows_an_active_id_from_outside_and_drops_one_that_left() {
    let (mut s, active) = rig(900, 400, Some("s2".to_owned()), |a| {
        let (de, en) = langs();
        side_by_side_translate(SideBySideTranslateProps::new(de, en, pairs(3))).active_id(move || a.get())
    });
    assert!(has(&s, "side-by-side-translate-source"));
    act(&mut s, || active.set(Some("gone".into())));
    assert!(
        has(&s, "side-by-side-translate-source"),
        "an unknown id lights nothing and breaks nothing"
    );
}

#[test]
fn side_by_side_translate_keeps_translated_sentences_under_an_error_and_each_retry_reaches_the_app() {
    let asked: Log<()> = Log::default();
    let log = asked.clone();
    let (mut s, _) = rig(900, 500, (), move |_| {
        let (de, en) = langs();
        let log = log.clone();
        side_by_side_translate(
            SideBySideTranslateProps::new(de, en, pairs(2))
                .status(TranslateStatus::Error)
                .error(Some("Quota ran out.".into()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(texts(&s).join(" ").contains("Two."), "translated sentences stay");
    click(&mut s, "side-by-side-translate-retry");
    click(&mut s, "side-by-side-translate-retry");
    assert_eq!(
        asked.borrow().len(),
        2,
        "the same error again: the next press still reaches the app"
    );
}

#[test]
fn side_by_side_translate_says_what_to_do_when_empty() {
    let (s, _) = rig(900, 300, (), |_| {
        let (de, en) = langs();
        side_by_side_translate(SideBySideTranslateProps::new(de, en, Vec::new()))
    });
    assert!(has(&s, "side-by-side-translate-empty"));
    assert!(shows(&s, "0 sentences"));
}

// --- suggest changes ---------------------------------------------------------------------------------------------

fn doc() -> Vec<SuggestBlock> {
    vec![
        SuggestBlock::new(
            "p1",
            vec![
                Segment::Text("We ".into()),
                Segment::Change(SuggestedChange::replace("c1", "will utilise", "use")),
                Segment::Text(" it".into()),
                Segment::Change(SuggestedChange::delete("c2", " really")),
                Segment::Text(".".into()),
            ],
        ),
        SuggestBlock::new(
            "p2",
            vec![
                Segment::Text("Done".into()),
                Segment::Change(SuggestedChange::insert("c3", " today")),
                Segment::Text(".".into()),
            ],
        ),
    ]
}

fn changes_of(blocks: &[SuggestBlock]) -> Vec<SuggestedChange> {
    blocks
        .iter()
        .flat_map(|b| b.segments.iter())
        .filter_map(|s| match s {
            Segment::Change(c) => Some(c.clone()),
            Segment::Text(_) => None,
        })
        .collect()
}

fn decided(pairs: &[(&str, Decision)]) -> SuggestDecisions {
    let all = changes_of(&doc());
    pairs.iter().fold(SuggestDecisions::new(), |d, (id, v)| {
        match all.iter().find(|c| c.id == *id) {
            Some(c) => d.with(c, *v),
            None => d,
        }
    })
}

#[test]
fn suggest_changes_undo_acts_on_the_change_the_bar_just_decided() {
    let (mut s, d) = rig(800, 600, SuggestDecisions::new(), |d| {
        suggest_changes(SuggestChangesProps::new("Notice", doc())).decisions_model(d)
    });
    // No change asked for: the bar starts on the first pending one.
    click(&mut s, "suggest-changes-accept");
    assert_eq!(d.get_untracked(), decided(&[("c1", Decision::Accepted)]));
    click(&mut s, "suggest-changes-next");
    click(&mut s, "suggest-changes-reject");
    assert_eq!(
        d.get_untracked(),
        decided(&[("c1", Decision::Accepted), ("c2", Decision::Rejected)])
    );
    click(&mut s, "suggest-changes-undo");
    assert_eq!(
        d.get_untracked(),
        decided(&[("c1", Decision::Accepted)]),
        "Undo puts back the change the bar names, c2, not c1"
    );
}

#[test]
fn suggest_changes_a_revised_change_reads_as_pending_again() {
    let heard: Log<SuggestDecisions> = Log::default();
    let log = heard.clone();
    let (mut s, blocks) = rig(800, 600, doc(), move |b| {
        let log = log.clone();
        suggest_changes(move || SuggestChangesProps::new("Notice", b.get()))
            .default_active_id(Some("c1".into()))
            .on_decisions_change(move |d| log.borrow_mut().push(d))
    });
    click(&mut s, "suggest-changes-accept");
    assert!(has(&s, "suggest-changes-undo"));
    // The assistant revises the accepted change: no one reviewed the new text.
    act(&mut s, || {
        blocks.update(|b| {
            if let Some(seg) = b.get_mut(0).and_then(|p| p.segments.get_mut(1)) {
                *seg = Segment::Change(SuggestedChange::replace("c1", "will utilise", "will never use"));
            }
        });
    });
    assert!(
        has(&s, "suggest-changes-accept") && !has(&s, "suggest-changes-undo"),
        "the revised change is pending again"
    );
    assert!(
        heard.borrow().last().is_some_and(SuggestDecisions::is_empty),
        "the stale decision is cleared in the model: {:?}",
        heard.borrow().last()
    );
}

#[test]
fn side_by_side_translate_keeps_focus_when_a_translation_streams_in() {
    let (mut s, n) = rig(900, 400, 1_usize, |n| {
        side_by_side_translate(move || {
            let (de, en) = langs();
            SideBySideTranslateProps::new(de, en, pairs(n.get())).status(TranslateStatus::Streaming)
        })
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    let before = s.read(gui::focus::focused);
    assert!(before.is_some(), "Tab reached the second sentence");
    act(&mut s, || n.set(2));
    assert_eq!(
        s.read(gui::focus::focused),
        before,
        "the second sentence keeps focus as its translation arrives"
    );
}

#[test]
fn suggest_changes_resolves_the_clean_text_for_every_kind_and_decision() {
    let blocks = doc();
    assert_eq!(
        resolve_suggested_text(&blocks, &SuggestDecisions::new()),
        "We will utilise it really.\n\nDone."
    );
    let all = decided(&[
        ("c1", Decision::Accepted),
        ("c2", Decision::Accepted),
        ("c3", Decision::Accepted),
    ]);
    assert_eq!(resolve_suggested_text(&blocks, &all), "We use it.\n\nDone today.");
    let none = decided(&[
        ("c1", Decision::Rejected),
        ("c2", Decision::Rejected),
        ("c3", Decision::Rejected),
    ]);
    assert_eq!(
        resolve_suggested_text(&blocks, &none),
        "We will utilise it really.\n\nDone."
    );
}

#[test]
fn suggest_changes_names_each_change_and_ticks_its_state() {
    let (mut s, _) = rig(800, 600, (), |_| {
        suggest_changes(SuggestChangesProps::new("Notice", doc()))
            .default_decisions(decided(&[("c2", Decision::Rejected)]))
    });
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"Replace “will utilise” with “use”".to_owned()));
    assert!(names.contains(&"Delete “really”".to_owned()));
    assert!(names.contains(&"Insert “today”".to_owned()));
    let ticks: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        ticks,
        [
            "Replace “will utilise” with “use”, pending",
            "Delete “really”, rejected",
            "Insert “today”, pending"
        ]
    );
    assert!(shows(&s, "2 of 3 left"));
}

#[test]
fn suggest_changes_accepts_and_rejects_by_key_and_moves_to_the_next_pending() {
    let heard: Log<SuggestDecisions> = Log::default();
    let log = heard.clone();
    let (mut s, _) = rig(800, 600, (), move |_| {
        let log = log.clone();
        suggest_changes(SuggestChangesProps::new("Notice", doc()))
            .on_decisions_change(move |d| log.borrow_mut().push(d))
    });
    // Reject all and Accept all come first; the third stop is the first change.
    for _ in 0..3 {
        press(&mut s, gui::NamedKey::Tab);
    }
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(heard.borrow().last(), Some(&decided(&[("c1", Decision::Accepted)])));
    assert!(
        texts(&s).join(" ").contains("We use it really."),
        "an accepted change resolves in place"
    );
    type_text(&mut s, "r");
    assert_eq!(
        heard.borrow().last(),
        Some(&decided(&[("c1", Decision::Accepted), ("c2", Decision::Rejected)])),
        "focus moved on: R rejected the next change"
    );
    type_text(&mut s, "a");
    assert_eq!(heard.borrow().len(), 3);
    assert!(shows(&s, "All 3 changes reviewed"));
}

#[test]
fn suggest_changes_undoes_a_decision_from_the_review_bar() {
    let (mut s, d) = rig(800, 600, SuggestDecisions::new(), |d| {
        suggest_changes(SuggestChangesProps::new("Notice", doc()))
            .decisions_model(d)
            .default_active_id(Some("c1".into()))
    });
    click(&mut s, "suggest-changes-accept");
    assert_eq!(d.get_untracked(), decided(&[("c1", Decision::Accepted)]));
    // The bar stays on the change it decided and offers Undo there.
    click(&mut s, "suggest-changes-undo");
    assert!(d.get_untracked().is_empty(), "Undo puts the change back to pending");
    // A decision made outside shows inside.
    act(&mut s, || d.set(decided(&[("c3", Decision::Accepted)])));
    assert!(texts(&s).join(" ").contains("Done today."));
}

#[test]
fn suggest_changes_waits_for_streaming_before_accept_all() {
    let (mut s, status) = rig(800, 600, SuggestStatus::Streaming, |st| {
        suggest_changes(move || SuggestChangesProps::new("Notice", doc()).status(st.get()))
    });
    click(&mut s, "suggest-changes-accept-all");
    assert!(shows(&s, "3 changes"), "Accept all waits while streaming");
    act(&mut s, || status.set(SuggestStatus::Idle));
    click(&mut s, "suggest-changes-accept-all");
    assert!(shows(&s, "All 3 changes reviewed"));
}

#[test]
fn suggest_changes_is_view_only_while_disabled() {
    let (mut s, _) = rig(800, 600, (), |_| {
        suggest_changes(SuggestChangesProps::new("Notice", doc()).disabled(true))
    });
    assert!(!has(&s, "suggest-changes-accept"));
    assert!(!has(&s, "suggest-changes-accept-all"));
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(shows(&s, "3 changes"), "no key decides");
}

#[test]
fn suggest_changes_keeps_changes_reviewable_under_an_error_and_each_retry_reaches_the_app() {
    let asked: Log<()> = Log::default();
    let log = asked.clone();
    let (mut s, _) = rig(800, 600, (), move |_| {
        let log = log.clone();
        suggest_changes(
            SuggestChangesProps::new("Notice", doc())
                .status(SuggestStatus::Error)
                .error(Some("Stopped after paragraph 2.".into()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    assert!(has(&s, "suggest-changes-accept"));
    click(&mut s, "suggest-changes-retry");
    click(&mut s, "suggest-changes-retry");
    assert_eq!(
        asked.borrow().len(),
        2,
        "the same error again: the next press still reaches the app"
    );
}
