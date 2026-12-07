//! Composer elements, as a user meets them: what they see, what the reader hears, what a press does.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

// Each group's tests, in `tests/composer/<group>.rs`.
mod composites;
mod edges;
mod pickers;
mod rich;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use chatcn::composer::{self as cmp, SendButtonProps, SendStatus, send_button};
use gui::Signal;
use gui::prelude::*;
use support::*;

/// The state a send-button test drives, and how many sends and stops it saw.
#[derive(Clone, Default)]
struct Rig {
    state: Rc<OnceCell<(Signal<SendStatus>, Signal<bool>)>>,
    sends: Rc<Cell<u32>>,
    stops: Rc<Cell<u32>>,
}

impl Rig {
    fn mount(&self, empty: bool) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let status = Signal::new(SendStatus::Idle);
            let is_empty = Signal::new(empty);
            // A cold rebuild runs this again; the first instance's signals are the ones the test drives.
            rig.state.get_or_init(|| (status, is_empty));
            let (sends, stops) = (rig.sends, rig.stops);
            gui::div().padding(40.0).child(send_button(
                SendButtonProps::default()
                    .status(move || status.get())
                    .empty(move || is_empty.get())
                    .on_send(move || sends.set(sends.get().saturating_add(1)))
                    .on_stop(move || stops.set(stops.get().saturating_add(1))),
            ))
        })
    }

    fn status(&self) -> Signal<SendStatus> {
        self.state.get().expect("mounted").0
    }

    fn empty(&self) -> Signal<bool> {
        self.state.get().expect("mounted").1
    }
}

fn the_button(s: &mut gui::Scenario) -> Heard {
    with_role(s, "Button").into_iter().next().expect("a button")
}

fn composer_send_button(s: &mut gui::Scenario) -> Heard {
    with_role(s, "Button")
        .into_iter()
        .find(|button| button.label.as_deref() == Some("Send message"))
        .expect("send button")
}

#[test]
fn send_button_is_named_send_and_a_press_sends() {
    let rig = Rig::default();
    let mut s = rig.mount(false);
    let b = the_button(&mut s);
    assert_eq!(b.label.as_deref(), Some("Send message"));
    assert_eq!(b.keys, None, "the caller has given no shortcut");
    assert!(!b.disabled);
    assert!(has(&s, "send-glyph-arrow"));
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 1);
    assert_eq!(rig.stops.get(), 0);
}

#[test]
fn send_button_with_nothing_to_send_is_unavailable_but_focusable_and_sends_nothing() {
    let rig = Rig::default();
    let mut s = rig.mount(true);
    assert!(the_button(&mut s).disabled, "aria-disabled while empty");
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 0, "an empty composer does not send");
    press(&mut s, gui::NamedKey::Tab);
    assert!(
        s.read(gui::focus::focused).is_some(),
        "it still takes focus, so a reader can find it and hear why it is off"
    );
    act(&mut s, || rig.empty().set(false));
    assert!(!the_button(&mut s).disabled);
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 1);
}

#[test]
fn send_button_while_streaming_is_stop_and_a_press_stops() {
    let rig = Rig::default();
    let mut s = rig.mount(true);
    act(&mut s, || rig.status().set(SendStatus::Submitting));
    let b = the_button(&mut s);
    assert_eq!(b.label.as_deref(), Some("Sending, press to stop"));
    assert!(!b.disabled, "an empty composer can still stop a run");
    assert!(has(&s, "send-glyph-spinner"));
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    assert_eq!(the_button(&mut s).label.as_deref(), Some("Stop generating"));
    assert_eq!(the_button(&mut s).keys, None, "Enter does not stop a run");
    assert!(has(&s, "send-glyph-stop"));
    click(&mut s, "send-button");
    assert_eq!(rig.stops.get(), 1);
    assert_eq!(rig.sends.get(), 0);
}

#[test]
fn send_button_keeps_its_box_in_every_state_and_swaps_only_its_glyph() {
    let rig = Rig::default();
    let mut s = rig.mount(false);
    let first = bounds(&s, "send-button").expect("the button");
    for status in [SendStatus::Submitting, SendStatus::Streaming, SendStatus::Idle] {
        act(&mut s, || rig.status().set(status));
        step(&mut s, 400);
        assert_eq!(bounds(&s, "send-button"), Some(first), "{status:?} moves nothing");
        let live = ["send-glyph-arrow", "send-glyph-spinner", "send-glyph-stop"]
            .iter()
            .filter(|n| has(&s, n))
            .count();
        assert_eq!(live, 1, "{status:?}: the old glyph has left once its exit played");
    }
}

