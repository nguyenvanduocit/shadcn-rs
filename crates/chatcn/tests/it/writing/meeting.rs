//! After a meeting: meeting summary and enhanced notes.

use chatcn::writing::*;
use gui::NamedKey;

use super::support::*;
use super::{Log, rig};

// --- meeting summary ---------------------------------------------------------------------------------------------

fn summary() -> MeetingSummaryProps {
    MeetingSummaryProps::new("Rollout review")
        .duration_ms(Some(600_000))
        .decisions(vec![MeetingDecision::new("d1", "Ship it").at(Some(60_000))])
        .actions(vec![
            MeetingAction::new("a1", "Write the notes")
                .at(Some(120_000))
                .owner(Some("Ines".into()))
                .due(Some("Fri 6 Nov".into())),
            MeetingAction::new("a2", "Send the numbers")
                .owner(Some("Tomas".into()))
                .due(Some("Mon 2 Nov".into()))
                .overdue(true),
        ])
        .questions(vec![MeetingQuestion::new("q1", "Who owns rollback?").at(Some(300_000))])
}

#[test]
fn meeting_summary_marks_every_item_with_a_moment_and_names_each_mark() {
    let (mut s, _) = rig(800, 700, (), |_| meeting_summary(summary()));
    assert_eq!(
        count(&s, "meeting-summary-mark"),
        3,
        "an item without a moment has no mark"
    );
    let marks: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert!(marks.contains(&"Decision at 1:00: Ship it".to_owned()));
    assert!(marks.contains(&"Open question at 5:00: Who owns rollback?".to_owned()));
    assert!(shows(&s, "10:00"), "the strip ends at the given length");
    let regions: Vec<_> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(regions, ["Decisions, 1", "Action items, 2", "Open questions, 1"]);
    assert!(shows(&s, "Overdue, Mon 2 Nov"), "overdue is said in words");
    assert!(shows(&s, "Due Fri 6 Nov"));
}

#[test]
fn meeting_summary_plays_from_a_moment_by_click_and_by_key() {
    let heard: Log<(u64, String)> = Log::default();
    let log = heard.clone();
    let (mut s, _) = rig(800, 700, (), move |_| {
        let log = log.clone();
        meeting_summary(summary().on_seek(move |ms, id| log.borrow_mut().push((ms, id))))
    });
    let jumps: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Play from"))
        .collect();
    assert_eq!(jumps, ["Play from 1:00", "Play from 2:00", "Play from 5:00"]);
    click(&mut s, "meeting-summary-jump");
    assert_eq!(heard.borrow().as_slice(), [(60_000, "d1".to_owned())]);
    press(&mut s, NamedKey::Enter);
    assert_eq!(heard.borrow().len(), 2, "Enter on the focused timestamp plays it");
}

#[test]
fn meeting_summary_checks_report_once_and_follow_the_data() {
    let heard: Log<(String, bool)> = Log::default();
    let log = heard.clone();
    let (mut s, done) = rig(800, 700, false, move |d| {
        let log = log.clone();
        meeting_summary(move || {
            let log = log.clone();
            let mut p = summary().on_action_done_change(move |id, on| log.borrow_mut().push((id, on)));
            if let Some(a) = p.actions.first_mut() {
                a.done = d.get();
            }
            p
        })
    });
    click(&mut s, "meeting-summary-check");
    assert_eq!(heard.borrow().as_slice(), [("a1".to_owned(), true)]);
    act(&mut s, || done.set(true));
    press(&mut s, NamedKey::Space);
    assert_eq!(
        heard.borrow().last(),
        Some(&("a1".to_owned(), false)),
        "Space unticks a done action"
    );
}

#[test]
fn meeting_summary_checks_are_read_only_without_a_handler() {
    let (mut s, _) = rig(800, 700, (), |_| meeting_summary(summary()));
    let checks: Vec<_> = with_role(&mut s, "CheckBox");
    assert_eq!(checks.len(), 2);
    assert!(checks.iter().all(|h| h.disabled));
    assert_eq!(
        checks.iter().filter_map(|h| h.label.clone()).collect::<Vec<_>>(),
        ["Write the notes", "Send the numbers"]
    );
}

