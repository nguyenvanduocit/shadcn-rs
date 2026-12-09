Status: CODED

# CHATCN-B34 Audio

All 23 B34 rows have an Audio implementation, a gallery page and an integration scenario in the new Audio test module. This is a code-only handoff. Cargo and tests were not run.

## Wiring

Add these declarations to `crates/chatcn/src/audio/mod.rs`.

```rust
mod pronunciation_dictionary;
pub use pronunciation_dictionary::{pronunciation_dictionary, PronunciationDictionaryProps, PronunciationKind, PronunciationRule};
mod lyrics_editor;
pub use lyrics_editor::{lyrics_editor, LyricsEditorProps, LyricsSectionKind, LyricsSection, estimate_lyric_syllables};
mod chapter_waveform;
pub use chapter_waveform::{chapter_waveform, ChapterWaveformProps, ChapterWaveformChapter};
mod speaker_lanes;
pub use speaker_lanes::{speaker_lanes, SpeakerLanesProps, SpeakerLane, SpeakerLaneSegment};
mod lyrics_sync;
pub use lyrics_sync::{lyrics_sync, LyricsSyncProps, LyricsSyncWord, LyricsSyncLine};
mod dubbing_panel;
pub use dubbing_panel::{dubbing_panel, DubbingPanelProps, DubLanguage, DubSpeaker, DubLine, DubTrack};
mod music_composer;
pub use music_composer::{music_composer, MusicComposerProps, MusicParams};
mod song_card;
pub use song_card::{song_card, SongCardProps, AudioStatus, AudioTake, SongCardLayout};
mod stem_mixer;
pub use stem_mixer::{stem_mixer, StemMixerProps, Stem, StemChannel, StemMix, stem_gain};
mod multitrack_timeline;
pub use multitrack_timeline::{multitrack_timeline, MultitrackTimelineProps, TimelineTrack, TimelineClip, TimelineGrid, TimelineLoop};
mod waveform_region_editor;
pub use waveform_region_editor::{waveform_region_editor, WaveformRegionEditorProps, WaveRegion};
mod spectrogram;
pub use spectrogram::{spectrogram, SpectrogramProps};
mod level_meter;
pub use level_meter::{level_meter, LevelMeterProps, LevelMeterOrientation, level_meter_db};
mod audio_ab_switch;
pub use audio_ab_switch::{audio_ab_switch, AudioAbSwitchProps, AudioAbTake, AudioAbChoice};
mod record_button;
pub use record_button::{record_button, RecordButtonProps};
mod tts_studio;
pub use tts_studio::{tts_studio, TtsStudioProps, StudioTake, StudioParagraph, StudioRequest, studio_sentence_at};
mod audio_tags;
pub use audio_tags::{audio_tags, AudioTagsProps, AudioTagInfo, AudioTagsSize, AudioScriptPart, parse_script, strip_tags, tag_query_at, audio_tag_text};
mod voice_design;
pub use voice_design::{voice_design, VoiceDesignProps, VoiceDesignPreview, VoiceDesignRequest, VoiceDesignStatus};
mod voice_clone_flow;
pub use voice_clone_flow::{voice_clone_flow, VoiceCloneFlowProps, CloneSampleAnalysis, CloneSample, VoiceCloneStep, VoiceCloneRequest};
mod voice_library;
pub use voice_library::{voice_library, VoiceLibraryProps, SpeechVoice, VoiceLibraryFilters};
mod speech_settings;
pub use speech_settings::{speech_settings, SpeechSettingsProps, SpeechValues, SpeechPreset, SpeechSettingKey};
mod sfx_generator;
pub use sfx_generator::{sfx_generator, SfxGeneratorProps, SfxVariation};
mod audio_overview;
pub use audio_overview::{audio_overview, AudioOverviewProps, OverviewHost, OverviewSource, OverviewTurn, AudioOverviewStatus, OverviewQuestion, OverviewAnswer, OverviewTransport};
```

`crates/chatcn/src/gallery/audio/mod.rs` is new and already contains all 23 `Page::new` entries in batch order. Add this declaration and this entry to `crates/chatcn/src/gallery/mod.rs`.

```rust
pub mod audio;

// Inside PAGES
Category {
    title: "Audio",
    pages: audio::PAGES,
},
```

Add `mod audio;` to `crates/chatcn/tests/it/main.rs`.

## Files and coverage

