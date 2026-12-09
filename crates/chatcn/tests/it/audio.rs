//! Audio component scenarios.

use chatcn::audio::*;

use crate::support::{click, has, mount, press, shows, step, texts};

#[test]
fn pronunciation_dictionary_renders_fixture() {
    let s = mount(|| {
        pronunciation_dictionary(PronunciationDictionaryProps::default().rules(vec![PronunciationRule {
            id: "harbor".into(),
            word: "harbour".into(),
            kind: PronunciationKind::Phoneme,
            value: "hɑːbə".into(),
        }]))
    });
    assert!(has(&s, "pronunciation-dictionary"));
    assert!(texts(&s).iter().any(|text| text.contains("Wrap IPA in slashes")));
}

#[test]
fn lyrics_editor_renders_fixture() {
    let s = mount(|| {
        lyrics_editor(LyricsEditorProps::default().sections(vec![LyricsSection {
            id: "verse".into(),
            kind: LyricsSectionKind::Verse,
            lines: vec!["Light on the water".into(), "Home on the tide".into()],
        }]))
    });
    assert!(has(&s, "lyrics-editor"));
    assert!(texts(&s).iter().any(|text| text.contains("Verse 1")));
}

#[test]
fn chapter_waveform_renders_fixture() {
    let s = mount(|| {
        chapter_waveform(
            ChapterWaveformProps::default()
                .duration(60.0)
                .current_time(20.0)
                .peaks(vec![0.1, 0.4, 0.6, 0.2, 0.9, 0.3, 0.7, 0.5])
                .chapters(vec![
                    ChapterWaveformChapter {
                        start: 0.0,
                        title: "Opening".into(),
                    },
                    ChapterWaveformChapter {
                        start: 15.0,
                        title: "The harbor".into(),
                    },
                ]),
        )
    });
    assert!(has(&s, "chapter-waveform"));
    assert!(texts(&s).iter().any(|text| text.contains("The harbor")));
}

#[test]
fn speaker_lanes_renders_fixture() {
    let s = mount(|| {
        speaker_lanes(
            SpeakerLanesProps::default()
                .speakers(vec![SpeakerLane {
                    id: "ana".into(),
                    name: "Ana".into(),
                }])
                .segments(vec![SpeakerLaneSegment {
                    id: "opening".into(),
                    speaker: "ana".into(),
                    start: 0.0,
                    end: 5.0,
                    text: Some("Welcome aboard".into()),
                }])
                .duration(20.0),
        )
    });
    assert!(has(&s, "speaker-lanes"));
    assert!(texts(&s).iter().any(|text| text.contains("Welcome aboard")));
}

#[test]
fn lyrics_sync_renders_fixture() {
    let s = mount(|| {
        lyrics_sync(LyricsSyncProps::default().current_time(2.0).lines(vec![LyricsSyncLine {
            start: 1.0,
            end: 4.0,
            text: "Home before the rain".into(),
            ..Default::default()
        }]))
    });
    assert!(has(&s, "lyrics-sync"));
    assert!(texts(&s).iter().any(|text| text.contains("Home before the rain")));
}

#[test]
fn dubbing_panel_renders_fixture() {
    let s = mount(|| {
        dubbing_panel(
            DubbingPanelProps::default()
                .source_language(DubLanguage {
                    code: "en".into(),
                    label: "English".into(),
                    rtl: false,
                })
                .target_language(DubLanguage {
                    code: "es".into(),
                    label: "Spanish".into(),
                    rtl: false,
                })
                .lines(vec![DubLine {
                    id: "ferry".into(),
                    source: "The ferry is leaving".into(),
                    target: "Sale el ferry".into(),
                    end: 2.0,
                    ..Default::default()
                }])
                .duration(10.0),
        )
    });
    assert!(has(&s, "dubbing-panel"));
    assert!(texts(&s).iter().any(|text| text.contains("English → Spanish")));
}

#[test]
fn music_composer_renders_fixture() {
    let s = mount(|| {
        music_composer(
            MusicComposerProps::default()
                .value(gui::Bind::default_value("A quiet harbor at dusk".into()))
                .genres(vec!["Jazz".into(), "Ambient".into()])
                .moods(vec!["Warm".into(), "Reflective".into()])
                .on_compose(|_| {}),
        )
    });
    assert!(has(&s, "music-composer"));
    assert!(texts(&s).iter().any(|text| text.contains("Tempo: Auto")));
}

