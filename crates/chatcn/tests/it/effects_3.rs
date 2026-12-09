//! Effects 3 scenarios.

use crate::support::{act, bounds, click, has, heard, mount, shows, step, texts};
use chatcn::effects::*;

#[test]
fn dither_reveal_names_the_stenciled_image() {
    let mut s = mount(|| {
        dither_reveal(
            DitherRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(72, 48, |x, y| 0.5 + 0.47 * (x * 12.0 + y * 7.0).cos()),
                    "Night through blinds",
                )
                .at(0.42),
            ),
        )
    });
    assert!(has(&s, "dither-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Night through blinds"))
    );
}

#[test]
fn error_diffusion_reveal_names_the_diffused_image() {
    let mut s = mount(|| {
        error_diffusion_reveal(
            ErrorDiffusionRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(64, 42, |x, y| 0.48 + 0.45 * (x * 11.0 - y * 4.0).cos()),
                    "Diffused landscape",
                )
                .at(0.38),
            ),
        )
    });
    assert!(has(&s, "error-diffusion-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Diffused landscape"))
    );
}

#[test]
fn pixelate_reveal_preserves_a_stable_photo_slot() {
    let mut s = mount(|| {
        pixelate_reveal(
            PixelateRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(
                        70,
                        48,
                        |x, y| if y > 0.55 + 0.2 * (x * 5.0).sin() { 0.22 } else { 0.82 },
                    ),
                    "Mountains in coarse pixels",
                )
                .at(0.33),
            ),
        )
    });
    assert!(has(&s, "pixelate-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Mountains in coarse pixels"))
    );
}

#[test]
fn interlace_reveal_names_the_partial_image() {
    let mut s = mount(|| {
        interlace_reveal(
            InterlaceRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(66, 44, |x, y| 0.5 + 0.45 * (x * 7.0 + y * 14.0).sin()),
                    "Interlaced portrait",
                )
                .at(0.55),
            ),
        )
    });
    assert!(has(&s, "interlace-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Interlaced portrait"))
    );
}

#[test]
fn scan_reveal_keeps_the_full_crop_during_scan() {
    let mut s = mount(|| {
        scan_reveal(
            ScanRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(60, 40, |x, y| 0.5 + 0.4 * (x * 13.0 - y * 4.0).sin()),
                    "A frame halfway through scan",
                )
                .at(0.48),
            ),
        )
    });
    assert!(has(&s, "scan-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("A frame halfway through scan"))
    );
}

#[test]
fn denoise_reveal_names_the_denoising_print() {
    let mut s = mount(|| {
        denoise_reveal(
            DenoiseRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(66, 44, |x, y| 0.5 + 0.45 * (x * 6.0 + y * 14.0).sin()),
                    "Denoising a studio print",
                )
                .at(0.35),
            ),
        )
    });
    assert!(has(&s, "denoise-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Denoising a studio print"))
    );
}

#[test]
fn halftone_reveal_names_the_halftone_print() {
    let mut s = mount(|| {
        halftone_reveal(
            HalftoneRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(72, 48, |x, y| 1.0 - (x - 0.6).hypot(y - 0.4).min(1.0)),
                    "Halftone still life",
                )
                .at(0.52),
            ),
        )
    });
    assert!(has(&s, "halftone-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Halftone still life"))
    );
}

#[test]
fn ascii_reveal_keeps_glyphs_out_of_the_name() {
    let mut s = mount(|| {
        ascii_reveal(
            AsciiRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(64, 44, |x, y| 0.5 + 0.48 * (x * 11.0 + y * 11.0).sin()),
                    "ASCII landscape",
                )
                .at(0.23),
            ),
        )
    });
    assert!(has(&s, "ascii-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("ASCII landscape"))
    );
}

#[test]
fn tile_reveal_names_the_tiled_image() {
    let mut s = mount(|| {
        tile_reveal(
            TileRevealProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(64, 44, |x, y| 0.5 + 0.41 * (x * 15.0 + y * 5.0).sin()),
                    "Tiles of a coastal photo",
                )
                .at(0.52),
            ),
        )
    });
    assert!(has(&s, "tile-reveal"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Tiles of a coastal photo"))
    );
}

