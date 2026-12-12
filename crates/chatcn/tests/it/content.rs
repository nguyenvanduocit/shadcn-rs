//! Content elements, as a reader meets them: what streams in, what holds its place, what the reader hears.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

use crate::support;

use std::cell::OnceCell;
use std::rc::Rc;

use chatcn::content::{
    AnsiOutputProps, Cadence, CodeBlockProps, FileCardProps, FileState, ImageGridProps, ImageItem, ImageProps,
    InlineCodeProps, JsonViewerProps, LinkPreviewProps, MarkdownProps, MathProps, MermaidProps, SnippetChoices,
    SnippetProps, StreamingTextProps, TableData, TableProps, ansi_output, code_block, file_card, image_grid,
    inline_code, json_viewer, link_preview, markdown, math, mermaid, message_image, package_manager_tabs, snippet,
    streaming_text, table,
};
use gui::Signal;
use gui::prelude::*;
use gui::{Callback, NamedKey};
use support::*;

/// Signals a test drives, made inside the mount closure; the first instance's are kept (a cold rebuild runs
/// the closure again).
#[derive(Clone)]
struct Held<T: Copy + 'static>(Rc<OnceCell<T>>);

impl<T: Copy + 'static> Default for Held<T> {
    fn default() -> Self {
        Self(Rc::new(OnceCell::new()))
    }
}

impl<T: Copy + 'static> Held<T> {
    fn keep(&self, v: T) -> T {
        *self.0.get_or_init(|| v)
    }

    fn get(&self) -> T {
        *self.0.get().expect("mounted")
    }
}

/// How often the named nodes were mounted so far.
fn mounts(s: &gui::Scenario, name: &str) -> usize {
    count(s, name)
}

// ---------------------------------------------------------------------------------------------------------------
// Streaming text

fn streaming_rig(cadence: Option<Cadence>) -> (gui::Scenario, Held<Stream>) {
    let held = Held::default();
    let keep = held.clone();
    let s = mount(move || {
        let (text, streaming) = keep.keep((Signal::new(String::new()), Signal::new(true)));
        gui::div().width(400.0).child(streaming_text(
            StreamingTextProps::default()
                .text(move || text.get())
                .streaming(move || streaming.get())
                .cadence(cadence)
                .placeholder(Some("Thinking".to_owned())),
        ))
    });
    (s, held)
}

#[test]
fn streaming_text_shows_its_placeholder_until_the_first_token() {
    let (mut s, held) = streaming_rig(None);
    assert!(has(&s, "streaming-text-placeholder"));
    act(&mut s, || held.get().0.set("Hello".to_owned()));
    assert!(!has(&s, "streaming-text-placeholder"));
    assert!(shows(&s, "Hello"));
}

