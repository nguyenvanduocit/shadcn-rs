use std::cell::OnceCell;
use std::rc::Rc;

use chatcn::media::{
    AspectRatioPickerProps, GenerationModel, GenerationSettingsProps, GenerationStatus, ImageCompareProps,
    ImageEditMode, ImageEditRegionProps, ImageGenerationProps, ImageLoaderProps, ImageLoaderStatus, MediaGalleryProps,
    MediaItem, MediaRatio, StylePickerProps, StylePreset, ToolImageGenProps, VideoPlayerProps, aspect_ratio_picker,
    generation_settings, image_compare, image_edit_region, image_generation, image_loader, media_gallery, style_picker,
    tool_image_gen, video_player,
};
use gui::prelude::*;
use gui::{Bind, NamedKey, Signal, div, text_bound};

use crate::support::{act, bounds, click, count, has, mount, press, shows, text_in, type_text, with_role};

#[test]
fn image_generation_announces_state_and_preserves_provider_frame() {
    let slot = Rc::new(OnceCell::new());
    let handle = slot.clone();
    let mut s = mount(move || {
        let status = Signal::new(GenerationStatus::Generating);
        slot.get_or_init(|| status);
        div().width(240.0).child(image_generation(
            ImageGenerationProps::default()
                .status(move || status.get())
                .count(Some(2))
                .progress(Some(56.0)),
        ))
    });
    assert_eq!(count(&s, "image-loader-frame"), 2);
    assert!(with_role(&mut s, "ProgressIndicator").len() >= 1);
    act(&mut s, || handle.get().expect("mounted").set(GenerationStatus::Blocked));
    assert_eq!(count(&s, "image-loader-frame"), 0);
    assert!(shows(
        &s,
        "The provider did not create this image. Revise the prompt and try again."
    ));
}

#[test]
fn image_edit_region_keyboard_marks_submit_and_undo_keep_the_prompt() {
    let mut s = mount(|| {
        let result = Signal::new(String::new());
        let sent = Signal::new(0_u32);
        div()
            .width(360.0)
            .child(image_edit_region(
                ImageEditRegionProps::default()
                    .aspect_ratio(MediaRatio::Size(16, 9))
                    .alt("Ridge".to_owned())
                    .default_mode(ImageEditMode::Rect)
                    .on_submit(move |edit| {
                        result.set(edit.prompt);
                        sent.update(|n| *n += 1);
                    }),
            ))
            .child(text_bound(move || result.get()).named("edit-received"))
            .child(text_bound(move || sent.get().to_string()).named("edit-count"))
    });
    click(&mut s, "image-edit-region-image");
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::ArrowRight);
    s.key_up(NamedKey::ArrowRight);
    click(&mut s, "image-edit-region-prompt");
    type_text(&mut s, "Add snow");
    press(&mut s, NamedKey::Enter);
    assert_eq!(text_in(&s, "edit-received").as_deref(), Some("Add snow"));
    assert_eq!(text_in(&s, "edit-count").as_deref(), Some("1"));
    click(&mut s, "image-edit-region-undo");
    click(&mut s, "image-edit-region-undo");
    // Undo removed the mark: the submit button (named by its text, which the accessibility tree
    // does not copy into a label) is disabled, so pressing it sends nothing.
    click(&mut s, "image-edit-region-submit");
    assert_eq!(text_in(&s, "edit-count").as_deref(), Some("1"));
    // Redo brings the mark back and the prompt was kept, so the same edit sends again.
    click(&mut s, "image-edit-region-redo");
    click(&mut s, "image-edit-region-submit");
    assert_eq!(text_in(&s, "edit-count").as_deref(), Some("2"));
    assert_eq!(text_in(&s, "edit-received").as_deref(), Some("Add snow"));
}

#[test]
fn video_player_clamps_seek_again_when_duration_shrinks() {
    let slot = Rc::new(OnceCell::new());
    let handle = slot.clone();
    let mut s = mount(move || {
        let duration = Signal::new(30.0_f64);
        slot.get_or_init(|| duration);
        let at = Signal::new(28.0_f64);
        div().width(360.0).child(video_player(
            VideoPlayerProps::default()
                .duration(move || duration.get())
                .current_time(move || at.get())
                .on_seek(move |n| at.set(n)),
        ))
    });
    assert!(shows(&s, "0:28 / 0:30"));
    act(&mut s, || handle.get().expect("mounted").set(10.0));
    assert!(shows(&s, "0:10 / 0:10"));
    click(&mut s, "video-player-play");
    assert!(shows(&s, "0:00 / 0:10"));
    assert!(shows(&s, "Pause"));
}

#[test]
fn media_gallery_windows_thumbnails_and_space_selects_the_focused_item() {
    let mut s = mount(|| {
        let items: Vec<MediaItem> = (0..200)
            .map(|i| MediaItem {
                id: format!("media-{i}"),
                title: format!("Asset {i}"),
                ..Default::default()
            })
            .collect();
        div().width(510.0).child(media_gallery(
            MediaGalleryProps::default().items(items).group_by_day(false),
        ))
    });
    assert!(count(&s, "media-gallery-tile") < 40);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    assert!(shows(&s, "1 selected"));
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "1 selected"));
}

