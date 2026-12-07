//! Composer composites: upload queue, multimodal tray, region capture, voice-first composer, search composer, CLI
//! composer, pill composer, steer input.

use super::*;

/// Labels of the nodes of `role`.
fn labels_of(s: &mut gui::Scenario, role: &str) -> Vec<String> {
    with_role(s, role).into_iter().filter_map(|h| h.label).collect()
}

/// What the focused node's reader name is.
fn focused_label(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused)?;
    let tree = gui::access::tree(s.last(), Some(focus), 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

// ---- upload queue ----

const MB: u64 = 1024 * 1024;

fn up(id: &str, name: &str, size: u64) -> cmp::UploadQueueFile {
    cmp::UploadQueueFile::new(id, cmp::ComposerFile::new(name, "", size))
}

fn every_state() -> Vec<cmp::UploadQueueFile> {
    use cmp::UploadStatus as S;
    vec![
        up("a", "subscriptions_2026_q1.csv", 48 * MB)
            .status(S::Uploading)
            .progress(0.5)
            .bytes_per_second(Some(4 * MB)),
        up("b", "invoices_2026_03.xlsx", 10 * MB),
        up("c", "Board deck.pdf", 13 * MB)
            .status(S::Processing)
            .processing_label(Some("Extracting text".to_owned())),
        up("d", "cohort-retention.png", 2 * MB).status(S::Done),
        up("e", "churn.zip", 32 * MB)
            .status(S::Failed)
            .error(Some("Connection lost. Retry to resume.".to_owned())),
        up("f", "events.json", 65 * MB).status(S::Canceled),
    ]
}

/// An upload queue's driven files and what it called back.
#[derive(Clone, Default)]
struct Uploads {
    files: Rc<OnceCell<Signal<Vec<cmp::UploadQueueFile>>>>,
    calls: Rc<RefCell<Vec<String>>>,
    expanded: Rc<RefCell<Vec<bool>>>,
}

impl Uploads {
    fn mount(&self, first: Vec<cmp::UploadQueueFile>, collapse: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(640, 720, move || {
            let files = Signal::new(first.clone());
            let files = *rig.files.get_or_init(|| files);
            let (c1, c2, c3, c4, ex) = (
                rig.calls.clone(),
                rig.calls.clone(),
                rig.calls.clone(),
                rig.calls,
                rig.expanded,
            );
            gui::div().padding(20.0).width(560.0).child(
                cmp::upload_queue(
                    cmp::UploadQueueProps::default()
                        .collapse_when_done(collapse)
                        .files(move || files.get())
                        .on_cancel(move |id| c1.borrow_mut().push(format!("cancel {id}")))
                        .on_cancel_all(move || c2.borrow_mut().push("cancel all".to_owned()))
                        .on_retry(move |id| c3.borrow_mut().push(format!("retry {id}")))
                        .on_remove(move |id| c4.borrow_mut().push(format!("remove {id}"))),
                )
                .on_expanded_change(move |v| ex.borrow_mut().push(v)),
            )
        })
    }

    fn files(&self) -> Signal<Vec<cmp::UploadQueueFile>> {
        *self.files.get().expect("mounted")
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

#[test]
fn upload_queue_row_glyph_follows_new_file_data_under_the_same_id() {
    let rig = Uploads::default();
    let mut s = rig.mount(vec![up("a", "notes.pdf", MB)], false);
    let icons = |s: &gui::Scenario| -> Vec<gui::Icon> {
        s.last()
            .nodes
            .iter()
            .filter_map(|n| match &n.content {
                gui::layout::Content::Icon { icon, .. } => Some(*icon),
                _ => None,
            })
            .collect()
    };
    let before = icons(&s);
    let files = rig.files();
    act(&mut s, move || files.set(vec![up("a", "photo.png", MB)]));
    // Same id, same state: only the file glyph (a document, then an image) may differ.
    assert_ne!(icons(&s), before, "the row's glyph reads the row");
    assert_eq!(icons(&s).len(), before.len());
}

#[test]
fn upload_queue_names_every_bar_and_button_with_its_file() {
    let rig = Uploads::default();
    let mut s = rig.mount(every_state(), true);
    let bars = labels_of(&mut s, "ProgressIndicator");
    assert!(bars.contains(&"Total upload progress".to_owned()), "{bars:?}");
    assert!(
        bars.contains(&"Uploading subscriptions_2026_q1.csv".to_owned()),
        "{bars:?}"
    );
    let buttons = labels_of(&mut s, "Button");
    for want in [
        "Cancel all",
        "Cancel subscriptions_2026_q1.csv",
        "Cancel invoices_2026_03.xlsx",
        "Remove cohort-retention.png",
        "Retry churn.zip",
        "Remove churn.zip",
        "Retry events.json",
        "Remove events.json",
    ] {
        assert!(buttons.contains(&want.to_owned()), "{want} missing from {buttons:?}");
    }
    assert!(
        !buttons.iter().any(|b| b == "Cancel Board deck.pdf"),
        "processing has no Cancel"
    );
    assert_eq!(
        text_in(&s, "upload-queue-title").as_deref(),
        Some("Uploading 3 of 5 files")
    );
    assert!(shows(&s, "Queued") && shows(&s, "Uploaded") && shows(&s, "Canceled"));
    assert!(shows(&s, "Extracting text"));
    assert!(shows(&s, "Connection lost. Retry to resume."));
    assert_eq!(
        text_in(&s, "upload-queue-rate").as_deref(),
        Some("4.0\u{a0}MB/s, 6\u{a0}s left")
    );
}

#[test]
fn upload_queue_buttons_are_reached_by_tab_and_each_calls_back_once_with_the_id() {
    let rig = Uploads::default();
    let mut s = rig.mount(every_state(), true);
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Cancel all"));
    press(&mut s, gui::NamedKey::Enter);
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Cancel subscriptions_2026_q1.csv")
    );
    press(&mut s, gui::NamedKey::Space);
    assert_eq!(rig.calls(), ["cancel all", "cancel a"]);
    click(&mut s, "upload-queue-retry");
    click(&mut s, "upload-queue-remove");
    assert_eq!(rig.calls(), ["cancel all", "cancel a", "retry e", "remove d"]);
}

#[test]
fn upload_queue_folds_into_chips_after_the_delay_and_the_list_button_reopens_it() {
    let rig = Uploads::default();
    let mut s = rig.mount(
        vec![up("a", "a.csv", MB).status(cmp::UploadStatus::Uploading).progress(0.5)],
        true,
    );
    act(&mut s, || {
        rig.files()
            .set(vec![up("a", "a.csv", MB).status(cmp::UploadStatus::Done)]);
    });
    assert_eq!(text_in(&s, "upload-queue-title").as_deref(), Some("Uploaded 1 file"));
    step(&mut s, 790);
    assert!(has(&s, "upload-queue"), "the finished list holds for 800 ms");
    step(&mut s, 20);
    assert!(!has(&s, "upload-queue"));
    assert!(has(&s, "upload-queue-chips"));
    assert!(
        labels_of(&mut s, "Button").contains(&"Remove a.csv".to_owned()),
        "the chip removes"
    );
    assert_eq!(rig.expanded.borrow().clone(), [false]);
    click(&mut s, "upload-queue-show");
    assert!(has(&s, "upload-queue"));
    assert_eq!(rig.expanded.borrow().clone(), [false, true]);
    // A new file opens the details again by itself, and the next fold waits for it.
    act(&mut s, || {
        rig.files().update(|v| v.push(up("b", "b.pdf", MB)));
    });
    step(&mut s, 2000);
    assert!(has(&s, "upload-queue"));
}

#[test]
fn upload_queue_never_folds_when_told_not_to_and_shows_nothing_when_empty() {
    let rig = Uploads::default();
    let mut s = rig.mount(vec![up("a", "a.csv", MB).status(cmp::UploadStatus::Done)], false);
    step(&mut s, 2000);
    assert!(has(&s, "upload-queue"));
    act(&mut s, || rig.files().set(Vec::new()));
    assert!(!has(&s, "upload-queue") && !has(&s, "upload-queue-chips"));
}

#[test]
fn upload_queue_says_a_failure_by_name_and_the_end_of_the_batch_but_never_the_progress() {
    let rig = Uploads::default();
    let mut s = rig.mount(
        vec![
            up("a", "a.csv", MB).status(cmp::UploadStatus::Uploading).progress(0.1),
            up("b", "b.zip", MB).status(cmp::UploadStatus::Uploading).progress(0.1),
        ],
        false,
    );
    let said = |s: &mut gui::Scenario| labels_of(s, "Status").join("|");
    act(&mut s, || {
        rig.files().update(|v| {
            for f in v.iter_mut() {
                f.progress = 0.6;
            }
        });
    });
    assert_eq!(said(&mut s), "", "progress is never said");
    act(&mut s, || {
        rig.files().set(vec![
            up("a", "a.csv", MB).status(cmp::UploadStatus::Uploading).progress(0.7),
            up("b", "b.zip", MB)
                .status(cmp::UploadStatus::Failed)
                .error(Some("Too large.".to_owned())),
        ]);
    });
    assert_eq!(said(&mut s), "b.zip failed. Too large.");
    act(&mut s, || {
        rig.files().set(vec![
            up("a", "a.csv", MB).status(cmp::UploadStatus::Done),
            up("b", "b.zip", MB).status(cmp::UploadStatus::Failed),
        ]);
    });
    assert_eq!(said(&mut s), "Upload failed");
}

#[test]
fn upload_queue_measures_the_rate_from_progress_and_shows_it_at_most_once_a_second() {
    let rig = Uploads::default();
    let at = |p: f32| {
        vec![
            up("a", "a.csv", 10 * MB)
                .status(cmp::UploadStatus::Uploading)
                .progress(p),
        ]
    };
    let mut s = rig.mount(at(0.0), false);
    assert_eq!(text_in(&s, "upload-queue-rate").as_deref(), Some("Starting\u{2026}"));
    step(&mut s, 1000);
    act(&mut s, || rig.files().set(at(0.1)));
    assert_eq!(
        text_in(&s, "upload-queue-rate").as_deref(),
        Some("1.0\u{a0}MB/s, 9\u{a0}s left")
    );
    step(&mut s, 500);
    act(&mut s, || rig.files().set(at(0.4)));
    assert_eq!(
        text_in(&s, "upload-queue-rate").as_deref(),
        Some("1.0\u{a0}MB/s, 6\u{a0}s left"),
        "the rate holds for a second; time left follows the bytes"
    );
    step(&mut s, 600);
    act(&mut s, || rig.files().set(at(0.5)));
    let rate = text_in(&s, "upload-queue-rate").unwrap_or_default();
    assert!(
        !rate.starts_with("1.0\u{a0}MB/s"),
        "a second on, the faster samples show: {rate}"
    );
}

// ---- multimodal tray ----

/// What a tray test heard.
#[derive(Clone, Default)]
struct TrayRig {
    picks: Rc<RefCell<Vec<cmp::TrayKind>>>,
    sent: Rc<RefCell<Vec<(String, usize)>>>,
    sketches: Rc<RefCell<Vec<String>>>,
    plays: Rc<RefCell<Vec<(String, bool)>>>,
}

impl TrayRig {
    fn mount(
        &self,
        tune: fn(cmp::MultimodalTrayProps) -> cmp::MultimodalTrayProps,
        items: Vec<cmp::TrayItem>,
    ) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 640, move || {
            let r = rig.clone();
            let (p, s, k, pl) = (r.picks, r.sent, r.sketches, r.plays);
            let props = tune(
                cmp::MultimodalTrayProps::default()
                    .on_pick(move |kind| p.borrow_mut().push(kind))
                    .on_submit(move |m| s.borrow_mut().push((m.text, m.items.len())))
                    .on_sketch(move |sk| k.borrow_mut().push(sk.svg))
                    .on_play(move |id, on| pl.borrow_mut().push((id, on))),
            );
            gui::div()
                .padding(20.0)
                .padding_top(320.0)
                .width(640.0)
                .child(cmp::multimodal_tray(props).default_items(items))
        })
    }
}

