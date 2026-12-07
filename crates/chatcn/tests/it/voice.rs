#![cfg(feature = "gallery")]

use crate::support::{click, has, mount, shows};

#[test]
fn voice_session_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::voice_session::render);
    click(&mut s, "voice-session-text");
    assert!(has(&s, "voice-session-composer"));
}

#[test]
fn voice_orb_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::voice_orb::render);
    assert!(has(&s, "voice-orb"));
}

#[test]
fn waveform_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::waveform::render);
    assert!(has(&s, "waveform"));
}

#[test]
fn audio_visualizer_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::audio_visualizer::render);
    assert!(has(&s, "audio-visualizer"));
}

#[test]
fn voice_controls_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::voice_controls::render);
    assert!(shows(&s, "Cancel"));
}

#[test]
fn transcript_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::transcript::render);
    assert!(has(&s, "transcript-log"));
}

#[test]
fn audio_player_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::audio_player::render);
    click(&mut s, "audio-player-play");
    assert!(shows(&s, "Pause"));
}

#[test]
fn voice_picker_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::voice_picker::render);
    assert!(shows(&s, "River"));
}

#[test]
fn use_chatcn_audio_level_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::use_chatcn_audio_level::render);
    assert!(has(&s, "audio-level-meter"));
}

#[test]
fn voice_type_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::voice_type::render);
    assert!(has(&s, "voice-type"));
}

#[test]
fn mic_selector_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::mic_selector::render);
    assert!(has(&s, "mic-selector"));
}

#[test]
fn voice_memo_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::voice_memo::render);
    click(&mut s, "voice-memo-record");
    assert!(has(&s, "voice-memo-stop"));
}

#[test]
fn call_log_table_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::call_log_table::render);
    assert!(has(&s, "call-log-table-export"));
}

#[test]
fn voice_agent_config_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::voice_agent_config::render);
    click(&mut s, "voice-agent-config-save");
    assert!(shows(&s, "Saved"));
}

#[test]
fn human_transfer_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::human_transfer::render);
    assert!(shows(&s, "Waiting for Billing"));
}

#[test]
fn sentiment_track_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::sentiment_track::render);
    assert!(has(&s, "sentiment-track-seek"));
}

#[test]
fn call_simulator_gallery_shows_preview() {
    let s = mount(chatcn::gallery::voice::call_simulator::render);
    assert!(shows(&s, "1/1 checks passed"));
}

#[test]
fn presence_pill_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::presence_pill::render);
    click(&mut s, "presence-pill-mute");
    assert!(shows(&s, "Unmute"));
}

#[test]
fn engraved_orb_gallery_responds_to_press() {
    let mut s = mount(chatcn::gallery::voice::engraved_orb::render);
    click(&mut s, "engraved-orb-pause");
    assert!(shows(&s, "Resume"));
}