Each row names its source and gallery file relative to `crates/chatcn/src/audio/` and `crates/chatcn/src/gallery/audio/` respectively. Scenario names refer to `crates/chatcn/tests/it/audio.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `pronunciation_dictionary.rs` | `pronunciation_dictionary`, `PronunciationDictionaryProps`, `PronunciationKind`, `PronunciationRule` | `pronunciation_dictionary_renders_fixture` |
| `lyrics_editor.rs` | `lyrics_editor`, `LyricsEditorProps`, `LyricsSectionKind`, `LyricsSection`, `estimate_lyric_syllables` | `lyrics_editor_renders_fixture` |
| `chapter_waveform.rs` | `chapter_waveform`, `ChapterWaveformProps`, `ChapterWaveformChapter` | `chapter_waveform_renders_fixture` |
| `speaker_lanes.rs` | `speaker_lanes`, `SpeakerLanesProps`, `SpeakerLane`, `SpeakerLaneSegment` | `speaker_lanes_renders_fixture` |
| `lyrics_sync.rs` | `lyrics_sync`, `LyricsSyncProps`, `LyricsSyncWord`, `LyricsSyncLine` | `lyrics_sync_renders_fixture` |
| `dubbing_panel.rs` | `dubbing_panel`, `DubbingPanelProps`, `DubLanguage`, `DubSpeaker`, `DubLine`, `DubTrack` | `dubbing_panel_renders_fixture` |
| `music_composer.rs` | `music_composer`, `MusicComposerProps`, `MusicParams` | `music_composer_renders_fixture` |
| `song_card.rs` | `song_card`, `SongCardProps`, `AudioStatus`, `AudioTake`, `SongCardLayout` | `song_card_renders_fixture` |
| `stem_mixer.rs` | `stem_mixer`, `StemMixerProps`, `Stem`, `StemChannel`, `StemMix`, `stem_gain` | `stem_mixer_renders_fixture` |
| `multitrack_timeline.rs` | `multitrack_timeline`, `MultitrackTimelineProps`, `TimelineTrack`, `TimelineClip`, `TimelineGrid`, `TimelineLoop` | `multitrack_timeline_renders_fixture` |
| `waveform_region_editor.rs` | `waveform_region_editor`, `WaveformRegionEditorProps`, `WaveRegion` | `waveform_region_editor_renders_fixture` |
| `spectrogram.rs` | `spectrogram`, `SpectrogramProps` | `spectrogram_renders_fixture` |
| `level_meter.rs` | `level_meter`, `LevelMeterProps`, `LevelMeterOrientation`, `level_meter_db` | `level_meter_renders_fixture` |
| `audio_ab_switch.rs` | `audio_ab_switch`, `AudioAbSwitchProps`, `AudioAbTake`, `AudioAbChoice` | `audio_ab_switch_renders_fixture` |
| `record_button.rs` | `record_button`, `RecordButtonProps` | `record_button_renders_ready_state` |
| `tts_studio.rs` | `tts_studio`, `TtsStudioProps`, `StudioTake`, `StudioParagraph`, `StudioRequest`, `studio_sentence_at` | `tts_studio_renders_fixture` |
| `audio_tags.rs` | `audio_tags`, `AudioTagsProps`, `AudioTagInfo`, `AudioTagsSize`, `AudioScriptPart`, `parse_script`, `strip_tags`, `tag_query_at`, `audio_tag_text` | `audio_tags_renders_fixture` |
| `voice_design.rs` | `voice_design`, `VoiceDesignProps`, `VoiceDesignPreview`, `VoiceDesignRequest`, `VoiceDesignStatus` | `voice_design_renders_fixture` |
| `voice_clone_flow.rs` | `voice_clone_flow`, `VoiceCloneFlowProps`, `CloneSampleAnalysis`, `CloneSample`, `VoiceCloneStep`, `VoiceCloneRequest` | `voice_clone_flow_renders_fixture` |
| `voice_library.rs` | `voice_library`, `VoiceLibraryProps`, `SpeechVoice`, `VoiceLibraryFilters` | `voice_library_renders_fixture` |
| `speech_settings.rs` | `speech_settings`, `SpeechSettingsProps`, `SpeechValues`, `SpeechPreset`, `SpeechSettingKey` | `speech_settings_renders_fixture` |
| `sfx_generator.rs` | `sfx_generator`, `SfxGeneratorProps`, `SfxVariation` | `sfx_generator_renders_fixture` |
| `audio_overview.rs` | `audio_overview`, `AudioOverviewProps`, `OverviewHost`, `OverviewSource`, `OverviewTurn`, `AudioOverviewStatus`, `OverviewQuestion`, `OverviewAnswer`, `OverviewTransport` | `audio_overview_renders_fixture` |

Additional scenarios cover recorder timing, clip reset, keyboard A/B selection, cue and sentence parsing, mixer gain, duration shrinkage, live duplicate detection, controlled playhead changes, callback replacement, switching between Generate and Stop, and an overview turn arriving on a stream.

## Engine gaps

- Audio playback and transport are typed host events for Chapter Waveform, Speaker Lanes, Lyrics Sync, Dubbing Panel, Song Card, Stem Mixer, Multitrack Timeline, Waveform Region Editor, A/B Switch, Record Button, TTS Studio, Voice Design, Voice Clone Flow, Voice Library, SFX Generator and Audio Overview. Sample-accurate stem sync, gain ramps, crossfades, region splices, and interruption playback require the host mixer.
- Record Button and Voice Clone Flow need host capture, permission and upload integration. Voice Clone Flow takes host sample analysis with levels, noise, clipping and speech time.
- Spectrogram consumes timestamp-ordered columns of dB bins. Decoding, Hann-window FFT analysis, the live sampling cadence and visibility suspension belong to its audio producer.

## Verification notes

- Fixtures cover representative render states. Browser-frame parity and the plain and cold scenario runs remain unverified.
- Check callback and typed binding signatures at the first compilation. The overview gallery feeds its captions from a scripted stream. The other pages use deterministic typed audio fixtures.
- Visual and interaction parity needs follow-through. Localized label overrides, inline rather than adjacent audio-tag chip paint, some listbox focus and timing details, and some of the documented enter and exit treatments are incomplete. The component and gallery APIs model host audio and generation explicitly, so the verifier can exercise those states without an audio device.

## Self-check

- Corrected Audio Tags to pass a boolean to `Styled::flex_wrap` and removed unused imports from Music Composer, Stem Mixer and TTS Studio.
- Checked the shared input and slider adapters against shadcn, the keyed and windowed row contracts against gui, and the scenario imports against `tests/it/support`.
- Scoped rustfmt and the export and scenario name checks passed. No Cargo command or scenario was run. Compile, runtime and frame verification remain with the verifier.