// ---- prompt input ----

/// The status, disabled, empty-override and drop a prompt-input test drives.
type ComposerState = (Signal<SendStatus>, Signal<bool>, Signal<bool>, cmp::FileDrop);

/// What a prompt-input test drives (the first mount's signals) and what the composer told it.
#[derive(Clone, Default)]
struct Composer {
    state: Rc<OnceCell<ComposerState>>,
    sent: Rc<RefCell<Vec<String>>>,
    stops: Rc<Cell<u32>>,
    picks: Rc<Cell<u32>>,
    files: Rc<RefCell<Vec<(String, cmp::FileSource)>>>,
    refused: Rc<RefCell<Vec<(String, cmp::RejectReason)>>>,
    handle: Rc<OnceCell<cmp::PromptInputHandle>>,
}

impl Composer {
    /// Mount a composer `tune` adjusts; `model` makes its text the caller's.
    fn mount(
        &self,
        tune: fn(cmp::PromptInputProps) -> cmp::PromptInputProps,
        model: Option<Signal<String>>,
    ) -> gui::Scenario {
        self.mount_sized(640, 480, tune, model)
    }

    fn mount_sized(
        &self,
        w: u32,
        h: u32,
        tune: fn(cmp::PromptInputProps) -> cmp::PromptInputProps,
        model: Option<Signal<String>>,
    ) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(w, h, move || {
            let status = Signal::new(SendStatus::Idle);
            let disabled = Signal::new(false);
            let has_content = Signal::new(false);
            let drop = cmp::FileDrop::new();
            let (status, disabled, has_content, drop) =
                *rig.state.get_or_init(|| (status, disabled, has_content, drop));
            let (sent, stops, picks, files, refused) = (rig.sent, rig.stops, rig.picks, rig.files, rig.refused);
            let props = tune(
                cmp::PromptInputProps::default()
                    .status(move || status.get())
                    .disabled(move || disabled.get())
                    .has_content(move || has_content.get())
                    .drop(drop)
                    .on_submit(move |p| sent.borrow_mut().push(p.text))
                    .on_stop(move || stops.set(stops.get().saturating_add(1)))
                    .on_pick(move || picks.set(picks.get().saturating_add(1)))
                    .on_files(move |fs, src| files.borrow_mut().extend(fs.into_iter().map(|f| (f.name, src))))
                    .on_files_rejected(move |rs| {
                        refused
                            .borrow_mut()
                            .extend(rs.into_iter().map(|r| (r.file.name, r.reason)));
                    }),
            );
            let handle = rig.handle.clone();
            // The default send button, from a part that also keeps the composer's handle for the test.
            let p = cmp::prompt_input(props).actions(move || {
                if let Some(h) = cmp::use_prompt_input() {
                    handle.get_or_init(|| h);
                }
                cmp::prompt_input_submit()
            });
            let p = match model {
                Some(m) => p.model(m),
                None => p,
            };
            gui::div().padding(20.0).child(p)
        })
    }

    fn status(&self) -> Signal<SendStatus> {
        self.state.get().expect("mounted").0
    }
    fn disabled(&self) -> Signal<bool> {
        self.state.get().expect("mounted").1
    }
    fn has_content(&self) -> Signal<bool> {
        self.state.get().expect("mounted").2
    }
    fn drop(&self) -> cmp::FileDrop {
        self.state.get().expect("mounted").3
    }
    fn sent(&self) -> Vec<String> {
        self.sent.borrow().clone()
    }
    /// The composer's text now.
    fn text(&self, s: &mut gui::Scenario) -> String {
        let h = self.handle.get().expect("mounted").clone();
        s.read(move || h.text())
    }
}

fn same(p: cmp::PromptInputProps) -> cmp::PromptInputProps {
    p
}

