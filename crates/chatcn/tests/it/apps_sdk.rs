//! Headless Apps SDK widget scenarios.

#![expect(
    clippy::disallowed_types,
    reason = "a rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use chatcn::apps_sdk::*;
use gui::{Element, NamedKey};

use crate::support::{act, click, has, mount, press, shows, step, type_text};

/// `view` mounted while a scripted tool call named `name` streams beside it. The widget mounts at once: a
/// scenario asserts right after mount, before the script's first timed step lands.
fn streamed(name: &'static str, view: impl Fn() -> Element + 'static) -> Element {
    let _stream = chatcn::ChatcnStream::play(
        chatcn::script()
            .assistant()
            .tool_call(name)
            .output(chatcn::Json::Null)
            .build(),
    );
    view()
}

#[test]
fn slides_widget_shows_sample_data() {
    let s = mount(|| {
        streamed("slides-widget", || {
            slides_widget(
                SlidesWidgetProps::default()
                    .title("Quarterly update".into())
                    .slides(vec![SlidesWidgetSlide::Title {
                        title: "Roadmap".into(),
                        subtitle: "Next quarter".into(),
                    }]),
            )
        })
    });
    assert!(has(&s, "slides-widget-canvas"));
}

#[test]
fn media_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("media-widget", || {
            media_widget(
                MediaWidgetProps::default()
                    .title("Maintainer interview".into())
                    .duration(90.0)
                    .kind(MediaWidgetKind::Audio)
                    .chapters(vec![MediaWidgetChapter::default().title("Introduction".into())]),
            )
        })
    });
    click(&mut s, "media-widget-play");
    assert!(shows(&s, "Pause"));
}

#[test]
fn translation_card_shows_sample_data() {
    let s = mount(|| {
        streamed("translation-card", || {
            translation_card(
                TranslationCardProps::default()
                    .from(TranslationCardSide::default().lang("en".into()))
                    .to(TranslationCardSide::default().lang("es".into()))
                    .pairs(vec![
                        TranslationCardPair::default()
                            .source("See you tomorrow.".into())
                            .target("Hasta mañana.".into()),
                    ]),
            )
        })
    });
    assert!(shows(&s, "Hasta mañana."));
}

#[test]
fn location_picker_handles_primary_action() {
    let mut s = mount(|| {
        streamed("location-picker", || {
            location_picker(LocationPickerProps::default().spots(
                vec![LocationPickerSpot::default().id("north".into()).name("North entrance".into()).x(240.0).y(140.0)],
            ))
        })
    });
    click(&mut s, "location-picker-confirm");
    assert!(shows(&s, "Change point"));
}

#[test]
fn sheet_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("sheet-widget", || {
            sheet_widget(
                SheetWidgetProps::default()
                    .columns(vec![
                        SheetWidgetColumn::default().id("item".into()).header("Item".into()),
                    ])
                    .default_rows(vec![
                        SheetWidgetRow::default()
                            .id("first".into())
                            .cells([("item".into(), "Train ticket".into())].into_iter().collect()),
                    ]),
            )
        })
    });
    click(&mut s, "sheet-widget-cell");
    assert!(has(&s, "sheet-widget-editor"));
}

#[test]
fn checklist_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("checklist-widget", || {
            checklist_widget(
                ChecklistWidgetProps::default()
                    .default_items(vec![
                        ChecklistWidgetItem::default()
                            .id("keys".into())
                            .label("Collect keys".into()),
                    ])
                    .addable(true),
            )
        })
    });
    click(&mut s, "checklist-widget-item");
    assert!(shows(&s, "1 of 1 complete"));
}

#[test]
fn rating_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("rating-widget", || {
            rating_widget(
                RatingWidgetProps::default()
                    .title("Workshop".into())
                    .default_value(Some(4))
                    .tags(vec!["Clear examples".into()]),
            )
        })
    });
    click(&mut s, "rating-widget-submit");
    assert!(has(&s, "rating-widget-sent"));
}

#[test]
fn file_picker_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("file-picker-widget", || {
            file_picker_widget(
                FilePickerWidgetProps::default()
                    .entries(vec![
                        FilePickerWidgetEntry::default()
                            .id("notes".into())
                            .name("Meeting notes".into())
                            .kind(FilePickerWidgetKind::Document),
                    ])
                    .on_attach(|_| {}),
            )
        })
    });
    click(&mut s, "file-picker-widget-entry");
    assert!(has(&s, "file-picker-widget-count"));
}

