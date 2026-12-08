//! Voice gallery pages.
use super::Page;
/// Preview for audio player.
pub mod audio_player;
/// Preview for audio visualizer.
pub mod audio_visualizer;
/// Preview for call log table.
pub mod call_log_table;
/// Preview for call simulator.
pub mod call_simulator;
/// Preview for engraved orb.
pub mod engraved_orb;
/// Preview for human transfer.
pub mod human_transfer;
/// Preview for mic selector.
pub mod mic_selector;
/// Preview for presence pill.
pub mod presence_pill;
/// Preview for sentiment track.
pub mod sentiment_track;
/// Preview for transcript.
pub mod transcript;
/// Preview for use chatcn audio level.
pub mod use_chatcn_audio_level;
/// Preview for voice agent config.
pub mod voice_agent_config;
/// Preview for voice controls.
pub mod voice_controls;
/// Preview for voice memo.
pub mod voice_memo;
/// Preview for voice orb.
pub mod voice_orb;
/// Preview for voice picker.
pub mod voice_picker;
/// Preview for voice session.
pub mod voice_session;
/// Preview for voice type.
pub mod voice_type;
/// Preview for waveform.
pub mod waveform;

pub mod ascii_orb;
pub mod audio_device_test;
pub mod call_detail;
pub mod call_screen;
pub mod camera_voice_view;
pub mod dither_orb;
pub mod halftone_orb;
pub mod live_captions;
pub mod mic_permission_gate;
pub mod particle_orb;
pub mod pixel_orb;
pub mod push_to_talk;
pub mod stipple_orb;
pub mod turn_indicator;
pub mod turn_latency_bar;
pub mod voice_fullscreen;
pub mod voice_widget;
pub mod wireframe_orb;

/// Voice gallery entries.
pub const PAGES: &[Page] = &[
    Page::new("voice-session", voice_session::render, voice_session::script),
    Page::new("voice-orb", voice_orb::render, voice_orb::script),
    Page::new("waveform", waveform::render, waveform::script),
    Page::new("audio-visualizer", audio_visualizer::render, audio_visualizer::script),
    Page::new("voice-controls", voice_controls::render, voice_controls::script),
    Page::new("transcript", transcript::render, transcript::script),
    Page::new("audio-player", audio_player::render, audio_player::script),
    Page::new("voice-picker", voice_picker::render, voice_picker::script),
    Page::new(
        "use-chatcn-audio-level",
        use_chatcn_audio_level::render,
        use_chatcn_audio_level::script,
    ),
    Page::new("voice-type", voice_type::render, voice_type::script),
    Page::new("mic-selector", mic_selector::render, mic_selector::script),
    Page::new("voice-memo", voice_memo::render, voice_memo::script),
    Page::new("call-log-table", call_log_table::render, call_log_table::script),
    Page::new(
        "voice-agent-config",
        voice_agent_config::render,
        voice_agent_config::script,
    ),
    Page::new("human-transfer", human_transfer::render, human_transfer::script),
    Page::new("sentiment-track", sentiment_track::render, sentiment_track::script),
    Page::new("call-simulator", call_simulator::render, call_simulator::script),
    Page::new("presence-pill", presence_pill::render, presence_pill::script),
    Page::new("engraved-orb", engraved_orb::render, engraved_orb::script),
    Page::new("stipple-orb", stipple_orb::render, stipple_orb::script),
    Page::new("live-captions", live_captions::render, live_captions::script),
    Page::new("voice-widget", voice_widget::render, voice_widget::script),
    Page::new(
        "camera-voice-view",
        camera_voice_view::render,
        camera_voice_view::script,
    ),
    Page::new("turn-latency-bar", turn_latency_bar::render, turn_latency_bar::script),
    Page::new("call-detail", call_detail::render, call_detail::script),
    Page::new(
        "mic-permission-gate",
        mic_permission_gate::render,
        mic_permission_gate::script,
    ),
    Page::new(
        "audio-device-test",
        audio_device_test::render,
        audio_device_test::script,
    ),
    Page::new("particle-orb", particle_orb::render, particle_orb::script),
    Page::new("pixel-orb", pixel_orb::render, pixel_orb::script),
    Page::new("wireframe-orb", wireframe_orb::render, wireframe_orb::script),
    Page::new("voice-fullscreen", voice_fullscreen::render, voice_fullscreen::script),
    Page::new("call-screen", call_screen::render, call_screen::script),
    Page::new("push-to-talk", push_to_talk::render, push_to_talk::script),
    Page::new("turn-indicator", turn_indicator::render, turn_indicator::script),
    Page::new("dither-orb", dither_orb::render, dither_orb::script),
    Page::new("halftone-orb", halftone_orb::render, halftone_orb::script),
    Page::new("ascii-orb", ascii_orb::render, ascii_orb::script),
];