fn primary() -> gui::Modifiers {
    gui::Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

fn typed(s: &mut gui::Scenario, text: &str) {
    click(s, "prompt-input-textarea");
    type_text(s, text);
}

fn key(s: &mut gui::Scenario, k: gui::NamedKey, m: gui::Modifiers) {
    s.press(k, m);
    s.settle().expect("settled");
}

#[test]
fn prompt_input_enter_sends_the_text_and_clears_it_when_uncontrolled() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    typed(&mut s, "Rename the flaky test");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent(), ["Rename the flaky test"]);
    assert_eq!(rig.text(&mut s), "", "uncontrolled, it clears itself");
    let area = with_role(&mut s, "MultilineTextInput");
    assert_eq!(area.first().and_then(|h| h.label.clone()).as_deref(), Some("Message"));
}

#[test]
fn prompt_input_shift_enter_is_a_new_line_and_sends_nothing() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    typed(&mut s, "first");
    key(&mut s, gui::NamedKey::Enter, gui::Modifiers::default().shift(true));
    type_text(&mut s, "second");
    assert!(rig.sent().is_empty());
    let text = s.read(|| gui::focus::focused()).map(|_| ());
    assert!(text.is_some(), "the text area keeps focus");
    key(&mut s, gui::NamedKey::Enter, primary());
    assert_eq!(rig.sent(), ["first\nsecond"], "Cmd/Ctrl+Enter sends the two lines");
}

#[test]
fn prompt_input_never_sends_while_an_input_method_composes() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    click(&mut s, "prompt-input-textarea");
    let _ = s.compose("nihon");
    s.settle().expect("settled");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.sent().is_empty(), "Enter picks the candidate, it does not send");
    let _ = s.commit("日本");
    s.settle().expect("settled");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent(), ["日本"]);
}

#[test]
fn prompt_input_in_mod_enter_mode_takes_enter_as_a_new_line() {
    let rig = Composer::default();
    let mut s = rig.mount(|p| p.submit_on(cmp::SubmitOn::ModEnter), None);
    typed(&mut s, "a");
    let expected = if cfg!(target_os = "macos") {
        "Meta+Enter"
    } else {
        "Control+Enter"
    };
    assert_eq!(composer_send_button(&mut s).keys.as_deref(), Some(expected));
    press(&mut s, gui::NamedKey::Enter);
    type_text(&mut s, "b");
    assert!(rig.sent().is_empty());
    key(&mut s, gui::NamedKey::Enter, primary());
    assert_eq!(rig.sent(), ["a\nb"]);
}

#[test]
fn voice_first_send_does_not_advertise_enter() {
    let mut s =
        mount(|| cmp::voice_first_composer(cmp::VoiceFirstComposerProps::default()).default_value("Feta and spinach"));
    let send = composer_send_button(&mut s);
    assert_eq!(send.keys, None);
}

#[test]
fn prompt_input_sends_nothing_while_empty_disabled_or_busy_and_has_content_allows_empty_text() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Enter);
    click(&mut s, "send-button");
    assert!(rig.sent().is_empty(), "empty");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Send message") && b.disabled)
    );
    act(&mut s, || rig.has_content().set(true));
    click(&mut s, "send-button");
    assert_eq!(rig.sent(), [""], "files attached: an empty text sends");
    act(&mut s, || rig.has_content().set(false));
    typed(&mut s, "busy");
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent().len(), 1, "not while a reply streams");
    act(&mut s, || {
        rig.status().set(SendStatus::Idle);
        rig.disabled().set(true);
    });
    click(&mut s, "send-button");
    assert_eq!(rig.sent().len(), 1, "not while disabled");
}

#[test]
fn prompt_input_escape_stops_a_reply_from_anywhere_in_the_composer() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 0, "nothing to stop while idle");
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    let said: Vec<_> = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(said.iter().any(|l| l == "Generating, press Escape to stop"), "{said:?}");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1);
    // From the send button too: focus it by Tab, then Escape.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 2);
    click(&mut s, "send-button");
    assert_eq!(rig.stops.get(), 3, "Stop stops");
}