#[test]
fn definition_card_shows_sample_data() {
    let s = mount(|| {
        streamed("definition-card", || {
            definition_card(DefinitionCardProps::default().word("Estuary".into()).entries(vec![
                DefinitionCardEntry::default().pos("noun".into()).senses(vec![
                    DefinitionCardSense::default().meaning("Where a river meets the sea.".into()),
                ]),
            ]))
        })
    });
    assert!(shows(&s, "Where a river meets the sea."));
}

#[test]
fn currency_widget_shows_sample_data() {
    let s = mount(|| {
        streamed("currency-widget", || {
            currency_widget(
                CurrencyWidgetProps::default().rates([("USD".into(), 1.0), ("EUR".into(), 0.9)].into_iter().collect()),
            )
        })
    });
    assert!(shows(&s, "1 USD = 0.9 EUR"));
}

#[test]
fn business_profile_handles_primary_action() {
    let mut s = mount(|| {
        streamed("business-profile", || {
            business_profile(
                BusinessProfileProps::default()
                    .name("Harbor Books".into())
                    .verified(true)
                    .hours(vec![BusinessProfileHours::default().day(1).open(540).close(1020)]),
            )
        })
    });
    click(&mut s, "business-profile-hours");
    assert!(shows(&s, "Mon · 09:00–17:00"));
}

#[test]
fn message_draft_handles_primary_action() {
    let mut s = mount(|| {
        streamed("message-draft", || {
            message_draft(
                MessageDraftProps::default()
                    .to(MessageDraftRecipient::default().name("Sam".into()))
                    .default_value("Meet at the station.".into())
                    .on_send(|_| Ok(())),
            )
        })
    });
    click(&mut s, "message-draft-send");
    assert!(has(&s, "message-draft-undo"));
}

#[test]
fn doc_card_shows_sample_data() {
    let s = mount(|| {
        streamed("doc-card", || {
            doc_card(
                DocCardProps::default().title("Research notes".into()).quote(Some(
                    DocCardQuote::default()
                        .text("Most observations clustered near the coast.".into())
                        .page(Some(3)),
                )),
            )
        })
    });
    assert!(has(&s, "doc-card-quote"));
}

#[test]
fn news_stack_handles_primary_action() {
    let mut s = mount(|| {
        streamed("news-stack", || {
            news_stack(NewsStackProps::default().items(vec![
                    NewsStackItem::default()
                        .id("river".into())
                        .title("River trail reopens".into())
                        .source("Local desk".into())
                        .summary(Some("Repairs finished on Friday.".into())),
                ]))
        })
    });
    click(&mut s, "news-stack-headline");
    assert!(shows(&s, "Repairs finished on Friday."));
}

#[test]
fn widget_skeletons_shows_sample_data() {
    let s = mount(|| {
        streamed("widget-skeletons", || {
            widget_skeletons(
                WidgetSkeletonsProps::default()
                    .kind(WidgetSkeletonKind::Document)
                    .quote(2)
                    .footer(true)
                    .pulse(false),
            )
        })
    });
    assert!(has(&s, "widget-skeletons"));
}

#[test]
fn availability_picker_handles_primary_action() {
    let mut s = mount(|| {
        streamed("availability-picker", || {
            availability_picker(
                AvailabilityPickerProps::default()
                    .title("Office hours".into())
                    .slots(vec![36_000, 39_600])
                    .on_book(|_| {}),
            )
        })
    });
    click(&mut s, "availability-picker-time");
    assert!(has(&s, "availability-picker-book"));
}

#[test]
fn rsvp_card_shows_sample_data() {
    let s = mount(|| {
        streamed("rsvp-card", || {
            rsvp_card(
                RsvpCardProps::default()
                    .title("Design review".into())
                    .start(36_000)
                    .end(39_600)
                    .calendar(vec![
                        RsvpCardEvent::default()
                            .id("call".into())
                            .title("Team call".into())
                            .start(35_000)
                            .end(38_000),
                    ]),
            )
        })
    });
    assert!(shows(&s, "Conflicts with Team call"));
}

