//! Image Studio B38 scenarios.

#![expect(clippy::expect_used, reason = "a missing fixture or request fails the scenario")]

use crate::support::*;
use chatcn::image_studio::*;

fn raster() -> Option<StudioRaster> {
    let pixels = (0..48_u8)
        .flat_map(|y| {
            (0..64_u8).flat_map(move |x| {
                if y < 22 {
                    [42_u8.saturating_add(x), 80_u8.saturating_add(y), 142, 255]
                } else if x.abs_diff(35) <= y.saturating_sub(10) {
                    [151, 62_u8.saturating_add(y), 123, 255]
                } else {
                    [71, 66, 117, 255]
                }
            })
        })
        .collect::<Vec<_>>();
    StudioRaster::new(64, 48, pixels)
}

fn sample() -> Option<gui::ImageSource> {
    raster().and_then(|raster| raster.image())
}

fn image(id: &str, alt: &str) -> StudioImage {
    StudioImage {
        id: id.into(),
        src: sample(),
        alt: alt.into(),
        width: 64,
        height: 48,
        ..Default::default()
    }
}

#[test]
fn text_in_image_edit_scenario() {
    let mut s = mount(|| {
        text_in_image_edit(
            TextInImageEditProps::default()
                .src(sample())
                .regions(vec![ImageTextRegion {
                    id: "title".into(),
                    text: "Desert notes".into(),
                    bounds: ImageTextBounds {
                        x: 0.2,
                        y: 0.3,
                        width: 0.5,
                        height: 0.15,
                    },
                    ..Default::default()
                }])
                .on_edit(|request| request.answer.finish(Ok(None))),
        )
    });
    click(&mut s, "text-in-image-edit-line");
    assert!(has(&s, "text-in-image-edit-input"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "text-in-image-edit-input"));
}

#[test]
fn generation_feed_scenario() {
    let mut s = mount(|| {
        generation_feed(
            GenerationFeedProps::default()
                .groups(vec![GenerationGroup {
                    id: "first".into(),
                    prompt: "An abstract desert at dusk".into(),
                    images: vec![image("first", "Desert at dusk"), image("second", "Dunes in violet")],
                    ..Default::default()
                }])
                .on_open(|_| {}),
        )
    });
    click(&mut s, "generation-feed-image");
    assert!(has(&s, "generation-feed"));
    assert!(shows(&s, "An abstract desert at dusk"));
}

#[test]
fn generation_lightbox_scenario() {
    let mut s = mount(|| {
        generation_lightbox(
            GenerationLightboxProps::default()
                .images(vec![image("a", "Dunes"), image("b", "Evening dunes")])
                .prompt("Desert study".to_owned())
                .default_open(true),
        )
    });
    click(&mut s, "generation-lightbox-next");
    assert!(has(&s, "generation-lightbox-image"));
    assert!(shows(&s, "Image 2 of 2"));
}

#[test]
fn variation_actions_scenario() {
    let mut s = mount(|| {
        variation_actions(VariationActionsProps::default().on_action(|request| request.answer.finish(Ok(()))))
    });
    click(&mut s, "variation-actions-action");
    assert!(has(&s, "variation-actions"));
    assert!(shows(&s, "Vary subtle · Done"));
}

#[test]
fn quad_grid_select_scenario() {
    let mut s = mount(|| {
        quad_grid_select(
            QuadGridSelectProps::default()
                .images(vec![
                    image("a", "First dune"),
                    image("b", "Second dune"),
                    image("c", "Third dune"),
                    image("d", "Fourth dune"),
                ])
                .on_action(|r| r.answer.finish(Ok(()))),
        )
    });
    click(&mut s, "quad-grid-select-tile");
    assert!(has(&s, "quad-grid-select-action"));
    assert!(has(&s, "quad-grid-select-tile"));
}

#[test]
fn edit_history_strip_scenario() {
    let mut s = mount(|| {
        edit_history_strip(
            EditHistoryStripProps::default()
                .steps(vec![
                    EditHistoryStep {
                        id: "original".into(),
                        label: "Original".into(),
                        src: sample(),
                        ..Default::default()
                    },
                    EditHistoryStep {
                        id: "edit".into(),
                        parent_id: Some("original".into()),
                        label: "Relit".into(),
                        src: sample(),
                        ..Default::default()
                    },
                ])
                .on_restore(|_| {}),
        )
    });
    click(&mut s, "edit-history-strip-step");
    assert!(has(&s, "edit-history-strip-restore"));
    assert!(shows(&s, "1. Original · Ready"));
}

#[test]
fn upscale_compare_scenario() {
    let mut s = mount(|| {
        upscale_compare(
            UpscaleCompareProps::default()
                .before(image("base", "Original dunes"))
                .after(Some(StudioImage {
                    width: 128,
                    height: 96,
                    ..image("up", "Upscaled dunes")
                })),
        )
    });
    click(&mut s, "upscale-compare-lens");
    assert!(has(&s, "upscale-compare-loupe"));
    assert!(has(&s, "upscale-compare-divider"));
}