fn open_tray(s: &mut gui::Scenario) {
    click(s, "prompt-input-textarea");
    press(s, gui::NamedKey::Tab);
    assert_eq!(
        focused_label(s).as_deref(),
        Some("Add photo, screen, file, voice or sketch")
    );
    press(s, gui::NamedKey::Enter);
}

#[test]
fn multimodal_tray_plus_opens_on_the_first_input_arrows_rove_and_escape_returns_to_the_message() {
    let rig = TrayRig::default();
    let mut s = rig.mount(|p| p, Vec::new());
    assert!(with_role(&mut s, "Button").iter().any(|b| b.expanded == Some(false)));
    open_tray(&mut s);
    assert!(has(&s, "multimodal-tray-panel"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Close") && b.expanded == Some(true))
    );
    assert_eq!(focused_label(&mut s).as_deref(), Some("Camera"));
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Screen"));
    press(&mut s, gui::NamedKey::End);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Sketch"));
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Camera"), "it wraps");
    press(&mut s, gui::NamedKey::Home);
    press(&mut s, gui::NamedKey::Tab);
    assert_ne!(
        focused_label(&mut s).as_deref(),
        Some("Screen"),
        "one tab stop: Tab leaves the inputs"
    );
    s.press(gui::NamedKey::Tab, gui::Modifiers::default().shift(true));
    s.settle().expect("settled");
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Camera"),
        "Shift+Tab comes back to the active input"
    );
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "multimodal-tray-panel"));
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Message"),
        "focus back in the message"
    );
    assert!(rig.picks.borrow().is_empty());
}

#[test]
fn multimodal_tray_digits_pick_once_and_an_unavailable_input_stays_focusable_with_its_reason() {
    let rig = TrayRig::default();
    let mut s = rig.mount(
        |p| p.unavailable(vec![(cmp::TrayKind::Screen, "Not on this phone".to_owned())]),
        Vec::new(),
    );
    open_tray(&mut s);
    s.shortcut('2', gui::Modifiers::default());
    s.settle().expect("settled");
    assert!(rig.picks.borrow().is_empty(), "an unavailable input does nothing");
    assert!(has(&s, "multimodal-tray-panel"));
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Screen"), "still focusable");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Screen") && b.disabled)
    );
    s.shortcut('4', gui::Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(rig.picks.borrow().clone(), [cmp::TrayKind::Voice]);
    assert!(!has(&s, "multimodal-tray-panel"), "a pick closes the tray");
}

#[test]
fn multimodal_tray_items_count_as_content_and_send_with_the_text() {
    let rig = TrayRig::default();
    let mut s = rig.mount(
        |p| p,
        vec![cmp::TrayItem::new("f", cmp::TrayItemKind::File, "prices.xlsx").size(Some(1000))],
    );
    assert!(labels_of(&mut s, "Button").contains(&"Remove prices.xlsx".to_owned()));
    click(&mut s, "send-button");
    assert_eq!(rig.sent.borrow().clone(), [(String::new(), 1)]);
    assert!(!has(&s, "attachment"), "uncontrolled, the row clears after sending");
}

#[test]
fn multimodal_tray_an_item_whose_delivery_changes_under_its_id_follows_it_in_place() {
    use cmp::AttachmentStatus as S;
    let items = Rc::new(OnceCell::new());
    let held = items.clone();
    let mut s = mount_sized(720, 640, move || {
        let list = *held.get_or_init(|| {
            Signal::new(vec![
                cmp::TrayItem::new("f", cmp::TrayItemKind::File, "prices.xlsx")
                    .size(Some(1000))
                    .status(S::Uploading)
                    .progress(0.2),
            ])
        });
        gui::div()
            .padding(20.0)
            .padding_top(320.0)
            .width(640.0)
            .child(cmp::multimodal_tray(cmp::MultimodalTrayProps::default()).items(gui::Model::bind(list)))
    });
    let list: Signal<Vec<cmp::TrayItem>> = *items.get().expect("mounted");
    let set = |s: &mut gui::Scenario, f: fn(cmp::TrayItem) -> cmp::TrayItem| {
        act(s, || list.update(|v| *v = v.drain(..).map(f).collect()));
    };
    set(&mut s, |i| i.progress(0.7));
    set(&mut s, |i| {
        i.status(S::Error).error(Some("Too large to read".to_owned()))
    });
    assert!(
        texts(&s).iter().any(|t| t.contains("Too large to read")),
        "the error shows under the same id"
    );
    set(&mut s, |i| i.status(S::Ready).error(None).size(Some(2000)));
    assert!(
        texts(&s).iter().all(|t| !t.contains("Too large to read")),
        "and goes when it is ready"
    );
    assert_eq!(count(&s, "attachment"), 1, "one tile throughout");
}

