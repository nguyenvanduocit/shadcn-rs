//! Headless scenarios for Frames 2.
use crate::support::{bounds, click, has, mount, mount_sized, press, shows, step};
use chatcn::frames::*;
use gui::{NamedKey, text, text_bound};
use std::time::Duration;

#[test]
fn screen_recording_resume_finishes_the_remaining_wait() {
    let mut s = mount(|| {
        let calls = gui::Signal::new(0_u32);
        let timeline = recording()
            .wait(Duration::from_millis(300))
            .call(move || calls.update(|calls| *calls = calls.saturating_add(1)))
            .build();
        screen_recording(
            ScreenRecordingProps::default().script(timeline).repeat(false),
            text_bound(move || format!("Delivered {}", calls.get())),
        )
    });
    step(&mut s, 150);
    click(&mut s, "recording-play");
    step(&mut s, 350);
    assert!(shows(&s, "Delivered 0"));
    click(&mut s, "recording-play");
    step(&mut s, 220);
    assert!(shows(&s, "Delivered 1"));
}

#[test]
fn zoom_inset_clamps_a_region_without_changing_its_valid_extent() {
    let bounded = ZoomRegion {
        x: 1.3,
        y: -0.4,
        width: 0.4,
        height: 0.5,
    }
    .bounded();
    assert_eq!(
        bounded,
        ZoomRegion {
            x: 0.6,
            y: 0.0,
            width: 0.4,
            height: 0.5
        }
    );
}
#[test]
fn zoom_inset_arrow_moves_selected_region() {
    let mut s = mount(|| {
        zoom_inset(
            ZoomInsetProps::default()
                .viewport(FrameSize::new(420.0, 260.0))
                .children(Some(FrameSlot::new(text("Document body")))),
        )
    });
    press(&mut s, NamedKey::Tab);
    let before = bounds(&s, "zoom-inset-region");
    press(&mut s, NamedKey::ArrowRight);
    let after = bounds(&s, "zoom-inset-region");
    assert!(matches!((before,after),(Some(a),Some(b)) if b.x>a.x));
}

#[test]
fn og_templates_preview_contains_changelog_overflow() {
    let s = mount(|| {
        og_template_preview(
            OgTemplatePreviewProps::default().alt("Version 2.8".into()),
            og_changelog(OgChangelogProps::default().version("2.8".into()).more(3)),
        )
    });
    assert!(has(&s, "og-template-preview"));
    assert!(shows(&s, "+3 more"));
}

#[test]
fn lock_screen_notification_opens_and_returns_to_stack() {
    // The probe clicks at layout (unscaled) bounds, so the phone renders at its native 419×878
    // (scale 1) in a window tall enough to hold it.
    let mut s = mount_sized(640, 920, || {
        lock_screen_notification(
            LockScreenNotificationProps::default()
                .phone(PhoneFrameProps::default().hardware(HardwareFrameOptions::sized(419.0)))
                .notifications(vec![LockScreenNotificationData {
                    id: "one".into(),
                    app: "Agent".into(),
                    body: "Done".into(),
                    ..LockScreenNotificationData::default()
                }]),
        )
    });
    click(&mut s, "lock-notification-stack");
    assert!(has(&s, "lock-notification-expanded"));
    click(&mut s, "lock-notification-show-less");
    assert!(has(&s, "lock-notification-stack"));
}

