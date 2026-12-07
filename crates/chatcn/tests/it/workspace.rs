//! Workspace elements, as a user meets them: resizable panes, the artifact card, panel and versions, the web and
//! JSX previews, and the chat adapter.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use chatcn::contract::{
    Approval, ApprovalScope, ChatcnMessage, ChatcnPart, Role as Speaker, ToolDisplayState, ToolPart, ToolState,
};
use chatcn::stream::{StreamStatus, script};
use chatcn::workspace::*;
use gui::component::once;
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Signal};
use serde_json::json;
use support::*;

/// `make(signal)` mounted in a `width`×`height` window, with the signal of `initial` the test drives (the first
/// instance's: a cold rebuild runs the closure again).
fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div().width(pct(100.0)).height(pct(100.0)).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

fn shift(s: &mut gui::Scenario, key: NamedKey) {
    s.press(key, Modifiers::default().shift(true));
    s.settle().expect("settled");
}

fn width_of(s: &gui::Scenario, name: &str, nth: usize) -> f32 {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(nth)
        .map_or(0.0, |n| n.bounds(gui::inspect::OUTSIDE).width)
}

fn focus_handle(s: &mut gui::Scenario) {
    // Tab moves focus to the first handle (the panels hold nothing focusable).
    press(s, NamedKey::Tab);
}

// --- the pure helpers -------------------------------------------------------------------------------------------

#[test]
fn artifact_versions_diff_counts_lines_and_times_read_as_a_reader_says_them() {
    let d = diff_lines("a\nb\nc", "a\nB\nc\nd");
    assert_eq!((d.added, d.removed), (2, 1));
    let at = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10_000_000);
    let ago = |s: u64| at - std::time::Duration::from_secs(s);
    assert_eq!(format_relative(ago(10), at), "just now");
    assert_eq!(format_relative(ago(150), at), "3 min ago");
    assert_eq!(format_relative(ago(7_300), at), "2 h ago");
    assert_eq!(format_relative(ago(90_000), at), "yesterday");
    assert_eq!(format_relative(ago(4 * 86_400), at), "4 days ago");
    assert_eq!(
        format_relative(at + std::time::Duration::from_secs(60), at),
        "just now",
        "a skewed clock"
    );
}

#[test]
fn web_preview_addresses_get_a_scheme_and_show_without_it() {
    assert_eq!(normalize_url("localhost:3000"), "http://localhost:3000");
    assert_eq!(normalize_url(" https://a.dev/x "), "https://a.dev/x");
    assert_eq!(normalize_url("about:blank"), "about:blank");
    assert_eq!(normalize_url("  "), "");
    assert_eq!(display_url("https://a.dev/x"), "a.dev/x");
}

#[test]
fn artifact_panel_download_name_comes_from_the_title_and_language() {
    assert_eq!(download_name("Usage meter", None, "tsx"), "usage-meter.tsx");
    assert_eq!(download_name("Release notes!", None, "markdown"), "release-notes.md");
    assert_eq!(download_name("x", Some("given.rs"), "tsx"), "given.rs");
    assert_eq!(download_name("???", None, ""), "artifact.txt");
}

// --- resizable --------------------------------------------------------------------------------------------------

fn two_panes(layout: Log<Vec<f64>>) -> impl IntoElement {
    resizable_group()
        .on_layout(move |l| layout.borrow_mut().push(l))
        .panel(resizable_panel(gui::div).default_size(50.0).min_size(20.0))
        .handle(resizable_handle())
        .panel(resizable_panel(gui::div).default_size(50.0))
}

#[test]
fn resizable_arrows_step_two_percent_and_shift_steps_ten() {
    let layout: Log<Vec<f64>> = Rc::default();
    let heard = layout.clone();
    let mut s = mount_sized(600, 300, move || two_panes(heard));
    focus_handle(&mut s);
    let handles = with_role(&mut s, "Splitter");
    assert_eq!(handles.len(), 1);
    assert_eq!(handles[0].label.as_deref(), Some("Resize panels"));
    press(&mut s, NamedKey::ArrowRight);
    let last = layout.borrow().last().cloned().unwrap_or_default();
    assert!((last[0] - 52.0).abs() < 0.01, "one step: {last:?}");
    shift(&mut s, NamedKey::ArrowLeft);
    let last = layout.borrow().last().cloned().unwrap_or_default();
    assert!((last[0] - 42.0).abs() < 0.01, "five steps back: {last:?}");
    for _ in 0..20 {
        press(&mut s, NamedKey::ArrowLeft);
    }
    let last = layout.borrow().last().cloned().unwrap_or_default();
    assert!((last[0] - 20.0).abs() < 0.01, "held at its minimum: {last:?}");
}

#[test]
fn resizable_enter_folds_the_collapsible_panel_and_brings_it_back() {
    let folded: Log<bool> = Rc::default();
    let heard = folded.clone();
    let mut s = mount_sized(600, 300, move || {
        resizable_group()
            .panel(
                resizable_panel(gui::div)
                    .default_size(30.0)
                    .min_size(20.0)
                    .collapsible(true)
                    .on_collapsed_change(move |on| heard.borrow_mut().push(on)),
            )
            .handle(resizable_handle())
            .panel(resizable_panel(gui::div))
    });
    let before = width_of(&s, "resizable-panel", 0);
    assert!((before - 180.0).abs() < 2.0, "30% of 600: {before}");
    focus_handle(&mut s);
    press(&mut s, NamedKey::Enter);
    assert!(width_of(&s, "resizable-panel", 0) < 1.0, "folded");
    press(&mut s, NamedKey::Enter);
    assert!(
        (width_of(&s, "resizable-panel", 0) - before).abs() < 2.0,
        "back at its width"
    );
    assert_eq!(*folded.borrow(), vec![true, false]);
}