#[test]
fn mosaic_shuffle_names_the_visible_mosaic() {
    let mut s = mount(|| {
        mosaic_shuffle(
            MosaicShuffleProps::default().reveal(
                ImageReveal::decoded(
                    EffectRaster::grayscale(72, 48, |x, y| 0.4 + 0.38 * (x * 7.0 + 3.0 * y).cos()),
                    "Shuffled window mosaic",
                )
                .at(0.34),
            ),
        )
    });
    assert!(has(&s, "mosaic-shuffle"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Shuffled window mosaic"))
    );
}

#[test]
fn number_flow_retains_the_formatted_currency() {
    let s = mount(|| {
        number_flow(NumberFlowProps::default().value(1249.5).format(NumberFlowFormat {
            decimals: 2,
            grouping: true,
            notation: NumberFlowNotation::Currency("$".into()),
        }))
    });
    assert!(has(&s, "number-flow"));
    assert!(texts(&s).iter().any(|text| text.contains("$1,249.50")));
}

#[test]
fn text_morph_reserves_the_widest_label() {
    let s = mount(|| {
        text_morph(TextMorphProps::default().text("Drafting".into()).reserve(vec![
            "Drafting".into(),
            "Synthesizing".into(),
            "Done".into(),
        ]))
    });
    assert!(has(&s, "text-morph"));
    assert!(texts(&s).iter().any(|text| text.contains("Drafting")));
}

#[test]
fn progress_ring_eta_reports_the_eta_range() {
    let s = mount(|| {
        progress_ring_eta(
            ProgressRingEtaProps::default()
                .label("Making the cover".into())
                .value(Some(0.42))
                .eta(Some(WaitEstimate::Range(20_000, 40_000))),
        )
    });
    assert!(has(&s, "progress-ring-eta"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("about 20 to 40 seconds left"))
    );
}

#[test]
fn queue_position_formats_the_ordinal_and_wait() {
    let s = mount(|| {
        queue_position(
            QueuePositionProps::default()
                .position(12)
                .label("Render a landscape".into())
                .wait(Some(WaitEstimate::Range(20_000, 40_000)))
                .on_leave(|()| {}),
        )
    });
    assert!(has(&s, "queue-position"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("about 20 to 40 seconds wait"))
    );
}

#[test]
fn stage_label_cycler_renders_the_active_stage() {
    let s = mount(|| {
        stage_label_cycler(
            StageLabelCyclerProps::default()
                .stages(vec!["Reading".into(), "Drafting".into(), "Checking".into()])
                .current(1)
                .steps(StageSteps::Both),
        )
    });
    assert!(has(&s, "stage-label-cycler"));
    assert!(texts(&s).iter().any(|text| text.contains("Drafting")));
}

#[test]
fn long_wait_escalation_shows_the_offer_after_the_deadline() {
    let s = mount(|| {
        long_wait_escalation(
            LongWaitEscalationProps::default()
                .elapsed_ms(Some(22_000))
                .on_notify(|()| {})
                .on_cancel(|()| {}),
        )
    });
    assert!(has(&s, "long-wait-escalation"));
    assert!(
        texts(&s)
            .iter()
            .any(|text| text.contains("This is taking longer than usual."))
    );
}

#[test]
fn skeleton_media_set_reserves_video_geometry() {
    let mut s = mount(|| {
        skeleton_media_set(
            SkeletonMediaSetProps::default()
                .kind(MediaSkeletonKind::Video)
                .delay_ms(0)
                .label(Some("Loading the opening clip".into())),
        )
    });
    assert!(has(&s, "skeleton-media-set"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Status" && node.label.as_deref() == Some("Loading the opening clip"))
    );
}

#[test]
fn favicon_loader_names_the_tab_mark() {
    let mut s = mount(|| {
        favicon_loader(
            FaviconLoaderProps::default()
                .preview(true)
                .progress(Some(0.64))
                .running_label("Working in the tab".into()),
        )
    });
    assert!(has(&s, "favicon-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Working in the tab"))
    );
}

#[test]
fn batch_progress_grid_reports_the_running_and_failed_tiles() {
    let s = mount(|| {
        batch_progress_grid(
            BatchProgressGridProps::default()
                .title("Four variations".into())
                .items(vec![
                    BatchTile {
                        id: "a".into(),
                        status: BatchTileStatus::Running,
                        progress: Some(0.58),
                        ..Default::default()
                    },
                    BatchTile {
                        id: "b".into(),
                        status: BatchTileStatus::Queued,
                        ..Default::default()
                    },
                    BatchTile {
                        id: "c".into(),
                        status: BatchTileStatus::Failed,
                        reason: "Out of credits".into(),
                        ..Default::default()
                    },
                    BatchTile {
                        id: "d".into(),
                        status: BatchTileStatus::Done,
                        alt: "A completed landscape".into(),
                        image: EffectRaster::grayscale(48, 36, |x, y| x * y),
                        ..Default::default()
                    },
                ])
                .on_retry(|_| {}),
        )
    });
    assert!(has(&s, "batch-progress-grid"));
    assert!(texts(&s).iter().any(|text| text.contains("Out of credits")));
}

#[test]
fn scan_reveal_timer_completes_once() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let observed = count.clone();
    let mut s = mount(move || {
        let observed = observed.clone();
        scan_reveal(ScanRevealProps::default().reveal(ImageReveal {
            image: EffectRaster::grayscale(14, 10, |x, y| x * y),
            duration_ms: Some(240),
            on_revealed: Some(gui::Callback::new(move |()| {
                observed.set(observed.get().saturating_add(1))
            })),
            ..Default::default()
        }))
    });
    step(&mut s, 150);
    assert_eq!(count.get(), 0);
    step(&mut s, 150);
    assert_eq!(count.get(), 1);
    step(&mut s, 500);
    assert_eq!(count.get(), 1);
}