#[test]
fn multimodal_tray_sketch_pad_draws_undoes_with_cmd_z_and_attaches_an_image() {
    let rig = TrayRig::default();
    let mut s = rig.mount(|p| p, Vec::new());
    open_tray(&mut s);
    s.shortcut('5', gui::Modifiers::default());
    s.settle().expect("settled");
    assert!(has(&s, "multimodal-tray-pad"));
    let pad = bounds(&s, "multimodal-tray-pad").expect("pad");
    s.drag((pad.x + 20.0, pad.y + 20.0), (pad.x + 120.0, pad.y + 60.0));
    s.settle().expect("settled");
    s.drag((pad.x + 30.0, pad.y + 100.0), (pad.x + 200.0, pad.y + 110.0));
    s.settle().expect("settled");
    let pad_label = |s: &mut gui::Scenario| labels_of(s, "Image").into_iter().find(|l| l.starts_with("Sketch pad"));
    assert_eq!(pad_label(&mut s).as_deref(), Some("Sketch pad, 2 strokes"));
    s.shortcut('z', primary());
    s.settle().expect("settled");
    assert_eq!(pad_label(&mut s).as_deref(), Some("Sketch pad, 1 stroke"));
    click(&mut s, "multimodal-tray-attach");
    assert_eq!(rig.sketches.borrow().len(), 1, "attached once");
    assert!(rig.sketches.borrow().first().is_some_and(|svg| svg.contains("<path")));
    assert!(!has(&s, "multimodal-tray-panel"));
    assert!(has(&s, "attachment"), "uncontrolled, the sketch is added");
}

#[test]
fn multimodal_tray_voice_note_plays_from_a_named_toggle() {
    let rig = TrayRig::default();
    let mut s = rig.mount(
        |p| p,
        vec![
            cmp::TrayItem::new("v", cmp::TrayItemKind::Voice, "Voice note")
                .duration(Some(std::time::Duration::from_secs(12)))
                .peaks(vec![10, 200, 90]),
        ],
    );
    assert!(shows(&s, "0:12"));
    click(&mut s, "multimodal-tray-play");
    assert!(labels_of(&mut s, "Button").contains(&"Pause voice note".to_owned()));
    click(&mut s, "multimodal-tray-play");
    assert_eq!(
        rig.plays.borrow().clone(),
        [("v".to_owned(), true), ("v".to_owned(), false)]
    );
    click(&mut s, "multimodal-tray-voice-remove");
    assert!(!has(&s, "multimodal-tray-voice"));
}

// ---- region capture ----

type Shots = Rc<RefCell<Vec<cmp::RegionCaptureResult>>>;

/// A region capture over the gallery's 640×360 frame, laid out 640 px wide (one frame pixel per point).
fn capture_mount(shots: &Shots, rect: Option<cmp::RegionRect>, error: Option<&'static str>) -> gui::Scenario {
    let shots = shots.clone();
    mount_sized(720, 640, move || {
        let (w, h, rgba) = chatcn::gallery::composer::region_capture::frame_rgba();
        let mut props = cmp::RegionCaptureProps::new(gui::ImageSource::from_rgba(w, h, &rgba).expect("a frame"))
            .pixels(gui::Pixels::from_straight(w, h, &rgba).map(Rc::new))
            .error(error.map(str::to_owned));
        let sh = shots.clone();
        props = props.on_capture(move |r| sh.borrow_mut().push(r));
        gui::div()
            .padding(20.0)
            .width(682.0)
            .child(cmp::region_capture(props).default_rect(rect))
    })
}

fn stage(s: &gui::Scenario) -> gui::Bounds {
    bounds(s, "region-capture-frame").expect("the frame")
}

fn selection_label(s: &mut gui::Scenario) -> Option<String> {
    labels_of(s, "Button").into_iter().find(|l| l.starts_with("Selection"))
}

#[test]
fn region_capture_drag_draws_a_selection_named_by_its_size_in_frame_pixels_then_moves_and_resizes_it() {
    let shots = Shots::default();
    let mut s = capture_mount(&shots, None, None);
    let b = stage(&s);
    let k = b.width / 640.0;
    assert!(has(&s, "region-capture-prompt"), "ready: the prompt over the frame");
    s.drag((b.x + 64.0 * k, b.y + 36.0 * k), (b.x + 384.0 * k, b.y + 216.0 * k));
    s.settle().expect("settled");
    assert_eq!(text_in(&s, "region-capture-size").as_deref(), Some("320 \u{d7} 180"));
    assert_eq!(
        selection_label(&mut s).as_deref(),
        Some("Selection, 320 \u{d7} 180 pixels")
    );
    assert_eq!(count(&s, "region-capture-handle"), 8);
    // Drag inside moves it.
    let sel = bounds(&s, "region-capture-selection").expect("selection");
    s.drag((sel.x + 50.0, sel.y + 50.0), (sel.x + 50.0 + 20.0 * k, sel.y + 50.0));
    s.settle().expect("settled");
    let moved = bounds(&s, "region-capture-selection").expect("selection");
    assert!(
        (moved.x - sel.x - 20.0 * k).abs() < 1.5,
        "moved by 20 px: {} to {}",
        sel.x,
        moved.x
    );
    assert_eq!(
        text_in(&s, "region-capture-size").as_deref(),
        Some("320 \u{d7} 180"),
        "a move keeps the size"
    );
    // The bottom-right handle resizes.
    let h = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("region-capture-handle"))
        .nth(4)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("the corner handle");
    let (hx, hy) = (h.x + h.width / 2.0, h.y + h.height / 2.0);
    s.drag((hx, hy), (hx - 100.0 * k, hy - 80.0 * k));
    s.settle().expect("settled");
    assert_eq!(text_in(&s, "region-capture-size").as_deref(), Some("220 \u{d7} 100"));
}

#[test]
fn region_capture_keys_start_a_box_move_it_resize_it_and_cancel() {
    let shots = Shots::default();
    let mut s = capture_mount(&shots, None, None);
    press(&mut s, gui::NamedKey::Tab);
    assert!(focused_label(&mut s).is_some_and(|l| l.starts_with("Select a region")));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        selection_label(&mut s).as_deref(),
        Some("Selection, 256 \u{d7} 144 pixels")
    );
    assert_eq!(
        focused_label(&mut s),
        selection_label(&mut s),
        "focus is on the selection"
    );
    let x0 = bounds(&s, "region-capture-selection").expect("selection").x;
    press(&mut s, gui::NamedKey::ArrowRight);
    key(&mut s, gui::NamedKey::ArrowRight, gui::Modifiers::default().shift(true));
    let x1 = bounds(&s, "region-capture-selection").expect("selection").x;
    let k = stage(&s).width / 640.0;
    assert!(
        (x1 - x0 - 11.0 * k).abs() < 0.6,
        "1 px, then 10 with Shift: {x0} to {x1}"
    );
    key(&mut s, gui::NamedKey::ArrowDown, gui::Modifiers::default().alt(true));
    key(&mut s, gui::NamedKey::ArrowRight, gui::Modifiers::default().alt(true));
    assert_eq!(
        selection_label(&mut s).as_deref(),
        Some("Selection, 257 \u{d7} 145 pixels")
    );
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "region-capture-selection"));
    assert!(shots.borrow().is_empty());
}

#[test]
fn region_capture_enter_captures_the_region_once_at_full_resolution() {
    let shots = Shots::default();
    let mut s = capture_mount(&shots, Some(cmp::RegionRect::new(0.25, 0.5, 0.5, 0.25)), None);
    click(&mut s, "region-capture-selection");
    press(&mut s, gui::NamedKey::Enter);
    let got = shots.borrow().clone();
    assert_eq!(got.len(), 1, "captured once");
    let r = got.into_iter().next().expect("one");
    assert_eq!((r.rect.x, r.rect.y, r.rect.width, r.rect.height), (160, 180, 320, 90));
    assert_eq!(r.image.map(|i| i.size()), Some((320, 90)));
    assert!(!has(&s, "region-capture-selection"), "capturing ends selecting");
}