#[test]
fn song_card_renders_fixture() {
    let s = mount(|| {
        song_card(
            SongCardProps::default()
                .title("Harbor lights".into())
                .tags(vec!["Lo-fi".into(), "92 bpm".into()])
                .takes(vec![AudioTake {
                    id: "a".into(),
                    label: "Take A".into(),
                    duration: 72.0,
                    peaks: vec![0.1, 0.6, 0.2, 0.8],
                    ..Default::default()
                }]),
        )
    });
    assert!(has(&s, "song-card"));
    assert!(texts(&s).iter().any(|text| text.contains("Harbor lights")));
}

#[test]
fn stem_mixer_renders_fixture() {
    let s = mount(|| {
        stem_mixer(StemMixerProps::default().stems(vec![Stem {
            id: "bass".into(),
            name: "Bass".into(),
            detail: "Electric".into(),
            level: 0.42,
            ..Default::default()
        }]))
    });
    assert!(has(&s, "stem-mixer"));
    assert!(texts(&s).iter().any(|text| text.contains("Bass · Electric")));
}

#[test]
fn multitrack_timeline_renders_fixture() {
    let s = mount(|| {
        multitrack_timeline(
            MultitrackTimelineProps::default()
                .tracks(vec![TimelineTrack {
                    id: "bass".into(),
                    name: "Bass".into(),
                }])
                .clips(gui::Bind::default_value(vec![TimelineClip {
                    id: "riff".into(),
                    track: "bass".into(),
                    name: "Bassline".into(),
                    start: 2.0,
                    duration: 8.0,
                    ..Default::default()
                }])),
        )
    });
    assert!(has(&s, "multitrack-timeline"));
    assert!(texts(&s).iter().any(|text| text.contains("Bassline")));
}

#[test]
fn waveform_region_editor_renders_fixture() {
    let s = mount(|| {
        waveform_region_editor(
            WaveformRegionEditorProps::default()
                .duration(30.0)
                .peaks(vec![0.5, 0.9, 0.3, 0.8])
                .region(gui::Bind::default_value(Some(WaveRegion { start: 6.0, end: 10.0 }))),
        )
    });
    assert!(has(&s, "waveform-region-editor"));
    assert!(texts(&s).iter().any(|text| text.contains("Region 6.0 to 10.0")));
}

#[test]
fn spectrogram_renders_fixture() {
    let s = mount(|| {
        spectrogram(
            SpectrogramProps::default().duration(12.0).columns(
                (0..70)
                    .map(|x| {
                        (0..40)
                            .map(|y| -95.0 + f32::from(u16::try_from((x * y + y * 7) % 65).unwrap_or(0)))
                            .collect()
                    })
                    .collect(),
            ),
        )
    });
    assert!(has(&s, "spectrogram"));
    assert!(texts(&s).iter().any(|text| text.contains("30 Hz – 16000 Hz")));
}

#[test]
fn level_meter_renders_fixture() {
    let s = mount(|| level_meter(LevelMeterProps::default().level(vec![1.0, 0.32]).scale(true)));
    assert!(has(&s, "level-meter"));
    assert!(texts(&s).iter().any(|text| text.contains("Clear clip")));
}

#[test]
fn audio_ab_switch_renders_fixture() {
    let s = mount(|| {
        audio_ab_switch(
            AudioAbSwitchProps::default()
                .a(AudioAbTake {
                    label: "A".into(),
                    note: "Dry mix".into(),
                    duration: 12.0,
                    peaks: vec![0.3, 0.8, 0.25],
                    ..Default::default()
                })
                .b(AudioAbTake {
                    label: "B".into(),
                    note: "Room mix".into(),
                    duration: 12.0,
                    peaks: vec![0.6, 0.25, 0.7],
                    ..Default::default()
                }),
        )
    });
    assert!(has(&s, "audio-ab-switch"));
    assert!(texts(&s).iter().any(|text| text.contains("Dry mix")));
}

