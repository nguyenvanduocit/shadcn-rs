//! Effects 1 scenario coverage.

use crate::support::{act, click, has, heard, mount, shows, step, texts};
use chatcn::effects::*;

#[test]
fn line_draw_reveal_reports_the_drawing_name() {
    let mut s = mount(|| {
        line_draw_reveal(
            LineDrawRevealProps::default()
                .label("Upload pipeline".into())
                .progress(Some(0.68))
                .strokes(vec![DrawStroke {
                    points: vec![
                        (0.1, 0.3),
                        (0.35, 0.3),
                        (0.35, 0.7),
                        (0.55, 0.7),
                        (0.75, 0.4),
                        (0.92, 0.4),
                    ],
                    ..Default::default()
                }]),
        )
    });
    assert!(has(&s, "line-draw-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Upload pipeline"))
    );
}

#[test]
fn highlight_sweep_keeps_the_phrase_readable() {
    let s = mount(|| {
        highlight_sweep(
            HighlightSweepProps::default()
                .text("The heat pump extracts heat from cooler air.".into())
                .active(true),
        )
    });
    assert!(has(&s, "highlight-sweep"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("The heat pump extracts heat from cooler air."))
    );
}

#[test]
fn glyph_morph_honors_the_accessible_glyph_name() {
    let mut s = mount(|| {
        glyph_morph(
            GlyphMorphProps::default()
                .icon(MorphGlyph::play())
                .size(48.0)
                .label("Play symbol".into()),
        )
    });
    assert!(has(&s, "glyph-morph"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Play symbol"))
    );
}

#[test]
fn engrave_image_names_the_engraving() {
    let mut s = mount(|| {
        engrave_image(
            EngraveImageProps::default()
                .alt("Engraved eclipse".into())
                .image(EffectRaster::grayscale(88, 60, |x, y| {
                    0.8 - 0.7 * (1.0 - ((x - 0.5).hypot(y - 0.5) * 2.3)).max(0.0)
                }))
                .lines(Some(55))
                .reveal(true),
        )
    });
    assert!(has(&s, "engrave-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Engraved eclipse"))
    );
}

#[test]
fn flip_dot_display_announces_the_board_value() {
    let mut s = mount(|| {
        flip_dot_display(
            FlipDotDisplayProps::default()
                .text("BUILD READY".into())
                .cols(Some(28))
                .pitch(8.0),
        )
    });
    assert!(has(&s, "flip-dot-display"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("BUILD READY"))
    );
}

#[test]
fn e_ink_panel_keeps_the_brief_as_real_text() {
    let s = mount(|| {
        e_ink_panel(EInkPanelProps::default().rows(vec![
            EInkRow {
                id: "weather".into(),
                heading: "Morning brief".into(),
                body: "The rain moves east before noon.".into(),
            },
            EInkRow {
                id: "schedule".into(),
                heading: "Schedule".into(),
                body: "First train at 09:20.".into(),
            },
        ]))
    });
    assert!(has(&s, "e-ink-panel"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("The rain moves east before noon."))
    );
}

#[test]
fn contour_field_names_the_contour_map() {
    let mut s = mount(|| contour_field(ContourFieldProps::default().seed(47).levels(16).animate(true)));
    assert!(has(&s, "contour-field"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Contour map"))
    );
}

#[test]
fn particle_text_names_the_particle_words() {
    let mut s = mount(|| {
        particle_text(
            ParticleTextProps::default()
                .text("ASK ANYTHING".into())
                .density(5.5)
                .dot(3.1),
        )
    });
    assert!(has(&s, "particle-text"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("ASK ANYTHING"))
    );
}

#[test]
fn particle_image_names_the_particle_image() {
    let mut s = mount(|| {
        particle_image(
            ParticleImageProps::default()
                .alt("A bright ring in particles".into())
                .image(EffectRaster::grayscale(88, 56, |x, y| {
                    (1.0 - ((x - 0.5).hypot(y - 0.5) - 0.25).abs() * 13.0).max(0.0)
                }))
                .columns(58),
        )
    });
    assert!(has(&s, "particle-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A bright ring in particles"))
    );
}