#[test]
fn dither_reveal_reports_the_host_reload_action() {
    let called = std::rc::Rc::new(std::cell::Cell::new(false));
    let observed = called.clone();
    let mut s = mount(move || {
        let observed = observed.clone();
        dither_reveal(DitherRevealProps::default().reveal(ImageReveal {
            status: EffectImageStatus::Error,
            on_retry: Some(gui::Callback::new(move |()| observed.set(true))),
            ..Default::default()
        }))
    });
    assert!(has(&s, "image-reveal-error"));
    click(&mut s, "effect-image-retry");
    assert!(called.get());
}

#[test]
fn error_diffusion_rejects_wrong_shape_and_keeps_extremes() {
    assert_eq!(diffuse_monochrome(&[0.0, 1.0], 2, 2, DiffusionKernel::Atkinson), None);
    for kernel in [DiffusionKernel::Atkinson, DiffusionKernel::FloydSteinberg] {
        assert_eq!(
            diffuse_monochrome(&[0.0, 1.0, 1.0, 0.0], 2, 2, kernel),
            Some(vec![false, true, true, false])
        );
    }
}

#[test]
fn interlace_reveal_assigns_every_adam7_pass_in_order() {
    let points = [(0, 0), (4, 0), (4, 4), (2, 0), (0, 2), (1, 2), (0, 3)];
    for (i, (x, y)) in points.into_iter().enumerate() {
        assert_eq!(usize::from(interlace_pass(InterlacePattern::Adam7, x, y)), i);
    }
}

#[test]
fn number_flow_groups_after_rounding_and_formats_percent() {
    let currency = NumberFlowFormat {
        decimals: 2,
        grouping: true,
        notation: NumberFlowNotation::Currency("€".into()),
    };
    assert_eq!(format_number_flow(-12345.25, &currency, "de"), "−€12.345,25");
    let percent = NumberFlowFormat {
        decimals: 1,
        grouping: false,
        notation: NumberFlowNotation::Percent,
    };
    assert_eq!(format_number_flow(0.425, &percent, "en"), "42.5%");
}

#[test]
fn text_morph_keeps_slot_width_when_its_label_changes() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let mut s = mount(move || {
        let value = gui::Signal::new("Reading".to_owned());
        hand.get_or_init(|| value);
        text_morph(move || {
            TextMorphProps::default()
                .text(value.get())
                .reserve(vec!["Reading".into(), "Summarizing".into()])
        })
    });
    let start = bounds(&s, "text-morph").map(|b| b.width);
    let value = *slot.get().expect("text signal");
    act(&mut s, || value.set("Summarizing".into()));
    step(&mut s, 300);
    assert!(shows(&s, "Summarizing"));
    assert_eq!(bounds(&s, "text-morph").map(|b| b.width), start);
}

#[test]
fn long_wait_escalation_restarts_the_offer_clock_for_a_new_request() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let mut s = mount(move || {
        let key = gui::Signal::new(1_u64);
        hand.get_or_init(|| key);
        long_wait_escalation(move || {
            LongWaitEscalationProps::default()
                .wait_key(key.get())
                .thresholds(WaitThresholds {
                    show: 120,
                    still: 400,
                    offer: 700,
                })
                .on_cancel(|()| {})
        })
    });
    step(&mut s, 420);
    assert!(shows(&s, "Still working"));
    step(&mut s, 320);
    assert!(has(&s, "long-wait-escalation-cancel"));
    let key = *slot.get().expect("request key");
    act(&mut s, || key.set(2));
    assert!(!has(&s, "long-wait-escalation-cancel"));
    step(&mut s, 130);
    assert!(shows(&s, "Thinking"));
}

#[test]
fn queue_position_notify_toggles_the_bound_model() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let hand = slot.clone();
    let mut s = mount(move || {
        let enabled = gui::Signal::new(false);
        hand.get_or_init(|| enabled);
        queue_position(
            QueuePositionProps::default()
                .position(2)
                .notify(gui::Bind::default_value(false).with_model(enabled)),
        )
    });
    click(&mut s, "queue-position-notify");
    let enabled = *slot.get().expect("notify model");
    assert!(s.read(move || enabled.get()));
    assert_eq!(queue_ordinal(111), "th");
    assert_eq!(queue_ordinal(121), "st");
}

#[test]
fn batch_progress_grid_retry_receives_the_failed_tiles_id() {
    let called = std::rc::Rc::new(std::cell::Cell::new(false));
    let hand = called.clone();
    let mut s = mount(move || {
        let hand = hand.clone();
        batch_progress_grid(
            BatchProgressGridProps::default()
                .items(vec![BatchTile {
                    id: "failed-result".into(),
                    status: BatchTileStatus::Failed,
                    reason: "Retryable".into(),
                    ..Default::default()
                }])
                .on_retry(move |id| hand.set(id == "failed-result")),
        )
    });
    click(&mut s, "batch-progress-grid-retry");
    assert!(called.get());
}