#[test]
fn prompt_input_controlled_text_is_the_callers_and_is_not_cleared() {
    let rig = Composer::default();
    let model: Rc<OnceCell<Signal<String>>> = Rc::default();
    let m = model.clone();
    let r = rig.clone();
    let mut s = mount(move || {
        let text = *m.get_or_init(|| Signal::new("draft".to_owned()));
        let (sent, handle) = (r.sent.clone(), r.handle);
        gui::div().child(
            cmp::prompt_input(cmp::PromptInputProps::default().on_submit(move |p| sent.borrow_mut().push(p.text)))
                .model(text)
                .actions(move || {
                    if let Some(h) = cmp::use_prompt_input() {
                        handle.get_or_init(|| h);
                    }
                    cmp::prompt_input_submit()
                }),
        )
    });
    let text = *model.get().expect("mounted");
    assert_eq!(rig.text(&mut s), "draft");
    act(&mut s, || text.set("from outside".to_owned()));
    assert_eq!(rig.text(&mut s), "from outside");
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::End);
    type_text(&mut s, "!");
    assert_eq!(s.read(move || text.get()), "from outside!");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent(), ["from outside!"]);
    assert_eq!(s.read(move || text.get()), "from outside!", "the caller clears it");
    assert_eq!(rig.text(&mut s), "from outside!");
}

#[test]
fn prompt_input_grows_with_its_text_up_to_forty_percent_of_the_window() {
    let rig = Composer::default();
    let mut s = rig.mount_sized(640, 500, same, None);
    act(&mut s, || gui::environment::set_window_size((640.0, 500.0)));
    let one = bounds(&s, "prompt-input-textarea").expect("area").height;
    typed(&mut s, "line");
    for _ in 0..30 {
        key(&mut s, gui::NamedKey::Enter, gui::Modifiers::default().shift(true));
        type_text(&mut s, "line");
    }
    let tall = bounds(&s, "prompt-input-textarea").expect("area").height;
    assert!(tall > one, "it grows");
    assert!(tall <= 200.5, "{tall} is past 40% of 500");
}

#[test]
fn prompt_input_takes_long_pastes_as_a_file_and_short_ones_as_text() {
    let files: Rc<RefCell<Vec<(cmp::ComposerFile, cmp::FileSource)>>> = Rc::default();
    let handle: Rc<OnceCell<cmp::PromptInputHandle>> = Rc::default();
    let (f, h) = (files.clone(), handle.clone());
    let mut s = mount(move || {
        let h = h.clone();
        cmp::prompt_input(
            cmp::PromptInputProps::default()
                .paste_text_as_file_at(Some(20))
                .on_files(move |fs, src| f.borrow_mut().extend(fs.into_iter().map(|x| (x, src)))),
        )
        // A custom tool reads the composer; the clipboard's Cmd/Ctrl+V takes the same path.
        .tools(move || {
            if let Some(p) = cmp::use_prompt_input() {
                h.get_or_init(|| p);
            }
            gui::div()
        })
    });
    let h = handle.get().expect("the composer's handle").clone();
    let mut short = false;
    act(&mut s, || short = h.paste_text("a short line"));
    assert!(!short, "an ordinary paste is never taken: the field types it");
    assert!(files.borrow().is_empty());
    let mut long = false;
    act(&mut s, || long = h.paste_text(&"x".repeat(40)));
    assert!(long);
    let got = files.borrow().clone();
    assert_eq!(got.len(), 1);
    let (file, src) = got.into_iter().next().expect("one");
    assert_eq!((file.name.as_str(), src), ("Pasted text.txt", cmp::FileSource::Paste));
    assert_eq!(file.text.as_deref().map(str::len), Some(40));
}

#[test]
fn prompt_input_says_before_the_drop_whether_files_will_be_taken_and_sorts_what_lands() {
    let rig = Composer::default();
    let mut s = rig.mount(
        |p| p.rules(cmp::FileRules::accept("image/*,.pdf").max_files(Some(2))),
        None,
    );
    let drop = rig.drop();
    let png = || cmp::ComposerFile::new("shot.png", "image/png", 1000);
    act(&mut s, || drop.enter(vec![png()]));
    step(&mut s, 200);
    assert_eq!(text_in(&s, "drop-zone-label").as_deref(), Some("Drop files to attach"));
    assert!(has(&s, "drop-zone-accept-glyph"));
    act(&mut s, || {
        drop.enter(vec![cmp::ComposerFile::new("notes.zip", "application/zip", 5)])
    });
    step(&mut s, 200);
    assert_eq!(
        text_in(&s, "drop-zone-label").as_deref(),
        Some("Only images and PDFs can be attached")
    );
    assert!(has(&s, "drop-zone-reject-glyph"));
    act(&mut s, || drop.enter(vec![png(), png(), png()]));
    assert_eq!(
        text_in(&s, "drop-zone-label").as_deref(),
        Some("Attach up to 2 files at a time")
    );
    assert_eq!(
        text_in(&s, "drop-zone-hint").as_deref(),
        Some("You\u{2019}re dragging 3.")
    );
    act(&mut s, || {
        drop.land(
            vec![png(), cmp::ComposerFile::new("notes.zip", "application/zip", 5)],
            cmp::FileSource::Drop,
        );
    });
    assert_eq!(
        rig.files.borrow().clone(),
        [("shot.png".to_owned(), cmp::FileSource::Drop)]
    );
    assert_eq!(
        rig.refused.borrow().clone(),
        [("notes.zip".to_owned(), cmp::RejectReason::Type)]
    );
}

