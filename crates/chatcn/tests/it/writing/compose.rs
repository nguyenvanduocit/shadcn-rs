//! Writing beside the assistant: a document beside its chat, and a deck drafted from an outline.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use chatcn::writing::*;
use gui::NamedKey;

use super::support::*;
use super::{Log, rig};

// --- doc chat split ----------------------------------------------------------------------------------------------

fn blocks() -> Vec<DocBlock> {
    vec![
        DocBlock::new("h", "Rollout").kind(DocBlockKind::Heading),
        DocBlock::new("b1", "The beta reached 1,140 inspectors."),
        DocBlock::new("b2", "Photo uploads over 12 MB fail on 3G."),
    ]
}

fn thread() -> Vec<DocMessage> {
    vec![
        DocMessage::user("m1", "How do we fix this?").context(vec![DocQuote::new("quote-1", "b2", "Photo uploads")]),
        DocMessage::assistant("m2", "Compress photos on the device.").insertable(true),
    ]
}

#[test]
fn doc_chat_split_inserts_an_answer_once_after_the_passage_it_quoted() {
    let inserted: Log<(String, String)> = Log::default();
    let log = inserted.clone();
    let (mut s, _) = rig(1_000, 600, (), move |_| {
        let log = log.clone();
        doc_chat_split(
            DocChatSplitProps::new("Plan", blocks(), thread())
                .on_insert(move |m, after| log.borrow_mut().push((m.id, after))),
        )
    });
    assert_eq!(
        count(&s, "doc-chat-split-insert"),
        1,
        "only the insertable answer offers it"
    );
    click(&mut s, "doc-chat-split-insert");
    click(&mut s, "doc-chat-split-insert");
    assert_eq!(
        *inserted.borrow(),
        [("m2".to_owned(), "b2".to_owned())],
        "after the quoted block, once"
    );
}

#[test]
fn doc_chat_split_keeps_or_undoes_an_inserted_block_once() {
    let kept: Log<String> = Log::default();
    let log = kept.clone();
    let (mut s, _) = rig(1_000, 600, (), move |_| {
        let log = log.clone();
        let mut doc = blocks();
        doc.push(DocBlock::new("ins", "Compress photos on the device.").inserted(true));
        doc_chat_split(
            DocChatSplitProps::new("Plan", doc, thread())
                .on_keep_insert(move |id| log.borrow_mut().push(id))
                .on_undo_insert(|_| {}),
        )
    });
    assert!(has(&s, "doc-chat-split-inserted"));
    click(&mut s, "doc-chat-split-keep");
    click(&mut s, "doc-chat-split-keep");
    assert_eq!(*kept.borrow(), ["ins"]);
}

#[test]
fn doc_chat_split_sends_the_question_with_its_quotes_and_clears_them_only_once_accepted() {
    let sends: Log<DocSend> = Log::default();
    let log = sends.clone();
    let quote = DocQuote::new("quote-9", "b1", "1,140 inspectors");
    let (mut s, status) = rig(1_000, 600, DocChatStatus::Idle, move |status| {
        let log = log.clone();
        doc_chat_split(move || {
            let log = log.clone();
            DocChatSplitProps::new("Plan", blocks(), Vec::new())
                .status(status.get())
                .on_send(move |send| log.borrow_mut().push(send))
        })
        .default_context(vec![quote.clone()])
    });
    assert_eq!(count(&s, "doc-chat-split-chip"), 1, "the quote waits in the composer");
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Is that all regions?");
    press(&mut s, NamedKey::Enter);
    // The app answered without moving the status: the next Enter still reaches it.
    press(&mut s, NamedKey::Enter);
    assert_eq!(sends.borrow().len(), 2, "Enter is held only while the app's send runs");
    let first = sends.borrow().first().cloned().expect("sent");
    assert_eq!(first.text, "Is that all regions?");
    assert_eq!(first.context.len(), 1);
    assert_eq!(
        count(&s, "doc-chat-split-chip"),
        1,
        "the chip stays until the send is accepted"
    );
    act(&mut s, || status.set(DocChatStatus::Error));
    assert_eq!(
        count(&s, "doc-chat-split-chip"),
        1,
        "an error keeps the question and its quotes"
    );
    press(&mut s, NamedKey::Enter);
    assert_eq!(sends.borrow().len(), 3, "after an error the same question can go again");
    act(&mut s, || status.set(DocChatStatus::Submitting));
    assert_eq!(count(&s, "doc-chat-split-chip"), 0, "accepted: the quotes clear");
}