#[test]
fn record_button_renders_ready_state() {
    let s = mount(|| {
        record_button(
            RecordButtonProps::default()
                .on_start(|()| {})
                .on_stop(|()| {})
                .count_in(3),
        )
    });
    assert!(has(&s, "record-button"));
    assert!(texts(&s).iter().any(|text| text.contains("Ready to record")));
}

#[test]
fn tts_studio_renders_fixture() {
    let s = mount(|| {
        tts_studio(
            TtsStudioProps::default()
                .voices(vec![SpeechVoice {
                    id: "narrator".into(),
                    name: "Narrator".into(),
                    ..Default::default()
                }])
                .paragraphs(gui::Bind::default_value(vec![StudioParagraph {
                    id: "opening".into(),
                    voice_id: "narrator".into(),
                    text: "The sun rose over the harbor.".into(),
                    ..Default::default()
                }])),
        )
    });
    assert!(has(&s, "tts-studio"));
    assert!(texts(&s).iter().any(|text| text.contains("Not generated")));
}

#[test]
fn audio_tags_renders_fixture() {
    let s = mount(|| {
        audio_tags(AudioTagsProps::default().value(gui::Bind::default_value(
            "Come closer. [whispers] I have a secret.".into(),
        )))
    });
    assert!(has(&s, "audio-tags"));
    assert!(texts(&s).iter().any(|text| text.contains("[whispers]")));
}

#[test]
fn voice_design_renders_fixture() {
    let s = mount(|| {
        voice_design(
            VoiceDesignProps::default()
                .description(gui::Bind::default_value("Warm, patient and a little breathy".into()))
                .previews(vec![VoiceDesignPreview {
                    take: AudioTake {
                        id: "a".into(),
                        label: "A".into(),
                        peaks: vec![0.2, 0.8, 0.3],
                        ..Default::default()
                    },
                    notes: "Soft delivery".into(),
                }]),
        )
    });
    assert!(has(&s, "voice-design"));
    assert!(texts(&s).iter().any(|text| text.contains("Soft delivery")));
}

#[test]
fn voice_clone_flow_renders_fixture() {
    let s = mount(|| {
        voice_clone_flow(
            VoiceCloneFlowProps::default().samples(gui::Bind::default_value(vec![CloneSample {
                id: "one".into(),
                name: "Kitchen.wav".into(),
                analysis: Some(CloneSampleAnalysis {
                    speech_seconds: 22.0,
                    noise_floor_db: Some(-28.0),
                    ..Default::default()
                }),
                ..Default::default()
            }])),
        )
    });
    assert!(has(&s, "voice-clone-flow"));
    assert!(texts(&s).iter().any(|text| text.contains("22 s recorded")));
}

#[test]
fn voice_library_renders_fixture() {
    let s = mount(|| {
        voice_library(VoiceLibraryProps::default().voices(vec![SpeechVoice {
            id: "orla".into(),
            name: "Orla".into(),
            accent: "Irish".into(),
            description: "Warm narration".into(),
            peaks: vec![0.6, 0.2, 0.8],
            ..Default::default()
        }]))
    });
    assert!(has(&s, "voice-library"));
    assert!(texts(&s).iter().any(|text| text.contains("Warm narration")));
}

#[test]
fn speech_settings_renders_fixture() {
    let s = mount(|| {
        speech_settings(
            SpeechSettingsProps::default().value(gui::Bind::default_value(SpeechValues {
                style: 0.85,
                stability: 0.25,
                ..SpeechValues::default()
            })),
        )
    });
    assert!(has(&s, "speech-settings"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("High style and low stability"))
    );
}

#[test]
fn sfx_generator_renders_fixture() {
    let s = mount(|| {
        sfx_generator(
            SfxGeneratorProps::default()
                .value(gui::Bind::default_value("Wind under a door".into()))
                .suggestions(vec!["Rain on a roof".into()])
                .variations(vec![SfxVariation {
                    take: AudioTake {
                        id: "a".into(),
                        label: "Variation 1".into(),
                        duration: 5.0,
                        peaks: vec![0.2, 0.4, 0.1],
                        ..Default::default()
                    },
                    status: AudioStatus::Ready,
                }]),
        )
    });
    assert!(has(&s, "sfx-generator"));
    assert!(texts(&s).iter().any(|text| text.contains("1 variations")));
}

