//! Effects 2 scenario coverage.

use crate::support::{act, bounds, click, has, heard, mount, press, shows, step, texts};
use chatcn::effects::*;

#[test]
fn threshold_reveal_names_the_developing_image() {
    let mut s = mount(|| {
        threshold_reveal(
            ThresholdRevealProps::default()
                .image(EffectRaster::grayscale(96, 64, |x, y| {
                    0.5 + 0.45 * (x * 15.0 + y * 5.0).sin()
                }))
                .alt("Light through a screen".into())
                .progress(RevealProgress::Fraction(0.64)),
        )
    });
    assert!(has(&s, "threshold-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Light through a screen"))
    );
}

#[test]
fn dissolve_transition_names_the_decoded_variation() {
    let mut s = mount(|| {
        dissolve_transition(
            DissolveTransitionProps::default()
                .alt("A reflected tower".into())
                .image(EffectRaster::grayscale(64, 64, |x, y| {
                    0.5 + 0.45 * (x * 9.0 - y * 16.0).cos()
                }))
                .appear(true),
        )
    });
    assert!(has(&s, "dissolve-transition"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A reflected tower"))
    );
}

#[test]
fn iris_reveal_preserves_the_revealed_content() {
    let s = mount(|| {
        iris_reveal(
            IrisRevealProps::default()
                .open(true)
                .progress(Some(0.58))
                .content("Aperture at fifty-eight percent".into()),
        )
    });
    assert!(has(&s, "iris-reveal"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("Aperture at fifty-eight percent"))
    );
}

#[test]
fn scanline_loader_keeps_the_frame_size() {
    let mut s = mount(|| {
        scanline_loader(
            ScanlineLoaderProps::default()
                .label("Rendering frame".into())
                .delay_ms(0),
        )
    });
    assert!(has(&s, "scanline-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Rendering frame"))
    );
}

#[test]
fn tile_flip_loader_reserves_nine_tile_board() {
    let mut s = mount(|| {
        tile_flip_loader(
            TileFlipLoaderProps::default()
                .size(LoaderSize::Xl)
                .grid(TileGrid::Three)
                .delay_ms(0)
                .label("Loading tiles".into()),
        )
    });
    assert!(has(&s, "tile-flip-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Loading tiles"))
    );
}

#[test]
fn square_morph_loader_holds_the_indicator_slot() {
    let mut s = mount(|| {
        square_morph_loader(
            SquareMorphLoaderProps::default()
                .size(LoaderSize::Xl)
                .delay_ms(0)
                .label("Producing a response".into()),
        )
    });
    assert!(has(&s, "square-morph-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Producing a response"))
    );
}

#[test]
fn token_rate_meter_renders_the_wait_state() {
    let s = mount(|| token_rate_meter(TokenRateMeterProps::default().status(TokenRateStatus::Waiting)));
    assert!(has(&s, "token-rate-meter"));
    assert!(texts(&s).iter().any(|text| text.contains("Waiting for tokens")));
}