#[test]
fn poll_widget_handles_primary_action() {
    let mut s = mount(|| {
        streamed("poll-widget", || {
            poll_widget(
                PollWidgetProps::default()
                    .question("Where should we meet?".into())
                    .options(vec![
                        PollWidgetOption::default()
                            .id("park".into())
                            .label("The park".into())
                            .votes(3),
                    ])
                    .on_vote(|_| Ok(())),
            )
        })
    });
    click(&mut s, "poll-widget-peek");
    assert!(shows(&s, "100% · 3 votes"));
}

#[test]
fn message_draft_undo_cancels_delivery() {
    let delivered = std::rc::Rc::new(std::cell::Cell::new(false));
    let delivered_out = delivered.clone();
    let mut s = mount(move || {
        message_draft(
            MessageDraftProps::default()
                .default_value("Draft text".into())
                .on_send(move |_| {
                    delivered_out.set(true);
                    Ok(())
                }),
        )
    });
    click(&mut s, "message-draft-send");
    step(&mut s, 4_900);
    click(&mut s, "message-draft-undo");
    step(&mut s, 200);
    assert!(!delivered.get());
    assert!(!has(&s, "message-draft-undo"));
    assert!(shows(&s, "Draft text"));
}

#[test]
fn sheet_widget_rejects_invalid_numbers_and_commits_formulas() {
    let mut s = mount(|| {
        sheet_widget(
            SheetWidgetProps::default()
                .columns(vec![
                    SheetWidgetColumn::default()
                        .id("amount".into())
                        .header("Amount".into())
                        .kind(SheetWidgetCellKind::Number)
                        .total(true),
                ])
                .default_rows(vec![SheetWidgetRow::default().id("first".into())])
                .formulas(true),
        )
    });
    click(&mut s, "sheet-widget-cell");
    type_text(&mut s, "unknown");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "sheet-widget-editor"));
    assert!(shows(&s, "Enter a valid number"));
    press(&mut s, NamedKey::Escape);
    click(&mut s, "sheet-widget-cell");
    type_text(&mut s, "=12*3+4");
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Amount total: 40"));
}

#[test]
fn poll_widget_rejected_vote_can_be_retried() {
    let mut s = mount(|| {
        poll_widget(
            PollWidgetProps::default()
                .options(vec![
                    PollWidgetOption::default()
                        .id("one".into())
                        .label("First".into())
                        .votes(2),
                ])
                .on_vote(|_| Err("The vote did not save".into())),
        )
    });
    click(&mut s, "poll-widget-option");
    click(&mut s, "poll-widget-vote");
    assert!(shows(&s, "The vote did not save"));
    assert!(has(&s, "poll-widget-vote"));
}

#[test]
fn poll_widget_success_blocks_duplicates_until_authoritative_update() {
    use std::{
        cell::{Cell, OnceCell},
        rc::Rc,
    };

    let vote_slot = Rc::new(OnceCell::new());
    let slot = vote_slot.clone();
    let votes = Rc::new(Cell::new(0));
    let closes = Rc::new(Cell::new(0));
    let vote_calls = votes.clone();
    let close_calls = closes.clone();
    let mut s = mount(move || {
        let vote = gui::Signal::new(None::<Vec<String>>);
        slot.get_or_init(|| vote);
        let props = PollWidgetProps::default()
            .options(vec![PollWidgetOption::default().id("one".into()).label("First".into())])
            .on_vote_request(move |_, reply| {
                vote_calls.set(vote_calls.get() + 1);
                reply.done(None);
            })
            .on_close_request(move |reply| {
                close_calls.set(close_calls.get() + 1);
                reply.done(None);
            });
        poll_widget(move || props.clone().vote(Some(vote.get())))
    });
    click(&mut s, "poll-widget-option");
    click(&mut s, "poll-widget-vote");
    if has(&s, "poll-widget-vote") {
        click(&mut s, "poll-widget-vote");
    }
    assert_eq!(votes.get(), 1);
    assert!(vote_slot.get().is_some());
    if let Some(vote) = vote_slot.get() {
        act(&mut s, || vote.set(Some(vec!["one".to_owned()])));
    }
    click(&mut s, "poll-widget-close");
    click(&mut s, "poll-widget-close");
    assert_eq!(closes.get(), 1);
}

