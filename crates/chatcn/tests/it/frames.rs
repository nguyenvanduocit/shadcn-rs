//! Headless scenarios for the first Frames batch.
use crate::support::{bounds, click, has, mount, mount_sized, press, shows, step};
use chatcn::frames::*;
use gui::prelude::*;
use gui::{NamedKey, div, text, text_bound};
use std::time::Duration;
fn sample_screen() -> gui::Div {
    div().child(text("Project notes"))
}
#[test]
fn plain_screen_phone_status_and_home_indicator() {
    let s = mount(|| plain_screen(PlainScreenProps::default(), sample_screen()));
    assert!(has(&s, "plain-screen-home"));
    assert!(shows(&s, "9:41"));
}

#[test]
fn site_widget_launcher_opens_and_escape_dismisses() {
    // The default 1280×800 desktop frame scales to fit its window and the probe clicks at layout
    // (unscaled) bounds, so the window is wide enough to show the frame at scale 1.
    let mut s = mount_sized(1400, 900, || {
        div().child(site_widget(SiteWidgetProps::default(), text("Support is here.")))
    });
    click(&mut s, "site-widget-launcher");
    assert!(has(&s, "site-widget-dialog"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "site-widget-dialog"));
}

#[test]
fn phone_keyboard_undo_expires() {
    let mut s = mount(|| {
        phone_keyboard(
            PhoneKeyboardProps::default()
                .interactive(true)
                .preview(Some("Kind reply".into()))
                .undo_for(Duration::from_millis(80)),
        )
    });
    click(&mut s, "phone-keyboard-replace");
    assert!(has(&s, "phone-keyboard-undo"));
    step(&mut s, 80);
    assert!(!has(&s, "phone-keyboard-undo"));
}

#[test]
fn search_page_matches_subdomains_and_marks_cited_result() {
    let s = mount(|| {
        search_page(
            SearchPageProps::default()
                .query("sound".into())
                .highlight("quiet.example".into())
                .answer(Some(SearchFrameAnswer {
                    text: "Panels.[1]".into(),
                    cite: std::collections::BTreeMap::from([(1, "result".into())]),
                }))
                .results(vec![SearchFrameResult {
                    id: "result".into(),
                    domain: "docs.quiet.example".into(),
                    title: "Panels".into(),
                    ..SearchFrameResult::default()
                }]),
        )
    });
    assert!(shows(&s, "Cited"));
    assert!(matches_domain("WWW.Quiet.Example/page", "quiet.example"));
    assert!(!matches_domain("notquiet.example", "quiet.example"));
}

#[test]
fn text_thread_delays_the_typing_label() {
    let mut s = mount(|| text_thread(TextThreadProps::default().typing(true)));
    step(&mut s, 350);
    assert!(shows(&s, "Juno is typing"));
}

#[test]
fn search_page_recovers_a_citation_after_an_unclosed_mark() {
    assert_eq!(
        parse_citations("Keep [literal and [002]. Leave [3x]."),
        vec![
            SearchCitation::Text("Keep [literal and ".into()),
            SearchCitation::Number(2),
            SearchCitation::Text(". Leave [3x].".into())
        ]
    );
}

#[test]
fn text_thread_still_updates_only_the_reaction_target() {
    let events = [
        ThreadScriptEvent::Message(TextThreadMessage {
            id: "first".into(),
            text: "First".into(),
            ..TextThreadMessage::default()
        }),
        ThreadScriptEvent::Message(TextThreadMessage {
            id: "second".into(),
            text: "Second".into(),
            ..TextThreadMessage::default()
        }),
        ThreadScriptEvent::Reaction("first".into(), Some("✓".into())),
    ];
    let state = thread_at(&events, events.len());
    assert_eq!(state.messages.first().and_then(|m| m.reaction.as_deref()), Some("✓"));
    assert_eq!(state.messages.last().and_then(|m| m.reaction.as_deref()), None);
}

#[test]
fn issue_thread_renders_the_explicit_status_and_title() {
    let s = mount(|| {
        issue_thread(
            IssueThreadProps::default()
                .status(IssueFrameStatus::Cancelled)
                .issue(IssueFrameIssue {
                    title: "Close this issue".into(),
                    ..IssueFrameIssue::default()
                }),
        )
    });
    assert!(shows(&s, "× Cancelled"));
    assert!(shows(&s, "Close this issue"));
}

#[test]
fn control_glow_takeover_notice_expires() {
    let mut s = mount(|| {
        div().height(130.0).position(Position::Relative).child(control_glow(
            ControlGlowProps::default()
                .state(ControlGlowState::User)
                .notice_duration(Duration::from_millis(90)),
        ))
    });
    assert!(has(&s, "control-glow-badge"));
    step(&mut s, 90);
    assert!(!has(&s, "control-glow-badge"));
}

#[test]
fn touch_playback_lifts_the_finger_after_idle() {
    let mut s = mount(|| {
        div().height(150.0).position(Position::Relative).child(touch_playback(
            TouchPlaybackProps::default().idle_after(Duration::from_millis(100)),
        ))
    });
    assert!(has(&s, "touch-playback-finger"));
    step(&mut s, 150);
    assert!(!has(&s, "touch-playback-finger"));
}