#[test]
fn prompt_input_attach_button_opens_the_picker_and_is_absent_without_on_files() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    click(&mut s, "prompt-input-attach");
    assert_eq!(rig.picks.get(), 1);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Attach files"))
    );
    let s2 = mount(|| cmp::prompt_input(cmp::PromptInputProps::default()));
    assert!(!has(&s2, "prompt-input-attach"), "no on_files, no attach button");
}

#[test]
fn prompt_input_a_click_on_its_surface_puts_the_caret_in_the_text() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    let tb = bounds(&s, "prompt-input-toolbar").expect("toolbar");
    s.click(tb.x + tb.width / 2.0, tb.y + tb.height / 2.0);
    s.settle().expect("settled");
    type_text(&mut s, "hi");
    assert_eq!(rig.text(&mut s), "hi");
}

#[test]
fn prompt_input_disabled_keeps_its_text_unfocusable_and_its_send_inactive() {
    let rig = Composer::default();
    let mut s = rig.mount(same, None);
    act(&mut s, || rig.disabled().set(true));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "x");
    assert_eq!(rig.text(&mut s), "", "a disabled composer takes no text");
    let send = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Send message"))
        .expect("send");
    assert!(send.disabled);
}

// ---- drop zone ----

#[test]
fn drop_zone_hides_its_overlay_until_files_are_dragged_and_takes_what_passes() {
    let files: Rc<RefCell<Vec<String>>> = Rc::default();
    let refused: Rc<RefCell<Vec<cmp::RejectReason>>> = Rc::default();
    let drop: Rc<OnceCell<cmp::FileDrop>> = Rc::default();
    let (f, r, d) = (files.clone(), refused.clone(), drop.clone());
    let mut s = mount(move || {
        let drop = *d.get_or_init(cmp::FileDrop::new);
        let f = f.clone();
        cmp::drop_zone(
            cmp::DropZoneProps::default()
                .drop(drop)
                .rules(cmp::FileRules::accept("image/*").max_size(Some(100)))
                .on_files(move |fs, _| f.borrow_mut().extend(fs.into_iter().map(|x| x.name)))
                .on_reject(move |rs| r.borrow_mut().extend(rs.into_iter().map(|x| x.reason))),
            gui::div().size(200.0),
        )
    });
    let drop = *drop.get().expect("mounted");
    let overlay_opacity = |s: &gui::Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("drop-zone-overlay"))
            .map(|n| n.look.opacity)
    };
    assert_eq!(overlay_opacity(&s), Some(0.0), "idle: hidden");
    assert!(
        with_role(&mut s, "Button").is_empty()
            && !heard(&mut s)
                .iter()
                .any(|h| h.label.as_deref() == Some("Drop files to attach")),
        "the overlay is decorative: the reader does not hear it"
    );
    act(&mut s, || {
        drop.enter(vec![cmp::ComposerFile::new("big.png", "image/png", 500)])
    });
    step(&mut s, 160);
    assert_eq!(overlay_opacity(&s), Some(1.0), "shown after its 150 ms fade");
    assert_eq!(
        text_in(&s, "drop-zone-label").as_deref(),
        Some("Files must be under 100\u{a0}B")
    );
    act(&mut s, || drop.leave());
    step(&mut s, 160);
    assert_eq!(overlay_opacity(&s), Some(0.0));
    act(&mut s, || {
        drop.land(
            vec![
                cmp::ComposerFile::new("a.png", "image/png", 50),
                cmp::ComposerFile::new("b.png", "image/png", 500),
                cmp::ComposerFile::new("c.txt", "text/plain", 5),
            ],
            cmp::FileSource::Drop,
        );
    });
    assert_eq!(files.borrow().clone(), ["a.png"]);
    assert_eq!(
        refused.borrow().clone(),
        [cmp::RejectReason::Size, cmp::RejectReason::Type]
    );
}