#[test]
fn region_capture_keeps_capture_off_for_a_tiny_region_and_a_blocked_one_says_why() {
    let shots = Shots::default();
    let mut s = capture_mount(&shots, Some(cmp::RegionRect::new(0.4, 0.4, 0.02, 0.03)), None);
    assert_eq!(
        text_in(&s, "region-capture-hint").as_deref(),
        Some("Make the region a little bigger")
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Capture") && b.disabled)
    );
    assert_eq!(
        count(&s, "region-capture-handle"),
        2,
        "two handles on a small selection"
    );
    click(&mut s, "region-capture-capture");
    assert!(shots.borrow().is_empty());
    let blocked = Shots::default();
    let mut s = capture_mount(
        &blocked,
        Some(cmp::RegionRect::new(0.1, 0.1, 0.5, 0.5)),
        Some("Capture was blocked."),
    );
    assert!(has(&s, "region-capture-error"));
    assert!(shows(&s, "Capture was blocked."));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(!has(&s, "region-capture-selection"), "the error replaces the selection");
    click(&mut s, "region-capture-capture");
    assert!(blocked.borrow().is_empty());
}

// ---- pill composer ----

/// A pill composer's driven status and what it heard.
#[derive(Clone, Default)]
struct Pill {
    status: Rc<OnceCell<Signal<SendStatus>>>,
    sent: Rc<RefCell<Vec<String>>>,
    stops: Rc<Cell<u32>>,
    handle: Rc<RefCell<Option<cmp::PromptInputHandle>>>,
}

impl Pill {
    fn mount(&self, open: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(640, 480, move || {
            let status = *rig.status.get_or_init(|| Signal::new(SendStatus::Idle));
            let (sent, stops, handle) = (rig.sent.clone(), rig.stops.clone(), rig.handle.clone());
            let p = cmp::pill_composer(
                cmp::PillComposerProps::default().input(
                    cmp::PromptInputProps::default()
                        .placeholder("Ask about this trip\u{2026}")
                        .status(move || status.get())
                        .on_submit(move |p| sent.borrow_mut().push(p.text))
                        .on_stop(move || stops.set(stops.get().saturating_add(1))),
                ),
            )
            .default_open(open)
            .tools(move || {
                *handle.borrow_mut() = cmp::use_prompt_input();
                gui::div()
            });
            gui::div().padding(20.0).padding_top(300.0).width(600.0).child(p)
        })
    }

    fn status(&self) -> Signal<SendStatus> {
        *self.status.get().expect("mounted")
    }
}

#[test]
fn pill_composer_tab_to_the_pill_opens_it_with_focus_in_the_text() {
    let rig = Pill::default();
    let mut s = rig.mount(false);
    let pill = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Ask about this trip\u{2026}, Write a message"))
        .expect("the pill, named with what it does");
    assert_eq!(pill.expanded, Some(false));
    assert!(!has(&s, "prompt-input"), "closed, the composer is not there to reach");
    press(&mut s, gui::NamedKey::Tab);
    assert!(has(&s, "pill-composer-surface"));
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Message"),
        "focus moves into the text"
    );
    type_text(&mut s, "Find a ryokan");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().clone(), ["Find a ryokan"], "sent once");
    assert!(!has(&s, "pill-composer-surface"), "a send folds it");
    assert_eq!(
        text_in(&s, "pill-composer-words").as_deref(),
        Some("Ask about this trip\u{2026}"),
        "and clears the draft"
    );
}

#[test]
fn pill_composer_escape_stops_a_reply_first_then_folds_keeping_the_draft_with_focus_on_the_pill() {
    let rig = Pill::default();
    let mut s = rig.mount(true);
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Add a day in Nara");
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1, "the reply stops first");
    assert!(has(&s, "pill-composer-surface"), "still open");
    act(&mut s, || rig.status().set(SendStatus::Idle));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "pill-composer-surface"), "then it folds");
    assert_eq!(
        text_in(&s, "pill-composer-words").as_deref(),
        Some("Add a day in Nara"),
        "the draft is kept"
    );
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Draft: Add a day in Nara, Write a message"),
        "focus is on the pill, which did not open again"
    );
    s.shortcut('/', gui::Modifiers::default());
    s.settle().expect("settled");
    assert!(has(&s, "pill-composer-surface"), "/ opens it from outside a text field");
    assert_eq!(rig.text_of(&mut s), "Add a day in Nara");
}

impl Pill {
    /// The open composer's text, read through its handle.
    fn text_of(&self, s: &mut gui::Scenario) -> String {
        let h = self.handle.borrow().clone().expect("open");
        s.read(move || h.text())
    }
}

#[test]
fn pill_composer_while_a_reply_streams_says_so_and_carries_stop() {
    let rig = Pill::default();
    let mut s = rig.mount(false);
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    assert_eq!(
        text_in(&s, "pill-composer-words").as_deref(),
        Some("Writing a reply\u{2026}")
    );
    click(&mut s, "pill-composer-stop");
    assert_eq!(rig.stops.get(), 1);
}

// ---- search composer ----

/// A search composer's query and scope, and what it searched.
#[derive(Clone, Default)]
struct Search {
    state: Rc<OnceCell<(Signal<String>, Signal<String>)>>,
    sent: Rc<RefCell<Vec<cmp::SearchSubmit>>>,
}

impl Search {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 480, move || {
            let (text, scope) = *rig
                .state
                .get_or_init(|| (Signal::new(String::new()), Signal::new("web".to_owned())));
            let sent = rig.sent;
            let c =
                cmp::search_composer(cmp::SearchComposerProps::default().on_submit(move |q| sent.borrow_mut().push(q)))
                    .model(gui::Model::bind(text))
                    .scope(gui::Model::bind(scope));
            gui::div().padding(20.0).width(680.0).child(c)
        })
    }
    fn text(&self) -> Signal<String> {
        self.state.get().expect("mounted").0
    }
    fn scope(&self) -> Signal<String> {
        self.state.get().expect("mounted").1
    }
    fn said(s: &mut gui::Scenario) -> Option<String> {
        heard(s)
            .into_iter()
            .filter(|h| h.role == "Status")
            .filter_map(|h| h.label)
            .find(|l| l.starts_with("Searching"))
    }
}

#[test]
fn search_composer_alt_digits_switch_scope_in_the_text_and_say_so() {
    let rig = Search::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "night buses");
    assert_eq!(focused_label(&mut s).as_deref(), Some("Search in Web"));
    s.shortcut('3', gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert_eq!(rig.scope().get_untracked(), "social");
    assert_eq!(rig.text().get_untracked(), "night buses", "the digit is not typed");
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Search in Social"),
        "focus stays in the text"
    );
    assert_eq!(Search::said(&mut s).as_deref(), Some("Searching Social"));
    assert!(labels_of(&mut s, "Button").iter().any(|l| l == "Search in: Social"));
    // Option with 2 on a Mac layout types ™.
    s.shortcut('\u{2122}', gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert_eq!(rig.scope().get_untracked(), "academic");
    assert!(
        shows(&s, "Peer reviewed papers and preprints, cited by DOI."),
        "the footnote follows the scope"
    );
    // Past the last scope, the key is the text's.
    s.shortcut('9', gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert_eq!(rig.scope().get_untracked(), "academic");
}

#[test]
fn search_composer_an_at_alias_at_the_start_becomes_the_scope() {
    let rig = Search::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@papers sleep spindles");
    assert_eq!(rig.scope().get_untracked(), "academic");
    assert_eq!(rig.text().get_untracked(), "sleep spindles", "the token is taken out");
    type_text(&mut s, " @social");
    assert_eq!(rig.scope().get_untracked(), "academic", "only at the start");
}

#[test]
fn search_composer_enter_searches_once_with_scope_and_recency_and_files_have_none() {
    let rig = Search::default();
    let mut s = rig.mount();
    assert!(has(&s, "search-composer-recency"));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "heat pump grants");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().len(), 1, "once");
    let first = rig.sent.borrow()[0].clone();
    assert_eq!(
        (first.query.as_str(), first.scope.as_str(), first.recency.as_deref()),
        ("heat pump grants", "web", Some("any"))
    );
    act(&mut s, || rig.scope().set("files".to_owned()));
    assert!(!has(&s, "search-composer-recency"), "files have no recency");
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "contract terms");
    press(&mut s, gui::NamedKey::Enter);
    let second = rig.sent.borrow()[1].clone();
    assert_eq!((second.scope.as_str(), second.recency), ("files", None));
}