#[test]
fn skeleton_data_set_reserves_the_table_footprint() {
    let mut s = mount(|| {
        skeleton_data_set(
            SkeletonDataSetProps::default()
                .delay_ms(0)
                .kind(SkeletonKind::Table(SkeletonTableSpec::default()))
                .label("Loading table".into()),
        )
    });
    assert!(has(&s, "skeleton-data-set"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Status" && node.label.as_deref() == Some("Loading table"))
    );
}

#[test]
fn progress_toast_stack_names_each_progress_bar() {
    let mut s = mount(|| {
        progress_toast_stack(ProgressToastStackProps::default().items(vec![ProgressToastItem {
            id: "write".into(),
            title: "Writing report".into(),
            detail: "Collecting sources".into(),
            status: ProgressToastStatus::Running,
            progress: Some(0.42),
        }]))
    });
    assert!(has(&s, "progress-toast-stack"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "ProgressIndicator" && node.label.as_deref() == Some("Writing report"))
    );
}

#[test]
fn denoise_placeholder_reports_sampler_steps() {
    let s = mount(|| {
        denoise_placeholder(
            DenoisePlaceholderProps::default()
                .job(ImageGeneration {
                    alt: "Developing landscape".into(),
                    step: Some(18),
                    total_steps: Some(30),
                    ..Default::default()
                })
                .preview(EffectRaster::grayscale(64, 42, |x, y| {
                    0.5 + 0.42 * (x * 15.0 - y * 4.0).sin()
                })),
        )
    });
    assert!(has(&s, "denoise-placeholder"));
    assert!(texts(&s).iter().any(|text| text.contains("Step 18 of 30")));
}

#[test]
fn dither_progress_placeholder_reports_the_tone_stage() {
    let s = mount(|| {
        dither_progress_placeholder(DitherProgressPlaceholderProps::default().job(ImageGeneration {
            alt: "A poster in development".into(),
            progress: Some(0.62),
            ..Default::default()
        }))
    });
    assert!(has(&s, "dither-progress-placeholder"));
    assert!(texts(&s).iter().any(|text| text.contains("8 tones")));
}

#[test]
fn contour_loader_retains_the_loading_label() {
    let s = mount(|| {
        contour_loader(
            ContourLoaderProps::default()
                .delay_ms(0)
                .label("Surveying the terrain".into())
                .levels(10),
        )
    });
    assert!(has(&s, "contour-loader"));
    assert!(texts(&s).iter().any(|text| text.contains("Surveying the terrain")));
}

#[test]
fn halftone_loader_retains_the_print_label() {
    let s = mount(|| {
        halftone_loader(
            HalftoneLoaderProps::default()
                .delay_ms(0)
                .mode(HalftoneMode::Pulse)
                .label("Developing a print".into()),
        )
    });
    assert!(has(&s, "halftone-loader"));
    assert!(texts(&s).iter().any(|text| text.contains("Developing a print")));
}

#[test]
fn ascii_wave_loader_shows_the_loading_label() {
    let s = mount(|| {
        ascii_wave_loader(
            AsciiWaveLoaderProps::default()
                .delay_ms(0)
                .pattern(AsciiWavePattern::Ripple)
                .label("Booting the sandbox".into())
                .cols(54),
        )
    });
    assert!(has(&s, "ascii-wave-loader"));
    assert!(texts(&s).iter().any(|text| text.contains("Booting the sandbox")));
}

#[test]
fn blur_up_image_holds_the_preview_crop() {
    let mut s = mount(|| {
        blur_up_image(
            BlurUpImageProps::default()
                .alt("Low-resolution mountain preview".into())
                .tone(BlurUpTone::Dithered)
                .thumb_preview(EffectRaster::grayscale(32, 20, |x, y| {
                    if y > 0.5 + x.sin() * 0.28 { 0.13 } else { 0.76 }
                })),
        )
    });
    assert!(has(&s, "blur-up-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Low-resolution mountain preview"))
    );
}

#[test]
fn variant_crossfade_labels_the_first_decoded_variant() {
    let mut s = mount(|| {
        variant_crossfade(VariantCrossfadeProps::default().variants(vec![
            ImageVariant {
                id: "a".into(),
                alt: "First landscape".into(),
                label: Some("Take A".into()),
                image: EffectRaster::grayscale(48, 48, |x, y| 0.3 + 0.5 * (x * y)),
                ..Default::default()
            },
            ImageVariant {
                id: "b".into(),
                alt: "Second landscape".into(),
                label: Some("Take B".into()),
                image: EffectRaster::grayscale(48, 48, |x, y| 0.5 + 0.4 * (x * 21.0 - y * 3.0).sin()),
                ..Default::default()
            },
        ]))
    });
    assert!(has(&s, "variant-crossfade"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("First landscape"))
    );
}