#[test]
fn availability_picker_latches_book_until_owner_replies() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let writes = calls.clone();
    let mut s = mount(move || {
        availability_picker(
            AvailabilityPickerProps::default()
                .slots(vec![36_000])
                .default_value(Some(36_000))
                .on_book(move |booking| {
                    assert_eq!(booking.end - booking.start, 1800);
                    writes.set(writes.get() + 1);
                }),
        )
    });
    click(&mut s, "availability-picker-book");
    click(&mut s, "availability-picker-book");
    assert_eq!(calls.get(), 1);
}

#[test]
fn widget_loading_waits_and_holds_the_placeholder() {
    use std::cell::OnceCell;
    use std::rc::Rc;
    let signal = Rc::new(OnceCell::new());
    let handle = signal.clone();
    let mut s = mount(move || {
        let loading = gui::Signal::new(true);
        let _ = handle.get_or_init(|| loading);
        widget_loading(
            move || WidgetLoadingProps::default().loading(loading.get()),
            || gui::div().named("apps-sdk-test-skeleton"),
            || gui::div().named("apps-sdk-test-content"),
        )
    });
    let loading = *signal.get().expect("mounted loading model");
    step(&mut s, 299);
    assert!(!has(&s, "apps-sdk-test-skeleton"));
    step(&mut s, 1);
    assert!(has(&s, "apps-sdk-test-skeleton"));
    act(&mut s, || loading.set(false));
    step(&mut s, 399);
    assert!(has(&s, "apps-sdk-test-skeleton"));
    step(&mut s, 1);
    assert!(has(&s, "apps-sdk-test-content"));
}

#[test]
fn media_widget_pauses_the_playhead() {
    let mut s = mount(|| {
        streamed("media-widget", || {
            media_widget(MediaWidgetProps::default().kind(MediaWidgetKind::Audio).duration(20.0))
        })
    });
    click(&mut s, "media-widget-play");
    step(&mut s, 2_000);
    assert!(shows(&s, "2.0 / 20.0 seconds"));
    click(&mut s, "media-widget-play");
    step(&mut s, 500);
    assert!(shows(&s, "2.0 / 20.0 seconds"));
}

#[test]
fn media_widget_source_replacement_resets_transport() {
    use std::{
        cell::{OnceCell, RefCell},
        rc::Rc,
    };

    let source_slot = Rc::new(OnceCell::new());
    let slot = source_slot.clone();
    let transport = Rc::new(RefCell::new(Vec::new()));
    let recorded = transport.clone();
    let mut s = mount(move || {
        let src = gui::Signal::new("a.mp4".to_owned());
        slot.get_or_init(|| src);
        let props = MediaWidgetProps::default()
            .kind(MediaWidgetKind::Audio)
            .duration(60.0)
            .on_transport(move |command| recorded.borrow_mut().push(command));
        media_widget(move || props.clone().src(Some(src.get())))
    });
    click(&mut s, "media-widget-play");
    step(&mut s, 10_000);
    assert!(shows(&s, "10.0 / 60.0 seconds"));
    assert!(source_slot.get().is_some());
    if let Some(src) = source_slot.get() {
        act(&mut s, || src.set("b.mp4".to_owned()));
    }
    assert_eq!(transport.borrow().len(), 1);
    click(&mut s, "media-widget-forward");
    assert_eq!(
        transport
            .borrow()
            .last()
            .map(|command| (command.src.as_deref(), command.position, command.playing)),
        Some((Some("b.mp4"), 5.0, false)),
    );
}

#[test]
fn currency_widget_reverses_the_rate() {
    let mut s = mount(|| {
        streamed("currency-widget", || {
            currency_widget(
                CurrencyWidgetProps::default().rates([("USD".into(), 1.0), ("EUR".into(), 0.5)].into_iter().collect()),
            )
        })
    });
    click(&mut s, "currency-widget-swap");
    assert!(shows(&s, "1 EUR = 2 USD"));
}