#[test]
fn tool_image_gen_policy_failure_uses_refusal_copy() {
    let s = mount(|| {
        let call = chatcn::agents::ToolSource::new(|| {
            chatcn::agents::ToolCallProps::new("generate_image", chatcn::ToolDisplayState::OutputError)
                .error_text(Some("content policy refusal".to_owned()))
        });
        div()
            .width(380.0)
            .child(tool_image_gen(ToolImageGenProps::default().call(call)))
    });
    assert!(shows(&s, "The provider declined this prompt. Revise it and try again."));
    assert!(!shows(&s, "content policy refusal"));
}

#[test]
fn image_loader_completion_keeps_geometry_and_removes_progress() {
    let slot = Rc::new(OnceCell::new());
    let rig = slot.clone();
    let mut s = mount(move || {
        let state = Signal::new(ImageLoaderStatus::Generating);
        rig.get_or_init(|| state);
        div().width(280.0).child(image_loader(
            ImageLoaderProps::default()
                .status(move || state.get())
                .aspect_ratio(MediaRatio::Size(16, 9))
                .progress(Some(0.52)),
        ))
    });
    let before = bounds(&s, "image-loader-frame").expect("preview frame");
    assert!(has(&s, "image-loader-status"));
    act(&mut s, || slot.get().expect("mounted").set(ImageLoaderStatus::Done));
    assert_eq!(
        bounds(&s, "image-loader-frame").expect("finished frame").height,
        before.height
    );
    assert!(!has(&s, "image-loader-status"));
}

#[test]
fn image_compare_keyboard_changes_position_and_reports_the_settled_value() {
    let mut s = mount(|| {
        let committed = Signal::new(0.0);
        div()
            .width(320.0)
            .child(image_compare(
                ImageCompareProps::default()
                    .aspect_ratio(MediaRatio::Size(16, 9))
                    .on_position_commit(move |n| committed.set(n)),
            ))
            .child(text_bound(move || format!("Committed {:.0}", committed.get())))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    s.key_up(NamedKey::ArrowRight);
    s.settle().expect("settled");
    assert!(shows(&s, "Committed 51"));
    assert!(
        with_role(&mut s, "Slider")
            .iter()
            .any(|h| h.label.as_deref() == Some("Compare Original and Edited"))
    );
}

#[test]
fn aspect_ratio_custom_step_snaps_and_preserves_locked_shape() {
    let mut s = mount(|| {
        let chosen = Signal::new("1:1".to_owned());
        div()
            .width(460.0)
            .child(aspect_ratio_picker(
                AspectRatioPickerProps::default()
                    .value(Bind::model(chosen))
                    .default_custom("1024:512".to_owned())
                    .step(32),
            ))
            .child(text_bound(move || chosen.get()).named("ratio-value"))
    });
    click(&mut s, "aspect-ratio-custom");
    assert_eq!(text_in(&s, "ratio-value").as_deref(), Some("1024:512"));
    click(&mut s, "aspect-ratio-lock");
    click(&mut s, "aspect-ratio-width");
    press(&mut s, NamedKey::ArrowUp);
    assert_eq!(text_in(&s, "ratio-value").as_deref(), Some("1056:544"));
}

#[test]
fn style_picker_keyboard_keeps_unselected_tiles_unavailable_at_cap() {
    let mut s = mount(|| {
        let value = Signal::new(vec!["a".to_owned()]);
        let styles: Vec<StylePreset> = [("a", "First"), ("b", "Second")]
            .into_iter()
            .map(|(id, label)| StylePreset {
                id: id.to_owned(),
                label: label.to_owned(),
                ..Default::default()
            })
            .collect();
        div()
            .width(320.0)
            .child(style_picker(
                StylePickerProps::default()
                    .styles(styles)
                    .multiple(true)
                    .max(Some(1))
                    .value(Bind::model(value)),
            ))
            .child(text_bound(move || value.get().join(",")))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    assert!(shows(&s, "a"));
    assert!(
        with_role(&mut s, "CheckBox")
            .iter()
            .any(|h| h.label.as_deref() == Some("Second") && h.disabled)
    );
}

#[test]
fn generation_settings_lock_follows_mounted_provider_state() {
    let slot = Rc::new(OnceCell::new());
    let rig = slot.clone();
    let mut s = mount(move || {
        let generating = Signal::new(false);
        rig.get_or_init(|| generating);
        div().width(460.0).child(generation_settings(
            GenerationSettingsProps::default()
                .models(vec![GenerationModel {
                    id: "ridge".to_owned(),
                    label: "Ridge".to_owned(),
                    ..Default::default()
                }])
                .generating(move || generating.get()),
        ))
    });
    click(&mut s, "generation-settings-advanced");
    assert!(has(&s, "generation-settings-negative"));
    act(&mut s, || slot.get().expect("mounted").set(true));
    assert!(shows(&s, "Settings are locked until this image finishes"));
    assert!(with_role(&mut s, "RadioButton").iter().any(|a| a.disabled));
}