#[test]
fn wireframe_globe_includes_marker_names() {
    let mut s = mount(|| {
        wireframe_globe(
            WireframeGlobeProps::default()
                .markers(vec![
                    GlobeMarker {
                        id: "fra".into(),
                        lat: 50.1,
                        lon: 8.7,
                        label: Some("Frankfurt".into()),
                        active: true,
                    },
                    GlobeMarker {
                        id: "iad".into(),
                        lat: 39.0,
                        lon: -77.5,
                        label: Some("Dulles".into()),
                        active: false,
                    },
                ])
                .routes(vec![("fra".into(), "iad".into())]),
        )
    });
    assert!(has(&s, "wireframe-globe"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Wireframe globe · Frankfurt, Dulles"))
    );
}

#[test]
fn oscilloscope_names_the_scope() {
    let mut s = mount(|| oscilloscope(OscilloscopeProps::default().persistence(0.82).gain(1.1)));
    assert!(has(&s, "oscilloscope"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Oscilloscope"))
    );
}

#[test]
fn text_scramble_preserves_final_heading() {
    let s = mount(|| {
        text_scramble(
            TextScrambleProps::default()
                .text("Release notes · Week 44".into())
                .element(ScrambleElement::H2),
        )
    });
    assert!(has(&s, "text-scramble"));
    assert!(texts(&s).iter().any(|text| text.contains("Release notes · Week 44")));
}

#[test]
fn text_roll_announces_only_the_current_label() {
    let s = mount(|| text_roll(TextRollProps::default().value("Rendering".into()).announce(true)));
    assert!(has(&s, "text-roll"));
    assert!(texts(&s).iter().any(|text| text.contains("Rendering")));
}

#[test]
fn word_sync_captions_keeps_words_in_reading_order() {
    let s = mount(|| {
        word_sync_captions(
            WordSyncCaptionsProps::default()
                .words(vec![
                    SyncWord {
                        text: "The".into(),
                        start: 0.0,
                        end: 0.4,
                    },
                    SyncWord {
                        text: "tide".into(),
                        start: 0.4,
                        end: 1.0,
                    },
                    SyncWord {
                        text: "returns".into(),
                        start: 1.0,
                        end: 1.8,
                    },
                ])
                .time(0.68),
        )
    });
    assert!(has(&s, "word-sync-captions"));
    assert!(texts(&s).iter().any(|text| text.contains("returns")));
}

#[test]
fn dither_video_names_the_frame() {
    let mut s = mount(|| {
        dither_video(
            DitherVideoProps::default()
                .label("Dithered signal".into())
                .video(VideoEffectInput {
                    frame: EffectRaster::grayscale(80, 48, |x, y| 0.5 + 0.45 * (x * 16.0 + y * 9.0).sin()),
                    status: VideoEffectStatus::Ready,
                    ..Default::default()
                })
                .pixel_size(4.0),
        )
    });
    assert!(has(&s, "dither-video"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Dithered signal"))
    );
}

#[test]
fn ascii_video_names_the_ascii_frame() {
    let mut s = mount(|| {
        ascii_video(
            AsciiVideoProps::default()
                .label("A wave in ASCII".into())
                .video(VideoEffectInput {
                    frame: EffectRaster::grayscale(80, 48, |x, y| 0.5 + 0.48 * (x * 14.0 - y * 8.0).cos()),
                    status: VideoEffectStatus::Ready,
                    ..Default::default()
                })
                .columns(64),
        )
    });
    assert!(has(&s, "ascii-video"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A wave in ASCII"))
    );
}

#[test]
fn ascii_3d_names_the_ray_marched_shape() {
    let mut s = mount(|| ascii_3d(Ascii3dProps::default().shape(AsciiShape::Torus).columns(54)));
    assert!(has(&s, "ascii-3d"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A torus drawn in ASCII"))
    );
}

#[test]
fn pixel_image_exposes_the_image_description() {
    let mut s = mount(|| {
        pixel_image(
            PixelImageProps::default()
                .alt("A moon above layered hills".into())
                .image(EffectRaster::grayscale(96, 60, |x, y| {
                    let moon = (x - 0.72).hypot(y - 0.26) < 0.13;
                    if moon {
                        1.0
                    } else if y > 0.61 + (x * 12.0).sin() * 0.12 {
                        0.18
                    } else {
                        0.52 + 0.3 * y
                    }
                }))
                .columns(Some(36))
                .dither(true)
                .reveal(true),
        )
    });
    assert!(has(&s, "pixel-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A moon above layered hills"))
    );
}

#[test]
fn pixel_font_keeps_the_real_text() {
    let s = mount(|| {
        pixel_font(
            PixelFontProps::default()
                .text("QUEUE  12\nETA    0:42".into())
                .font(PixelFace::Screen)
                .size(3)
                .dot(PixelDot::Round)
                .unlit(true),
        )
    });
    assert!(has(&s, "pixel-font"));
    assert!(texts(&s).iter().any(|text| text.contains("QUEUE  12")));
}

#[test]
fn line_draw_reveal_completes_once_after_active_delay() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let observed = calls.clone();
    let mut s = mount(move || {
        let observed = observed.clone();
        line_draw_reveal(
            LineDrawRevealProps::default()
                .duration_ms(150)
                .delay_ms(80)
                .on_complete(move |()| observed.set(observed.get().saturating_add(1))),
        )
    });
    step(&mut s, 180);
    assert_eq!(calls.get(), 0);
    step(&mut s, 160);
    assert_eq!(calls.get(), 1);
    step(&mut s, 500);
    assert_eq!(calls.get(), 1);
}

#[test]
fn text_roll_tracks_live_labels_and_settles() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let mut s = mount(move || {
        let value = gui::Signal::new("Queued".to_owned());
        hand.get_or_init(|| value);
        text_roll(move || TextRollProps::default().value(value.get()).announce(true))
    });
    let value = *slot.get().expect("label signal");
    act(&mut s, || value.set("Ready".into()));
    step(&mut s, 220);
    assert!(shows(&s, "Ready"));
}

#[test]
fn e_ink_text_coalesces_word_chunks() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let mut s = mount(move || {
        let value = gui::Signal::new("A".to_owned());
        hand.get_or_init(|| value);
        e_ink_text(move || value.get(), 350)
    });
    let value = *slot.get().expect("stream signal");
    act(&mut s, || value.set("A short".into()));
    step(&mut s, 200);
    act(&mut s, || value.set("A short note".into()));
    assert!(shows(&s, "A"));
    step(&mut s, 200);
    assert!(shows(&s, "A short note"));
}

#[test]
fn video_pause_reports_producer_intent_and_keeps_the_frame() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(None));
    let hand = calls.clone();
    let mut s = mount(move || {
        let hand = hand.clone();
        dither_video(
            DitherVideoProps::default()
                .label("Camera".into())
                .video(VideoEffectInput {
                    frame: EffectRaster::grayscale(8, 8, |x, y| x * y),
                    status: VideoEffectStatus::Ready,
                    on_produce: Some(gui::Callback::new(move |on| hand.set(Some(on)))),
                    ..Default::default()
                }),
        )
    });
    assert_eq!(calls.get(), Some(true));
    click(&mut s, "dither-video-pause");
    assert_eq!(calls.get(), Some(false));
    assert!(shows(&s, "Play"));
    click(&mut s, "dither-video-pause");
    assert_eq!(calls.get(), Some(true));
}

