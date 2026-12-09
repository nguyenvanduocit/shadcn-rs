//! Image Studio B37 scenarios.

#![expect(clippy::expect_used, reason = "a missing fixture or request fails the scenario")]

use crate::support::*;
use chatcn::image_studio::*;
use gui::NamedKey;

fn sample() -> Option<StudioRaster> {
    let rgba: Vec<_> = (0..48_u8)
        .flat_map(|y| {
            (0..64_u8).flat_map(move |x| {
                if y < 22 {
                    [88_u8.saturating_add(x), 150_u8.saturating_add(y), 187, 255]
                } else if x.abs_diff(31) < y.saturating_sub(6) {
                    [183, 88_u8.saturating_add(y), 72, 255]
                } else {
                    [133, 104, 146, 255]
                }
            })
        })
        .collect();
    StudioRaster::new(64, 48, rgba)
}

fn mask() -> Option<MaskSource> {
    MaskSource::new(
        64,
        48,
        (0..48_u8)
            .flat_map(|y| {
                (0..64_u8).map(move |x| {
                    if y >= 22 && x.abs_diff(31) < y.saturating_sub(6) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect::<Vec<_>>(),
    )
}

#[test]
fn palette_extract_scenario() {
    let mut s = mount(|| palette_extract(PaletteExtractProps::default().src(sample()).on_apply_shift(|_| {})));
    click(&mut s, "palette-extract-shift");
    assert!(has(&s, "palette-extract-apply"));
    assert!(shows(&s, "Extracted palette"));
}

#[test]
fn character_sheet_scenario() {
    let mut s = mount(|| {
        character_sheet(
            CharacterSheetProps::default()
                .name("Mara".to_owned())
                .views(vec![CharacterView {
                    id: "front".into(),
                    label: "Front".into(),
                    kind: "Angle".into(),
                    content: sample().and_then(|r| r.image()),
                    ..Default::default()
                }])
                .max_pinned(1)
                .consistency(Some(0.89)),
        )
    });
    click(&mut s, "character-sheet-pin");
    assert!(has(&s, "character-sheet"));
    assert!(shows(&s, "1 references pinned"));
}

#[test]
fn layer_stack_scenario() {
    let mut s = mount(|| {
        layer_stack(
            LayerStackProps::default()
                .layers(vec![StudioLayer {
                    id: "stone".into(),
                    name: "Stone".into(),
                    content: sample().and_then(|r| r.image()),
                    ..Default::default()
                }])
                .on_visibility_change(|_| {})
                .on_regenerate(|_| {}),
        )
    });
    click(&mut s, "layer-stack-select");
    assert!(has(&s, "layer-stack-prompt"));
    assert!(has(&s, "layer-stack-prompt"));
}

#[test]
fn remix_lineage_scenario() {
    let mut s = mount(|| {
        remix_lineage(RemixLineageProps::default().nodes(vec![
            LineageNode {
                id: "root".into(),
                label: "Original".into(),
                src: sample().and_then(|r| r.image()),
                ..Default::default()
            },
            LineageNode {
                id: "edit".into(),
                parent_id: Some("root".into()),
                label: "Change light".into(),
                created_at: 1,
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "remix-lineage-fold");
    assert!(has(&s, "remix-lineage-detail"));
    assert!(has(&s, "remix-lineage-detail"));
}

#[test]
fn describe_image_scenario() {
    let mut s = mount(|| {
        describe_image(
            DescribeImageProps::default()
                .default_image(Some(DescribeImageSource {
                    image: sample().and_then(|r| r.image()),
                    alt: "Desert study".into(),
                    name: "study.png".into(),
                    media_type: "image/png".into(),
                    size: 800,
                }))
                .prompts(Some(vec!["Desert clay in the late afternoon".into()]))
                .on_use(|_| {}),
        )
    });
    click(&mut s, "describe-image-edit");
    assert!(has(&s, "describe-image-edit-field"));
    assert!(has(&s, "describe-image-edit-field"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "describe-image-edit-field"));
}

#[test]
fn preference_pair_scenario() {
    let mut s = mount(|| {
        preference_pair(PreferencePairProps::default().pairs(vec![PreferencePairItem {
            id: "study".into(),
            a: PreferenceImage {
                image: sample().and_then(|r| r.image()),
                alt: "Desert study".into(),
            },
            b: PreferenceImage {
                image: sample().and_then(|r| r.image()),
                alt: "Second view".into(),
            },
            prompt: Some("Evening color study".into()),
        }]))
    });
    click(&mut s, "preference-pair-skip");
    assert!(has(&s, "preference-pair-undo"));
    assert!(shows(&s, "No pairs left"));
    click(&mut s, "preference-pair-undo");
    assert!(has(&s, "preference-pair-a"));
}

#[test]
fn collection_board_scenario() {
    let mut s = mount(|| {
        collection_board(
            CollectionBoardProps::default()
                .images(vec![CollectionImage {
                    id: "study".into(),
                    image: sample().and_then(|r| r.image()),
                    alt: "Desert study".into(),
                    width: 64,
                    height: 48,
                    has_alpha: false,
                }])
                .default_boards(vec![CollectionBoard {
                    id: "edits".into(),
                    name: "Edits".into(),
                    ..Default::default()
                }])
                .on_delete(|_| {}),
        )
    });
    click(&mut s, "collection-board-image");
    assert!(has(&s, "collection-board-delete"));
    assert!(shows(&s, "1 selected"));
    click(&mut s, "collection-board-delete");
    assert!(has(&s, "collection-board-undo"));
    click(&mut s, "collection-board-undo");
    assert!(has(&s, "collection-board-image"));
}

#[test]
fn prompt_history_scenario() {
    let mut s = mount(|| {
        prompt_history(
            PromptHistoryProps::default()
                .entries(vec![PromptHistoryEntry {
                    id: "study".into(),
                    prompt: "Desert clay in the late afternoon".into(),
                    model: "Studio".into(),
                    starred: true,
                    images: sample().and_then(|r| r.image()).into_iter().collect(),
                    ..Default::default()
                }])
                .on_reuse(|_| {}),
        )
    });
    click(&mut s, "prompt-history-starred");
    assert!(has(&s, "prompt-history-reuse"));
    assert!(has(&s, "prompt-history-reuse"));
}

#[test]
fn node_canvas_scenario() {
    let mut s = mount(|| {
        node_canvas(
            NodeCanvasProps::default().default_nodes(
                MEDIA_NODE_SPECS
                    .iter()
                    .take(2)
                    .enumerate()
                    .map(|(i, s)| s.node(s.id, f32::from(u16::try_from(i).unwrap_or_default()) * 180.0, 20.0))
                    .collect(),
            ),
        )
    });
    click(&mut s, "node-canvas-zoom-in");
    assert!(has(&s, "node-canvas-plane"));
    assert!(has(&s, "node-canvas-plane"));
    assert_eq!(count(&s, "node-canvas-node"), 2);
}

#[test]
fn node_card_set_scenario() {
    let mut s = mount(|| node_palette(NodePaletteProps::default().on_add(|_| {})));
    click(&mut s, "node-palette-entry");
    assert!(has(&s, "node-palette"));
    assert!(shows(&s, "Prompt"));
}

#[test]
fn image_export_dialog_scenario() {
    let mut s = mount(|| {
        image_export_dialog(
            ImageExportDialogProps::default()
                .images(vec![CollectionImage {
                    id: "study".into(),
                    width: 640,
                    height: 480,
                    ..Default::default()
                }])
                .on_export(|_| {}),
        )
    });
    click(&mut s, "image-export-trigger");
    assert!(has(&s, "image-export-dialog"));
    assert!(has(&s, "image-export-dialog"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "image-export-dialog"));
}

#[test]
fn mask_overlay_scenario() {
    let mut s = mount(|| {
        mask_overlay(
            MaskOverlayProps::default()
                .src(sample())
                .alt("Desert study".to_owned())
                .width(64)
                .height(48)
                .mask(mask()),
        )
    });
    click(&mut s, "mask-overlay-mode");
    assert!(has(&s, "mask-overlay"));
    assert!(texts(&s).iter().any(|t| t.contains("64 × 48")));
}

#[test]
fn click_segment_scenario() {
    let mut s = mount(|| {
        click_segment(
            ClickSegmentProps::default()
                .src(sample())
                .alt("Desert study".to_owned())
                .on_segment(|request| {
                    request.finish(Ok(mask().map(|mask| SegmentResult {
                        mask,
                        label: "Dunes".into(),
                    })))
                }),
        )
    });
    click(&mut s, "click-segment-surface");
    assert!(has(&s, "click-segment-undo"));
    assert!(shows(&s, "1 selection points"));
    click(&mut s, "click-segment-undo");
    assert!(shows(&s, "Click the subject or move the crosshair and press Enter"));
}

#[test]
fn background_remover_scenario() {
    let mut s = mount(|| {
        background_remover(
            BackgroundRemoverProps::default()
                .src(sample())
                .alt("Desert study".to_owned())
                .mask(mask())
                .on_export(|_| {}),
        )
    });
    click(&mut s, "background-remover-keep");
    assert!(has(&s, "background-remover-export"));
    assert!(has(&s, "background-remover-export"));
}

#[test]
fn outpaint_canvas_scenario() {
    let mut s = mount(|| {
        outpaint_canvas(
            OutpaintCanvasProps::default()
                .src(sample().and_then(|r| r.image()))
                .width(640.0)
                .height(480.0)
                .on_generate(|_| {}),
        )
    });
    click(&mut s, "outpaint-canvas-handle");
    assert!(has(&s, "outpaint-canvas-undo"));
    assert!(shows(&s, "648 × 480 px"));
    click(&mut s, "outpaint-canvas-undo");
    assert!(shows(&s, "640 × 480 px"));
}

#[test]
fn relight_sphere_scenario() {
    let mut s = mount(|| relight_sphere(RelightSphereProps::default().temperature(Some(true))));
    click(&mut s, "relight-sphere-preset");
    assert!(has(&s, "relight-sphere-orbit"));
    assert!(shows(&s, "Light direction · 0"));
}

#[test]
fn camera_angle_gizmo_scenario() {
    let mut s = mount(|| {
        camera_angle_gizmo(
            CameraAngleGizmoProps::default()
                .src(sample().and_then(|r| r.image()))
                .alt("Desert study".to_owned()),
        )
    });
    click(&mut s, "camera-angle-gizmo-distance");
    assert!(has(&s, "camera-angle-gizmo-copy"));
    assert!(shows(&s, "Close shot from front, at eye level"));
}

#[test]
fn sketch_pad_scenario() {
    let mut s = mount(|| {
        sketch_pad(SketchPadProps::default().default_items(vec![SketchItem {
            tool: SketchTool::Ellipse,
            points: vec![(0.2, 0.2), (0.75, 0.75)],
            color: [51, 107, 189, 255],
            width: 0.02,
            filled: false,
        }]))
    });
    click(&mut s, "sketch-pad-clear");
    assert!(has(&s, "sketch-pad-undo"));
    assert!(shows(&s, "Draw a sketch"));
    click(&mut s, "sketch-pad-undo");
    assert!(!shows(&s, "Draw a sketch"));
}

#[test]
fn realtime_canvas_scenario() {
    let mut s = mount(|| realtime_canvas(RealtimeCanvasProps::default().on_frame(|_| {})));
    click(&mut s, "realtime-canvas-pause");
    assert!(has(&s, "realtime-canvas-prompt"));
    assert!(shows(&s, "Paused"));
    click(&mut s, "realtime-canvas-pause");
    assert!(shows(&s, "Live"));
}

#[test]
fn palette_extract_ignores_transparent_pixels() {
    let image = StudioRaster::new(2, 1, vec![255, 0, 0, 0, 0, 255, 0, 255]).expect("one visible pixel");
    assert_eq!(
        extract_palette(&image, 6),
        vec![PaletteSwatch {
            rgb: [0, 255, 0],
            percent: 10_000
        }]
    );
}

#[test]
fn background_remover_keeps_untouched_rgb() {
    let image = StudioRaster::new(1, 1, vec![40, 80, 110, 255]).expect("one pixel");
    let mask = MaskSource::new(1, 1, vec![100]).expect("one alpha");
    let result = cutout(&image, Some(&mask), &[]).expect("matching matte");
    assert_eq!(result.rgba(), &[40, 80, 110, 100]);
}

#[test]
fn sketch_snapshot_eraser_reveals_the_paper() {
    let mark = SketchItem {
        tool: SketchTool::Brush,
        points: vec![(0.5, 0.5)],
        color: [0, 0, 0, 255],
        width: 2.0,
        filled: false,
    };
    let snapshot = SketchSnapshot {
        items: vec![
            mark.clone(),
            SketchItem {
                tool: SketchTool::Eraser,
                ..mark
            },
        ],
        width: 1,
        aspect: 1.0,
    };
    assert_eq!(snapshot.raster([255; 4]).expect("drawn pixel").rgba(), &[255; 4]);
}

#[test]
fn describe_image_discards_a_superseded_answer() {
    use std::cell::{OnceCell, RefCell};
    use std::rc::Rc;

    let model = Rc::new(OnceCell::new());
    let store_model = model.clone();
    let requests: Rc<RefCell<Vec<DescribeImageRequest>>> = Rc::new(RefCell::new(Vec::new()));
    let capture = requests.clone();
    let source = |name: &str| DescribeImageSource {
        image: None,
        name: name.into(),
        alt: name.into(),
        media_type: "image/png".into(),
        size: 128,
    };
    let mut s = mount(move || {
        let input = gui::Signal::new(Some(source("first")));
        store_model.get_or_init(|| input);
        let capture = capture.clone();
        describe_image(
            DescribeImageProps::default()
                .image_model(input)
                .on_describe(move |request| {
                    capture.borrow_mut().push(request);
                }),
        )
    });

    let first = requests.borrow().first().cloned().expect("first request");
    let input = *model.get().expect("image model");
    act(&mut s, || input.set(Some(source("second"))));
    let second = requests.borrow().last().cloned().expect("second request");
    assert_ne!(first.source.name, second.source.name);
    act(&mut s, || first.finish(Ok(vec!["Superseded prompt".into()])));
    assert!(!shows(&s, "Superseded prompt"));
    act(&mut s, || second.finish(Ok(vec!["Current prompt".into()])));
    assert!(shows(&s, "Current prompt"));
}

#[test]
fn preference_pair_undo_restores_the_exact_choice() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let choices = Rc::new(RefCell::new(Vec::new()));
    let undone = Rc::new(RefCell::new(Vec::new()));
    let capture = choices.clone();
    let undo_capture = undone.clone();
    let mut s = mount(move || {
        let capture = capture.clone();
        let undo_capture = undo_capture.clone();
        preference_pair(
            PreferencePairProps::default()
                .pairs(vec![PreferencePairItem {
                    id: "original".into(),
                    ..Default::default()
                }])
                .on_choose(move |(choice, pair)| capture.borrow_mut().push((choice, pair.id)))
                .on_undo(move |(choice, pair)| undo_capture.borrow_mut().push((choice, pair.id))),
        )
    });
    click(&mut s, "preference-pair-skip");
    click(&mut s, "preference-pair-undo");
    assert_eq!(*choices.borrow(), [(PreferenceChoice::Skip, "original".into())]);
    assert_eq!(*choices.borrow(), *undone.borrow());
    assert!(has(&s, "preference-pair-skip"));
}

#[test]
fn image_export_rejects_an_oversized_held_scale() {
    use std::cell::Cell;
    use std::rc::Rc;

    let exports = Rc::new(Cell::new(0_u32));
    let capture = exports.clone();
    let mut s = mount(move || {
        let capture = capture.clone();
        image_export_dialog(
            ImageExportDialogProps::default()
                .images(vec![CollectionImage {
                    id: "large".into(),
                    width: 4800,
                    height: 2400,
                    ..Default::default()
                }])
                .value(ExportSettings {
                    scale: 2.0,
                    ..Default::default()
                })
                .on_export(move |_| capture.set(capture.get().saturating_add(1))),
        )
    });
    click(&mut s, "image-export-trigger");
    click(&mut s, "image-export-start");
    assert_eq!(exports.get(), 0);
}

#[test]
fn character_sheet_does_not_exceed_the_pin_limit() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let ids = Rc::new(RefCell::new(Vec::<String>::new()));
    let capture = ids.clone();
    let mut s = mount(move || {
        let capture = capture.clone();
        character_sheet(
            CharacterSheetProps::default()
                .max_pinned(0)
                .views(vec![CharacterView {
                    id: "angle".into(),
                    label: "Angle".into(),
                    ..Default::default()
                }])
                .on_pinned_change(move |next| *capture.borrow_mut() = next),
        )
    });
    click(&mut s, "character-sheet-pin");
    assert!(ids.borrow().is_empty());
    assert!(shows(&s, "0 references pinned"));
}

#[test]
fn mask_coverage_counts_partial_alpha() {
    let mask = MaskSource::new(1, 1, vec![128]).expect("one alpha sample");
    assert!((mask.coverage() - 128.0 / 255.0).abs() < 0.000001);
}