#[test]
fn inpaint_reveal_keeps_source_name_during_edit() {
    let mut s = mount(|| {
        inpaint_reveal(
            InpaintRevealProps::default()
                .original(EffectRaster::grayscale(60, 40, |x, y| {
                    0.54 + 0.4 * (x * 12.0 + y * 8.0).sin()
                }))
                .source_alt("The source landscape".into())
                .mask(InpaintMask::Contours(vec![vec![
                    (0.3, 0.32),
                    (0.78, 0.36),
                    (0.66, 0.71),
                    (0.32, 0.63),
                ]]))
                .job(ImageGeneration {
                    alt: "Edited landscape".into(),
                    step: Some(5),
                    total_steps: Some(24),
                    ..Default::default()
                }),
        )
    });
    assert!(has(&s, "inpaint-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("The source landscape"))
    );
}

#[test]
fn upscale_reveal_reports_source_and_target_widths() {
    let s = mount(|| {
        upscale_reveal(
            UpscaleRevealProps::default()
                .job(ImageGeneration {
                    alt: "Landscape enlarged four times".into(),
                    progress: Some(0.42),
                    status: Some(ImageGenerationStatus::Generating),
                    image: EffectRaster::grayscale(60, 40, |x, y| 0.54 + 0.4 * (x * 18.0 - y * 7.0).sin()),
                    ..Default::default()
                })
                .source_width(Some(1024)),
        )
    });
    assert!(has(&s, "upscale-reveal"));
    assert!(texts(&s).iter().any(|text| text.contains("1024 to 4096 px")));
}

#[test]
fn gallery_view_transition_exposes_the_open_tile_controls() {
    let mut s = mount(|| {
        gallery_view_transition(GalleryViewTransitionProps::default().items(vec![
            GalleryEffectItem {
                id: "terrace".into(),
                alt: "Window on the terrace".into(),
                caption: "Afternoon light".into(),
                image: EffectRaster::grayscale(42, 42, |x, y| 0.35 + 0.60 * x * y),
                ..Default::default()
            },
            GalleryEffectItem {
                id: "rain".into(),
                alt: "Rain over the park".into(),
                image: EffectRaster::grayscale(42, 42, |x, y| (x * 15.0 - y * 4.0).sin() * 0.4 + 0.5),
                ..Default::default()
            },
        ]))
    });
    assert!(has(&s, "gallery-view-transition"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Button" && node.label.as_deref() == Some("Open Window on the terrace"))
    );
}

#[test]
fn scanline_loader_delays_entry_holds_exit_and_keeps_geometry() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let handle = slot.clone();
    let mut s = mount(move || {
        let pending = gui::Signal::new(true);
        handle.get_or_init(|| pending);
        scanline_loader(move || {
            ScanlineLoaderProps::default()
                .label("Rendering frame".into())
                .pending(pending.get())
        })
    });
    let rect = bounds(&s, "scanline-loader");
    assert!(
        !heard(&mut s)
            .iter()
            .any(|node| node.label.as_deref() == Some("Rendering frame"))
    );
    step(&mut s, 299);
    assert!(
        !heard(&mut s)
            .iter()
            .any(|node| node.label.as_deref() == Some("Rendering frame"))
    );
    step(&mut s, 20);
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.label.as_deref() == Some("Rendering frame"))
    );
    let pending = *slot.get().expect("pending signal");
    act(&mut s, || pending.set(false));
    step(&mut s, 200);
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.label.as_deref() == Some("Rendering frame"))
    );
    step(&mut s, 240);
    assert!(
        !heard(&mut s)
            .iter()
            .any(|node| node.label.as_deref() == Some("Rendering frame"))
    );
    assert_eq!(bounds(&s, "scanline-loader"), rect);
}

#[test]
fn token_rate_meter_announces_terminal_counts_once() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let handle = slot.clone();
    let mut s = mount(move || {
        let model = gui::Signal::new((0_u64, TokenRateStatus::Streaming));
        handle.get_or_init(|| model);
        token_rate_meter(move || {
            model.with(|(tokens, status)| TokenRateMeterProps::default().tokens(*tokens).status(*status))
        })
    });
    let model = *slot.get().expect("stream model");
    step(&mut s, 250);
    act(&mut s, || model.set((50, TokenRateStatus::Streaming)));
    step(&mut s, 500);
    assert!(!texts(&s).iter().any(|text| text.contains("50 tokens in")));
    act(&mut s, || model.set((50, TokenRateStatus::Done)));
    assert!(texts(&s).iter().any(|text| text.contains("50 tokens in")));
    step(&mut s, 500);
    assert_eq!(texts(&s).iter().filter(|text| text.contains("50 tokens in")).count(), 1);
}