#[test]
fn translation_card_follows_tone_while_mounted() {
    let mut s = mount(|| {
        streamed("translation-card", || {
            let original = vec![
                TranslationCardPair::default()
                    .source("Good morning".into())
                    .target("Bonjour".into()),
            ];
            let alternate = vec![
                TranslationCardPair::default()
                    .source("Good morning".into())
                    .target("Salut".into()),
            ];
            translation_card(
                TranslationCardProps::default().pairs(original.clone()).variants(
                    [("Casual".into(), alternate), ("Formal".into(), original)]
                        .into_iter()
                        .collect(),
                ),
            )
        })
    });
    assert!(shows(&s, "Bonjour"));
    click(&mut s, "translation-card-tone");
    assert!(shows(&s, "Salut"));
}

#[test]
fn location_picker_reopens_a_confirmed_point() {
    let mut s = mount(|| streamed("location-picker", || location_picker(LocationPickerProps::default())));
    click(&mut s, "location-picker-confirm");
    assert!(shows(&s, "Change point"));
    click(&mut s, "location-picker-confirm");
    assert!(shows(&s, "Set point"));
}

#[test]
fn file_picker_widget_does_not_attach_excluded_types() {
    let mut s = mount(|| {
        streamed("file-picker-widget", || {
            file_picker_widget(
                FilePickerWidgetProps::default()
                    .entries(vec![
                        FilePickerWidgetEntry::default()
                            .id("movie".into())
                            .name("Movie".into())
                            .kind(FilePickerWidgetKind::Video),
                    ])
                    .accept(vec![FilePickerWidgetKind::Pdf])
                    .default_selected(vec!["movie".into()])
                    .on_attach(|_| {}),
            )
        })
    });
    click(&mut s, "file-picker-widget-attach");
    assert!(shows(&s, "0 selected · 0 bytes"));
    assert!(shows(&s, "Movie · Unsupported file type"));
}

#[test]
fn definition_card_follows_a_changed_lookup() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let handle = slot.clone();
    let mut s = mount(move || {
        let word = gui::Signal::new("river".to_owned());
        let _ = handle.get_or_init(|| word);
        definition_card(move || DefinitionCardProps::default().word(word.get()))
    });
    assert!(shows(&s, "river"));
    let word = *slot.get().expect("mounted lookup");
    act(&mut s, || word.set("coast".to_owned()));
    assert!(shows(&s, "coast"));
}

#[test]
fn doc_card_reports_access_request_failure() {
    let mut s = mount(|| {
        streamed("doc-card", || {
            doc_card(
                DocCardProps::default()
                    .access(DocCardAccess::None)
                    .on_request_access(|| Err("Ask the owner first".into())),
            )
        })
    });
    click(&mut s, "doc-card-request");
    assert!(shows(&s, "Ask the owner first"));
}

#[test]
fn news_stack_closes_the_disclosed_article() {
    let mut s = mount(|| {
        streamed("news-stack", || {
            news_stack(
                NewsStackProps::default()
                    .items(vec![
                        NewsStackItem::default()
                            .id("story".into())
                            .title("The headline".into())
                            .summary(Some("The story".into())),
                    ])
                    .default_open(Some("story".into())),
            )
        })
    });
    assert!(shows(&s, "The story"));
    click(&mut s, "news-stack-headline");
    assert!(!shows(&s, "The story"));
}

#[test]
fn rsvp_card_reports_a_reply() {
    let mut s = mount(|| streamed("rsvp-card", || rsvp_card(RsvpCardProps::default())));
    click(&mut s, "rsvp-card-reply");
    assert!(shows(&s, "Reply: Going"));
}

#[test]
fn message_draft_shows_the_sending_state_until_reply() {
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let handle = slot.clone();
    let mut s = mount(move || {
        message_draft(
            MessageDraftProps::default()
                .default_value("Hello".into())
                .undo_seconds(0)
                .on_send_request(move |_, reply| handle.set(Some(reply))),
        )
    });
    // The delivery state is a live region a reader hears, not text on screen.
    let status = |s: &mut gui::Scenario| crate::support::with_role(s, "Status").into_iter().find_map(|h| h.label);
    click(&mut s, "message-draft-send");
    assert_eq!(status(&mut s).as_deref(), Some("Sending…"));
    let reply = slot.get().expect("delivery reply");
    act(&mut s, || reply.done(None));
    assert_eq!(status(&mut s).as_deref(), Some("Sent"));
}