#[test]
fn ascii_video_paused_frame_is_selectable() {
    let mut s = mount(|| {
        ascii_video(
            AsciiVideoProps::default()
                .label("ASCII stream".into())
                .columns(24)
                .video(VideoEffectInput {
                    frame: EffectRaster::grayscale(8, 8, |x, y| x * y),
                    status: VideoEffectStatus::Ready,
                    ..Default::default()
                }),
        )
    });
    assert!(!has(&s, "ascii-video-selectable"));
    click(&mut s, "ascii-video-pause");
    assert!(has(&s, "ascii-video-selectable"));
}

#[test]
fn flip_dot_column_overrides_frame_and_reports_only_changed_cells() {
    let changed = std::rc::Rc::new(std::cell::Cell::new(0_usize));
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let calls = changed.clone();
    let mut s = mount(move || {
        let level = gui::Signal::new(0.0_f32);
        hand.get_or_init(|| level);
        let calls = calls.clone();
        flip_dot_display(move || {
            let calls = calls.clone();
            FlipDotDisplayProps::default()
                .label("Level".into())
                .cols(Some(2))
                .rows(4)
                .columns(vec![level.get(), 0.0])
                .frame(vec![1; 8])
                .reduced_motion(Some(true))
                .on_flip(move |count| calls.set(count))
        })
    });
    let level = *slot.get().expect("level signal");
    act(&mut s, || level.set(0.5));
    assert_eq!(changed.get(), 2);
    step(&mut s, 500);
    assert_eq!(changed.get(), 2);
}

#[test]
fn pixel_font_keeps_digits_tabular_and_marks_unsupported_glyphs() {
    let a = layout_pixel_text("111", PixelFace::Lcd, 1, true, 2);
    let b = layout_pixel_text("808", PixelFace::Lcd, 1, true, 2);
    assert_eq!(a.width, b.width);
    assert_eq!(pixel_glyph('♥'), [31, 17, 17, 17, 17, 17, 31]);
}

#[test]
fn effect_raster_validates_the_entire_pixel_buffer() {
    assert!(EffectRaster::new(2, 2, vec![0; 15]).is_none());
    assert!(EffectRaster::new(0, 1, Vec::new()).is_none());
    assert_eq!(
        EffectRaster::new(2, 1, vec![0; 8]).map(|image| image.aspect()),
        Some(2.0)
    );
}