#[test]
fn search_composer_scope_menu_is_reached_by_tab_and_a_pick_returns_to_the_text() {
    let rig = Search::default();
    let mut s = rig.mount();
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Search in: Web"),
        "the scope comes first"
    );
    press(&mut s, gui::NamedKey::Enter);
    assert!(
        with_role(&mut s, "MenuItemRadio").len() >= 4,
        "the menu lists the scopes"
    );
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.scope().get_untracked(), "academic");
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Search in Academic"),
        "the pick returns focus to the text"
    );
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Recency: Any time"));
}

// ---- steer input ----

/// A steer input with a run the test drives, and what it heard.
#[derive(Clone, Default)]
struct SteerRig {
    running: Rc<OnceCell<Signal<bool>>>,
    sent: Rc<RefCell<Vec<cmp::SteerSubmit>>>,
    stops: Rc<Cell<u32>>,
}

impl SteerRig {
    fn mount(&self, running: bool, default_mode: chatcn::planning::QueueMode) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 560, move || {
            let run = *rig.running.get_or_init(|| Signal::new(running));
            let (sent, stops) = (rig.sent.clone(), rig.stops.clone());
            let el = cmp::steer_input(
                cmp::SteerInputProps::default()
                    .input(cmp::PromptInputProps::default().on_stop(move || stops.set(stops.get().saturating_add(1))))
                    .running(move || run.get())
                    .activity(
                        "Editing app/(dashboard)/settings/billing/components/subscription/invoice-history-table.tsx"
                            .to_owned(),
                    )
                    .activity_chars(48)
                    .meta("1 m 12 s".to_owned())
                    .default_mode(default_mode)
                    .on_submit(move |m| sent.borrow_mut().push(m)),
            );
            gui::div().padding(20.0).width(680.0).child(el)
        })
    }
    fn running(&self) -> Signal<bool> {
        *self.running.get().expect("mounted")
    }
    fn sent(&self) -> Vec<(String, Option<chatcn::planning::QueueMode>)> {
        self.sent.borrow().iter().map(|m| (m.text.clone(), m.mode)).collect()
    }
}

#[test]
fn steer_input_idle_is_an_ordinary_composer_and_enter_sends_without_a_mode() {
    let rig = SteerRig::default();
    let mut s = rig.mount(false, chatcn::planning::QueueMode::Steer);
    assert!(!has(&s, "steer-input-choices") && !has(&s, "steer-input-run") && !has(&s, "steer-input-hint"));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Move the billing page");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent(), [("Move the billing page".to_owned(), None)]);
}

#[test]
fn steer_input_during_a_run_enter_steers_alt_enter_queues_and_escape_stops() {
    use chatcn::planning::QueueMode;
    let rig = SteerRig::default();
    let mut s = rig.mount(true, QueueMode::Steer);
    assert!(has(&s, "steer-input-run") && has(&s, "steer-input-hint"));
    assert!(
        labels_of(&mut s, "Button")
            .iter()
            .any(|l| l == "Stop generating" || l == "Stop"),
        "Stop in Send's place"
    );
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.sent().is_empty(), "nothing to send");
    type_text(&mut s, "Keep the old columns");
    press(&mut s, gui::NamedKey::Enter);
    type_text(&mut s, "Then open a PR");
    s.press(gui::NamedKey::Enter, gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert_eq!(
        rig.sent(),
        [
            ("Keep the old columns".to_owned(), Some(QueueMode::Steer)),
            ("Then open a PR".to_owned(), Some(QueueMode::AfterRun))
        ],
        "each once, in its mode"
    );
    assert!(
        texts(&s).iter().all(|t| !t.contains("Then open a PR")),
        "the draft clears"
    );
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1, "Escape stops the run");
    act(&mut s, || rig.running().set(false));
    assert!(!has(&s, "steer-input-choices"), "the choices go with the run");
}

#[test]
fn steer_input_choices_are_a_named_group_by_tab_disabled_until_a_draft_and_default_first() {
    use chatcn::planning::QueueMode;
    let rig = SteerRig::default();
    let mut s = rig.mount(true, QueueMode::AfterRun);
    assert!(labels_of(&mut s, "Group").iter().any(|l| l == "Send as"));
    let buttons = with_role(&mut s, "Button");
    let order: Vec<_> = buttons
        .iter()
        .filter_map(|b| b.label.clone())
        .filter(|l| l == "Steer" || l == "Queue")
        .collect();
    assert_eq!(order, ["Queue", "Steer"], "the default comes first");
    assert!(
        buttons
            .iter()
            .filter(|b| matches!(b.label.as_deref(), Some("Steer" | "Queue")))
            .all(|b| b.disabled),
        "disabled, never hidden"
    );
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Ask Ilse to review");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .filter(|b| b.label.as_deref() == Some("Steer"))
            .all(|b| !b.disabled)
    );
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Queue"));
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Steer"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        rig.sent(),
        [("Ask Ilse to review".to_owned(), Some(QueueMode::Steer))],
        "once, by key"
    );
}

#[test]
fn steer_input_cuts_a_long_step_in_the_middle_keeping_the_file_name() {
    let rig = SteerRig::default();
    let s = rig.mount(true, chatcn::planning::QueueMode::Steer);
    let line = text_in(&s, "steer-input-activity").expect("the step");
    assert!(
        line.ends_with("/invoice-history-table.tsx") && line.contains('\u{2026}'),
        "{line}"
    );
    assert_eq!(text_in(&s, "steer-input-meta").as_deref(), Some("1 m 12 s"));
}

// ---- CLI composer ----

/// A CLI composer with the gallery's commands and history, its draft held by the test.
#[derive(Clone, Default)]
struct CliRig {
    text: Rc<OnceCell<Signal<String>>>,
    sent: Rc<RefCell<Vec<cmp::CliSubmit>>>,
    stops: Rc<Cell<u32>>,
}

impl CliRig {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 560, move || {
            let text = *rig.text.get_or_init(|| Signal::new(String::new()));
            let (sent, stops) = (rig.sent.clone(), rig.stops);
            let el = cmp::cli_composer(
                cmp::CliComposerProps::default()
                    .commands(chatcn::gallery::composer::cli_composer::commands())
                    .context(vec!["~/code/ledger-api".to_owned(), "main".to_owned()])
                    .input(cmp::PromptInputProps::default().on_stop(move || stops.set(stops.get().saturating_add(1))))
                    .on_submit(move |m| {
                        sent.borrow_mut().push(m);
                        text.set(String::new());
                    }),
            )
            .model(gui::Model::bind(text))
            .default_history(chatcn::gallery::composer::cli_composer::history());
            gui::div().padding(20.0).width(680.0).child(el)
        })
    }
    fn text(&self) -> String {
        self.text.get().expect("mounted").get_untracked()
    }
}

#[test]
fn cli_composer_up_and_down_walk_history_and_the_draft_comes_back() {
    let rig = CliRig::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "half typed");
    press(&mut s, gui::NamedKey::ArrowUp);
    assert_eq!(rig.text(), "/cost");
    press(&mut s, gui::NamedKey::ArrowUp);
    assert_eq!(rig.text(), "why does the tax column round down on credit notes");
    press(&mut s, gui::NamedKey::ArrowDown);
    assert_eq!(rig.text(), "/cost");
    press(&mut s, gui::NamedKey::ArrowDown);
    assert_eq!(rig.text(), "half typed", "past the newest line the draft comes back");
    assert!(with_role(&mut s, "MultilineTextInput").len() == 1);
}