#[test]
fn doc_chat_split_removes_a_chip_and_says_so_to_the_caller() {
    let heard: Log<usize> = Log::default();
    let log = heard.clone();
    let (mut s, _) = rig(1_000, 600, (), move |_| {
        let log = log.clone();
        doc_chat_split(DocChatSplitProps::new("Plan", blocks(), Vec::new()))
            .default_context(vec![DocQuote::new("quote-1", "b1", "1,140")])
            .on_context_change(move |c| log.borrow_mut().push(c.len()))
    });
    click(&mut s, "doc-chat-split-chip-remove");
    assert_eq!(*heard.borrow(), [0]);
    assert_eq!(count(&s, "doc-chat-split-chip"), 0);
}

#[test]
fn doc_chat_split_reads_only_while_disabled_and_each_retry_reaches_the_app() {
    let retried = Rc::new(Cell::new(0_u32));
    let n = retried.clone();
    let (mut s, _) = rig(1_000, 600, (), move |_| {
        let n = n.clone();
        doc_chat_split(
            DocChatSplitProps::new("Plan", blocks(), thread())
                .disabled(true)
                .on_insert(|_, _| {})
                .status(DocChatStatus::Error)
                .error(Some("The answer stopped.".into()))
                .on_retry(move || n.set(n.get() + 1)),
        )
    });
    assert_eq!(count(&s, "doc-chat-split-insert"), 0, "no inserting while read only");
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "doc-chat-split-retry");
    click(&mut s, "doc-chat-split-retry");
    assert_eq!(
        retried.get(),
        2,
        "the same error again: the next press still reaches the app"
    );
}

// --- deck generator ----------------------------------------------------------------------------------------------

fn outline() -> Vec<DeckOutlineItem> {
    vec![
        DeckOutlineItem::new("s1", "Opening"),
        DeckOutlineItem::new("s2", "Numbers"),
        DeckOutlineItem::new("s3", "Next"),
    ]
}

fn slides(n: usize) -> BTreeMap<String, DeckSlide> {
    let all = [
        ("s1", DeckSlide::new(DeckLayout::Title).title("Opening").body("Q4")),
        (
            "s2",
            DeckSlide::new(DeckLayout::Stats)
                .title("Numbers")
                .stats(vec![DeckStat::new("1,140", "inspectors")]),
        ),
        (
            "s3",
            DeckSlide::new(DeckLayout::Bullets)
                .title("Next")
                .bullets(vec!["Roll out".into()]),
        ),
    ];
    all.into_iter().take(n).map(|(k, v)| (k.to_owned(), v)).collect()
}

fn stage(s: &mut gui::Scenario) -> String {
    with_role(s, "Image")
        .into_iter()
        .filter_map(|h| h.label)
        .find(|l| l.starts_with("Slide "))
        .unwrap_or_default()
}

#[test]
fn deck_generator_names_each_slot_and_the_stage_in_words() {
    let (mut s, _) = rig(1_100, 800, (), |_| {
        deck_generator(DeckGeneratorProps::new("Deck", outline()).slides(slides(2)))
    });
    assert!(shows(&s, "3 slides"));
    let names: Vec<_> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        names,
        ["Slide 1: Opening", "Slide 2: Numbers", "Slide 3: Next, not drafted"]
    );
    assert_eq!(stage(&mut s), "Slide 1 of 3, Title: Opening. Q4");
    assert_eq!(count(&s, "deck-slide-stat"), 1, "the filmstrip draws drafted slides");
}