#[test]
fn resizable_pixel_minimum_holds_in_pixels() {
    let mut s = mount_sized(800, 300, || {
        resizable_group()
            .panel(resizable_panel(gui::div).default_size(50.0).min_size(Size::Px(300.0)))
            .handle(resizable_handle())
            .panel(resizable_panel(gui::div))
    });
    focus_handle(&mut s);
    for _ in 0..6 {
        shift(&mut s, NamedKey::ArrowLeft);
    }
    let w = width_of(&s, "resizable-panel", 0);
    assert!(w >= 299.0, "never narrower than 300 px: {w}");
}

#[test]
fn resizable_hidden_panel_returns_at_its_last_width() {
    let (mut s, shown) = rig(900, 300, true, |shown| {
        resizable_group()
            .panel(resizable_panel(gui::div).default_size(40.0))
            .handle(resizable_handle())
            .panel(resizable_panel(gui::div).default_size(30.0))
            .handle(resizable_handle())
            .panel(
                resizable_panel(|| gui::div().named("third"))
                    .default_size(30.0)
                    .shown(move || shown.get()),
            )
    });
    assert!(has(&s, "third"));
    // The second handle moves the third panel's edge: wider by one shift step.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    shift(&mut s, NamedKey::ArrowLeft);
    let wide = width_of(&s, "resizable-panel", 2);
    act(&mut s, || shown.set(false));
    assert!(!has(&s, "third"), "its body is gone while hidden");
    assert!(width_of(&s, "resizable-panel", 2) < 1.0);
    act(&mut s, || shown.set(true));
    assert!(has(&s, "third"));
    let back = width_of(&s, "resizable-panel", 2);
    assert!((back - wide).abs() < 2.0, "back at {wide}, got {back}");
}

// --- artifact ---------------------------------------------------------------------------------------------------

#[test]
fn artifact_card_toggles_the_panel_and_says_when_it_is_ready() {
    let opened: Log<bool> = Rc::default();
    let heard = opened.clone();
    let (mut s, status) = rig(640, 240, ArtifactStatus::Streaming, move |status| {
        let heard = heard.clone();
        artifact("Usage meter")
            .label("React component")
            .content("a\nb\nc")
            .status(move || status.get())
            .on_open_change(move |on| heard.borrow_mut().push(on))
    });
    let card = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref().is_some_and(|l| l.starts_with("Usage meter")))
        .expect("the card is one button");
    assert_eq!(card.expanded, Some(false));
    act(&mut s, || status.set(ArtifactStatus::Done));
    let said = with_role(&mut s, "Status");
    assert!(
        said.iter().any(|h| h.label.as_deref() == Some("Usage meter is ready")),
        "the end is announced: {said:?}"
    );
    click(&mut s, "artifact");
    assert_eq!(*opened.borrow(), vec![true]);
    let card = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref().is_some_and(|l| l.starts_with("Usage meter")))
        .expect("the card");
    assert_eq!(card.expanded, Some(true));
    let meta = text_in(&s, "artifact-meta").unwrap_or_default();
    assert!(meta.contains("3 lines"), "{meta}");
}

// --- artifact versions ------------------------------------------------------------------------------------------

fn three() -> Vec<ArtifactVersion> {
    (1..=3)
        .map(|i| {
            ArtifactVersion::new(format!("v{i}"))
                .additions(Some(i))
                .deletions(Some(1))
        })
        .collect()
}