#[test]
fn audio_overview_renders_fixture() {
    let s = mount(|| {
        audio_overview(
            AudioOverviewProps::default()
                .hosts(vec![OverviewHost {
                    id: "ina".into(),
                    name: "Ina".into(),
                }])
                .sources(vec![OverviewSource {
                    id: "f".into(),
                    title: "Harbor report".into(),
                }])
                .turns(vec![OverviewTurn {
                    id: "intro".into(),
                    speaker: "ina".into(),
                    text: "Here is what we found.".into(),
                    start: 0.0,
                    end: 5.0,
                }]),
        )
    });
    assert!(has(&s, "audio-overview"));
    assert!(texts(&s).iter().any(|text| text.contains("Here is what we found.")));
}

#[test]
fn record_button_count_in_and_max_length_stop() {
    let mut s = mount(|| {
        record_button(
            RecordButtonProps::default()
                .count_in(2)
                .count_seconds(0.25)
                .max_seconds(1.0)
                .on_start(|()| {})
                .on_stop(|()| {}),
        )
    });
    click(&mut s, "record-button-main");
    assert!(shows(&s, "Starting in 2"));
    step(&mut s, 250);
    assert!(shows(&s, "Starting in 1"));
    step(&mut s, 250);
    assert!(shows(&s, "Recording"));
    step(&mut s, 1_000);
    assert!(shows(&s, "Review take"));
}

#[test]
fn level_meter_clear_clip_latch() {
    let mut s = mount(|| level_meter(LevelMeterProps::default().level(vec![1.0])));
    assert!(shows(&s, "Clear clip"));
    click(&mut s, "level-meter-clip");
    assert!(shows(&s, "No clip"));
}

#[test]
fn audio_ab_switch_changes_active_take() {
    let mut s = mount(|| {
        audio_ab_switch(
            AudioAbSwitchProps::default()
                .a(AudioAbTake {
                    label: "A".into(),
                    ..Default::default()
                })
                .b(AudioAbTake {
                    label: "B".into(),
                    ..Default::default()
                }),
        )
    });
    assert!(texts(&s).iter().any(|t| t.starts_with("Hearing A")));
    click(&mut s, "audio-ab-switch-take");
    press(&mut s, gui::NamedKey::ArrowRight);
    assert!(texts(&s).iter().any(|t| t.starts_with("Hearing B")));
}

#[test]
fn audio_tags_parser_keeps_unfinished_and_literal_text() {
    assert_eq!(
        parse_script("Go [whispers] café [unfinished"),
        vec![
            AudioScriptPart::Text("Go ".into()),
            AudioScriptPart::Tag("whispers".into()),
            AudioScriptPart::Text(" café [unfinished".into()),
        ]
    );
    assert_eq!(tag_query_at("é [wh", "é [wh".len()), Some((3, "wh")));
    assert_eq!(tag_query_at("é [wh", 1), None);
    assert_eq!(strip_tags("First [pause] second"), "First  second");
}

#[test]
fn studio_sentence_range_keeps_utf8_boundaries() {
    let text = "Hello. Café at dawn!";
    let range = studio_sentence_at(text, 10).expect("a sentence at the caret");
    assert_eq!(text.get(range), Some("Café at dawn!"));
    assert_eq!(studio_sentence_at(text, 10_usize.saturating_add(1)), None);
}

#[test]
fn stem_gain_applies_solo_and_mute_before_volume() {
    let mut mix = StemMix::from([
        (
            "bass".into(),
            StemChannel {
                volume: 0.75,
                solo: true,
                muted: false,
            },
        ),
        ("drums".into(), StemChannel::default()),
    ]);
    assert_eq!(stem_gain(&mix, "bass"), 0.75);
    assert_eq!(stem_gain(&mix, "drums"), 0.0);
    if let Some(bass) = mix.get_mut("bass") {
        bass.muted = true;
    }
    assert_eq!(stem_gain(&mix, "bass"), 0.0);
}

#[test]
fn waveform_region_editor_reclamps_both_handles_when_duration_shrinks() {
    let duration = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = duration.clone();
    let mut s = mount(move || {
        let local = gui::Signal::new(12.0_f32);
        hand.get_or_init(|| local);
        let region = gui::Bind::default_value(Some(WaveRegion { start: 8.0, end: 11.0 }));
        waveform_region_editor(move || {
            WaveformRegionEditorProps::default()
                .duration(local.get())
                .region(region.clone())
        })
    });
    assert!(shows(&s, "Region 8.0 to 11.0 s"));
    let local = *duration.get().expect("duration signal");
    crate::support::act(&mut s, || local.set(4.0));
    assert!(shows(&s, "Region 3.0 to 4.0 s"));
}