#[test]
fn deck_generator_follows_the_slide_being_drafted_until_one_is_picked() {
    let picked: Log<Option<String>> = Log::default();
    let log = picked.clone();
    let (mut s, at) = rig(1_100, 800, 1_usize, move |at| {
        let log = log.clone();
        deck_generator(move || {
            let n = at.get();
            DeckGeneratorProps::new("Deck", outline())
                .slides(slides(n))
                .drafting_id(Some(format!("s{n}")))
                .status(DeckStatus::Generating)
        })
        .on_selected_change(move |id| log.borrow_mut().push(id))
    });
    assert!(shows(&s, "Drafting slide 1 of 3"));
    assert!(has(&s, "deck-generator-drafting-bar"));
    act(&mut s, || at.set(2));
    assert!(stage(&mut s).starts_with("Slide 2 of 3"), "the stage follows the draft");
    click(&mut s, "deck-generator-thumb");
    assert_eq!(*picked.borrow(), [Some("s1".to_owned())]);
    act(&mut s, || at.set(3));
    assert!(stage(&mut s).starts_with("Slide 1 of 3"), "a pick pins the stage");
}

#[test]
fn deck_generator_steps_the_filmstrip_by_key() {
    let picked: Log<Option<String>> = Log::default();
    let log = picked.clone();
    let (mut s, _) = rig(1_100, 800, (), move |_| {
        let log = log.clone();
        deck_generator(DeckGeneratorProps::new("Deck", outline()).slides(slides(3)))
            .on_selected_change(move |id| log.borrow_mut().push(id))
    });
    click(&mut s, "deck-generator-thumb");
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Home);
    let ids: Vec<_> = picked.borrow().iter().flatten().cloned().collect();
    assert_eq!(
        ids,
        ["s1", "s2", "s3", "s1"],
        "End stays put at the end; Home goes back"
    );
    assert!(stage(&mut s).starts_with("Slide 1 of 3"));
}

#[test]
fn deck_generator_asks_for_a_layout_on_each_press_and_shows_it_once_it_lands() {
    let asked: Log<(String, DeckLayout)> = Log::default();
    let log = asked.clone();
    let (mut s, deck) = rig(1_100, 800, slides(3), move |deck| {
        let log = log.clone();
        deck_generator(move || {
            let log = log.clone();
            DeckGeneratorProps::new("Deck", outline())
                .slides(deck.get())
                .on_layout_change(move |id, l| log.borrow_mut().push((id, l)))
        })
    });
    let radios: Vec<_> = with_role(&mut s, "RadioButton")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        radios.iter().any(|l| l == "Statement"),
        "the layouts are a radio group: {radios:?}"
    );
    // The middle of the group is a layout other than the slide's Title.
    click(&mut s, "deck-generator-layouts");
    // The app has not taken it yet: the press is asked again, not swallowed.
    click(&mut s, "deck-generator-layouts");
    assert_eq!(
        asked.borrow().len(),
        2,
        "each press reaches the app: {:?}",
        asked.borrow()
    );
    let (id, l) = asked.borrow().first().cloned().expect("asked");
    assert_eq!(id, "s1");
    assert_ne!(l, DeckLayout::Title);
    act(&mut s, || deck.update(|d| d.entry(id).or_default().layout = l));
    assert!(stage(&mut s).contains(l.name()), "the stage takes the new layout");
}

