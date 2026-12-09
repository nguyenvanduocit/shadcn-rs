//! Headless scenarios for the Video category.
use crate::support::{act, click, mount, press, texts};
use chatcn::video::*;

fn visible(s: &gui::Scenario, words: &str) {
    assert!(texts(s).iter().any(|line| line.contains(words)), "missing {words:?}");
}

#[test]
fn timecode_shows_drop_frame_after_the_minute_boundary() {
    let mut s = mount(|| {
        timecode(
            TimecodeProps::default()
                .fps(FrameRate::F2997)
                .drop_frame(true)
                .default_value(60.06)
                .show_rate(true)
                .max(Some(120.0)),
        )
    });
    click(&mut s, "timecode-field");
    press(&mut s, gui::NamedKey::ArrowRight);
    visible(&s, "29.97 DF");
}

#[test]
fn loop_card_shows_render_progress() {
    let s = mount(|| {
        loop_card(
            LoopCardProps::default()
                .title("Estuary at sunrise".into())
                .status(LoopCardStatus::Rendering)
                .progress(Some(0.65)),
        )
    });
    visible(&s, "Rendering · 65%");
}

#[test]
fn audio_lanes_labels_lanes_silenced_by_solo() {
    let s = mount(|| {
        audio_lanes(AudioLanesProps::default().duration(12.0).lanes(vec![
    AudioLane::default().id("voice".into()).name("Voiceover".into()).kind(AudioLaneKind::Voice).solo(true),
    AudioLane::default().id("music".into()).name("Music bed".into()),
]))
    });
    visible(&s, "Silent while another lane is soloed");
}

#[test]
fn caption_editor_flags_fast_cues() {
    let s = mount(|| {
        caption_editor(CaptionEditorProps::default().duration(10.0).cues(vec![
                CaptionCue::default()
                    .id("dialogue".into())
                    .start(0.0)
                    .end(0.5)
                    .text("A line that is too fast to read comfortably.".into()),
            ]))
    });
    visible(&s, "Too fast to read");
}

#[test]
fn reference_elements_enforces_the_shot_selection_budget() {
    let mut s = mount(|| {
        reference_elements(
            ReferenceElementsProps::default()
                .elements(vec![
                    ReferenceElement::default().id("pilot".into()).name("Pilot".into()),
                    ReferenceElement::default()
                        .id("hangar".into())
                        .name("Hangar".into())
                        .kind(ReferenceKind::Scene),
                ])
                .max_selected(1),
        )
    });
    click(&mut s, "reference-elements-use");
    visible(&s, "1 of 1 references in this shot");
}

#[test]
fn lipsync_panel_marks_low_confidence() {
    let s = mount(|| {
        lipsync_panel(
            LipsyncPanelProps::default()
                .face(Some(LipsyncFace::default().label("Original face".into()).duration(8.0)))
                .voice(Some(
                    LipsyncVoice::default().label("Dubbed words".into()).duration(10.0),
                ))
                .status(LipsyncStatus::Ready)
                .result(Some(LipsyncResult::default().score(0.52).issues(vec![
                        LipsyncIssue::default()
                            .id("late".into())
                            .label("Late consonants".into())
                            .span(VideoSpan { start: 2.0, end: 3.0 }),
                    ]))),
        )
    });
    visible(&s, "Poor sync");
}

#[test]
fn video_player_pro_cycles_the_time_readout() {
    let mut s = mount(|| {
        video_player_pro(
            VideoPlayerProProps::default()
                .source(Some(ClipSource::new(8.0, FrameRate::F24, Vec::new())))
                .default_time(2.0),
        )
    });
    click(&mut s, "video-player-pro-format");
    visible(&s, "0:02");
}

#[test]
fn frame_scrubber_seeks_to_the_last_frame_with_end() {
    let mut s = mount(|| {
        frame_scrubber(
            FrameScrubberProps::default()
                .duration(8.0)
                .default_value(2.0)
                .format(VideoTimeFormat::Frames),
        )
    });
    click(&mut s, "frame-scrubber-seek");
    press(&mut s, gui::NamedKey::End);
    visible(&s, "Frame 192");
}

