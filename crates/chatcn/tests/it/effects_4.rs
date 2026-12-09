//! Effects 4 scenarios.

use crate::support::{act, bounds, click, has, heard, mount, press, shows, step, texts};
use chatcn::effects::*;

#[test]
fn pixel_grid_loader_exposes_a_single_named_pattern() {
    let mut s = mount(|| {
        pixel_grid_loader(
            PixelGridLoaderProps::default()
                .pattern(LoaderPattern::Spiral)
                .grid(6)
                .size(LoaderSize::Xl)
                .label("Loading matrix".into()),
        )
    });
    assert!(has(&s, "pixel-grid-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Loading matrix"))
    );
}

#[test]
fn bayer_loader_names_the_ordered_matrix() {
    let mut s = mount(|| {
        bayer_loader(
            BayerLoaderProps::default()
                .matrix(BayerMatrix::Eight)
                .shape(PixelDot::Round)
                .size(LoaderSize::Xl)
                .label("Ordered dots".into()),
        )
    });
    assert!(has(&s, "bayer-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Ordered dots"))
    );
}

#[test]
fn dot_matrix_loader_announces_the_whole_scrolling_label() {
    let mut s = mount(|| {
        dot_matrix_loader(
            DotMatrixLoaderProps::default()
                .label("Reading 12 sources".into())
                .variant(DotMatrixVariant::Both)
                .length(Some(10)),
        )
    });
    assert!(has(&s, "dot-matrix-loader"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Reading 12 sources"))
    );
}

#[test]
fn led_matrix_keeps_real_readable_text() {
    let s = mount(|| {
        led_matrix(
            LedMatrixProps::default()
                .value(MatrixValue::Text("BUILD PASSED".into()))
                .length(Some(12))
                .live(true),
        )
    });
    assert!(has(&s, "led-matrix"));
    assert!(texts(&s).iter().any(|text| text.contains("BUILD PASSED")));
}

#[test]
fn split_flap_retains_the_departure_label() {
    let s = mount(|| {
        split_flap(
            SplitFlapProps::default()
                .value(MatrixValue::Text("DEPARTING".into()))
                .length(Some(10))
                .live(true),
        )
    });
    assert!(has(&s, "split-flap"));
    assert!(texts(&s).iter().any(|text| text.contains("DEPARTING")));
}

#[test]
fn ascii_spinner_set_keeps_glyphs_out_of_the_accessible_name() {
    let mut s = mount(|| {
        ascii_spinner_set(
            AsciiSpinnerSetProps::default()
                .kind(AsciiSpinnerKind::BrailleSnake)
                .label("Indexing the workspace".into()),
        )
    });
    assert!(has(&s, "ascii-spinner-set"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Indexing the workspace"))
    );
}

#[test]
fn braille_progress_reports_the_fraction_and_failed_state() {
    let s = mount(|| {
        braille_progress(
            BrailleProgressProps::default()
                .label("Exporting report".into())
                .value(Some(71.0))
                .status(Some(ProgressDisplayStatus::Failed)),
        )
    });
    assert!(has(&s, "braille-progress"));
    assert!(texts(&s).iter().any(|text| text.contains("71%, Failed")));
}

#[test]
fn segmented_progress_announces_percent_and_status() {
    let s = mount(|| {
        segmented_progress(
            SegmentedProgressProps::default()
                .value(43.0)
                .label("Uploading".into())
                .ticks(true),
        )
    });
    assert!(has(&s, "segmented-progress"));
    assert!(texts(&s).iter().any(|text| text.contains("43%")));
}

#[test]
fn effect_engine_names_the_shared_frame_preview() {
    let mut s = mount(|| {
        effect_engine(
            EffectEngineProps::default()
                .progress(Some(0.54))
                .dpr(2.0)
                .max_pixels(90_000),
        )
    });
    assert!(has(&s, "effect-engine"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Effect runtime preview"))
    );
}

#[test]
fn dither_image_names_the_still_image() {
    let mut s = mount(|| {
        dither_image(DitherImageProps::default().frame(EffectImageInput {
            reveal: true,
            ..EffectImageInput::decoded(
                EffectRaster::grayscale(72, 48, |x, y| 0.48 + 0.45 * (x * 13.0 - y * 7.0).sin()),
                "Dithered print",
            )
        }))
    });
    assert!(has(&s, "dither-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Dithered print"))
    );
}

#[test]
fn dither_gradient_keeps_the_overlay_as_text() {
    let s = mount(|| {
        dither_gradient(
            DitherGradientProps::default()
                .caption("Reading area".into())
                .from(0.0)
                .to(0.8)
                .smooth(true),
        )
    });
    assert!(has(&s, "dither-gradient"));
    assert!(texts(&s).iter().any(|text| text.contains("Reading area")));
}

#[test]
fn dither_field_names_the_ripple_field() {
    let mut s = mount(|| {
        dither_field(
            DitherFieldProps::default()
                .mode(DitherFieldMode::Ripple)
                .label("Pointer ripple field".into())
                .paper(Some(gui::Color::TRANSPARENT)),
        )
    });
    assert!(has(&s, "dither-field"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Pointer ripple field"))
    );
}

#[test]
fn halftone_image_preserves_the_image_name() {
    let mut s = mount(|| {
        halftone_image(HalftoneImageProps::default().frame(EffectImageInput {
            reveal: true,
            ..EffectImageInput::decoded(
                EffectRaster::grayscale(72, 50, |x, y| 1.0 - (x - 0.60).hypot(y - 0.35).min(1.0)),
                "Halftone profile",
            )
        }))
    });
    assert!(has(&s, "halftone-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Halftone profile"))
    );
}

#[test]
fn ascii_image_names_the_whole_grid() {
    let mut s = mount(|| {
        ascii_image(AsciiImageProps::default().columns(52).frame(EffectImageInput::decoded(
            EffectRaster::grayscale(72, 48, |x, y| 0.5 + 0.44 * (x * 12.0 - y * 6.0).sin()),
            "ASCII landscape",
        )))
    });
    assert!(has(&s, "ascii-image"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("ASCII landscape"))
    );
}

#[test]
fn ascii_heading_preserves_a_real_heading() {
    let s = mount(|| {
        ascii_heading(
            AsciiHeadingProps::default()
                .text("READY".into())
                .font(AsciiHeadingFont::Shadow)
                .width(Some(440.0)),
        )
    });
    assert!(has(&s, "ascii-heading"));
    assert!(texts(&s).iter().any(|text| text.contains("READY")));
}

#[test]
fn film_grain_keeps_underlying_text_readable() {
    let s = mount(|| {
        film_grain(
            FilmGrainProps::default()
                .caption("Photographic grain".into())
                .intensity(0.14)
                .animated(true),
        )
    });
    assert!(has(&s, "film-grain"));
    assert!(texts(&s).iter().any(|text| text.contains("Photographic grain")));
}

#[test]
fn loupe_exposes_keyboard_help_with_the_image_name() {
    let mut s = mount(|| {
        loupe(
            LoupeProps::default()
                .alt("Detail in a hill print".into())
                .image(EffectRaster::grayscale(90, 64, |x, y| {
                    0.5 + 0.42 * (x * 22.0 - y * 12.0).sin()
                })),
        )
    });
    assert!(has(&s, "loupe"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Group" && node.label.as_deref() == Some("Detail in a hill print, magnifier"))
    );
}

#[test]
fn dither_avatar_names_the_person_and_presence() {
    let mut s = mount(|| {
        dither_avatar(
            DitherAvatarProps::default()
                .name("Code reviewer".into())
                .status(Some(AvatarPresence::Busy))
                .size(68.0)
                .ring(true),
        )
    });
    assert!(has(&s, "dither-avatar"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|node| node.role == "Image" && node.label.as_deref() == Some("Code reviewer, busy"))
    );
}

#[test]
fn loader_delays_entry_and_reserves_its_footprint() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let out = slot.clone();
    let mut s = mount(move || {
        let pending = gui::Signal::new(true);
        out.get_or_init(|| pending);
        pixel_grid_loader(move || {
            PixelGridLoaderProps::default()
                .pending(pending.get())
                .delay_ms(300)
                .label("Delayed grid".into())
        })
    });
    let extent = bounds(&s, "pixel-grid-loader");
    step(&mut s, 280);
    assert!(!has(&s, "pixel-grid-loader-pattern"));
    step(&mut s, 30);
    assert!(has(&s, "pixel-grid-loader-pattern"));
    let pending = *slot.get().expect("pending state");
    act(&mut s, || pending.set(false));
    step(&mut s, 200);
    assert!(has(&s, "pixel-grid-loader-pattern"));
    step(&mut s, 230);
    assert!(!has(&s, "pixel-grid-loader-pattern"));
    assert_eq!(bounds(&s, "pixel-grid-loader"), extent);
}

#[test]
fn ascii_spinner_kinds_all_have_unique_names_and_frames() {
    let mut names = std::collections::BTreeSet::new();
    for kind in AsciiSpinnerKind::ALL {
        let def = kind.definition();
        assert!(names.insert(def.name));
        assert!(!def.frames.is_empty());
        assert!(def.interval_ms > 0);
    }
    assert_eq!(names.len(), 30);
}

#[test]
fn braille_progress_uses_standard_fourth_dot_bits() {
    assert_eq!(u32::from(braille_cell(0)), 0x2800);
    assert_eq!(u32::from(braille_cell(4)), 0x2847);
    assert_eq!(u32::from(braille_cell(8)), 0x28ff);
}

#[test]
fn effect_engine_respects_the_exact_pixel_cap() {
    for (w, h, limit) in [(400.0, 240.0, 90_000), (60_000.0, 3.0, 512), (23.0, 2_000.0, 7)] {
        let backing = fit_effect_backing_store(w, h, 2.0, limit);
        assert!(u64::from(backing.width) * u64::from(backing.height) <= u64::from(limit));
        assert!(backing.ratio <= 2.0);
        assert!(effect_cell_pixels(2.0, backing) > 0);
    }
}

#[test]
fn led_matrix_updates_readable_value_without_changing_board_width() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let out = slot.clone();
    let mut s = mount(move || {
        let value = gui::Signal::new(42.0_f64);
        out.get_or_init(|| value);
        led_matrix(move || {
            LedMatrixProps::default()
                .value(MatrixValue::Number(value.get()))
                .length(Some(6))
                .live(true)
        })
    });
    let extent = bounds(&s, "led-matrix").map(|b| b.width);
    let value = *slot.get().expect("matrix value");
    act(&mut s, || value.set(1234.0));
    step(&mut s, 260);
    assert!(shows(&s, "1234"));
    assert_eq!(bounds(&s, "led-matrix").map(|b| b.width), extent);
}

#[test]
fn loupe_keyboard_focus_opens_and_escape_hides_the_lens() {
    let mut s = mount(|| {
        loupe(
            LoupeProps::default()
                .image(EffectRaster::grayscale(20, 16, |x, y| x * y))
                .alt("Photo".into()),
        )
    });
    assert!(!has(&s, "loupe-lens"));
    press(&mut s, gui::NamedKey::Tab);
    assert!(has(&s, "loupe-lens"));
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 150);
    assert!(!has(&s, "loupe-lens"));
    press(&mut s, gui::NamedKey::ArrowRight);
    assert!(has(&s, "loupe-lens"));
}