#[test]
fn deck_generator_exports_through_a_job_and_ignores_a_stale_one() {
    let jobs: Log<DeckExportJob> = Log::default();
    let log = jobs.clone();
    let (mut s, _) = rig(1_100, 800, (), move |_| {
        let log = log.clone();
        deck_generator(
            DeckGeneratorProps::new("Deck", outline())
                .slides(slides(3))
                .on_export(move |job| log.borrow_mut().push(job)),
        )
    });
    click(&mut s, "deck-generator-export");
    click(&mut s, "deck-generator-export");
    assert_eq!(jobs.borrow().len(), 1, "one export at a time");
    let first = jobs.borrow().first().copied().expect("job");
    assert_eq!(first.format(), DeckExportFormat::Pdf);
    assert!(shows(&s, "Exporting PDF"), "how far is unknown until the app says");
    act(&mut s, || first.progress(f32::NAN));
    assert!(shows(&s, "Exporting PDF"), "a value that is not a number stays unknown");
    act(&mut s, || first.progress(0.5));
    assert!(shows(&s, "Exporting PDF, 50%"));
    act(&mut s, || first.fail("The server is busy."));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "deck-generator-export-retry");
    assert_eq!(jobs.borrow().len(), 2);
    act(&mut s, || first.resolve(DeckExportFile::new("old.pdf")));
    assert!(
        !texts(&s).join(" ").contains("old.pdf"),
        "the retired job's answer is ignored"
    );
    let second = jobs.borrow().get(1).copied().expect("job");
    act(&mut s, || {
        second.resolve(DeckExportFile::new("deck.pdf").size(Some("2 MB".into())))
    });
    assert!(shows(&s, "PDF ready: deck.pdf, 2 MB"));
}

#[test]
fn deck_generator_generate_reaches_the_app_again_after_it_refused() {
    let n = Rc::new(Cell::new(0_u32));
    let count_calls = n.clone();
    let (mut s, _) = rig(1_100, 800, (), move |_| {
        let c = count_calls.clone();
        deck_generator(
            DeckGeneratorProps::new("Deck", outline())
                .status(DeckStatus::Outline)
                .on_generate(move || c.set(c.get() + 1)),
        )
    });
    assert!(shows(&s, "Outline, 3 slides"));
    click(&mut s, "deck-generator-generate");
    // The app refused (the status stayed at the outline): the next press reaches it.
    click(&mut s, "deck-generator-generate");
    assert_eq!(n.get(), 2);
}

#[test]
fn deck_generator_says_how_to_fix_a_failed_slide_and_each_try_reaches_the_app() {
    let asked: Log<String> = Log::default();
    let log = asked.clone();
    let (mut s, why) = rig(1_100, 800, "Shorten the line.".to_owned(), move |why| {
        let log = log.clone();
        deck_generator(move || {
            let log = log.clone();
            DeckGeneratorProps::new("Deck", outline())
                .slides(slides(2))
                .errors(BTreeMap::from([("s3".to_owned(), why.get())]))
                .status(DeckStatus::Error)
                .on_regenerate(move |id| log.borrow_mut().push(id))
        })
        .default_selected(Some("s3".into()))
    });
    assert!(shows(&s, "2 of 3 drafted, 1 slide failed"));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "deck-generator-slide-retry");
    // It failed again with a new message, then again the same way: each try reaches the app.
    act(&mut s, || why.set("The model is busy.".into()));
    click(&mut s, "deck-generator-slide-retry");
    click(&mut s, "deck-generator-slide-retry");
    assert_eq!(*asked.borrow(), ["s3", "s3", "s3"]);
}

#[test]
fn deck_generator_picks_a_theme_by_key() {
    let themes: Log<DeckTheme> = Log::default();
    let log = themes.clone();
    let (mut s, _) = rig(1_100, 800, (), move |_| {
        let log = log.clone();
        deck_generator(DeckGeneratorProps::new("Deck", outline()).slides(slides(1)))
            .on_theme_change(move |t| log.borrow_mut().push(t))
    });
    click(&mut s, "deck-generator-choice");
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::End);
    assert_eq!(*themes.borrow(), [DeckTheme::Contrast, DeckTheme::Signal]);
}

#[test]
fn deck_generator_says_what_to_do_with_no_outline() {
    let (s, _) = rig(1_100, 600, (), |_| {
        deck_generator(DeckGeneratorProps::new("Deck", Vec::new()))
    });
    assert!(has(&s, "deck-generator-empty"));
    assert!(shows(&s, "0 slides"));
}