#[test]
fn cli_composer_ctrl_r_finds_the_newest_match_goes_further_back_and_escape_keeps_the_draft() {
    let rig = CliRig::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "draft");
    let ctrl = gui::Modifiers::default().control(true);
    s.shortcut('r', ctrl);
    s.settle().expect("settled");
    assert!(has(&s, "cli-composer-search"));
    type_text(&mut s, "tax");
    assert_eq!(
        rig.text(),
        "draft",
        "typing goes to the search, the field keeps its value"
    );
    assert_eq!(text_in(&s, "cli-composer-count").as_deref(), Some("1 of 2"));
    assert!(
        labels_of(&mut s, "Status")
            .iter()
            .any(|l| l.starts_with("why does the tax column")),
        "said politely"
    );
    s.shortcut('r', ctrl);
    s.settle().expect("settled");
    assert_eq!(text_in(&s, "cli-composer-count").as_deref(), Some("2 of 2"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "cli-composer-search"));
    assert_eq!(rig.text(), "draft", "Escape restores the draft");
    assert_eq!(rig.stops.get(), 0, "Escape in search does not stop the agent");
    s.shortcut('r', ctrl);
    s.settle().expect("settled");
    type_text(&mut s, "zzz");
    assert!(labels_of(&mut s, "Status").contains(&"No match".to_owned()));
    press(&mut s, gui::NamedKey::Backspace);
    press(&mut s, gui::NamedKey::Backspace);
    press(&mut s, gui::NamedKey::Backspace);
    type_text(&mut s, "export");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.text(), "run the export tests", "Enter takes the match");
    assert!(rig.sent.borrow().is_empty(), "and does not send it");
}

#[test]
fn cli_composer_slash_lists_commands_as_a_combobox_tab_completes_and_enter_runs_once() {
    let rig = CliRig::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "/");
    assert_eq!(count(&s, "cli-composer-command"), 6);
    assert_eq!(
        with_role(&mut s, "MultilineTextInput").first().and_then(|h| h.expanded),
        Some(true)
    );
    type_text(&mut s, "mo");
    assert_eq!(labels_of(&mut s, "ListBoxOption"), ["/model"]);
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(rig.text(), "/model ", "Tab completes a command that takes arguments");
    assert!(!has(&s, "cli-composer-commands"));
    type_text(&mut s, "opus");
    press(&mut s, gui::NamedKey::Enter);
    let first = rig.sent.borrow()[0].clone();
    assert_eq!(
        first.command.map(|c| (c.name, c.args)),
        Some(("model".to_owned(), "opus".to_owned()))
    );
    type_text(&mut s, "/c");
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().len(), 2, "once");
    let second = rig.sent.borrow()[1].clone();
    assert_eq!(
        (second.text.as_str(), second.command.map(|c| c.name)),
        ("/cost", Some("cost".to_owned()))
    );
    type_text(&mut s, "/");
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "cli-composer-commands"), "Escape closes the list");
    assert_eq!(rig.stops.get(), 0);
}

#[test]
fn cli_composer_sent_lines_join_the_history_and_escape_stops_a_running_agent() {
    let rig = CliRig::default();
    let mut s = rig.mount();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "check the PDF export");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow()[0].command, None);
    press(&mut s, gui::NamedKey::ArrowUp);
    assert_eq!(rig.text(), "check the PDF export", "the sent line is the newest");
    let running = CliRig::default();
    let mut s = mount_sized(720, 400, {
        let stops = running.stops.clone();
        move || {
            cmp::cli_composer(
                cmp::CliComposerProps::default().input(
                    cmp::PromptInputProps::default()
                        .status(SendStatus::Streaming)
                        .on_stop(move || stops.set(stops.get().saturating_add(1))),
                ),
            )
        }
    });
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(running.stops.get(), 1);
}

// ---- voice first composer ----

/// The signals a voice-first test drives: (said, interim, listening, status, error).
type VoiceSignals = (
    Signal<String>,
    Signal<String>,
    Signal<bool>,
    Signal<SendStatus>,
    Signal<Option<cmp::DictationError>>,
);

/// A voice first composer whose words, mic, status and error the test drives, and what it called back.
#[derive(Clone, Default)]
struct Voice {
    state: Rc<OnceCell<VoiceSignals>>,
    sent: Rc<RefCell<Vec<cmp::VoiceFirstSubmit>>>,
    opened: Rc<RefCell<Vec<bool>>>,
    stops: Rc<Cell<u32>>,
}

impl Voice {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 420, move || {
            let first = (
                Signal::new(String::new()),
                Signal::new(String::new()),
                Signal::new(false),
                Signal::new(SendStatus::Idle),
                Signal::new(None),
            );
            let (said, interim, listening, status, error) = *rig.state.get_or_init(|| first);
            let (sent, opened, stops) = (rig.sent.clone(), rig.opened.clone(), rig.stops);
            gui::div().padding(20.0).child(
                cmp::voice_first_composer(
                    cmp::VoiceFirstComposerProps::default()
                        .interim(move || interim.get())
                        .error(move || error.get())
                        .input(
                            cmp::PromptInputProps::default()
                                .status(move || status.get())
                                .on_stop(move || stops.set(stops.get().saturating_add(1))),
                        )
                        .on_submit(move |s| sent.borrow_mut().push(s)),
                )
                .model(said)
                .listening(listening)
                .on_listening_change(move |open: bool| opened.borrow_mut().push(open)),
            )
        })
    }

    fn signals(&self) -> VoiceSignals {
        *self.state.get().expect("mounted")
    }
}

#[test]
fn voice_first_mic_is_a_named_toggle_that_opens_and_closes_listening() {
    let rig = Voice::default();
    let mut s = rig.mount();
    assert!(labels_of(&mut s, "Button").contains(&"Start talking".to_owned()));
    let rest = bounds(&s, "voice-first-mic").expect("mic");
    click(&mut s, "voice-first-mic");
    assert_eq!(rig.opened.borrow().clone(), [true], "the press is heard once");
    let listening = rig.signals().2;
    assert!(s.read(move || listening.get()), "the caller's mic is open");
    assert!(labels_of(&mut s, "Button").contains(&"Stop listening".to_owned()));
    step(&mut s, 400);
    let open = bounds(&s, "voice-first-mic").expect("mic");
    assert!(open.width > rest.width * 3.0, "the circle widened into the pill");
    assert_eq!(open.height, rest.height, "only its width changes");
    assert_eq!(text_in(&s, "voice-first-time").as_deref(), Some("0:00"));
    step(&mut s, 2100);
    assert_eq!(
        text_in(&s, "voice-first-time").as_deref(),
        Some("0:02"),
        "the time runs a tick a second"
    );
    click(&mut s, "voice-first-mic");
    assert_eq!(rig.opened.borrow().clone(), [true, false]);
    assert!(!has(&s, "voice-first-time"));
}

#[test]
fn voice_first_mic_opened_by_the_caller_runs_its_time_too() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (_, _, listening, _, _) = rig.signals();
    act(&mut s, || listening.set(true));
    step(&mut s, 1050);
    assert_eq!(text_in(&s, "voice-first-time").as_deref(), Some("0:01"));
    act(&mut s, || listening.set(false));
    act(&mut s, || listening.set(true));
    step(&mut s, 400);
    assert_eq!(
        text_in(&s, "voice-first-time").as_deref(),
        Some("0:00"),
        "a new session starts from zero"
    );
}

#[test]
fn voice_first_time_stops_with_the_composer_when_it_leaves_while_listening() {
    let shown = Rc::new(OnceCell::new());
    let seen = shown.clone();
    let mut s = mount_sized(720, 420, move || {
        let on = *seen.get_or_init(|| Signal::new(true));
        gui::div().padding(20.0).child(gui::component::show(
            move || on.get(),
            move || cmp::voice_first_composer(cmp::VoiceFirstComposerProps::default()).default_listening(true),
        ))
    });
    step(&mut s, 1050);
    assert_eq!(text_in(&s, "voice-first-time").as_deref(), Some("0:01"));
    let on: Signal<bool> = *shown.get().expect("mounted");
    // Mid-second: the next tick is due after the composer has gone.
    step(&mut s, 400);
    act(&mut s, || on.set(false));
    assert!(!has(&s, "voice-first-time"));
    step(&mut s, 2500);
    assert!(
        !has(&s, "voice-first-composer"),
        "it stays gone and its time no longer ticks"
    );
}