#[test]
fn inbox_frame_narrow_back_returns_to_list() {
    let mut s = mount(|| {
        inbox_frame(
            InboxFrameProps::default()
                .frame(FrameOptions::desktop(390.0, 580.0))
                .selected_id(gui::Bind::default_value(Some("m".into())))
                .threads(vec![InboxThread {
                    id: "m".into(),
                    subject: "Invoice".into(),
                    ..InboxThread::default()
                }]),
        )
    });
    assert!(has(&s, "inbox-frame-reader"));
    click(&mut s, "inbox-frame-back");
    assert!(has(&s, "inbox-frame-list"));
}

#[test]
fn home_widgets_marks_the_completed_prefix() {
    let s = mount(|| {
        widget_list(
            vec![
                ("a".into(), "Reserve rooms".into()),
                ("b".into(), "Send itinerary".into()),
            ],
            || 1,
        )
    });
    assert!(shows(&s, "✓"));
    assert!(shows(&s, "◐"));
}

#[test]
fn meeting_grid_caption_control_toggles_log() {
    // A window wide enough for the 1280×760 desktop frame at scale 1, so layout bounds are clickable.
    let mut s = mount_sized(1400, 900, || {
        meeting_grid(MeetingGridProps::default().captions(vec![MeetingCaption {
            id: "one".into(),
            speaker: "Jules".into(),
            text: "Ready".into(),
            live: true,
        }]))
    });
    assert!(has(&s, "meeting-grid-captions"));
    click(&mut s, "meeting-grid-toggle-captions");
    assert!(!has(&s, "meeting-grid-captions"));
}

#[test]
fn car_display_positions_a_stop_and_shows_eta() {
    let s = mount(|| {
        car_map(
            CarMapProps::default()
                .stops(vec![CarMapStop {
                    id: "charge".into(),
                    at: 1.5,
                    label: "Charger".into(),
                }])
                .arrival("6:40 PM".into()),
        )
    });
    assert!(shows(&s, "Charger"));
    assert!(shows(&s, "6:40 PM"));
}

#[test]
fn keyboard_type_along_completes() {
    let mut s = mount(|| {
        let at = use_type_along(
            "Hi".into(),
            11.0,
            Duration::from_millis(20),
            FrameScriptOptions::default(),
            || false,
        );
        text_bound(move || at.with(|s| s.typed.clone()))
    });
    step(&mut s, 400);
    assert!(shows(&s, "Hi"));
}

#[test]
fn spatial_window_arrow_moves_the_focused_grabber() {
    let mut s = mount(|| spatial_window(SpatialWindowProps::default(), text("Window content")));
    press(&mut s, NamedKey::Tab);
    let before = bounds(&s, "spatial-window");
    press(&mut s, NamedKey::ArrowRight);
    let after = bounds(&s, "spatial-window");
    assert!(matches!((before,after),(Some(a),Some(b)) if b.x>a.x));
}

#[test]
fn team_chat_frame_failed_agent_reply_has_retry() {
    let s = mount(|| {
        team_chat_frame(TeamChatFrameProps::default().messages(vec![TeamFrameMessage {
            id: "one".into(),
            author: "Ledger".into(),
            agent: true,
            status: TeamFrameStatus::Error,
            error: Some("Connection lost".into()),
            ..TeamFrameMessage::default()
        }]))
    });
    assert!(shows(&s, "Connection lost"));
    assert!(has(&s, "team-chat-retry"));
}

#[test]
fn menubar_popover_escape_returns_to_the_closed_menubar() {
    let mut s = mount(|| menubar_popover(MenubarPopoverProps::default().default_open(false), text("No runs yet")));
    click(&mut s, "menubar-popover-trigger");
    assert!(has(&s, "menubar-popover-panel"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "menubar-popover-panel"));
}

#[test]
fn paper_frame_shows_the_print_footer() {
    let s = mount(|| {
        paper_frame(
            PaperFrameProps::default().page_number(Some(2)).page_count(Some(6)),
            text("Report"),
        )
    });
    assert!(shows(&s, "2 of 6"));
    assert!(shows(&s, "Report"));
}

#[test]
fn device_stack_both_viewports_render_when_inert() {
    let s = mount(|| {
        device_stack(
            DeviceStackProps::default().inert(true),
            text("Laptop content"),
            text("Phone content"),
        )
    });
    assert!(has(&s, "device-stack-laptop"));
    assert!(shows(&s, "Phone content"));
}

#[test]
fn annotated_screenshot_marker_selects_and_escape_clears() {
    let mut s = mount(|| {
        annotated_screenshot(
            AnnotatedScreenshotProps::default()
                .notes(ScreenshotNotes::None)
                .viewport(FrameSize::new(420.0, 220.0))
                .children(Some(FrameSlot::new(text("Preview"))))
                .callouts(vec![ScreenshotCallout {
                    id: "one".into(),
                    x: 0.4,
                    y: 0.4,
                    title: "Details".into(),
                    ..ScreenshotCallout::default()
                }]),
        )
    });
    click(&mut s, "annotated-screenshot-marker");
    assert!(has(&s, "annotated-screenshot-card"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "annotated-screenshot-card"));
}