#[test]
fn clip_timeline_moves_a_clip_by_keyboard() {
    let mut s = mount(|| {
        clip_timeline(
            ClipTimelineProps::default()
                .tracks(vec![
                    TimelineTrack::default().id("video".into()).label("Video 1".into()),
                ])
                .default_clips(vec![
                    TimelineClip::default()
                        .id("opening".into())
                        .track_id("video".into())
                        .label("Opening shot".into())
                        .span(VideoSpan { start: 0.0, end: 4.0 }),
                ])
                .default_snap(false),
        )
    });
    click(&mut s, "clip-timeline-clip");
    press(&mut s, gui::NamedKey::ArrowRight);
    visible(&s, "Moved Opening shot");
}

#[test]
fn render_filmstrip_counts_ready_frames() {
    let s = mount(|| {
        render_filmstrip(
            RenderFilmstripProps::default()
                .status(FilmstripStatus::Rendering)
                .layout(FilmstripLayout::Grid)
                .frames(vec![
                    FilmstripFrame::default()
                        .id("a".into())
                        .status(FilmstripFrameStatus::Ready),
                    FilmstripFrame::default().id("b".into()),
                    FilmstripFrame::default()
                        .id("c".into())
                        .status(FilmstripFrameStatus::Failed),
                ]),
        )
    });
    visible(&s, "1 of 3 frames");
}

#[test]
fn video_compare_picks_a_take() {
    let mut s = mount(|| {
        video_compare(
            VideoCompareProps::default()
                .layout(VideoCompareLayout::Split)
                .variants(vec![
                    CompareVariant::default().id("a".into()).label("Take A".into()),
                    CompareVariant::default()
                        .id("b".into())
                        .label("Take B".into())
                        .status(CompareTakeStatus::Rendering),
                ]),
        )
    });
    click(&mut s, "video-compare-pick");
    visible(&s, "Picked Take A");
}

#[test]
fn shot_storyboard_adds_a_stable_shot() {
    let mut s = mount(|| {
        shot_storyboard(
            ShotStoryboardProps::default()
                .default_shots(vec![
                    StoryboardShot::default()
                        .id("opening".into())
                        .prompt("Fog on the estuary".into()),
                ])
                .balance(Some(20.0)),
        )
    });
    click(&mut s, "shot-storyboard-add");
    visible(&s, "Shot added");
}

#[test]
fn shot_sequencer_subtracts_the_transition_overlap() {
    let mut s = mount(|| {
        shot_sequencer(ShotSequencerProps::default().default_shots(vec![
                SequenceShot::default()
                    .id("opening".into())
                    .label("Opening".into())
                    .duration(5.0)
                    .transition(SequenceTransition::Dissolve),
                SequenceShot::default()
                    .id("closing".into())
                    .label("Closing".into())
                    .duration(8.0),
            ]))
    });
    click(&mut s, "shot-sequencer-shot");
    visible(&s, "0:12 total");
}

#[test]
fn asset_viewer_3d_cycles_to_wireframe() {
    let mut s = mount(|| {
        asset_viewer_3d(
            AssetViewer3dProps::default()
                .mesh(Some(lathe_mesh(
                    &[(0.0, -0.8), (0.7, -0.5), (0.8, 0.2), (0.3, 0.7), (0.0, 0.8)],
                    24,
                )))
                .alt("Turned ceramic vessel".into()),
        )
    });
    click(&mut s, "asset-viewer-3d-mode");
    visible(&s, "Wireframe shading");
}