#[test]
fn voice_first_shows_settled_words_and_the_ones_still_heard_and_type_takes_both() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (said, interim, listening, _, _) = rig.signals();
    act(&mut s, || {
        listening.set(true);
        said.set("Two chicken thighs".to_owned());
        interim.set("and some".to_owned());
    });
    assert_eq!(
        text_in(&s, "voice-first-settled").as_deref(),
        Some("Two chicken thighs")
    );
    assert_eq!(text_in(&s, "voice-first-interim").as_deref(), Some("and some"));
    click(&mut s, "voice-first-type");
    assert!(!s.read(move || listening.get()), "typing closes the mic");
    assert_eq!(
        s.read(move || said.get()),
        "Two chicken thighs and some",
        "the unsettled words came too"
    );
    assert!(has(&s, "prompt-input-textarea"));
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Message"),
        "the caret is in the text"
    );
    type_text(&mut s, " feta");
    assert_eq!(s.read(move || said.get()), "Two chicken thighs and some feta");
    click(&mut s, "voice-first-talk");
    assert!(has(&s, "voice-first-mic"), "back to the mic");
    assert!(s.read(move || listening.get()), "Talk opens the mic");
}

#[test]
fn voice_first_send_while_listening_closes_the_mic_and_sends_what_was_said() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (said, interim, listening, _, _) = rig.signals();
    act(&mut s, || {
        listening.set(true);
        said.set("Move the dentist".to_owned());
        interim.set("to Thursday".to_owned());
    });
    click(&mut s, "send-button");
    assert!(!s.read(move || listening.get()));
    let sent = rig.sent.borrow().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, "Move the dentist to Thursday");
    assert_eq!(sent[0].via, cmp::VoiceMode::Voice);
}

#[test]
fn voice_first_escape_closes_the_mic_keeping_the_words_then_stops_a_reply() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (said, _, listening, status, _) = rig.signals();
    act(&mut s, || said.set("Half a bag of spinach".to_owned()));
    click(&mut s, "voice-first-mic");
    press(&mut s, gui::NamedKey::Escape);
    assert!(!s.read(move || listening.get()), "Escape closes the mic");
    assert_eq!(s.read(move || said.get()), "Half a bag of spinach", "the words stay");
    assert_eq!(rig.stops.get(), 0);
    act(&mut s, || status.set(SendStatus::Streaming));
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1, "with the mic closed it stops the reply");
}

#[test]
fn voice_first_mic_works_by_key_and_enter_on_the_words_switches_to_typing() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (said, _, listening, _, _) = rig.signals();
    act(&mut s, || said.set("Feta and spinach".to_owned()));
    let mut seen = Vec::new();
    for _ in 0..6 {
        press(&mut s, gui::NamedKey::Tab);
        let l = focused_label(&mut s).unwrap_or_default();
        if l == "Start talking" {
            break;
        }
        seen.push(l);
    }
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Start talking"),
        "Tab reaches the mic after {seen:?}"
    );
    press(&mut s, gui::NamedKey::Enter);
    assert!(s.read(move || listening.get()), "Enter opens the mic");
    press(&mut s, gui::NamedKey::Enter);
    assert!(!s.read(move || listening.get()), "and closes it");
    assert!(
        seen.contains(&"Feta and spinach".to_owned()),
        "the words are in the tab order: {seen:?}"
    );
    for _ in 0..6 {
        press(&mut s, gui::NamedKey::Tab);
        if focused_label(&mut s).as_deref() == Some("Feta and spinach") {
            break;
        }
    }
    press(&mut s, gui::NamedKey::Enter);
    assert!(
        has(&s, "prompt-input-textarea"),
        "Enter on the words switches to typing"
    );
}

#[test]
fn voice_first_blocked_mic_is_an_alert_and_type_stays_available() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let (_, _, listening, _, error) = rig.signals();
    act(&mut s, || error.set(Some(cmp::DictationError::NotAllowed)));
    assert!(blocked_alert(&mut s), "an alert says how to fix it");
    assert!(
        shows(&s, &cmp::VoiceFirstLabels::default().blocked),
        "in words that say how to fix it"
    );
    let mic = with_role(&mut s, "Button")
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Start talking"));
    assert!(mic.is_some_and(|h| h.disabled), "the mic is unavailable");
    click(&mut s, "voice-first-mic");
    assert!(!s.read(move || listening.get()), "a blocked mic does not open");
    click(&mut s, "voice-first-type");
    assert!(has(&s, "prompt-input-textarea"), "Type still works");
}

/// Whether the frame holds the blocked-mic alert.
fn blocked_alert(s: &mut gui::Scenario) -> bool {
    has(s, "voice-first-error") && !with_role(s, "Alert").is_empty()
}

#[test]
fn voice_first_switching_modes_again_and_again_keeps_the_graph_flat() {
    let rig = Voice::default();
    let mut s = rig.mount();
    let size = |s: &mut gui::Scenario| s.read(|| gui::reactive::graph().signals);
    click(&mut s, "voice-first-type");
    click(&mut s, "voice-first-talk");
    click(&mut s, "voice-first-mic");
    let first = size(&mut s);
    for _ in 0..4 {
        click(&mut s, "voice-first-type");
        click(&mut s, "voice-first-talk");
        click(&mut s, "voice-first-mic");
    }
    assert_eq!(size(&mut s), first, "each mode's state goes with it");
}

// ---- inline edit box ----

const NOTE: &str = "Water shutoff\n\nWe will shut off the water on Thursday.\n\nThe lifts still work.";

/// An inline edit box on a document the test holds, the asks it got and the edits accepted.
#[derive(Clone, Default)]
struct Inline {
    doc: Rc<OnceCell<Signal<String>>>,
    asks: Rc<RefCell<Vec<cmp::EditRequest>>>,
    accepted: Rc<RefCell<Vec<cmp::EditAccepted>>>,
}

impl Inline {
    /// Mounted with `edit` open at mount (or none), the page read only or not.
    fn mount(&self, edit: Option<cmp::DefaultEdit>, read_only: bool, disabled: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 520, move || {
            let doc = *rig.doc.get_or_init(|| Signal::new(NOTE.to_owned()));
            let (asks, accepted) = (rig.asks.clone(), rig.accepted.clone());
            gui::div().padding(20.0).child(
                cmp::inline_edit_box(
                    cmp::InlineEditBoxProps::default()
                        .default_edit(edit.clone())
                        .read_only(read_only)
                        .disabled(disabled)
                        .on_edit(move |r| asks.borrow_mut().push(r))
                        .on_accept(move |a| accepted.borrow_mut().push(a)),
                )
                .model(doc),
            )
        })
    }

    fn doc(&self) -> Signal<String> {
        *self.doc.get().expect("mounted")
    }

    /// The document now.
    fn text(&self, s: &mut gui::Scenario) -> String {
        let doc = self.doc();
        s.read(move || doc.get())
    }

    fn ask(&self, k: usize) -> cmp::EditRequest {
        self.asks.borrow().get(k).cloned().expect("an ask")
    }
}

/// The selected sentence of [`NOTE`].
fn sentence() -> cmp::DefaultEdit {
    let start = NOTE.find("We will").expect("in the note");
    cmp::DefaultEdit::new(
        start,
        start.saturating_add("We will shut off the water on Thursday.".len()),
    )
}

fn primary_mods() -> gui::Modifiers {
    gui::Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

#[test]
fn inline_edit_box_cmd_k_edits_the_paragraph_at_the_caret_in_a_named_dialog_that_takes_focus() {
    let rig = Inline::default();
    let mut s = rig.mount(None, false, false);
    assert!(!has(&s, "inline-edit-box-prompt"));
    // The caret in the middle paragraph.
    let b = bounds(&s, "inline-edit-box-page").expect("page");
    s.click(b.x + 120.0, b.y + 16.0 + 24.0 * 2.0 + 12.0);
    s.settle().expect("settled");
    s.shortcut('k', primary_mods());
    s.settle().expect("settled");
    assert!(has(&s, "inline-edit-box-prompt"), "Cmd K opens the box");
    assert!(
        labels_of(&mut s, "Dialog").contains(&"Edit selection".to_owned()),
        "a labelled dialog"
    );
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Change the selection\u{2026}"),
        "focus moves into it"
    );
    assert_eq!(
        text_in(&s, "inline-edit-box-status").as_deref(),
        Some("8 words selected esc Close")
    );
    type_text(&mut s, "Friendlier");
    press(&mut s, gui::NamedKey::Enter);
    let ask = rig.ask(0);
    assert_eq!(ask.instruction(), "Friendlier");
    assert_eq!(
        ask.selection(),
        "We will shut off the water on Thursday.",
        "the paragraph at the caret"
    );
    assert_eq!(ask.before(), "Water shutoff\n\n");
    assert_eq!(ask.after(), "\n\nThe lifts still work.");
    assert_eq!(ask.previous(), None);
}