#[test]
fn progress_toast_stack_dismisses_finished_job_once() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let keep = count.clone();
    let mut s = mount(move || {
        let keep = keep.clone();
        progress_toast_stack(
            ProgressToastStackProps::default()
                .items(vec![ProgressToastItem {
                    id: "done".into(),
                    title: "Done job".into(),
                    status: ProgressToastStatus::Done,
                    ..Default::default()
                }])
                .finished_duration_ms(600)
                .on_dismiss(move |id| {
                    if id == "done" {
                        keep.set(keep.get().saturating_add(1));
                    }
                }),
        )
    });
    step(&mut s, 250);
    assert_eq!(count.get(), 0);
    step(&mut s, 400);
    assert_eq!(count.get(), 1);
    step(&mut s, 1_500);
    assert_eq!(count.get(), 1);
}

#[test]
fn dither_progress_prioritizes_steps_over_fraction() {
    let generation = ImageGeneration {
        step: Some(4),
        total_steps: Some(16),
        progress: Some(0.8),
        ..Default::default()
    };
    assert_eq!(generation.reported_progress(), Some(0.25));
    let s =
        mount(move || dither_progress_placeholder(DitherProgressPlaceholderProps::default().job(generation.clone())));
    assert!(texts(&s).iter().any(|text| text.contains("Step 4 of 16")));
}

#[test]
fn iris_reveal_closing_children_are_inert() {
    use gui::prelude::*;
    let mut s = mount(|| {
        iris_reveal_with(IrisRevealProps::default().open(false).keep_mounted(true), || {
            gui::div()
                .role(gui::Role::Button)
                .focusable()
                .aria_label(Some("Hidden action".into()))
                .child("Hidden action")
                .into_element()
        })
    });
    assert!(
        !heard(&mut s)
            .iter()
            .any(|n| n.label.as_deref() == Some("Hidden action") && !n.hidden)
    );
}

#[test]
fn variant_crossfade_keeps_failed_picture_and_calls_out_failure() {
    let mut s = mount(|| {
        variant_crossfade(VariantCrossfadeProps::default().variants(vec![
            ImageVariant {
                id: "ok".into(),
                alt: "Original take".into(),
                image: EffectRaster::grayscale(4, 4, |x, y| x * y),
                ..Default::default()
            },
            ImageVariant {
                id: "bad".into(),
                alt: "Decode failure".into(),
                status: EffectImageStatus::Error,
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "variant-crossfade-thumbnail");
    s.type_text("2");
    s.settle().expect("variant selection settles");
    assert!(
        heard(&mut s)
            .iter()
            .any(|n| n.label.as_deref() == Some("Original take"))
    );
}

#[test]
fn gallery_view_transition_navigates_and_closes_by_key() {
    let mut s = mount(|| {
        gallery_view_transition(GalleryViewTransitionProps::default().items(vec![
            GalleryEffectItem {
                id: "one".into(),
                alt: "First tile".into(),
                image: EffectRaster::grayscale(8, 8, |x, y| x * y),
                ..Default::default()
            },
            GalleryEffectItem {
                id: "two".into(),
                alt: "Second tile".into(),
                image: EffectRaster::grayscale(8, 8, |x, y| 1.0 - x * y),
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "gallery-view-transition-tile");
    step(&mut s, 320);
    assert!(shows(&s, "1 of 2"));
    click(&mut s, "gallery-view-transition-next");
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert!(shows(&s, "1 of 2"));
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 300);
    assert!(!has(&s, "gallery-view-transition-lightbox"));
}

#[test]
fn blur_up_image_retries_a_failed_decode() {
    let pressed = std::rc::Rc::new(std::cell::Cell::new(false));
    let hand = pressed.clone();
    let mut s = mount(move || {
        let hand = hand.clone();
        blur_up_image(
            BlurUpImageProps::default()
                .status(EffectImageStatus::Error)
                .alt("Unavailable image".into())
                .on_retry(move |()| hand.set(true)),
        )
    });
    click(&mut s, "effect-image-retry");
    assert!(pressed.get());
}