#[test]
fn video_prompt_bar_reports_insufficient_credits_on_enter() {
    let mut s = mount(|| {
        video_prompt_bar(
            VideoPromptBarProps::default()
                .default_value("A tracking shot across the harbor".into())
                .balance(Some(3.0))
                .on_generate(|_| {}),
        )
    });
    click(&mut s, "video-prompt-bar-prompt");
    press(&mut s, gui::NamedKey::Enter);
    visible(&s, "Need 2 more credits");
}

#[test]
fn keyframe_strip_inserts_between_endpoints() {
    let mut s = mount(|| keyframe_strip(KeyframeStripProps::default().duration(6.0).on_request_image(|_| {})));
    click(&mut s, "keyframe-strip-insert");
    visible(&s, "Keyframe added at 3.00 seconds");
}

#[test]
fn camera_motion_picker_describes_selected_strength() {
    let mut s = mount(|| {
        camera_motion_picker(
            CameraMotionPickerProps::default()
                .moves(vec![CameraMoveId::Dolly, CameraMoveId::Orbit])
                .max(1)
                .default_intensity(0.35),
        )
    });
    click(&mut s, "camera-motion-picker-tile");
    visible(&s, "Dolly in 35%");
}

#[test]
fn motion_brush_paints_by_keyboard() {
    let mut s = mount(|| motion_brush(MotionBrushProps::default().alt("Start frame".into())));
    click(&mut s, "motion-brush-add");
    click(&mut s, "motion-brush-stage");
    press(&mut s, gui::NamedKey::Space);
    visible(&s, "1 painted regions");
}

#[test]
fn motion_path_adds_an_ordered_point() {
    let mut s = mount(|| {
        motion_path(MotionPathProps::default().alt("Estuary".into()).default_points(vec![
                MotionPathPoint::default()
                    .id("a".into())
                    .point(VideoPoint { x: 0.1, y: 0.8 }),
                MotionPathPoint::default()
                    .id("b".into())
                    .point(VideoPoint { x: 0.8, y: 0.2 }),
            ]))
    });
    click(&mut s, "motion-path-add");
    visible(&s, "3 path points");
}

#[test]
fn duration_picker_reports_the_credit_shortfall() {
    let mut s = mount(|| {
        duration_picker(
            DurationPickerProps::default()
                .limits(VideoModelLimits::default().max_seconds(8.0).credits_per_second(4.0))
                .balance(Some(13.0)),
        )
    });
    click(&mut s, "duration-picker-custom");
    visible(&s, "Need 7 more credits");
}

#[test]
fn extend_clip_reports_the_extension_progress() {
    let mut s = mount(|| {
        extend_clip(
            ExtendClipProps::default()
                .duration(8.0)
                .status(ExtendClipStatus::Generating)
                .progress(Some(0.55))
                .default_value("The camera follows the boat".into())
                .on_stop(|| {}),
        )
    });
    click(&mut s, "extend-clip-submit");
    visible(&s, "Extending · 55%");
}

#[test]
fn generation_queue_counts_credits_for_rendering_jobs() {
    let mut s = mount(|| {
        generation_queue(GenerationQueueProps::default().jobs(vec![
                QueueJob::default()
                    .id("active".into())
                    .prompt("Clouds over the harbor".into())
                    .status(QueueJobStatus::Rendering)
                    .progress(Some(0.42))
                    .credits(12.0),
                QueueJob::default()
                    .id("next".into())
                    .prompt("A slow push toward the pier".into()),
                QueueJob::default()
                    .id("failed".into())
                    .prompt("Blue hour".into())
                    .status(QueueJobStatus::Failed)
                    .error(Some("Source frame expired".into())),
            ]))
    });
    click(&mut s, "generation-queue-notify");
    visible(&s, "12 credits spent");
}

#[test]
fn timecode_skips_the_correct_labels_at_non_tenth_minutes() {
    assert_eq!(to_timecode(1799, FrameRate::F2997, true), "00:00:59;29");
    assert_eq!(to_timecode(1800, FrameRate::F2997, true), "00:01:00;02");
    assert_eq!(to_timecode(17982, FrameRate::F2997, true), "00:10:00;00");
    assert_eq!(from_timecode("00:01:00;01", FrameRate::F2997, true), None);
    assert_eq!(from_timecode("10:00:00;00", FrameRate::F5994, true), Some(2_157_840));
}

