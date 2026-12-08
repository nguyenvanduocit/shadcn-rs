//! Voice 2 scenarios. This module is wired by the verifier after B32.

use crate::support::{act, click, has, mount, press, shows, step};
use chatcn::voice as m;
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

#[test]
fn stipple_orb_scenario() {
    let mut s = mount(|| m::stipple_orb(m::StippleOrbProps::default().pause_control(Some(true))));
    click(&mut s, "stipple-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "stipple-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn particle_orb_scenario() {
    let mut s = mount(|| m::particle_orb(m::ParticleOrbProps::default().pause_control(Some(true))));
    click(&mut s, "particle-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "particle-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn pixel_orb_scenario() {
    let mut s = mount(|| m::pixel_orb(m::PixelOrbProps::default().pause_control(Some(true))));
    click(&mut s, "pixel-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "pixel-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn wireframe_orb_scenario() {
    let mut s = mount(|| m::wireframe_orb(m::WireframeOrbProps::default().pause_control(Some(true))));
    click(&mut s, "wireframe-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "wireframe-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn dither_orb_scenario() {
    let mut s = mount(|| m::dither_orb(m::DitherOrbProps::default().pause_control(Some(true))));
    click(&mut s, "dither-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "dither-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn halftone_orb_scenario() {
    let mut s = mount(|| m::halftone_orb(m::HalftoneOrbProps::default().pause_control(Some(true))));
    click(&mut s, "halftone-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "halftone-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn ascii_orb_scenario() {
    let mut s = mount(|| m::ascii_orb(m::AsciiOrbProps::default().pause_control(Some(true))));
    click(&mut s, "ascii-orb-pause");
    assert!(shows(&s, "Resume"));
    click(&mut s, "ascii-orb-pause");
    assert!(shows(&s, "Pause"));
}

#[test]
fn live_captions_scenario() {
    let s = mount(|| m::live_captions(m::LiveCaptionsProps::default().status(m::CaptionStatus::Paused)));
    assert!(shows(&s, "Captions paused"));
}

#[test]
fn push_to_talk_scenario() {
    let mut s = mount(|| m::push_to_talk(m::PushToTalkProps::default()));
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(shows(&s, "Recording · 0:00"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(shows(&s, "Hold to talk"));
}

#[test]
fn mic_permission_gate_scenario() {
    let mut s = mount(|| {
        m::mic_permission_gate(
            m::MicPermissionGateProps::default()
                .on_request(|r: m::MicGateRequest| r.finish(Some(m::MicGateStatus::Granted))),
        )
    });
    click(&mut s, "mic-permission-gate-allow");
    assert!(shows(&s, "Microphone ready"));
}

#[test]
fn audio_device_test_scenario() {
    let mut s = mount(|| {
        m::audio_device_test(m::AudioDeviceTestProps::default().on_test_tone(|r: m::ToneRequest| r.finish(true)))
    });
    click(&mut s, "audio-device-test-tone");
    assert!(shows(&s, "Did you hear the tone?"));
    click(&mut s, "audio-device-test-yes");
    assert!(shows(&s, "Speaker check passed"));
}

#[test]
fn voice_widget_scenario() {
    // Under a parent: a deferred layer at the scenario's root mounts nothing (filed with the architect).
    let mut s = mount(|| gui::div().child(m::voice_widget(m::VoiceWidgetProps::default())));
    click(&mut s, "voice-widget-launcher");
    assert!(shows(&s, "I agree"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "voice-widget-panel"));
}

#[test]
fn voice_fullscreen_scenario() {
    let mut s = mount(|| gui::div().child(m::voice_fullscreen(m::VoiceFullscreenProps::default())));
    click(&mut s, "voice-fullscreen-toggle-camera");
    assert!(has(&s, "voice-fullscreen-camera"));
}

#[test]
fn camera_voice_view_scenario() {
    let s = mount(|| m::camera_voice_view(m::CameraVoiceViewProps::default().status(m::CameraVoiceStatus::Blocked)));
    assert!(shows(&s, "Allow camera access to share video."));
}

#[test]
fn call_screen_scenario() {
    let mut s = mount(|| m::call_screen(m::CallScreenProps::default().status(m::CallScreenStatus::Active)));
    click(&mut s, "call-screen-keypad");
    assert!(has(&s, "call-screen-digit"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "call-screen-digit"));
}

#[test]
fn turn_indicator_scenario() {
    let s = mount(|| m::turn_indicator(m::TurnIndicatorProps::default().speaker(m::TurnSpeaker::Both)));
    assert!(shows(&s, "Both speaking · barge-in"));
}

#[test]
fn turn_latency_bar_scenario() {
    let s = mount(|| {
        m::turn_latency_bar(m::TurnLatencyBarProps::default().turn(m::TurnLatency {
            stages: m::LatencyStages {
                llm: Some(850),
                ..m::LatencyStages::default()
            },
            ..m::TurnLatency::default()
        }))
    });
    assert!(shows(&s, "850 ms · over budget"));
}

#[test]
fn call_detail_scenario() {
    let s = mount(|| m::call_detail(m::CallDetailProps::default().recording(m::CallRecording::Unavailable)));
    assert!(shows(
        &s,
        "The recording is unavailable. You can still review the transcript."
    ));
    assert!(shows(&s, "No speech in this call"));
}

#[test]
fn permission_gate_ignores_an_old_reply_after_controlled_state_changes() {
    let state_slot = Rc::new(OnceCell::new());
    let saved = state_slot.clone();
    let request_slot = Rc::new(OnceCell::new());
    let held = request_slot.clone();
    let mut s = mount(move || {
        gui::once::component(move || {
            let status = gui::Signal::new(Some(m::MicGateStatus::Prompt));
            saved.get_or_init(|| status);
            m::mic_permission_gate(m::MicPermissionGateProps::default().status(status).on_request(
                move |request: m::MicGateRequest| {
                    held.get_or_init(|| request);
                },
            ))
        })
    });
    click(&mut s, "mic-permission-gate-allow");
    if let Some(status) = state_slot.get() {
        act(&mut s, || status.set(Some(m::MicGateStatus::Denied)));
    }
    if let Some(request) = request_slot.get() {
        act(&mut s, || request.finish(Some(m::MicGateStatus::Granted)));
    }
    assert!(shows(&s, "Microphone access was denied."));
    assert!(!shows(&s, "Microphone ready"));
}

#[test]
fn permission_gate_reports_a_controlled_reply_once() {
    let reports = Rc::new(Cell::new(0));
    let recorded = reports.clone();
    let mut s = mount(move || {
        let status = gui::Signal::new(Some(m::MicGateStatus::Prompt));
        m::mic_permission_gate(
            m::MicPermissionGateProps::default()
                .status(status)
                .on_request(gui::Callback::new(|request: m::MicGateRequest| {
                    request.finish(Some(m::MicGateStatus::Granted));
                }))
                .on_status_change(gui::Callback::new(move |outcome| {
                    if outcome == m::MicGateStatus::Granted {
                        recorded.set(recorded.get() + 1);
                    }
                    status.set(Some(outcome));
                })),
        )
    });
    click(&mut s, "mic-permission-gate-allow");
    assert_eq!(reports.get(), 1);
}

#[test]
fn push_to_talk_sends_once_when_hold_reaches_its_limit() {
    let count = Rc::new(Cell::new(0_u32));
    let out = count.clone();
    let mut s = mount(move || {
        m::push_to_talk(
            m::PushToTalkProps::default()
                .min_duration(80)
                .max_duration(180)
                .on_send(move |elapsed| {
                    assert_eq!(elapsed, 180);
                    out.set(out.get().saturating_add(1));
                }),
        )
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 179);
    assert_eq!(count.get(), 0);
    step(&mut s, 2);
    assert_eq!(count.get(), 1);
    step(&mut s, 500);
    assert_eq!(count.get(), 1);
}

#[test]
fn call_detail_keyboard_seek_clamps_to_the_call_duration() {
    let time = Rc::new(Cell::new(0));
    let reported = time.clone();
    let mut s = mount(move || {
        m::call_detail(
            m::CallDetailProps::default()
                .duration(3200)
                .on_time_change(move |time| reported.set(time)),
        )
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(time.get(), 3200);
}

#[test]
fn turn_latency_distinguishes_pending_from_a_fast_completed_turn() {
    let s = mount(|| {
        m::turn_latency_chart(m::TurnLatencyChartProps::default().turns(vec![
            m::TurnLatency {
                id: "pending".to_owned(),
                status: m::LatencyStatus::Pending,
                ..m::TurnLatency::default()
            },
            m::TurnLatency {
                id: "complete".to_owned(),
                stages: m::LatencyStages {
                    llm: Some(320),
                    ..m::LatencyStages::default()
                },
                ..m::TurnLatency::default()
            },
        ]))
    });
    assert!(shows(&s, "p50 320 ms · p90 320 ms"));
    assert!(shows(&s, "In progress"));
}

#[test]
fn turn_timeline_reports_the_intersection_of_both_speakers() {
    let event = Rc::new(OnceCell::new());
    let reported = event.clone();
    let mut s = mount(move || {
        m::turn_timeline(
            m::TurnTimelineProps::default()
                .duration(6000)
                .turns(vec![
                    m::VoiceTurn {
                        id: "a".to_owned(),
                        speaker: m::TurnSpeaker::Agent,
                        start: 1000,
                        end: Some(4800),
                    },
                    m::VoiceTurn {
                        id: "u".to_owned(),
                        speaker: m::TurnSpeaker::User,
                        start: 3200,
                        end: None,
                    },
                ])
                .on_select_barge_in(move |event: m::BargeIn| {
                    reported.get_or_init(|| event);
                }),
        )
    });
    click(&mut s, "turn-timeline-barge-in");
    assert_eq!(event.get().map(|event| (event.start, event.end)), Some((3200, 4800)));
}