#[test]
fn inline_edit_box_cmd_k_takes_a_selection_and_the_chip_shows_under_one() {
    let rig = Inline::default();
    let mut s = rig.mount(None, false, false);
    click(&mut s, "inline-edit-box-page");
    assert!(!has(&s, "inline-edit-box-chip"), "no chip without a selection");
    s.shortcut('a', primary_mods());
    s.settle().expect("settled");
    assert!(has(&s, "inline-edit-box-chip"), "the Edit chip under a selection");
    click(&mut s, "inline-edit-box-chip");
    assert!(has(&s, "inline-edit-box-prompt"));
    type_text(&mut s, "Shorter");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.ask(0).selection(), NOTE, "the whole selection");
}

#[test]
fn inline_edit_box_streams_into_the_page_then_accept_replaces_the_range_once() {
    let rig = Inline::default();
    let mut s = rig.mount(Some(sentence()), false, false);
    type_text(&mut s, "Friendlier");
    press(&mut s, gui::NamedKey::Enter);
    assert!(
        has(&s, "inline-edit-box-stop"),
        "Stop in the send button's place while it writes"
    );
    assert!(shows(&s, "Writing"), "the status says it is writing");
    let ask = rig.ask(0);
    act(&mut s, || ask.push("On Thursday the water "));
    let page = text_in(&s, "inline-edit-box-marked").expect("page");
    assert!(
        page.contains("We will shut off the water on Thursday."),
        "the selection stays, struck: {page}"
    );
    assert!(
        page.contains("On Thursday the water"),
        "the new words arrive in place: {page}"
    );
    act(&mut s, || {
        ask.push("is off.");
        ask.finish();
    });
    assert_eq!(text_in(&s, "inline-edit-box-size").as_deref(), Some("8 words to 6"));
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Ask for a different take\u{2026}")
    );
    key(&mut s, gui::NamedKey::Enter, primary_mods());
    let want = "Water shutoff\n\nOn Thursday the water is off.\n\nThe lifts still work.";
    assert_eq!(rig.text(&mut s), want);
    let accepted = rig.accepted.borrow().clone();
    assert_eq!(accepted.len(), 1, "accepted once");
    assert_eq!(
        (accepted[0].start, accepted[0].text.as_str()),
        (15, "On Thursday the water is off.")
    );
    assert!(has(&s, "inline-edit-box-accepted"), "the new words fade in place");
    step(&mut s, 100);
    assert!(
        has(&s, "inline-edit-box-accepted"),
        "the tint is still fading at 100 ms"
    );
    step(&mut s, 250);
    assert!(!has(&s, "inline-edit-box-accepted"), "then the session is over");
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Document"),
        "focus is back on the page"
    );
    act(&mut s, || ask.push(" late"));
    assert_eq!(rig.text(&mut s), want, "a late chunk changes nothing");
}

#[test]
fn inline_edit_box_escape_stops_then_rejects_restoring_the_text_and_closes() {
    let rig = Inline::default();
    let mut s = rig.mount(Some(sentence()), false, false);
    type_text(&mut s, "Shorter");
    press(&mut s, gui::NamedKey::Enter);
    let first = rig.ask(0);
    press(&mut s, gui::NamedKey::Escape);
    assert!(!first.is_current(), "Escape stops the running edit");
    act(&mut s, || first.answer("Water off Thursday."));
    assert!(!has(&s, "inline-edit-box-size"), "its late answer is dropped");
    assert!(has(&s, "inline-edit-box-send"), "back to asking");
    press(&mut s, gui::NamedKey::Enter);
    let second = rig.ask(1);
    act(&mut s, || second.answer("Water off Thursday."));
    assert!(has(&s, "inline-edit-box-size"), "in review");
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "inline-edit-box-prompt"), "Escape rejects");
    assert_eq!(rig.text(&mut s), NOTE, "the text is as it was");
    assert!(rig.accepted.borrow().is_empty());
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Document"),
        "focus is back on the page"
    );
    s.shortcut('k', primary_mods());
    s.settle().expect("settled");
    assert!(
        has(&s, "inline-edit-box-prompt"),
        "the selection came back: Cmd K opens on it"
    );
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "inline-edit-box-prompt"), "Escape closes the box");
}

#[test]
fn inline_edit_box_a_new_instruction_in_review_asks_for_another_take_passing_the_last() {
    let rig = Inline::default();
    let mut s = rig.mount(
        Some(sentence().result(Some("Water off Thursday.".to_owned()))),
        false,
        false,
    );
    assert!(has(&s, "inline-edit-box-size"), "opened in review");
    type_text(&mut s, "Warmer");
    press(&mut s, gui::NamedKey::Enter);
    let ask = rig.ask(0);
    assert_eq!(ask.previous(), Some("Water off Thursday."));
    assert_eq!(ask.instruction(), "Warmer");
}

#[test]
fn inline_edit_box_a_failed_edit_is_an_alert_and_try_again_asks_again() {
    let rig = Inline::default();
    let mut s = rig.mount(
        Some(sentence().instruction(Some("Friendlier".to_owned()))),
        false,
        false,
    );
    press(&mut s, gui::NamedKey::Enter);
    let ask = rig.ask(0);
    act(&mut s, || ask.fail(""));
    assert!(!with_role(&mut s, "Alert").is_empty(), "an alert");
    assert!(
        shows(&s, &cmp::InlineEditBoxLabels::default().failed),
        "that says how to fix it"
    );
    click(&mut s, "inline-edit-box-retry");
    assert_eq!(rig.asks.borrow().len(), 2);
    assert_eq!(rig.ask(1).instruction(), "Friendlier", "the same instruction again");
}

#[test]
fn inline_edit_box_read_only_keeps_the_text_but_cmd_k_works_and_disabled_opens_nothing() {
    let rig = Inline::default();
    let mut s = rig.mount(None, true, false);
    click(&mut s, "inline-edit-box-page");
    type_text(&mut s, "xyz");
    assert_eq!(rig.text(&mut s), NOTE, "read only: no typing");
    s.shortcut('k', primary_mods());
    s.settle().expect("settled");
    assert!(has(&s, "inline-edit-box-prompt"), "Cmd K still works");
    let off = Inline::default();
    let mut s = off.mount(None, false, true);
    click(&mut s, "inline-edit-box-page");
    s.shortcut('k', primary_mods());
    s.settle().expect("settled");
    assert!(!has(&s, "inline-edit-box-prompt"), "disabled: nothing opens");
}

#[test]
fn inline_edit_box_follows_its_document_from_outside_and_sessions_leave_no_state_behind() {
    let rig = Inline::default();
    let mut s = rig.mount(None, false, false);
    let doc = rig.doc();
    act(&mut s, || doc.set("One line.".to_owned()));
    click(&mut s, "inline-edit-box-page");
    let size = |s: &mut gui::Scenario| s.read(|| gui::reactive::graph().signals);
    s.shortcut('k', primary_mods());
    s.settle().expect("settled");
    press(&mut s, gui::NamedKey::Escape);
    let first = size(&mut s);
    for _ in 0..4 {
        s.shortcut('k', primary_mods());
        s.settle().expect("settled");
        type_text(&mut s, "x");
        press(&mut s, gui::NamedKey::Enter);
        press(&mut s, gui::NamedKey::Escape);
        press(&mut s, gui::NamedKey::Escape);
    }
    assert_eq!(size(&mut s), first, "each session's state goes with it");
    assert_eq!(
        rig.ask(0).selection(),
        "One line.",
        "the outside change reached the page"
    );
}