#[test]
fn streaming_text_keeps_line_breaks_and_moves_the_caret_to_the_last_line() {
    let (mut s, held) = streaming_rig(None);
    act(&mut s, || held.get().0.set("one\ntwo".to_owned()));
    assert_eq!(count(&s, "streaming-text-line"), 2);
    assert_eq!(count(&s, "caret"), 1);
    let caret = bounds(&s, "caret").expect("caret");
    let lines: Vec<_> = s
        .last()
        .walk()
        .filter(|n| n.name == Some("streaming-text-line"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let last = lines.last().expect("two lines");
    assert!(
        caret.y >= last.y && caret.y < last.y + last.height,
        "the caret sits on the last line"
    );
    act(&mut s, || held.get().1.set(false));
    assert_eq!(count(&s, "caret"), 0, "no caret once done");
}

#[test]
fn streaming_text_a_token_changes_one_line_and_mounts_nothing_new() {
    let (mut s, held) = streaming_rig(None);
    let many: String = (0..200).map(|i| format!("line {i}\n")).collect();
    act(&mut s, || held.get().0.set(many.clone()));
    assert_eq!(count(&s, "streaming-text-line"), 201);
    let before = s.read(gui::component::structure_stats);
    act(&mut s, || held.get().0.set(format!("{many}more")));
    let after = s.read(gui::component::structure_stats);
    assert_eq!(
        (after.mounts, after.unmounts),
        (before.mounts, before.unmounts),
        "a token on the last line mounts and unmounts nothing"
    );
    assert!(shows(&s, "more"));
    assert_eq!(mounts(&s, "streaming-text-line"), 201);
}

#[test]
fn streaming_text_caret_blinks_only_after_600ms_without_a_token() {
    let (mut s, held) = streaming_rig(None);
    act(&mut s, || held.get().0.set("Hi".to_owned()));
    step(&mut s, 599);
    assert!(!has(&s, "caret-blink"), "solid while tokens may still flow");
    step(&mut s, 2);
    assert!(has(&s, "caret-blink"), "blinks once it waits");
    act(&mut s, || held.get().0.set("Hi there".to_owned()));
    assert!(!has(&s, "caret-blink"), "a token makes it solid again");
}

#[test]
fn streaming_text_announces_once_when_done_and_not_per_token() {
    let (mut s, held) = streaming_rig(None);
    act(&mut s, || held.get().0.set("Partial".to_owned()));
    let status = |s: &mut gui::Scenario| {
        with_role(s, "Status")
            .into_iter()
            .find_map(|h| h.label)
            .unwrap_or_default()
    };
    assert_eq!(status(&mut s), "", "nothing while streaming");
    act(&mut s, || {
        held.get().0.set("Partial answer.".to_owned());
        held.get().1.set(false);
    });
    assert_eq!(status(&mut s), "Partial answer.");
}

#[test]
fn streaming_text_cadence_releases_a_burst_gradually_and_stays_within_its_lag() {
    let (mut s, held) = streaming_rig(Some(Cadence::default()));
    let burst = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho";
    act(&mut s, || held.get().0.set(burst.to_owned()));
    step(&mut s, 50);
    let early = text_in(&s, "streaming-text").unwrap_or_default();
    assert!(early.len() < burst.len(), "a burst is not shown at once: {early}");
    assert!(
        early.trim_end().split(' ').all(|w| burst.split(' ').any(|b| b == w)),
        "only whole words: {early}"
    );
    for _ in 0..6 {
        step(&mut s, 50);
    }
    let late = text_in(&s, "streaming-text").unwrap_or_default();
    assert!(late.contains("rho"), "caught up within the lag: {late}");
}

/// The label of the first status region (a polite announcement), empty when silent.
fn status_of(s: &mut gui::Scenario, label_has: &str) -> String {
    with_role(s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .find(|l| l.contains(label_has))
        .unwrap_or_default()
}

/// Mounts and unmounts so far.
fn structure(s: &mut gui::Scenario) -> (u64, u64) {
    let st = s.read(gui::component::structure_stats);
    (st.mounts, st.unmounts)
}

/// A streamed text and whether it is still streaming, as a test drives them.
type Stream = (Signal<String>, Signal<bool>);

/// A markdown rig's stream and the addresses it opened.
type Opened = (Signal<String>, Signal<bool>, Signal<Vec<String>>);

// ---------------------------------------------------------------------------------------------------------------
// Markdown

fn markdown_rig(text: &str, streaming: bool) -> (gui::Scenario, Held<Opened>) {
    let held = Held::default();
    let keep = held.clone();
    let text = text.to_owned();
    let s = mount_sized(720, 1600, move || {
        let (t, live, opened) = keep.keep((Signal::new(text), Signal::new(streaming), Signal::new(Vec::new())));
        gui::div().width(640.0).child(markdown(
            MarkdownProps::default()
                .text(move || t.get())
                .streaming(move || live.get())
                .on_link(Some(Callback::new(move |url: String| opened.update(|o| o.push(url))))),
        ))
    });
    (s, held)
}

#[test]
fn markdown_draws_its_blocks() {
    let (s, _) = markdown_rig(
        "## Title\n\nSome **bold** text.\n\n- [x] done\n- [ ] open\n- plain\n\n```rs\nfn main() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n> quoted\n\n---",
        false,
    );
    assert_eq!(count(&s, "markdown-heading"), 1);
    assert_eq!(count(&s, "markdown-paragraph"), 1);
    assert_eq!(count(&s, "markdown-item"), 3);
    assert_eq!(count(&s, "markdown-task"), 2);
    assert_eq!(count(&s, "table-row"), 1);
    assert_eq!(count(&s, "markdown-quote"), 1);
    assert_eq!(count(&s, "markdown-rule"), 1);
    assert!(
        text_in(&s, "markdown-paragraph")
            .unwrap_or_default()
            .contains("Some bold text.")
    );
}

#[test]
fn markdown_a_token_changes_the_last_block_and_mounts_nothing_new() {
    let many: String = (0..60)
        .map(|i| format!("Paragraph {i} with `code` and **bold**.\n\n"))
        .collect();
    let (mut s, held) = markdown_rig(&many, true);
    assert_eq!(count(&s, "markdown-paragraph"), 60);
    act(&mut s, || held.get().0.set(format!("{many}The last")));
    let before = structure(&mut s);
    act(&mut s, || held.get().0.set(format!("{many}The last one")));
    assert_eq!(
        structure(&mut s),
        before,
        "a token in the last paragraph mounts and unmounts nothing"
    );
    assert!(texts(&s).iter().any(|t| t.contains("The last one")));
}

#[test]
fn markdown_heals_an_unclosed_mark_only_while_streaming() {
    let (mut s, held) = markdown_rig("Hello **wor", true);
    let shown = |s: &gui::Scenario| text_in(s, "markdown-paragraph").unwrap_or_default();
    assert!(
        !shown(&s).contains("**"),
        "streaming hides the half-arrived mark: {}",
        shown(&s)
    );
    act(&mut s, || held.get().1.set(false));
    assert!(
        shown(&s).contains("**wor"),
        "at rest an unclosed mark is text: {}",
        shown(&s)
    );
}

#[test]
fn markdown_a_link_asks_before_it_opens_and_opens_on_confirm() {
    let (mut s, held) = markdown_rig("[docs](https://example.com/a/long/path)", false);
    let p = bounds(&s, "markdown-paragraph").expect("paragraph");
    s.click(p.x + 6.0, p.y + p.height / 2.0);
    ok(s.settle());
    assert!(
        shows(&s, "https://example.com/a/long/path"),
        "the dialog shows the full address"
    );
    assert!(
        held.get().2.get_untracked().is_empty(),
        "nothing opens before the reader agrees"
    );
    click(&mut s, "markdown-link-open");
    assert_eq!(
        held.get().2.get_untracked(),
        vec!["https://example.com/a/long/path".to_owned()]
    );
}

#[test]
fn markdown_announces_once_when_the_answer_ends() {
    let (mut s, held) = markdown_rig("Partial", true);
    assert_eq!(status_of(&mut s, "Partial"), "");
    act(&mut s, || {
        held.get().0.set("Partial answer.".to_owned());
        held.get().1.set(false);
    });
    assert_eq!(status_of(&mut s, "Partial"), "Partial answer.");
}

// ---------------------------------------------------------------------------------------------------------------
// Code block, inline code, snippet

#[test]
fn code_block_collapses_a_long_block_until_asked_and_never_while_streaming() {
    let long = (1..=40).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
    let code = long.clone();
    let mut s = mount_sized(720, 1600, move || {
        gui::div().width(600.0).child(code_block(
            CodeBlockProps::default().code(code).language("txt".to_owned()),
        ))
    });
    assert!(has(&s, "code-block-more"));
    click(&mut s, "code-block-more");
    assert!(!has(&s, "code-block-more"));
    let streamed = mount_sized(720, 1600, move || {
        gui::div().width(600.0).child(code_block(
            CodeBlockProps::default()
                .code(long)
                .language("txt".to_owned())
                .streaming(true),
        ))
    });
    assert!(!has(&streamed, "code-block-more"), "a streaming block shows all it has");
}

#[test]
fn inline_code_copy_button_is_named_by_its_value() {
    let mut s = mount(|| inline_code(InlineCodeProps::default().code("pnpm i".to_owned()).copyable(true)));
    assert!(has(&s, "inline-code-copy"));
    assert!(heard(&mut s).iter().any(|h| h.label.as_deref() == Some("Copy pnpm i")));
}

#[test]
fn snippet_copies_without_its_prompt_and_shares_its_tab_by_key() {
    let copied: Held<(Signal<Vec<String>>, SnippetChoices)> = Held::default();
    let keep = copied.clone();
    let mut s = mount_sized(720, 600, move || {
        let (log, choices) = keep.keep((Signal::new(Vec::new()), SnippetChoices::provide()));
        // A cold rebuild runs this again: it must read the registry the test writes.
        gui::component::provide(choices);
        let tabs = |package: &str| {
            snippet(
                SnippetProps::default()
                    .tabs(package_manager_tabs(package))
                    .storage_key(Some("pm".to_owned())),
            )
        };
        gui::div()
            .width(600.0)
            .child(snippet(
                SnippetProps::default()
                    .code("npx chatcn init".to_owned())
                    .on_copy(Some(Callback::new(move |t: String| log.update(|l| l.push(t))))),
            ))
            .child(tabs("chatcn"))
            .child(tabs("zod"))
    });
    click(&mut s, "snippet-copy");
    assert_eq!(copied.get().0.get_untracked(), vec!["npx chatcn init".to_owned()]);
    assert!(shows(&s, "pnpm add chatcn") && shows(&s, "pnpm add zod"));
    act(&mut s, || copied.get().1.set("pm", "bun".to_owned()));
    assert!(
        shows(&s, "bun add chatcn") && shows(&s, "bun add zod"),
        "one choice, every snippet with the key"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Table, math, mermaid

#[test]
fn table_draws_its_rows_and_names_its_scroll_region() {
    let mut s = mount_sized(720, 800, || {
        gui::div()
            .width(600.0)
            .child(table(TableProps::default().data(TableData::new(
                ["Region", "Requests"],
                [["us", "1,204"], ["eu", "882"], ["ap", "310"]],
            ))))
    });
    assert_eq!(count(&s, "table-row"), 3);
    assert!(has(&s, "table-copy") && has(&s, "table-expand"));
    assert!(!with_role(&mut s, "ScrollView").is_empty());
}

#[test]
fn math_draws_a_fraction_names_it_by_its_tex_and_explains_an_error() {
    let mut s = mount(|| math(MathProps::default().tex("\\frac{a}{b}".to_owned()).display(true)));
    assert!(has(&s, "math-frac"));
    assert!(
        with_role(&mut s, "Math")
            .iter()
            .any(|h| h.label.as_deref() == Some("\\frac{a}{b}"))
    );
    let broken = mount(|| math(MathProps::default().tex("\\frac{a}{".to_owned()).display(true)));
    assert!(has(&broken, "math-error"));
}

#[test]
fn mermaid_draws_a_flowchart_zooms_and_shows_source_while_streaming() {
    let live: Held<Signal<bool>> = Held::default();
    let keep = live.clone();
    let mut s = mount_sized(720, 900, move || {
        let streaming = keep.keep(Signal::new(true));
        gui::div().width(640.0).child(mermaid(
            MermaidProps::default()
                .chart("flowchart TD\n A[One] --> B{Two}\n B --> C(Three)".to_owned())
                .streaming(move || streaming.get()),
        ))
    });
    assert!(
        has(&s, "mermaid-source") && !has(&s, "mermaid-diagram"),
        "a streaming diagram shows its source"
    );
    act(&mut s, || live.get().set(false));
    assert_eq!(count(&s, "mermaid-node"), 3);
    assert!(!with_role(&mut s, "Image").is_empty());
    click(&mut s, "mermaid-zoom-in");
    assert_eq!(text_in(&s, "mermaid-zoom-level").as_deref(), Some("125%"));
    let broken = mount(|| mermaid(MermaidProps::default().chart("flowchart LR\n A[open --> B".to_owned())));
    assert!(has(&broken, "mermaid-error") && has(&broken, "mermaid-source"));
}

// ---------------------------------------------------------------------------------------------------------------
// Image, image grid, file card, link preview

fn picture() -> Option<gui::image::ImageSource> {
    gui::image::ImageSource::from_rgba(4, 3, &[200; 48])
}

#[test]
fn image_opens_its_lightbox_and_a_failed_one_offers_retry() {
    let mut s = mount_sized(720, 800, || {
        gui::div().width(400.0).child(message_image(
            ImageProps::default().item(ImageItem::new("A bay").source(picture())),
        ))
    });
    assert!(has(&s, "image-picture"));
    click(&mut s, "image-frame");
    assert!(has(&s, "image-lightbox"));
    let failed = mount(|| {
        message_image(
            ImageProps::default()
                .item(ImageItem::new("A chart").failed(true))
                .on_retry(|| {}),
        )
    });
    assert!(has(&failed, "image-retry"));
}

#[test]
fn image_grid_shows_four_tiles_and_counts_the_rest() {
    let s = mount_sized(720, 800, || {
        let images: Vec<ImageItem> = (0..6)
            .map(|i| ImageItem::new(format!("Picture {i}")).source(picture()))
            .collect();
        gui::div()
            .width(400.0)
            .child(image_grid(ImageGridProps::default().images(images)))
    });
    assert_eq!(count(&s, "image-grid-tile"), 4);
    assert_eq!(
        text_in(&s, "image-grid-more").as_deref(),
        Some("+2"),
        "the fourth tile shows, two more hide"
    );
}

#[test]
fn file_card_shows_progress_while_generating_and_retry_on_error() {
    let state: Held<Signal<FileState>> = Held::default();
    let keep = state.clone();
    let mut s = mount(move || {
        let st = keep.keep(Signal::new(FileState::Generating));
        gui::div().width(380.0).child(file_card(
            FileCardProps::default()
                .name("report.pdf".to_owned())
                .state(move || st.get())
                .progress(Some(0.5))
                .on_retry(|| {}),
        ))
    });
    assert!(has(&s, "file-card-progress"));
    act(&mut s, || state.get().set(FileState::Error));
    assert!(has(&s, "file-card-retry") && !has(&s, "file-card-progress"));
    assert!(!status_of(&mut s, "report.pdf").is_empty(), "the failure is heard");
}

#[test]
fn link_preview_opens_its_address_on_click() {
    let opened: Held<Signal<Vec<String>>> = Held::default();
    let keep = opened.clone();
    let mut s = mount(move || {
        let log = keep.keep(Signal::new(Vec::new()));
        gui::div().width(420.0).child(link_preview(
            LinkPreviewProps::default()
                .url("https://vitejs.dev/guide".to_owned())
                .title(Some("Guide".to_owned()))
                .on_open(move |u| log.update(|l| l.push(u))),
        ))
    });
    click(&mut s, "link-preview");
    assert_eq!(
        opened.get().get_untracked(),
        vec!["https://vitejs.dev/guide".to_owned()]
    );
}

// ---------------------------------------------------------------------------------------------------------------
// JSON viewer, ANSI output

#[test]
fn json_viewer_opens_one_level_and_search_opens_the_path_to_a_match() {
    let mut s = mount_sized(720, 900, || {
        gui::div()
            .width(560.0)
            .child(json_viewer(JsonViewerProps::default().data(serde_json::json!({
                "title": "Fix login",
                "labels": [{ "name": "auth" }],
                "user": { "login": "octocat" },
            }))))
    });
    assert_eq!(count(&s, "json-viewer-row"), 4, "the root and its three keys");
    assert!(!with_role(&mut s, "Tree").is_empty());
    click(&mut s, "json-viewer-search");
    type_text(&mut s, "auth");
    assert_eq!(
        count(&s, "json-viewer-row"),
        6,
        "labels and its first item open to the match"
    );
    assert_eq!(text_in(&s, "json-viewer-count").as_deref(), Some("1 of 1"));
}

fn resume_ansi(append: bool) -> (f32, f32) {
    let held = Held::default();
    let keep = held.clone();
    let mut scene = mount_sized(720, 900, move || {
        let (text, live) = keep.keep((Signal::new("line\n".repeat(100)), Signal::new(true)));
        gui::div().width(600.0).child(ansi_output(
            AnsiOutputProps::default()
                .text(move || text.get())
                .streaming(move || live.get()),
        ))
    });
    let presented = |s: &gui::Scenario| {
        s.presented()
            .scroll
            .first()
            .expect("presented ANSI scroll offset")
            .offset
            .1
    };
    assert_eq!(presented(&scene), 1604.0);
    let body = bounds(&scene, "ansi-output-body").expect("ANSI viewport");
    scene.hover(body.x + 40.0, body.y + 40.0);
    assert!(scene.wheel(-100.0));
    scene.frame("read earlier lines").expect("reader wheel frame");
    assert_eq!(presented(&scene), 1504.0);
    let (text, live) = held.get();
    scene.act("stop", || live.set(false));
    scene.frame("paused").expect("stopped frame");
    assert_eq!(presented(&scene), 1504.0);
    scene.act("restart", || live.set(true));
    scene.frame("same lines").expect("restart frame");
    let restarted = presented(&scene);
    if append {
        scene.act("append", || text.update(|v| v.push_str(&"line\n".repeat(5))));
        scene.frame("five more lines").expect("append frame");
        let pane = scene
            .last()
            .walk()
            .find(|n| n.name == Some("ansi-output-body"))
            .expect("ANSI pane after append");
        assert_eq!(
            pane.scroll(gui::inspect::OUTSIDE)
                .expect("scroll range after append")
                .max
                .1,
            1699.0
        );
    }
    (restarted, presented(&scene))
}

#[test]
fn follow_within_resume_stream_away() {
    assert_eq!(resume_ansi(false).0, 1504.0);
}

#[test]
fn restart_stream_with_reader_away() {
    assert_eq!(resume_ansi(true), (1504.0, 1504.0));
}

#[test]
fn streaming_one_pixel_from_end() {
    let held = Held::default();
    let keep = held.clone();
    let mut s = mount_sized(720, 900, move || {
        let text = keep.keep(Signal::new("line\n".repeat(100)));
        gui::div().width(600.0).child(ansi_output(
            AnsiOutputProps::default().text(move || text.get()).streaming(true),
        ))
    });
    let position = |s: &gui::Scenario| {
        let body = s
            .last()
            .walk()
            .find(|n| n.name == Some("ansi-output-body"))
            .and_then(|n| n.scroll(gui::inspect::OUTSIDE))
            .expect("output scroller");
        let shown = s.presented();
        let offset = shown.scroll.first().expect("presented output").offset.1;
        (offset, body.max.1)
    };
    assert_eq!(position(&s), (1604.0, 1604.0));
    let body = bounds(&s, "ansi-output-body").expect("output viewport");
    s.hover(body.x + 40.0, body.y + 40.0);
    assert!(s.wheel(-1.0));
    s.frame("one pixel up").expect("wheel");
    assert_eq!(position(&s), (1603.0, 1604.0));
    s.act("five more lines", || {
        held.get().update(|v| v.push_str(&"line\n".repeat(5)))
    });
    s.frame("stream continues").expect("append");
    assert_eq!(position(&s), (1699.0, 1699.0));
}

#[test]
fn ansi_output_streams_a_line_at_a_time_and_marks_a_failure() {
    let held: Held<(Signal<String>, Signal<Option<i32>>)> = Held::default();
    let keep = held.clone();
    let mut s = mount_sized(720, 900, move || {
        let (text, code) = keep.keep((Signal::new(String::new()), Signal::new(None)));
        gui::div().width(600.0).child(ansi_output(
            AnsiOutputProps::default()
                .text(move || text.get())
                .command(Some("make".to_owned()))
                .streaming(move || code.get().is_none())
                .exit_code(move || code.get()),
        ))
    });
    let many: String = (0..100).map(|i| format!("\u{1b}[32mok\u{1b}[0m {i}\n")).collect();
    act(&mut s, || held.get().0.set(many.clone()));
    let before = structure(&mut s);
    act(&mut s, || held.get().0.set(format!("{many}\u{1b}[31mfail\u{1b}[0m")));
    let after = structure(&mut s);
    assert_eq!(after.1, before.1, "a new line unmounts nothing");
    assert!(
        after.0.saturating_sub(before.0) <= 4,
        "a new line mounts one row: {before:?} -> {after:?}"
    );
    act(&mut s, || held.get().1.set(Some(2)));
    assert!(has(&s, "ansi-output-failed"));
}

// ---------------------------------------------------------------------------------------------------------------
// Review round 1 (Codex): each a repro that ran

/// 20 words and "last", present when it mounts.
fn at_mount() -> String {
    let mut t: String = (0..20).map(|i| format!("word{i} ")).collect();
    t.push_str("last");
    t
}

#[test]
fn streaming_text_cadence_bounds_the_lag_of_text_present_at_mount() {
    let text = at_mount();
    let mut s = mount(move || {
        gui::div().width(600.0).child(streaming_text(
            StreamingTextProps::default()
                .text(text)
                .streaming(true)
                .cadence(Some(Cadence::default().chars_per_second(1))),
        ))
    });
    step(&mut s, 300);
    let shown = text_in(&s, "streaming-text").unwrap_or_default();
    assert!(shown.contains("last"), "past the 240 ms bound all of it shows: {shown}");
}

#[test]
fn markdown_cadence_bounds_the_lag_of_text_present_at_mount() {
    let text = at_mount();
    let mut s = mount(move || {
        gui::div().width(600.0).child(markdown(
            MarkdownProps::default()
                .text(text)
                .streaming(true)
                .cadence(Some(Cadence::default().chars_per_second(1))),
        ))
    });
    step(&mut s, 300);
    let shown = text_in(&s, "markdown").unwrap_or_default();
    assert!(shown.contains("last"), "past the 240 ms bound all of it shows: {shown}");
}

#[test]
fn markdown_a_link_opens_from_the_keyboard() {
    let (mut s, _) = markdown_rig("[Details](https://example.com)", false);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        text_in(&s, "markdown-link-address").as_deref(),
        Some("https://example.com")
    );
}

#[test]
fn markdown_tab_steps_through_the_links_of_a_paragraph() {
    let (mut s, _) = markdown_rig("See [one](https://a.dev) and [two](https://b.dev).", false);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(text_in(&s, "markdown-link-address").as_deref(), Some("https://b.dev"));
}

#[test]
fn json_viewer_a_match_past_the_page_limit_is_shown() {
    let mut s = mount_sized(720, 900, || {
        gui::div().width(560.0).child(json_viewer(
            JsonViewerProps::default()
                .data(serde_json::json!(["first", "needle"]))
                .page_size(1_usize),
        ))
    });
    click(&mut s, "json-viewer-search");
    type_text(&mut s, "needle");
    press(&mut s, NamedKey::Enter);
    assert_eq!(text_in(&s, "json-viewer-count").as_deref(), Some("1 of 1"));
    let tree = text_in(&s, "json-viewer-tree").unwrap_or_default();
    assert!(tree.contains("\"needle\""), "the match is on screen: {tree}");
}