#[test]
fn caption_editor_clamps_both_edges_against_neighbours() {
    let mut rows = vec![
        CaptionCue::default().id("first".into()).start(0.0).end(1.0),
        CaptionCue::default().id("middle".into()).start(2.0).end(3.0),
        CaptionCue::default().id("last".into()).start(4.0).end(8.0),
    ];
    assert!(trim_caption_cue(&mut rows, "middle", true, 0.3, 10.0));
    assert!(trim_caption_cue(&mut rows, "middle", false, 6.0, 10.0));
    assert_eq!(rows.get(1).map(|r| (r.start, r.end)), Some((1.0, 4.0)));
}

#[test]
fn motion_path_timing_can_overshoot_the_final_point() {
    let v = cubic_bezier(
        EasingCurve {
            x1: 0.3,
            y1: 1.6,
            x2: 0.6,
            y2: 1.7,
        },
        0.75,
    );
    assert!(v > 1.0);
    assert!(
        sample_path(&[VideoPoint { x: 0.25, y: 0.5 }, VideoPoint { x: 0.75, y: 0.5 }], v).is_some_and(|p| p.x > 0.75)
    );
}

#[test]
fn asset_viewer_3d_parses_relative_faces_and_rejects_missing_vertices() {
    let mesh = parse_obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4 -3 -2 -1");
    assert_eq!(mesh.ok().map(|m| m.triangles), Some(vec![[0, 1, 2], [0, 2, 3]]));
    assert!(parse_obj("v 0 0 0\nf 1 2 3").is_err());
}

#[test]
fn frame_scrubber_reclamps_without_remounting_when_the_duration_shrinks() {
    let duration = std::rc::Rc::new(std::cell::OnceCell::new());
    let keep = duration.clone();
    let mut s = mount(move || {
        let seconds = gui::Signal::new(9.0);
        keep.get_or_init(|| seconds);
        frame_scrubber(move || {
            FrameScrubberProps::default()
                .duration(seconds.get())
                .value(Some(8.0))
                .variant(ScrubberVariant::Bar)
                .format(VideoTimeFormat::Frames)
        })
    });
    visible(&s, "Frame 192");
    assert!(duration.get().is_some(), "missing duration signal");
    if let Some(seconds) = duration.get().copied() {
        act(&mut s, || seconds.set(3.0));
    }
    visible(&s, "Frame 72");
}

#[test]
fn generation_queue_uses_the_current_cancel_handler_and_reports_a_decision_once() {
    let current = std::rc::Rc::new(std::cell::OnceCell::new());
    let calls = std::rc::Rc::new(std::cell::Cell::new((0_u32, 0_u32)));
    let keep = current.clone();
    let receive = calls.clone();
    let mut s = mount(move || {
        let second = gui::Signal::new(false);
        keep.get_or_init(|| second);
        generation_queue(move || {
            let use_second = second.get();
            let calls = receive.clone();
            GenerationQueueProps::default()
                .jobs(vec![
                    QueueJob::default()
                        .id("active".into())
                        .prompt("A clip".into())
                        .status(QueueJobStatus::Rendering),
                ])
                .on_cancel(move |id| {
                    assert_eq!(id, "active");
                    let (first, second) = calls.get();
                    calls.set(if use_second {
                        (first, second.saturating_add(1))
                    } else {
                        (first.saturating_add(1), second)
                    });
                })
        })
    });
    assert!(current.get().is_some(), "missing handler selector");
    if let Some(current) = current.get().copied() {
        act(&mut s, || current.set(true));
    }
    click(&mut s, "generation-queue-cancel");
    click(&mut s, "generation-queue-cancel");
    assert_eq!(calls.get(), (0, 1));
}