#[test]
fn inpaint_brush_scenario() {
    let mut s = mount(|| inpaint_brush(InpaintBrushProps::default().src(raster()).width(64).height(48)));
    click(&mut s, "inpaint-brush-invert");
    assert!(has(&s, "inpaint-brush-surface"));
    assert!(shows(&s, "100% selected"));
}

#[test]
fn imagine_bar_scenario() {
    let mut s = mount(|| {
        imagine_bar(
            ImagineBarProps::default()
                .models(vec![StudioImageModel {
                    id: "studio".into(),
                    name: "Studio".into(),
                    credits: 2,
                    ..Default::default()
                }])
                .default_value("Dunes at blue hour".into())
                .on_generate(|_| {}),
        )
    });
    click(&mut s, "imagine-bar-generate");
    assert!(has(&s, "imagine-bar-prompt"));
    assert!(shows(&s, "2 credits"));
}

#[test]
fn prompt_builder_scenario() {
    let mut s = mount(|| {
        prompt_builder(PromptBuilderProps::default().rows(vec![PromptBuilderRow {
            id: "light".into(),
            label: "Lighting".into(),
            options: vec!["Blue hour".into(), "Soft daylight".into()],
            placeholder: "Add a lighting term".into(),
        }]))
    });
    click(&mut s, "prompt-builder-term");
    assert!(has(&s, "prompt-builder-compiled"));
    assert!(shows(&s, "Blue hour"));
}