fn long_deck(n: usize) -> DeckGeneratorProps {
    let outline: Vec<_> = (0..n)
        .map(|i| DeckOutlineItem::new(format!("s{i}"), format!("Slide {i}")))
        .collect();
    let slides = (0..n)
        .map(|i| {
            (
                format!("s{i}"),
                DeckSlide::new(DeckLayout::Bullets)
                    .title(format!("Slide {i}"))
                    .bullets(vec!["A point".into()]),
            )
        })
        .collect();
    DeckGeneratorProps::new("Long deck", outline).slides(slides)
}

#[test]
fn deck_generator_builds_slides_and_outline_rows_only_near_the_viewport() {
    let (s, _) = rig(1_100, 800, (), |_| deck_generator(long_deck(300)));
    let slides = count(&s, "deck-slide");
    assert!(slides < 40, "a 300-slide deck builds {slides} slide views");
    let lines = count(&s, "deck-generator-outline-item");
    assert!(lines < 60, "a 300-line outline mounts {lines} rows");
    assert!(lines > 0 && slides > 1, "what is in view is built");
}

#[test]
fn deck_generator_builds_the_picked_slide_far_along_the_strip() {
    let (mut s, _) = rig(1_100, 800, (), |_| {
        deck_generator(long_deck(300)).default_selected(Some("s250".into()))
    });
    assert!(stage(&mut s).starts_with("Slide 251 of 300"));
    let frame = s.last();
    let strip = frame
        .walk()
        .find(|n| n.name == Some("deck-generator-filmstrip"))
        .unwrap();
    let picked = frame
        .walk()
        .filter(|n| n.name == Some("deck-generator-thumb"))
        .nth(250)
        .unwrap();
    let viewport = gui::testing::window_bounds(frame, strip);
    let slide = gui::testing::window_bounds(frame, picked);
    assert!(
        slide.width > 0.0 && slide.x >= viewport.x - 0.5 && slide.right() <= viewport.right() + 0.5,
        "picked slide {slide:?} must be visible within {viewport:?}"
    );
    let names: Vec<_> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        names.iter().any(|n| n.starts_with("Slide 251:")),
        "the picked slot is named in the strip"
    );
}

#[test]
fn doc_chat_split_mounts_only_the_blocks_and_messages_in_view() {
    let blocks: Vec<_> = (0..300)
        .map(|i| DocBlock::new(format!("b{i}"), format!("Paragraph {i} of a long document.")))
        .collect();
    let messages: Vec<_> = (0..300)
        .map(|i| {
            if i % 2 == 0 {
                DocMessage::user(format!("m{i}"), format!("Question {i}"))
            } else {
                DocMessage::assistant(format!("m{i}"), format!("Answer {i}"))
            }
        })
        .collect();
    let (s, _) = rig(1_000, 700, (), move |_| {
        doc_chat_split(DocChatSplitProps::new("Long", blocks.clone(), messages.clone()))
    });
    let b = count(&s, "doc-chat-split-block");
    let m = count(&s, "doc-chat-split-message");
    assert!(b < 80, "300 blocks mount {b} rows");
    assert!(m < 80, "300 messages mount {m} rows");
    assert!(b > 0 && m > 0);
}

#[test]
fn deck_generator_cancels_an_export_the_app_never_answers() {
    let jobs: Log<DeckExportJob> = Log::default();
    let log = jobs.clone();
    let (mut s, _) = rig(1_100, 800, (), move |_| {
        let log = log.clone();
        deck_generator(
            DeckGeneratorProps::new("Deck", outline())
                .slides(slides(3))
                .on_export(move |job| log.borrow_mut().push(job)),
        )
    });
    click(&mut s, "deck-generator-export");
    assert!(shows(&s, "Exporting PDF"));
    click(&mut s, "deck-generator-export-cancel");
    assert!(!shows(&s, "Exporting PDF"), "Cancel retires the job");
    let dropped = jobs.borrow().first().copied().expect("job");
    act(&mut s, || dropped.resolve(DeckExportFile::new("late.pdf")));
    assert!(
        !texts(&s).join(" ").contains("late.pdf"),
        "a cancelled job's answer is ignored"
    );
    click(&mut s, "deck-generator-export");
    assert_eq!(jobs.borrow().len(), 2, "Export works again");
}
