//! Audio gallery pages.

use super::Page;

/// Gallery example for audio ab switch.
pub mod audio_ab_switch;
/// Gallery example for audio overview.
pub mod audio_overview;
/// Gallery example for audio tags.
pub mod audio_tags;
/// Gallery example for chapter waveform.
pub mod chapter_waveform;
/// Gallery example for dubbing panel.
pub mod dubbing_panel;
/// Gallery example for level meter.
pub mod level_meter;
/// Gallery example for lyrics editor.
pub mod lyrics_editor;
/// Gallery example for lyrics sync.
pub mod lyrics_sync;
/// Gallery example for multitrack timeline.
pub mod multitrack_timeline;
/// Gallery example for music composer.
pub mod music_composer;
/// Gallery example for pronunciation dictionary.
pub mod pronunciation_dictionary;
/// Gallery example for record button.
pub mod record_button;
/// Gallery example for sfx generator.
pub mod sfx_generator;
/// Gallery example for song card.
pub mod song_card;
/// Gallery example for speaker lanes.
pub mod speaker_lanes;
/// Gallery example for spectrogram.
pub mod spectrogram;
/// Gallery example for speech settings.
pub mod speech_settings;
/// Gallery example for stem mixer.
pub mod stem_mixer;
/// Gallery example for tts studio.
pub mod tts_studio;
/// Gallery example for voice clone flow.
pub mod voice_clone_flow;
/// Gallery example for voice design.
pub mod voice_design;
/// Gallery example for voice library.
pub mod voice_library;
/// Gallery example for waveform region editor.
pub mod waveform_region_editor;

/// Audio page entries.
pub const PAGES: &[Page] = &[
    Page::new(
        "pronunciation-dictionary",
        pronunciation_dictionary::render,
        pronunciation_dictionary::script,
    ),
    Page::new("lyrics-editor", lyrics_editor::render, lyrics_editor::script),
    Page::new("chapter-waveform", chapter_waveform::render, chapter_waveform::script),
    Page::new("speaker-lanes", speaker_lanes::render, speaker_lanes::script),
    Page::new("lyrics-sync", lyrics_sync::render, lyrics_sync::script),
    Page::new("dubbing-panel", dubbing_panel::render, dubbing_panel::script),
    Page::new("music-composer", music_composer::render, music_composer::script),
    Page::new("song-card", song_card::render, song_card::script),
    Page::new("stem-mixer", stem_mixer::render, stem_mixer::script),
    Page::new(
        "multitrack-timeline",
        multitrack_timeline::render,
        multitrack_timeline::script,
    ),
    Page::new(
        "waveform-region-editor",
        waveform_region_editor::render,
        waveform_region_editor::script,
    ),
    Page::new("spectrogram", spectrogram::render, spectrogram::script),
    Page::new("level-meter", level_meter::render, level_meter::script),
    Page::new("audio-ab-switch", audio_ab_switch::render, audio_ab_switch::script),
    Page::new("record-button", record_button::render, record_button::script),
    Page::new("tts-studio", tts_studio::render, tts_studio::script),
    Page::new("audio-tags", audio_tags::render, audio_tags::script),
    Page::new("voice-design", voice_design::render, voice_design::script),
    Page::new("voice-clone-flow", voice_clone_flow::render, voice_clone_flow::script),
    Page::new("voice-library", voice_library::render, voice_library::script),
    Page::new("speech-settings", speech_settings::render, speech_settings::script),
    Page::new("sfx-generator", sfx_generator::render, sfx_generator::script),
    Page::new("audio-overview", audio_overview::render, audio_overview::script),
];