#[test]
fn image_model_picker_scenario() {
    let mut s = mount(|| {
        image_model_picker(ImageModelPickerProps::default().models(vec![
            StudioImageModel {
                id: "studio".into(),
                name: "Studio".into(),
                credits: 2,
                speed_seconds: 8,
                quality: 4,
                ..Default::default()
            },
            StudioImageModel {
                id: "detail".into(),
                name: "Detail".into(),
                credits: 4,
                speed_seconds: 16,
                quality: 5,
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "image-model-picker-model");
    assert!(has(&s, "image-model-picker-options"));
    assert!(shows(&s, "Studio · 2 credits"));
}

#[test]
fn resolution_picker_scenario() {
    let mut s = mount(|| {
        resolution_picker(
            ResolutionPickerProps::default()
                .aspect_ratio("3:2".to_owned())
                .max_megapixels(Some(4.0)),
        )
    });
    click(&mut s, "resolution-picker-size");
    assert!(has(&s, "resolution-picker"));
    assert!(shows(&s, "1024 × 704 · 0.7 MP"));
}

#[test]
fn batch_stepper_scenario() {
    let mut s = mount(|| batch_stepper(BatchStepperProps::default().credits_per_image(3).balance(Some(9))));
    click(&mut s, "batch-stepper-plus");
    assert!(has(&s, "batch-stepper-value"));
    assert!(shows(&s, "6 credits · 9 available"));
}

#[test]
fn reference_tray_scenario() {
    let mut s = mount(|| {
        reference_tray(ReferenceTrayProps::default().default_value(vec![StudioReference {
            id: "dunes".into(),
            src: sample(),
            alt: "Dunes".into(),
            kind: ReferenceKind::Style,
            weight: 75,
        }]))
    });
    click(&mut s, "reference-tray-kind");
    assert!(has(&s, "reference-tray-card"));
    assert!(shows(&s, "Character"));
}

#[test]
fn moodboard_scenario() {
    let mut s = mount(|| {
        moodboard(
            MoodboardProps::default()
                .default_name("Desert palette".into())
                .default_items(vec![MoodboardItem {
                    id: "dunes".into(),
                    src: sample(),
                    alt: "Violet dunes".into(),
                    width: 64,
                    height: 48,
                }]),
        )
    });
    click(&mut s, "moodboard-name");
    assert!(has(&s, "moodboard-name-input"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(shows(&s, "Desert palette"));
}

#[test]
fn generation_metadata_scenario() {
    let mut s = mount(|| {
        generation_metadata(GenerationMetadataProps::default().parameters(ImageParameters{prompt:"Blue hour over a wide valley with folded dunes and traces of gold where the last sunlight touches the edge of the eastern ridge.".into(),model:"Studio".into(),seed:Some(42),width:640,height:480,..Default::default()}))
    });
    click(&mut s, "generation-metadata-expand");
    assert!(has(&s, "generation-metadata"));
    assert!(shows(&s, "Show less"));
}

#[test]
fn moderation_blur_gate_scenario() {
    let mut s = mount(|| {
        moderation_blur_gate(
            ModerationBlurGateProps::default()
                .src(sample())
                .alt("A gated preview".to_owned())
                .policy(ModerationPolicy::AgeGate),
        )
    });
    click(&mut s, "moderation-blur-gate-show");
    assert!(has(&s, "moderation-blur-gate-age"));
    assert!(!has(&s, "moderation-blur-gate-hide"));
    click(&mut s, "moderation-blur-gate-age-confirm");
    assert!(has(&s, "moderation-blur-gate-hide"));
}

#[test]
fn provenance_badge_scenario() {
    let mut s = mount(|| {
        provenance_badge(
            ProvenanceBadgeProps::default()
                .status(ProvenanceStatus::Verified)
                .issuer(Some("Studio".into()))
                .history(vec![ProvenanceEntry {
                    id: "initial".into(),
                    action: "Generated".into(),
                    tool: "Studio".into(),
                    generative: true,
                    ..Default::default()
                }]),
        )
    });
    click(&mut s, "provenance-badge-trigger");
    assert!(has(&s, "provenance-badge-details"));
    assert!(shows(&s, "Generated · Generative"));
}

#[test]
fn blocked_moderation_never_mounts_a_controlled_reveal() {
    use gui::IntoElement;
    let s = mount(|| {
        moderation_blur_gate(
            ModerationBlurGateProps::default()
                .children(Some(gui::text("Sensitive subject").named("gated-media").into_element()))
                .policy(ModerationPolicy::Blocked)
                .revealed(true),
        )
    });
    assert!(!has(&s, "gated-media"));
    assert!(!has(&s, "moderation-blur-gate-show"));
}

#[test]
fn resolution_budget_is_checked_after_upscale() {
    let value = ResolutionValue { size: 1024, upscale: 2 };
    let choice = resolution_choice(value, "1:1", 64, Some(4.0));
    assert_eq!((choice.width, choice.height), (2048, 2048));
    assert!(choice.locked);
}

#[test]
fn imagine_flags_preserve_prompt_content_and_clamp_count() {
    let (prompt, params) = parse_flags(
        "Fine-grain  dunes --ar 3:2 --count 88 --seed 42",
        ImagineParams::default(),
        &["3:2".to_owned()],
        8,
    );
    assert_eq!(prompt, "Fine-grain  dunes");
    assert_eq!(
        (params.aspect.as_str(), params.count, params.seed),
        ("3:2", 8, Some(42))
    );
}

#[test]
fn inpaint_empty_inversion_produces_opaque_coverage() {
    let mask = InpaintMask {
        width: 2,
        height: 2,
        strokes: Vec::new(),
        inverted: true,
    };
    assert_eq!(mask.raster().expect("valid dimensions").alpha(), &[255; 4]);
}

#[test]
fn variation_keeps_an_action_in_flight_until_the_host_answers() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let requests = Rc::new(RefCell::new(Vec::<VariationRequest>::new()));
    let capture = requests.clone();
    let mut s = mount(move || {
        let capture = capture.clone();
        variation_actions(
            VariationActionsProps::default()
                .actions(vec![VariationAction::Remix])
                .on_action(move |request| capture.borrow_mut().push(request)),
        )
    });
    click(&mut s, "variation-actions-action");
    click(&mut s, "variation-actions-action");
    assert_eq!(requests.borrow().len(), 1);
    let request = requests.borrow().first().cloned().expect("request");
    act(&mut s, || {
        request.answer.finish(Err("The renderer is unavailable".into()))
    });
    assert!(shows(&s, "Remix · Retry"));
    click(&mut s, "variation-actions-action");
    assert_eq!(requests.borrow().len(), 2);
}

#[test]
fn imagine_counts_terminal_flags_in_the_held_credit_quote() {
    use std::cell::Cell;
    use std::rc::Rc;
    let called = Rc::new(Cell::new(0_u32));
    let capture = called.clone();
    let mut s = mount(move || {
        let capture = capture.clone();
        imagine_bar(
            ImagineBarProps::default()
                .models(vec![StudioImageModel {
                    id: "studio".into(),
                    name: "Studio".into(),
                    credits: 2,
                    ..Default::default()
                }])
                .default_value("Dunes --count 8".into())
                .balance(Some(4))
                .on_generate(move |_| capture.set(capture.get().saturating_add(1))),
        )
    });
    assert!(shows(&s, "16 credits"));
    click(&mut s, "imagine-bar-generate");
    assert_eq!(called.get(), 0);
}

#[test]
fn reference_kind_and_weight_survive_reordering() {
    let mut s = mount(|| {
        reference_tray(ReferenceTrayProps::default().default_value(vec![
            StudioReference {
                id: "style".into(),
                alt: "Brushwork".into(),
                kind: ReferenceKind::Style,
                weight: 65,
                ..Default::default()
            },
            StudioReference {
                id: "shape".into(),
                alt: "Silhouette".into(),
                kind: ReferenceKind::Composition,
                weight: 25,
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "reference-tray-kind");
    assert!(shows(&s, "Character"));
    assert!(shows(&s, "Weight · 65"));
}

#[test]
fn prompt_weight_compiles_in_category_order() {
    let rows = [
        PromptBuilderRow {
            id: "light".into(),
            ..Default::default()
        },
        PromptBuilderRow {
            id: "palette".into(),
            ..Default::default()
        },
    ];
    let terms = PromptTerms::from([
        (
            "palette".into(),
            vec![WeightedTerm {
                text: "blue".into(),
                weight: TermWeight::default(),
            }],
        ),
        (
            "light".into(),
            vec![WeightedTerm {
                text: "late sun".into(),
                weight: WeightRange::default().clamp(1.5),
            }],
        ),
    ]);
    assert_eq!(compile_prompt(&rows, &terms, true, ", "), "(late sun:1.50), blue");
}