#[test]
fn editor_window_arrow_selects_another_file() {
    let mut s = mount(|| {
        editor_window(EditorWindowProps::default().tabs(vec![
            EditorTab {
                id: "a".into(),
                path: "src/a.rs".into(),
                content: Some(FrameSlot::new(text("Editor A"))),
                ..EditorTab::default()
            },
            EditorTab {
                id: "b".into(),
                path: "src/b.rs".into(),
                content: Some(FrameSlot::new(text("Editor B"))),
                ..EditorTab::default()
            },
        ]))
    });
    assert!(shows(&s, "Editor A"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert!(shows(&s, "Editor B"));
}

#[test]
fn device_preview_arrow_switches_to_tablet() {
    let mut s = mount(|| device_preview(DevicePreviewProps::default().height(390.0), text("Live content")));
    assert!(has(&s, "phone-frame"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert!(has(&s, "tablet-frame"));
}

#[test]
fn phone_island_escape_collapses_working_card() {
    let mut s = mount(|| {
        phone_island(
            PhoneIslandProps::default()
                .status(IslandStatus::Working)
                .title("Checking".into())
                .progress(Some(0.5)),
        )
    });
    click(&mut s, "phone-island-open");
    assert!(has(&s, "phone-island-card"));
    press(&mut s, NamedKey::Escape);
    assert!(has(&s, "phone-island-open"));
}

#[test]
fn exploded_screen_focus_exposes_layer_names() {
    let mut s = mount(|| {
        exploded_screen(ExplodedScreenProps::default().hover(true).layers(vec![ExplodedLayer {
            id: "floor".into(),
            depth: 0,
            label: "Base plate".into(),
            anchor: None,
            shadow: false,
            plane: true,
            content: FrameSlot::new(text("Contents")),
        }]))
    });
    assert!(has(&s, "exploded-layer"));
    press(&mut s, NamedKey::Tab);
    assert!(shows(&s, "Base plate"));
}

#[test]
fn fold_frame_closed_posture_only_shows_cover() {
    let s = mount(|| {
        fold_frame(
            FoldFrameProps::default()
                .posture(FoldPosture::Closed)
                .cover(Some(FrameSlot::new(text("Cover content"))))
                .inner(Some(FrameSlot::new(text("Private inner content")))),
        )
    });
    assert!(shows(&s, "Cover content"));
    assert!(!shows(&s, "Private inner content"));
}

#[test]
fn phone_frame_rear_view_excludes_front_content() {
    let s = mount(|| phone_frame(PhoneFrameProps::default().view(PhoneView::Back), text("Front only")));
    assert!(has(&s, "phone-frame-back"));
    assert!(!shows(&s, "Front only"));
}

#[test]
fn tablet_frame_landscape_shows_keyboard_case() {
    let s = mount(|| {
        tablet_frame(
            TabletFrameProps::default()
                .orientation(DeviceOrientation::Landscape)
                .keyboard(true),
            text("Tablet note"),
        )
    });
    assert!(has(&s, "tablet-keyboard-case"));
    assert!(shows(&s, "Tablet note"));
}

#[test]
fn laptop_frame_replays_trackpad_ripple() {
    let s = mount(|| {
        laptop_frame(
            LaptopFrameProps::default()
                .view(LaptopView::High)
                .trackpad_tap(Some(TrackpadTap {
                    x: 0.3,
                    y: 0.6,
                    id: "one".into(),
                })),
            text("Laptop"),
        )
    });
    assert!(has(&s, "laptop-trackpad-tap"));
}

#[test]
fn monitor_frame_stand_can_be_omitted() {
    let s = mount(|| monitor_frame(MonitorFrameProps::default().stand(false), text("Desktop")));
    assert!(has(&s, "monitor-frame-screen"));
    assert!(!has(&s, "monitor-frame-stand"));
}

#[test]
fn watch_frame_round_face_keeps_live_content() {
    let s = mount(|| {
        watch_frame(
            WatchFrameProps::default().face(WatchFace::Round).band(false),
            text("Pulse"),
        )
    });
    assert!(has(&s, "watch-frame-crown"));
    assert!(shows(&s, "Pulse"));
}

#[test]
fn browser_frame_shows_determinate_loading() {
    let s = mount(|| {
        browser_frame(
            BrowserFrameProps::default()
                .url("https://example.org/docs".into())
                .loading(BrowserLoading::Progress(0.5)),
            text("Page"),
        )
    });
    assert!(has(&s, "browser-frame-progress"));
    assert_eq!(browser_address("https://[::1]:8888/a"), (true, "[::1]:8888", "/a"));
}

#[test]
fn app_window_glyph_invokes_close() {
    let mut s = mount(|| {
        let closed = gui::Signal::new(false);
        app_window(
            AppWindowProps::default().window_controls(
                WindowControlsProps::default()
                    .controls(WindowControlStyle::Glyphs)
                    .on_close(Some(gui::Callback::new(move |()| closed.set(true)))),
            ),
            text_bound(move || if closed.get() { "Closed" } else { "Ready" }.into()),
        )
    });
    click(&mut s, "window-control");
    assert!(shows(&s, "Closed"));
}

#[test]
fn terminal_window_cursor_keeps_its_footprint() {
    let s = mount(|| {
        terminal_window(
            TerminalWindowProps::default(),
            terminal_cursor(TerminalCursorShape::Underline, false),
        )
    });
    assert!(has(&s, "terminal-window-content"));
    assert!(has(&s, "terminal-cursor"));
}

#[test]
fn device_tilt_interpolates_and_keeps_content_live() {
    let s = mount(|| device_tilt(DeviceTiltProps::default().progress(Some(1.0)), text("Live content")));
    assert!(has(&s, "device-tilt-content"));
    assert_eq!(
        tilt_angles(
            TiltAngles {
                x: 20.0,
                y: 0.0,
                z: 0.0
            },
            TiltAngles::default(),
            0.5
        )
        .x,
        10.0
    );
}

#[test]
fn screen_recording_pause_and_play_gate_timeline() {
    let mut s = mount(|| {
        let count = gui::Signal::new(0_u32);
        let script = recording()
            .wait(Duration::from_millis(40))
            .call(move || count.update(|n| *n += 1))
            .build();
        screen_recording(
            ScreenRecordingProps::default()
                .script(script)
                .auto_play(false)
                .repeat(false),
            text_bound(move || format!("Calls: {}", count.get())),
        )
    });
    step(&mut s, 100);
    assert!(shows(&s, "Calls: 0"));
    click(&mut s, "recording-play");
    step(&mut s, 150);
    assert!(shows(&s, "Calls: 1"));
}

#[test]
fn chat_share_card_retains_readable_excerpt() {
    let s = mount(|| {
        chat_share_card(
            ChatShareCardProps::default()
                .title("Release notes".into())
                .excerpt("Ready to share".into())
                .size(ChatShareSize::Linkedin),
        )
    });
    assert!(shows(&s, "Ready to share"));
    assert_eq!(ChatShareSize::Linkedin.pixels(), (1200, 627));
}