// ---- attachment ----

#[test]
fn attachment_names_its_buttons_after_the_file_and_shows_each_state() {
    let status: Rc<OnceCell<Signal<cmp::AttachmentStatus>>> = Rc::default();
    let retries = Rc::new(Cell::new(0_u32));
    let (st, re) = (status.clone(), retries.clone());
    let mut s = mount(move || {
        let status = *st.get_or_init(|| Signal::new(cmp::AttachmentStatus::Uploading));
        cmp::attachment(
            cmp::AttachmentProps::new("orders.csv")
                .size(Some(4_300))
                .variant(cmp::AttachmentVariant::Chip)
                .status(move || status.get())
                .progress(0.42)
                .on_retry(move || re.set(re.get().saturating_add(1)))
                .on_remove(|| {}),
        )
    });
    let status = *status.get().expect("mounted");
    let bar = with_role(&mut s, "ProgressIndicator");
    assert_eq!(bar.len(), 1, "uploading shows a progress bar");
    assert_eq!(text_in(&s, "attachment-meta").as_deref(), Some("42%"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Remove orders.csv"))
    );
    act(&mut s, || status.set(cmp::AttachmentStatus::Processing));
    assert!(has(&s, "attachment-processing"));
    assert_eq!(text_in(&s, "attachment-meta").as_deref(), Some("Processing"));
    act(&mut s, || status.set(cmp::AttachmentStatus::Ready));
    assert_eq!(text_in(&s, "attachment-meta").as_deref(), Some("4.2\u{a0}KB"));
    act(&mut s, || status.set(cmp::AttachmentStatus::Error));
    assert!(text_in(&s, "attachment-meta").is_some_and(|t| t.starts_with("Upload failed")));
    click(&mut s, "attachment-retry");
    assert_eq!(retries.get(), 1);
}

#[test]
fn attachment_remove_plays_its_exit_then_calls_back_and_hands_focus_on() {
    let removed: Rc<RefCell<Vec<u32>>> = Rc::default();
    let items: Rc<OnceCell<Signal<Vec<u32>>>> = Rc::default();
    let (rm, it) = (removed.clone(), items);
    let mut s = mount(move || {
        let items = *it.get_or_init(|| Signal::new(vec![1, 2]));
        cmp::attachment_list(
            None,
            gui::component::each(
                move || items.get(),
                |k| *k,
                move |r| {
                    let key = r.key();
                    let rm = rm.clone();
                    cmp::attachment(
                        cmp::AttachmentProps::new(format!("file-{key}.txt"))
                            .variant(cmp::AttachmentVariant::Chip)
                            .on_remove(move || {
                                rm.borrow_mut().push(key);
                                items.update(|v| v.retain(|x| *x != key));
                            }),
                    )
                },
            ),
        )
    });
    // From the keyboard: Tab to the first Remove and press Enter.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 100);
    assert!(removed.borrow().is_empty(), "the exit plays first (140 ms)");
    assert_eq!(count(&s, "attachment"), 2);
    step(&mut s, 60);
    assert_eq!(removed.borrow().clone(), [1]);
    assert_eq!(count(&s, "attachment"), 1);
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some(), "focus went on to the next Remove, not to the page");
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 200);
    assert_eq!(removed.borrow().clone(), [1, 2], "the next Remove had focus");
}

/// Every Composer gallery page builds and plays its script, as `tests/gallery.rs` does for all pages; here so a
/// failing page of another category does not hide these.
#[test]
fn every_composer_gallery_page_plays_its_script() {
    let mut played = 0_u32;
    for (category, page) in chatcn::gallery::pages().filter(|(c, _)| *c == "Composer") {
        let mut s = mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("{category} / {}: {e}", page.name));
        played += 1;
    }
    assert!(played >= 29, "the Composer pages are registered ({played})");
}