#[test]
fn dither_field_pause_control_updates_the_bound_model() {
    let slot = std::rc::Rc::new(std::cell::OnceCell::new());
    let out = slot.clone();
    let mut s = mount(move || {
        let paused = gui::Signal::new(false);
        out.get_or_init(|| paused);
        dither_field(DitherFieldProps::default().paused(gui::Bind::default_value(false).with_model(paused)))
    });
    click(&mut s, "dither-field-pause");
    let paused = *slot.get().expect("pause model");
    assert!(s.read(move || paused.get()));
    assert!(shows(&s, "Play"));
}

#[test]
fn dither_gradient_linear_coverage_increases_downward_at_180_degrees() {
    let top = gradient_coverage(DitherGradientKind::Linear, 180.0, (0.5, 0.5), (0.5, 0.0));
    let bottom = gradient_coverage(DitherGradientKind::Linear, 180.0, (0.5, 0.5), (0.5, 1.0));
    assert!(top < 0.001);
    assert!(bottom > 0.999);
}

#[test]
fn dither_image_reload_calls_the_host_once_per_press() {
    let reload = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let out = reload.clone();
    let mut s = mount(move || {
        let out = out.clone();
        dither_image(DitherImageProps::default().frame(EffectImageInput {
            alt: "Missing print".into(),
            status: EffectImageStatus::Error,
            on_retry: Some(gui::Callback::new(move |()| out.set(out.get().saturating_add(1)))),
            ..Default::default()
        }))
    });
    click(&mut s, "effect-image-retry");
    assert_eq!(reload.get(), 1);
}