/// What the reader hears the menu button say: `v2 of 3, choose a version`.
fn trigger(s: &mut gui::Scenario) -> String {
    with_role(s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .find(|l| l.ends_with("choose a version"))
        .unwrap_or_default()
}

#[test]
fn artifact_versions_follow_a_new_newest_unless_the_reader_stepped_back() {
    let (mut s, list) = rig(640, 200, three(), |list| artifact_versions(move || list.get()));
    assert_eq!(trigger(&mut s), "v3 of 3, choose a version");
    act(&mut s, || list.update(|l| l.push(ArtifactVersion::new("v4"))));
    assert_eq!(trigger(&mut s), "v4 of 4, choose a version", "on the newest: follows");
    click(&mut s, "artifact-versions-previous");
    assert_eq!(trigger(&mut s), "v3 of 4, choose a version");
    act(&mut s, || list.update(|l| l.push(ArtifactVersion::new("v5"))));
    assert_eq!(trigger(&mut s), "v3 of 5, choose a version", "stepped back: stays");
}

#[test]
fn artifact_versions_controlled_value_moves_only_when_the_caller_moves_it() {
    let asked: Log<String> = Rc::default();
    let heard = asked.clone();
    let (mut s, _) = rig(640, 200, (), move |_| {
        let heard = heard.clone();
        artifact_versions(three())
            .value_of("v2".to_owned())
            .on_value_change(move |id: String| heard.borrow_mut().push(id))
    });
    assert_eq!(trigger(&mut s), "v2 of 3, choose a version");
    click(&mut s, "artifact-versions-next");
    assert_eq!(*asked.borrow(), vec!["v3".to_owned()]);
    assert_eq!(
        trigger(&mut s),
        "v2 of 3, choose a version",
        "the caller did not move it"
    );
}

#[test]
fn artifact_versions_say_the_diff_in_words() {
    let (mut s, _) = rig(640, 200, (), |_| {
        artifact_versions(three()).default_value("v2").show_meta(true)
    });
    let groups = heard(&mut s);
    assert!(
        groups
            .iter()
            .any(|h| h.label.as_deref() == Some("2 lines added, 1 line removed")),
        "{groups:?}"
    );
}

// --- artifact panel ---------------------------------------------------------------------------------------------

#[test]
fn artifact_panel_shows_code_while_writing_and_preview_after_unless_the_reader_chose() {
    let (mut s, live) = rig(720, 420, true, |live| {
        artifact_panel("Usage meter", "<p>hi</p>")
            .language("tsx")
            .streaming(move || live.get())
            .preview(|_| gui::div().named("the-preview"))
    });
    assert!(has(&s, "artifact-panel-code") && !has(&s, "the-preview"));
    act(&mut s, || live.set(false));
    assert!(has(&s, "the-preview"), "done: the preview");
    click(&mut s, "artifact-panel-tab-code");
    act(&mut s, || live.set(true));
    act(&mut s, || live.set(false));
    assert!(has(&s, "artifact-panel-code"), "the reader chose code: it stays");
}

#[test]
fn artifact_panel_escape_leaves_full_screen_before_it_closes() {
    let closed = Rc::new(Cell::new(0_u32));
    let n = closed.clone();
    let (mut s, full) = rig(720, 420, false, move |full| {
        let n = n.clone();
        artifact_panel("Usage meter", "x")
            .fullscreen(full)
            .on_close(move || n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "artifact-panel-fullscreen");
    assert!(s.read(|| full.get()));
    press(&mut s, NamedKey::Escape);
    assert!(!s.read(|| full.get()), "Escape leaves full screen first");
    assert_eq!(closed.get(), 0);
    press(&mut s, NamedKey::Escape);
    assert_eq!(closed.get(), 1, "then closes");
}

#[test]
fn artifact_panel_download_waits_for_the_end_and_names_the_file() {
    let got: Log<(String, String)> = Rc::default();
    let heard = got.clone();
    let (mut s, live) = rig(720, 420, true, move |live| {
        let heard = heard.clone();
        artifact_panel("Usage meter", "body")
            .language("tsx")
            .streaming(move || live.get())
            .on_download(move |f| heard.borrow_mut().push(f))
    });
    let download = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Download"))
        .expect("a download button");
    assert!(download.disabled, "nothing to save while it is written");
    assert!(has(&s, "artifact-panel-caret"), "the caret marks where it writes");
    act(&mut s, || live.set(false));
    // With no preview the view stays on the code, and the caret still follows the writing.
    assert!(has(&s, "artifact-panel-code"));
    assert!(!has(&s, "artifact-panel-caret"), "and goes when it stops");
    click(&mut s, "artifact-panel-download");
    assert_eq!(*got.borrow(), vec![("usage-meter.tsx".to_owned(), "body".to_owned())]);
}

// --- web preview ------------------------------------------------------------------------------------------------

fn page_view(page: WebPage) -> gui::Div {
    gui::div().named("the-page").child(gui::text(page.url))
}

#[test]
fn web_preview_navigates_normalizes_and_walks_its_history() {
    let (mut s, url) = rig(800, 480, "http://localhost:3000".to_owned(), |url| {
        web_preview(page_view).url(url)
    });
    assert!(shows(&s, "http://localhost:3000"));
    click(&mut s, "web-preview-url");
    for _ in 0..30 {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "example.com/runs");
    press(&mut s, NamedKey::Enter);
    assert_eq!(s.read(|| url.get()), "https://example.com/runs");
    click(&mut s, "web-preview-back");
    assert_eq!(s.read(|| url.get()), "http://localhost:3000");
    click(&mut s, "web-preview-forward");
    assert_eq!(s.read(|| url.get()), "https://example.com/runs");
}

#[test]
fn web_preview_escape_puts_the_address_back() {
    let (mut s, url) = rig(800, 480, "http://localhost:3000".to_owned(), |url| {
        web_preview(page_view).url(url)
    });
    click(&mut s, "web-preview-url");
    type_text(&mut s, "zzz");
    press(&mut s, NamedKey::Escape);
    assert_eq!(s.read(|| url.get()), "http://localhost:3000", "nothing navigated");
    // The field holds the address again: Enter now reloads it rather than going to what was typed.
    click(&mut s, "web-preview-url");
    press(&mut s, NamedKey::Enter);
    assert_eq!(s.read(|| url.get()), "http://localhost:3000");
}

#[test]
fn web_preview_crash_shows_its_page_and_retry_asks_the_caller() {
    let retried = Rc::new(Cell::new(0_u32));
    let n = retried.clone();
    let (mut s, crashed) = rig(800, 480, true, move |crashed| {
        let n = n.clone();
        web_preview(page_view)
            .default_url("localhost:3000")
            .error(move || crashed.get().then(|| WebPreviewError::new("limit is undefined")))
            .on_retry(move || n.set(n.get().saturating_add(1)))
    });
    assert!(has(&s, "web-preview-crash") && !has(&s, "the-page"));
    assert!(shows(&s, "limit is undefined"));
    click(&mut s, "web-preview-retry");
    assert_eq!(retried.get(), 1);
    act(&mut s, || crashed.set(false));
    assert!(has(&s, "the-page"));
}

#[test]
fn web_preview_console_counts_and_filters() {
    let logs = vec![
        WebPreviewLog::new(WebPreviewLogLevel::Info, "Compiled"),
        WebPreviewLog::new(WebPreviewLogLevel::Warn, "No width"),
        WebPreviewLog::new(WebPreviewLogLevel::Error, "Boom"),
        WebPreviewLog::new(WebPreviewLogLevel::Error, "Bang"),
    ];
    let (mut s, _) = rig(800, 520, (), move |_| {
        web_preview(page_view).default_url("localhost:3000").logs(logs.clone())
    });
    let toggle = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref().is_some_and(|l| l.starts_with("Console")))
        .expect("the console toggle");
    assert_eq!(toggle.label.as_deref(), Some("Console, 2 errors, 1 warning"));
    assert_eq!(toggle.expanded, Some(false));
    click(&mut s, "web-preview-console");
    assert_eq!(count(&s, "web-preview-log-row"), 4);
    click(&mut s, "web-preview-filter-errors");
    assert_eq!(count(&s, "web-preview-log-row"), 2);
    click(&mut s, "web-preview-filter-warnings");
    assert_eq!(count(&s, "web-preview-log-row"), 1);
}

#[test]
fn web_preview_loading_bar_waits_before_it_shows_and_finishes_before_it_goes() {
    let (mut s, loading) = rig(800, 480, false, |loading| {
        web_preview(page_view)
            .default_url("localhost:3000")
            .loading(move || Some(loading.get()))
    });
    act(&mut s, || loading.set(true));
    step(&mut s, 100);
    assert!(!has(&s, "web-preview-loading"), "a quick load shows no bar");
    act(&mut s, || loading.set(false));
    step(&mut s, 300);
    assert!(!has(&s, "web-preview-loading"));
    act(&mut s, || loading.set(true));
    step(&mut s, 200);
    assert!(has(&s, "web-preview-loading"), "a slow one does");
    act(&mut s, || loading.set(false));
    step(&mut s, 100);
    assert!(has(&s, "web-preview-loading"), "held at full a moment");
    step(&mut s, 800);
    assert!(!has(&s, "web-preview-loading"), "then gone");
}

// --- JSX preview ------------------------------------------------------------------------------------------------

#[test]
fn jsx_preview_renders_the_finished_part_while_streaming_and_keeps_the_last_good_tree() {
    let (mut s, src) = rig(640, 320, "<div><p>Hello <strong>wor".to_owned(), |src| {
        jsx_preview(move || src.get()).streaming(true)
    });
    assert!(texts(&s).iter().any(|t| t.contains("Hello")), "{:?}", texts(&s));
    // A mismatch mid-stream: the last good tree stays.
    act(&mut s, || src.set("<div><p>Hello world</div>".to_owned()));
    assert!(texts(&s).iter().any(|t| t.contains("Hello")));
    assert!(!has(&s, "jsx-preview-fallback"), "no fallback while it streams");
}

#[test]
fn jsx_preview_fallback_names_the_line_and_shows_the_source() {
    let errors: Log<JsxError> = Rc::default();
    let heard = errors.clone();
    let (mut s, _) = rig(640, 400, (), move |_| {
        let heard = heard.clone();
        jsx_preview("<ul>\n<li>a\n</ul>").on_error(move |e| heard.borrow_mut().push(e))
    });
    assert!(has(&s, "jsx-preview-fallback"));
    assert_eq!(errors.borrow().len(), 1, "told once");
    assert_eq!(errors.borrow()[0].line, 3);
    let alerts = with_role(&mut s, "Alert");
    assert_eq!(alerts.len(), 1);
    assert!(!has(&s, "jsx-preview-source"));
    click(&mut s, "jsx-preview-show-source");
    assert!(has(&s, "jsx-preview-source"));
    let button = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.expanded.is_some())
        .expect("show source");
    assert_eq!(button.expanded, Some(true));
}

#[test]
fn jsx_preview_drops_scripts_handlers_and_unsafe_links() {
    let links: Log<String> = Rc::default();
    let heard = links.clone();
    let (s, _) = rig(640, 400, (), move |_| {
        let heard = heard.clone();
        jsx_preview(
            "<div><p>kept</p><script>steal()</script><iframe src=\"x\">inner</iframe>\
             <a href=\"javascript:alert(1)\">bad</a><Secret>child</Secret></div>",
        )
        .unknown_component(UnknownComponent::Omit)
        .on_link(move |u| heard.borrow_mut().push(u))
    });
    let all = texts(&s).join("|");
    assert!(all.contains("kept"));
    assert!(
        !all.contains("steal") && !all.contains("inner") && !all.contains("child"),
        "{all}"
    );
    assert!(all.contains("bad"), "the link's text stays, as text");
    assert!(links.borrow().is_empty(), "nothing was opened");
}

#[test]
fn jsx_preview_flex_children_are_items_and_lists_mark_only_on_request() {
    let (s, _) = rig(640, 300, (), |_| {
        jsx_preview(
            "<div><div className=\"flex justify-between\"><span>Build</span> <span>38 s</span></div>\
             <ul className=\"list-disc\"><li>one</li></ul><ul><li>two</li></ul></div>",
        )
    });
    assert!(shows(&s, "Build") && shows(&s, "38 s"), "{:?}", texts(&s));
    assert_eq!(
        texts(&s).iter().filter(|t| *t == "\u{2022}").count(),
        1,
        "one marked list"
    );
}

#[test]
fn jsx_preview_reads_bindings_and_repeats_a_map() {
    let (s, _) = rig(640, 400, (), |_| {
        jsx_preview("<ul>{rows.map((r) => <li>{r.name}</li>)}</ul>{flag && <p>shown</p>}")
            .bindings(json!({ "rows": [{ "name": "Build" }, { "name": "Tests" }], "flag": true }))
    });
    for t in ["Build", "Tests", "shown"] {
        assert!(shows(&s, t), "{t} in {:?}", texts(&s));
    }
}

// --- AI SDK -----------------------------------------------------------------------------------------------------

/// A chat over `transport`, mounted; the chat the test drives.
fn chat_rig(transport: impl Fn() -> Rc<dyn ChatTransport> + Clone + 'static) -> (gui::Scenario, ChatcnChat) {
    let slot: Rc<OnceCell<ChatcnChat>> = Rc::default();
    let keep = slot.clone();
    let s = mount(move || {
        once::component(move || {
            let chat = use_chatcn_chat(transport());
            let read = chat.clone();
            slot.get_or_init(|| chat);
            gui::text_bound(move || format!("{} messages", read.with_messages(<[ChatcnMessage]>::len)))
        })
    });
    let chat = keep.get().expect("mounted").clone();
    (s, chat)
}

fn tool_state(s: &mut gui::Scenario, chat: &ChatcnChat) -> Option<ToolState> {
    s.read(|| chat.with_messages(|m| m.iter().flat_map(|m| m.tools()).last().map(|t| t.state)))
}

#[test]
fn ai_sdk_approval_ends_the_response_and_answering_it_resumes_the_run() {
    let turn = script()
        .assistant()
        .text("I'll run the tests.")
        .tool_call("run_command")
        .input(json!({ "command": "pnpm test" }))
        .await_approval("go")
        .output(json!({ "ok": true }))
        .text("All passed.")
        .build();
    let (mut s, chat) = chat_rig(move || mock_transport(turn.clone()));
    let actions = chat.actions.clone();
    act(&mut s, || {
        assert!(actions.send("Run the tests"));
    });
    step(&mut s, 2_000);
    assert_eq!(tool_state(&mut s, &chat), Some(ToolState::ApprovalRequested));
    assert_eq!(
        s.read(|| chat.status()),
        StreamStatus::Ready,
        "the response ended at the approval"
    );
    act(&mut s, || {
        assert!(actions.approve("go", ApprovalScope::Once));
    });
    assert!(
        s.read(|| chat.is_streaming()),
        "the answer sends again and the run goes on"
    );
    step(&mut s, 3_000);
    assert_eq!(tool_state(&mut s, &chat), Some(ToolState::OutputAvailable));
    let (count, last) = s.read(|| chat.with_messages(|m| (m.len(), m.last().map(ChatcnMessage::text))));
    assert_eq!(count, 2, "one user message and one assistant message, resumed in place");
    assert!(last.unwrap_or_default().contains("All passed."));
    assert_eq!(s.read(|| chat.status()), StreamStatus::Ready);
}

/// A transport that keeps each sink, for the test to answer late.
struct Held(Rc<RefCell<Vec<ChatSink>>>);

impl ChatTransport for Held {
    fn send(&self, _request: ChatRequest, sink: ChatSink) {
        self.0.borrow_mut().push(sink);
    }
}

#[test]
fn ai_sdk_an_answer_after_stop_is_dropped() {
    let sinks: Rc<RefCell<Vec<ChatSink>>> = Rc::default();
    let keep = sinks.clone();
    let (mut s, chat) = chat_rig(move || -> Rc<dyn ChatTransport> { Rc::new(Held(keep.clone())) });
    let actions = chat.actions.clone();
    act(&mut s, || {
        let _ = actions.send("Hi");
    });
    assert_eq!(s.read(|| chat.status()), StreamStatus::Submitted);
    act(&mut s, || actions.stop());
    let late = sinks.borrow().first().copied().expect("a sink");
    act(&mut s, || {
        late.update(vec![
            ChatcnMessage::new("late", Speaker::Assistant).part(ChatcnPart::text("too late")),
        ]);
        late.finish();
    });
    assert!(!late.is_live());
    assert_eq!(
        s.read(|| chat.with_messages(<[ChatcnMessage]>::len)),
        1,
        "the late answer is dropped"
    );
    // A new send gets its own session; its sink writes.
    act(&mut s, || {
        let _ = actions.send("Again");
    });
    let fresh = sinks.borrow().last().copied().expect("a sink");
    act(&mut s, || {
        fresh.update(vec![
            ChatcnMessage::new("a1", Speaker::Assistant).part(ChatcnPart::text("hello")),
        ]);
        fresh.finish();
    });
    assert_eq!(s.read(|| chat.with_messages(<[ChatcnMessage]>::len)), 3);
    assert_eq!(s.read(|| chat.status()), StreamStatus::Ready);
}

#[test]
fn ai_sdk_edit_and_regenerate_cut_the_conversation_where_they_start() {
    let sinks: Rc<RefCell<Vec<ChatSink>>> = Rc::default();
    let keep = sinks.clone();
    let (mut s, chat) = chat_rig(move || -> Rc<dyn ChatTransport> { Rc::new(Held(keep.clone())) });
    let actions = chat.actions.clone();
    act(&mut s, || {
        let _ = actions.send("First");
    });
    let sink = sinks.borrow().last().copied().expect("a sink");
    act(&mut s, || {
        sink.update(vec![
            ChatcnMessage::new("a1", Speaker::Assistant).part(ChatcnPart::text("one")),
        ]);
        sink.finish();
    });
    act(&mut s, || assert!(actions.regenerate(None)));
    assert_eq!(
        s.read(|| chat.with_messages(<[ChatcnMessage]>::len)),
        1,
        "the answer is cut"
    );
    act(&mut s, || assert!(actions.edit_message("user-1", "First, edited")));
    let (n, first) = s.read(|| chat.with_messages(|m| (m.len(), m.first().map(ChatcnMessage::text))));
    assert_eq!((n, first.as_deref()), (1, Some("First, edited")));
    assert_eq!(sinks.borrow().len(), 3, "each started a request");
}

fn grow(s: &mut gui::Scenario, text: Signal<String>) {
    act(s, || text.set("a\nb".to_owned()));
    act(s, || text.set("a\nb\nc".to_owned()));
}

#[test]
fn artifact_panel_code_grows_line_by_line_while_written() {
    let (mut s, text) = rig(720, 420, "a".to_owned(), |text| {
        artifact_panel("Usage meter", move || text.get()).streaming(true)
    });
    grow(&mut s, text);
    assert!(shows(&s, "c"), "{:?}", texts(&s));
}

#[test]
fn artifact_layout_panel_code_grows_line_by_line_while_written() {
    let (mut s, text) = rig(960, 520, "a".to_owned(), |text| {
        artifact_layout(
            move || artifact_panel("Usage meter", move || text.get()).streaming(true),
            gui::div,
        )
        .default_open(true)
    });
    grow(&mut s, text);
    assert!(shows(&s, "c"), "{:?}", texts(&s));
}

// --- review r1: each finding's class -----------------------------------------------------------------------------

/// A chat over a transport that keeps each sink; the sinks, for the test to answer with.
fn held_chat() -> (gui::Scenario, ChatcnChat, Rc<RefCell<Vec<ChatSink>>>) {
    let sinks: Rc<RefCell<Vec<ChatSink>>> = Rc::default();
    let keep = sinks.clone();
    let (s, chat) = chat_rig(move || -> Rc<dyn ChatTransport> { Rc::new(Held(keep.clone())) });
    (s, chat, sinks)
}

fn last_sink(sinks: &Rc<RefCell<Vec<ChatSink>>>) -> ChatSink {
    sinks.borrow().last().copied().expect("a sink")
}

#[test]
fn ai_sdk_stop_cancels_open_calls_and_every_answer_to_them_is_refused() {
    let (mut s, chat, sinks) = held_chat();
    let actions = chat.actions.clone();
    act(&mut s, || {
        assert!(actions.send("Run the tools"));
        let mut asks = ToolPart::new("call-a", "deploy");
        asks.state = ToolState::ApprovalRequested;
        asks.approval = Some(Approval::new("go"));
        let mut runs = ToolPart::new("call-b", "search");
        runs.state = ToolState::InputAvailable;
        last_sink(&sinks).update(vec![
            ChatcnMessage::new("answer", Speaker::Assistant)
                .part(ChatcnPart::Tool(Box::new(asks)))
                .part(ChatcnPart::Tool(Box::new(runs))),
        ]);
    });
    act(&mut s, || actions.stop());
    let shown = s.read(|| {
        chat.with_messages(|m| {
            m.iter()
                .flat_map(ChatcnMessage::tools)
                .map(ToolPart::display_state)
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(
        shown,
        vec![ToolDisplayState::Cancelled; 2],
        "Stop cancels both open calls"
    );
    act(&mut s, || {
        assert!(!actions.approve("go", ApprovalScope::Once), "approve");
        assert!(!actions.deny("go", None), "deny");
        assert!(
            !actions.submit_tool_output("call-a", Ok(json!(1))),
            "output to the asking call"
        );
        assert!(
            !actions.submit_tool_output("call-b", Err("late".to_owned())),
            "output to the running call"
        );
    });
    assert_eq!(sinks.borrow().len(), 1, "nothing was sent again");
    let after = s.read(|| {
        chat.with_messages(|m| {
            m.iter()
                .flat_map(ChatcnMessage::tools)
                .map(|t| (t.state, t.output.is_some()))
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(
        after,
        vec![
            (ToolState::ApprovalRequested, false),
            (ToolState::InputAvailable, false)
        ],
        "no answer landed"
    );
}

#[test]
fn ai_sdk_generated_user_ids_never_collide_with_the_transports() {
    let (mut s, chat, sinks) = held_chat();
    let actions = chat.actions.clone();
    for (question, answer_id) in [("First", "user-2"), ("Second", "user-3"), ("Third", "a")] {
        act(&mut s, || {
            assert!(actions.send(question));
            let sink = last_sink(&sinks);
            sink.update(vec![
                ChatcnMessage::new(answer_id, Speaker::Assistant).part(ChatcnPart::text("answer")),
            ]);
            sink.finish();
        });
    }
    let ids = s.read(|| chat.with_messages(|m| m.iter().map(|x| (x.id.clone(), x.role)).collect::<Vec<_>>()));
    assert_eq!(ids.len(), 6, "{ids:?}");
    let distinct: std::collections::HashSet<&str> = ids.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(distinct.len(), ids.len(), "every message has its own id: {ids:?}");
    let roles: Vec<Speaker> = ids.iter().map(|(_, r)| *r).collect();
    assert_eq!(
        roles,
        [Speaker::User, Speaker::Assistant].repeat(3),
        "each answer kept its question: {ids:?}"
    );
}

#[test]
fn web_preview_enter_on_the_shown_address_reloads_it_and_keeps_its_scheme() {
    let (mut s, url) = rig(800, 480, "https://example.com".to_owned(), |url| {
        web_preview(page_view).url(url)
    });
    click(&mut s, "web-preview-url");
    press(&mut s, NamedKey::Enter);
    assert_eq!(s.read(|| url.get()), "https://example.com");
    click(&mut s, "web-preview-back");
    assert_eq!(
        s.read(|| url.get()),
        "https://example.com",
        "no history entry was added"
    );
    let typed = |s: &mut gui::Scenario, what: &str| {
        click(s, "web-preview-url");
        for _ in 0..40 {
            press(s, NamedKey::Backspace);
        }
        type_text(s, what);
        press(s, NamedKey::Enter);
        s.read(|| url.get())
    };
    assert_eq!(
        typed(&mut s, "example.org/x"),
        "https://example.org/x",
        "a host defaults to https"
    );
    assert_eq!(
        typed(&mut s, "localhost:3000"),
        "http://localhost:3000",
        "a local host to http"
    );
    assert_eq!(
        typed(&mut s, "127.0.0.1:8080/a"),
        "http://127.0.0.1:8080/a",
        "an address to http"
    );
}

#[test]
fn web_preview_addresses_default_to_https_except_local_ones() {
    assert_eq!(normalize_url("example.com"), "https://example.com");
    assert_eq!(normalize_url("app.localhost:5173"), "http://app.localhost:5173");
    assert_eq!(normalize_url("192.168.1.4"), "http://192.168.1.4");
    assert_eq!(normalize_url("[::1]:3000/x"), "http://[::1]:3000/x");
    assert_eq!(normalize_url("http://example.com"), "http://example.com");
}

#[test]
fn web_preview_a_controlled_address_reaches_the_page_and_history_with_a_scheme() {
    let (mut s, url) = rig(800, 480, "localhost:3000".to_owned(), |url| {
        web_preview(page_view).url(url)
    });
    assert_eq!(text_in(&s, "the-page").as_deref(), Some("http://localhost:3000"));
    act(&mut s, || url.set("example.com".to_owned()));
    assert_eq!(text_in(&s, "the-page").as_deref(), Some("https://example.com"));
    click(&mut s, "web-preview-back");
    assert_eq!(text_in(&s, "the-page").as_deref(), Some("http://localhost:3000"));
}

#[test]
fn artifact_panel_default_view_holds_against_the_automatic_switch() {
    let (mut s, live) = rig(720, 420, false, |live| {
        artifact_panel("Report", "source")
            .streaming(move || live.get())
            .default_view(ArtifactView::Code)
            .preview(|_| gui::div().named("the-preview"))
    });
    assert!(!has(&s, "the-preview"), "Code was asked for");
    act(&mut s, || live.set(true));
    act(&mut s, || live.set(false));
    assert!(!has(&s, "the-preview"), "and stays after a write");
    let (s2, _) = rig(720, 420, true, |live| {
        artifact_panel("Report", "source")
            .streaming(move || live.get())
            .default_view(ArtifactView::Preview)
            .preview(|_| gui::div().named("the-preview"))
    });
    assert!(has(&s2, "the-preview"), "Preview was asked for, while written too");
}

#[test]
fn artifact_panel_preview_follows_the_kind_while_the_preview_tab_stays() {
    let red = gui::ImageSource::from_rgba(1, 1, &[255, 0, 0, 255]);
    let (mut s, kind) = rig(720, 420, ArtifactKind::Document, move |kind| {
        artifact_panel("Report", "Document body")
            .kind(move || kind.get())
            .image(red.clone())
    });
    assert!(shows(&s, "Document body"));
    act(&mut s, || kind.set(ArtifactKind::Image));
    assert!(!shows(&s, "Document body"), "the image replaced the document");
    act(&mut s, || kind.set(ArtifactKind::Document));
    assert!(shows(&s, "Document body"), "and back");
}

#[test]
fn artifact_panel_image_preview_shows_each_new_picture() {
    let pixels = |w: u32, h: u32| {
        let n = usize::try_from(w * h * 4).unwrap_or(0);
        gui::ImageSource::from_rgba(w, h, &vec![200; n])
    };
    let slot: Rc<OnceCell<Signal<Option<gui::ImageSource>>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(720, 420, move || {
        once::component(move || {
            let picture = Signal::new(pixels(10, 10));
            slot.get_or_init(|| picture);
            artifact_panel("Logo", "")
                .kind(ArtifactKind::Image)
                .image(move || picture.get())
        })
    });
    let picture = *keep.get().expect("mounted");
    let shape = |s: &gui::Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("artifact-panel-image"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .map(|b| (b.width, b.height))
    };
    let square = shape(&s).expect("an image");
    act(&mut s, || picture.set(pixels(30, 10)));
    let wide = shape(&s).expect("an image");
    assert_ne!(square, wide, "the new picture replaced the old: {square:?} -> {wide:?}");
}

#[test]
fn artifact_card_thumbnail_shows_each_new_picture() {
    // The referee is the cold rebuild (`GUI_COLD_CHECK=1`): a thumbnail kept from the old picture differs from it.
    let pixels = |w: u32, h: u32| {
        let n = usize::try_from(w * h * 4).unwrap_or(0);
        gui::ImageSource::from_rgba(w, h, &vec![200; n])
    };
    let slot: Rc<OnceCell<Signal<Option<gui::ImageSource>>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(640, 240, move || {
        once::component(move || {
            let picture = Signal::new(pixels(10, 10));
            slot.get_or_init(|| picture);
            artifact("Logo").kind(ArtifactKind::Image).image(move || picture.get())
        })
    });
    let picture = *keep.get().expect("mounted");
    act(&mut s, || picture.set(pixels(30, 10)));
    act(&mut s, || picture.set(None));
    act(&mut s, || picture.set(pixels(20, 10)));
    assert!(has(&s, "artifact"));
}

#[test]
fn artifact_versions_large_diffs_count_repeated_lines_exactly() {
    let old = "same\n".repeat(2048);
    let d = diff_lines(&old, &(old.clone() + "same\n"));
    assert_eq!((d.added, d.removed), (1, 0), "one more of a repeated line");
    let d = diff_lines(&(old.clone() + "same\n"), &old);
    assert_eq!((d.added, d.removed), (0, 1), "one fewer");
    // A middle too large to align: the counts still follow every copy of a line.
    let a = format!("{}top\n{}", "x\n".repeat(2100), "y\n".repeat(2100));
    let b = format!("{}bottom\n{}", "y\n".repeat(2101), "x\n".repeat(2100));
    let d = diff_lines(&a, &b);
    assert_eq!(
        d.added.saturating_sub(d.removed),
        1,
        "net growth is one line: {} added, {} removed",
        d.added,
        d.removed
    );
    assert!(d.added >= 2 && d.removed >= 1, "bottom and a y came, top went");
    assert_eq!(d.new_lines.iter().filter(|n| **n).count(), d.added);
}

#[test]
fn jsx_preview_return_scan_knows_text_strings_and_braces() {
    let cases = [
        (
            "function Demo() { return (<p>Step 1) Start here</p>); }",
            "<p>Step 1) Start here</p>",
        ),
        (
            "const A = () => { return (<p title=\")\">it's (fine</p>) }",
            "<p title=\")\">it's (fine</p>",
        ),
        (
            "function B() { return (<div>{\"a ) } b\"}{ok && <i>don't)</i>}</div>); }",
            "<div>{\"a ) } b\"}{ok && <i>don't)</i>}</div>",
        ),
        ("function C() { return <p>x) y</p>; }", "<p>x) y</p>"),
    ];
    for (source, jsx) in cases {
        assert_eq!(extract_jsx(source).as_deref(), Some(jsx), "{source}");
        assert!(parse_jsx(jsx, false).is_ok(), "{jsx}");
    }
}

#[test]
fn jsx_preview_tags_nested_in_expressions_meet_the_depth_limit() {
    // A tag in an attribute's expression, in a tag in an attribute's expression, … far past the limit.
    let deep = format!("{}{}", "<a b={".repeat(5_000), "}/>".repeat(5_000));
    assert!(
        parse_jsx(&deep, false).is_err(),
        "strict: an error, not a stack overflow"
    );
    assert!(
        parse_jsx(&deep, true).is_err(),
        "tolerant parsing also enforces the depth limit"
    );
    let wrapped = format!("function D() {{ return ({deep}); }}");
    assert_eq!(extract_jsx(&wrapped).as_deref(), Some(deep.as_str()));
}

/// A seeded source: a component whose JSX text, attribute strings and expressions hold the characters a naive scan
/// trips on.
fn generated_component(seed: u64) -> (String, String, usize) {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        usize::try_from(x % 1_000)
            .unwrap_or(0)
            .checked_rem(n.max(1))
            .expect("the divisor is at least one")
    };
    const TEXT: [&str; 8] = ["a", " ) ", "(", "'", "\"", "`", "//", ";"];
    const STR: [&str; 7] = ["a", ")", "(", "}", "{", "'", "<b>"];
    let mut jsx = String::from("<section>");
    let pieces = next(5).saturating_add(1);
    for _ in 0..pieces {
        jsx.push('t');
        for _ in 0..next(6) {
            jsx.push_str(TEXT.get(next(TEXT.len())).expect("generated text index is in bounds"));
        }
        let inner: String = (0..next(5))
            .map(|_| *STR.get(next(STR.len())).expect("generated string index is in bounds"))
            .collect();
        match next(4) {
            0 => jsx.push_str(&format!("<b title=\"{}\">x</b>", inner.replace('"', ""))),
            1 => jsx.push_str(&format!("{{\"{}\"}}", inner.replace('"', ""))),
            2 => jsx.push_str(&format!("{{'{}'}}", inner.replace('\'', ""))),
            _ => jsx.push_str("{ok && <i>don't)</i>}"),
        }
    }
    jsx.push_str("</section>");
    let source = if next(2) == 0 {
        format!("export function Gen() {{\n  return (\n    {jsx}\n  );\n}}\n")
    } else {
        format!("const Gen = () => {{ return {jsx}; }}")
    };
    (source, jsx, pieces.saturating_mul(2))
}

#[test]
fn jsx_preview_return_scan_holds_over_generated_sources() {
    for seed in 0..400_u64 {
        let (source, jsx, children) = generated_component(seed);
        assert_eq!(
            extract_jsx(&source).as_deref(),
            Some(jsx.as_str()),
            "seed {seed}: {source}"
        );
        let nodes = parse_jsx(&jsx, false).unwrap_or_else(|e| panic!("seed {seed}: {e} in {jsx}"));
        let n = match nodes.as_slice() {
            [JsxNode::Element { children, .. }] => children.len(),
            _ => 0,
        };
        assert_eq!(n, children, "seed {seed}: {jsx}");
    }
}

// --- the gallery pages ------------------------------------------------------------------------------------------

#[test]
fn workspace_gallery_pages_play_their_scripts() {
    for page in chatcn::gallery::workspace::PAGES {
        let mut s = mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("{}: {e}", page.name));
    }
}