#[test]
fn meeting_summary_keeps_a_partial_summary_under_an_error_and_each_retry_reaches_the_app() {
    let asked: Log<()> = Log::default();
    let log = asked.clone();
    let (mut s, _) = rig(800, 700, (), move |_| {
        let log = log.clone();
        meeting_summary(
            summary()
                .status(MeetingStatus::Error)
                .error(Some("Transcript stopped.".into()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    assert!(shows(&s, "Transcript stopped."));
    assert!(shows(&s, "Ship it"), "what arrived stays");
    click(&mut s, "meeting-summary-retry");
    click(&mut s, "meeting-summary-retry");
    assert_eq!(
        asked.borrow().len(),
        2,
        "the same error again: the next press still reaches the app"
    );
}

#[test]
fn meeting_summary_shows_loading_and_an_empty_meeting_in_words() {
    let (mut s, status) = rig(800, 400, MeetingStatus::Loading, |st| {
        meeting_summary(move || MeetingSummaryProps::new("Standup").status(st.get()))
    });
    assert!(has(&s, "meeting-summary-loading"));
    act(&mut s, || status.set(MeetingStatus::Idle));
    assert!(has(&s, "meeting-summary-empty"));
}

#[test]
fn meeting_summary_puts_the_caret_on_the_newest_item_while_streaming() {
    let (mut s, status) = rig(800, 700, MeetingStatus::Streaming, |st| {
        meeting_summary(move || summary().status(st.get()))
    });
    assert_eq!(count(&s, "streaming-caret"), 1);
    act(&mut s, || status.set(MeetingStatus::Idle));
    assert_eq!(count(&s, "streaming-caret"), 0);
}

// --- enhanced notes ----------------------------------------------------------------------------------------------

fn notes() -> Vec<NoteSection> {
    vec![NoteSection::new(
        "s",
        "Photos",
        vec![
            NoteLine::yours("y1", "compress on device"),
            NoteLine::added("a1", "Keep the original").at(Some(42_000)).depth(1),
        ],
    )]
}

#[test]
fn enhanced_notes_speaks_provenance_and_counts_each_side() {
    let (mut s, _) = rig(800, 500, (), |_| {
        enhanced_notes(EnhancedNotesProps::new("Review", notes()).on_source(|_| {}))
    });
    let fields: Vec<_> = heard(&mut s)
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l == "Your note" || l == "Added from the transcript")
        .collect();
    assert_eq!(fields, ["Your note", "Added from the transcript"]);
    assert!(shows(&s, "Yours 1") && shows(&s, "Added 1"));
    let sources: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        sources.contains(&"Play from 0:42".to_owned()),
        "a line with a moment has a source button"
    );
}

#[test]
fn enhanced_notes_saves_an_edited_line_on_enter_once_and_reverts_on_escape() {
    let saved: Log<(String, String)> = Log::default();
    let log = saved.clone();
    let (mut s, _) = rig(800, 500, notes(), move |doc| {
        let log = log.clone();
        enhanced_notes(move || {
            let log = log.clone();
            EnhancedNotesProps::new("Review", doc.get()).on_line_change(move |id, t| {
                log.borrow_mut().push((id.clone(), t.clone()));
                // The app takes the edit, as a real one would.
                doc.update(|d| {
                    for l in d.iter_mut().flat_map(|s| s.lines.iter_mut()).filter(|l| l.id == id) {
                        l.text.clone_from(&t);
                    }
                });
            })
        })
    });
    click(&mut s, "enhanced-notes-field");
    press(&mut s, NamedKey::End);
    type_text(&mut s, "!");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        saved.borrow().as_slice(),
        [("y1".to_owned(), "compress on device!".to_owned())]
    );
    press(&mut s, NamedKey::Enter);
    assert_eq!(saved.borrow().len(), 1, "Enter with unchanged text saves nothing");
    type_text(&mut s, "?");
    press(&mut s, NamedKey::Escape);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        saved.borrow().len(),
        1,
        "Escape reverted the line to the saved text, so Enter has nothing to save"
    );
}

#[test]
fn enhanced_notes_hides_additions_with_show_only_mine_without_losing_them() {
    let (mut s, _) = rig(800, 500, (), |_| {
        enhanced_notes(EnhancedNotesProps::new("Review", notes()))
    });
    assert_eq!(count(&s, "enhanced-notes-line"), 2);
    click(&mut s, "enhanced-notes-only-mine");
    assert_eq!(count(&s, "enhanced-notes-line"), 1);
    click(&mut s, "enhanced-notes-only-mine");
    assert_eq!(count(&s, "enhanced-notes-line"), 2, "the additions come back");
}

#[test]
fn enhanced_notes_plays_a_source_even_read_only_and_presses_the_active_one() {
    let played: Log<String> = Log::default();
    let log = played.clone();
    let (mut s, active) = rig(800, 500, None::<String>, move |a| {
        let log = log.clone();
        enhanced_notes(move || {
            let log = log.clone();
            EnhancedNotesProps::new("Review", notes())
                .disabled(true)
                .active_line_id(a.get())
                .on_source(move |l| log.borrow_mut().push(l.id))
        })
    });
    click(&mut s, "enhanced-notes-source");
    assert_eq!(played.borrow().as_slice(), ["a1"]);
    act(&mut s, || active.set(Some("a1".into())));
    assert!(has(&s, "enhanced-notes-source"));
}

#[test]
fn enhanced_notes_keeps_your_notes_under_an_error_and_shows_the_caret_while_enhancing() {
    let asked = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let n = asked.clone();
    let (mut s, status) = rig(800, 500, NotesStatus::Error, move |st| {
        let n = n.clone();
        enhanced_notes(move || {
            let n = n.clone();
            EnhancedNotesProps::new("Review", notes())
                .status(st.get())
                .error(Some("Transcript unreadable.".into()))
                .on_retry(move || n.set(n.get() + 1))
        })
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert_eq!(count(&s, "enhanced-notes-line"), 2);
    click(&mut s, "enhanced-notes-retry");
    click(&mut s, "enhanced-notes-retry");
    assert_eq!(
        asked.get(),
        2,
        "the same error again: the next press still reaches the app"
    );
    act(&mut s, || status.set(NotesStatus::Enhancing));
    assert_eq!(count(&s, "streaming-caret"), 1);
}

#[test]
fn enhanced_notes_says_what_to_do_while_empty() {
    let (s, _) = rig(800, 300, (), |_| {
        enhanced_notes(EnhancedNotesProps::new("Review", Vec::new()))
    });
    assert!(has(&s, "enhanced-notes-empty"));
}