#[test]
fn pronunciation_dictionary_flags_duplicate_after_live_update() {
    let rules = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = rules.clone();
    let mut s = mount(move || {
        let local = gui::Signal::new(vec![PronunciationRule {
            id: "first".into(),
            word: "Harbor".into(),
            value: "Harbour".into(),
            ..Default::default()
        }]);
        hand.get_or_init(|| local);
        pronunciation_dictionary(move || PronunciationDictionaryProps::default().rules(local.get()))
    });
    let local = *rules.get().expect("pronunciation rules");
    crate::support::act(&mut s, || {
        local.update(|rules| {
            rules.push(PronunciationRule {
                id: "second".into(),
                word: "harbor".into(),
                value: "harbour".into(),
                ..Default::default()
            })
        })
    });
    assert!(shows(&s, "Duplicate of rule 1"));
}

#[test]
fn lyrics_sync_updates_caption_from_controlled_playhead() {
    let position = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = position.clone();
    let mut s = mount(move || {
        let at = gui::Signal::new(0.0_f32);
        hand.get_or_init(|| at);
        lyrics_sync(move || {
            LyricsSyncProps::default()
                .current_time(at.get())
                .lines(vec![LyricsSyncLine {
                    start: 1.0,
                    end: 5.0,
                    text: "Under the pines".into(),
                    ..Default::default()
                }])
        })
    });
    assert!(shows(&s, "Instrumental"));
    let at = *position.get().expect("playhead");
    crate::support::act(&mut s, || at.set(2.0));
    assert!(shows(&s, "Under the pines"));
}

#[test]
fn music_composer_uses_latest_submit_callback() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let read = calls.clone();
    let changed = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = changed.clone();
    let mut s = mount(move || {
        let next = gui::Signal::new(false);
        hand.get_or_init(|| next);
        let read = read.clone();
        music_composer(move || {
            let increment = if next.get() { 10_u32 } else { 1_u32 };
            let read = read.clone();
            MusicComposerProps::default()
                .value(gui::Bind::default_value("Ambient piano".into()))
                .on_compose(move |_| read.set(u32::saturating_add(read.get(), increment)))
        })
    });
    let next = *changed.get().expect("callback switch");
    crate::support::act(&mut s, || next.set(true));
    click(&mut s, "music-composer-compose");
    assert_eq!(calls.get(), 10);
}

#[test]
fn sfx_generator_switches_start_to_stop_for_pending_props() {
    let mut s = mount(|| {
        let status = gui::Signal::new(AudioStatus::Idle);
        sfx_generator(move || {
            SfxGeneratorProps::default()
                .value(gui::Bind::default_value("Rain".into()))
                .status(status.get())
                .on_generate(move |_| status.set(AudioStatus::Generating))
                .on_stop(move |()| status.set(AudioStatus::Idle))
        })
    });
    click(&mut s, "sfx-generator-submit");
    assert!(shows(&s, "Stop"));
    click(&mut s, "sfx-generator-submit");
    assert!(shows(&s, "Generate"));
}

#[test]
fn audio_overview_displays_scripted_turn_when_stream_arrives() {
    let mut s = mount(|| {
        let stream = chatcn::stream::ChatcnStream::play(
            chatcn::stream::script()
                .assistant()
                .text("Welcome to our field report.")
                .build(),
        );
        audio_overview(move || {
            AudioOverviewProps::default()
                .hosts(vec![OverviewHost {
                    id: "host".into(),
                    name: "Host".into(),
                }])
                .turns(stream.with_messages(|messages| {
                    messages
                        .last()
                        .map(|message| OverviewTurn {
                            id: "first".into(),
                            speaker: "host".into(),
                            text: message.text(),
                            start: 0.0,
                            end: 5.0,
                        })
                        .into_iter()
                        .collect()
                }))
        })
    });
    step(&mut s, 1_000);
    assert!(shows(&s, "Host · Welcome to our field report."));
}
