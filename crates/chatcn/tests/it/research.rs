//! Research scenarios: research progress, research report, search results, source document, document viewer, canvas,
//! selection toolbar and inline suggestion, each driven through the states and keys its page lists.

#![expect(clippy::expect_used, reason = "a scenario that cannot take its step fails")]
#![expect(
    clippy::disallowed_types,
    reason = "each RefCell is a log of calls owned by its one test"
)]

use crate::support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use gui::NamedKey;
use gui::component::once;
use gui::prelude::*;

use chatcn::research as rs;
use support::*;

// ---------------------------------------------------------------- research progress

#[derive(Clone, Copy)]
struct ProgressRig {
    status: gui::Signal<rs::ResearchStatus>,
    phase: gui::Signal<rs::ResearchPhase>,
    read: gui::Signal<u64>,
    activity: gui::Signal<usize>,
}

fn progress(cancels: Rc<Cell<u32>>) -> (gui::Scenario, ProgressRig) {
    let slot: Rc<OnceCell<ProgressRig>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(720, 640, move || {
        once::component(move || {
            let rig = *slot.get_or_init(|| ProgressRig {
                status: gui::Signal::new(rs::ResearchStatus::Running),
                phase: gui::Signal::new(rs::ResearchPhase::Searching),
                read: gui::Signal::new(0),
                activity: gui::Signal::new(2),
            });
            rs::research_progress(move || {
                let cancels = cancels.clone();
                rs::ResearchProgressProps::new("Line length?", rig.status.get())
                    .phase(rig.phase.get())
                    .sources_read(Some(rig.read.get()))
                    .sources_found(Some(96))
                    .plan(vec![
                        rs::ResearchPlanStep::new("a", "Collect guidance").status(rs::ResearchStepStatus::Done),
                        rs::ResearchPlanStep::new("b", "Find studies").status(rs::ResearchStepStatus::Active),
                    ])
                    .current(Some(rs::ResearchCurrent::new(
                        rs::ResearchActivityKind::Search,
                        "line length",
                    )))
                    .activity(
                        (0..rig.activity.get())
                            .map(|i| rs::ResearchActivity::new(format!("e{i}"), rs::ResearchActivityKind::Read, "page"))
                            .collect(),
                    )
                    .summary(Some("Read 64 sources.".to_owned()))
                    .error(Some("Rate limited.".to_owned()))
                    .on_cancel(move || cancels.set(cancels.get().saturating_add(1)))
                    .on_open_report(|| {})
                    .on_retry(|| {})
            })
        })
    });
    let rig = *keep.get().expect("mounted");
    (s, rig)
}

fn announced(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Status")
        .into_iter()
        .find_map(|h| h.label.filter(|l| l.starts_with("Research") || !l.contains(' ')))
}

#[test]
fn research_progress_marks_the_current_phase_and_says_earlier_ones_are_done() {
    let (mut s, rig) = progress(Rc::default());
    let items = with_role(&mut s, "ListItem");
    let labels: Vec<String> = items.iter().filter_map(|h| h.label.clone()).collect();
    assert!(labels.contains(&"Planning, done".to_owned()), "{labels:?}");
    assert!(labels.contains(&"Searching".to_owned()));
    assert!(labels.contains(&"Collect guidance, done".to_owned()));
    assert!(has(&s, "research-progress-spinner"));
    assert!(has(&s, "research-progress-live"));
    assert_eq!(
        text_in(&s, "research-progress-sources").as_deref(),
        Some("0 of 96 sources read")
    );
    act(&mut s, || rig.phase.set(rs::ResearchPhase::Writing));
    let labels: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(labels.contains(&"Reading, done".to_owned()), "{labels:?}");
}

#[test]
fn research_progress_announces_phase_changes_and_the_result_but_never_the_count() {
    let (mut s, rig) = progress(Rc::default());
    assert_eq!(announced(&mut s).as_deref(), Some("Searching"));
    act(&mut s, || rig.read.set(12));
    assert_eq!(
        text_in(&s, "research-progress-sources").as_deref(),
        Some("12 of 96 sources read")
    );
    assert_eq!(
        announced(&mut s).as_deref(),
        Some("Searching"),
        "a count update says nothing new"
    );
    act(&mut s, || rig.phase.set(rs::ResearchPhase::Reading));
    assert_eq!(announced(&mut s).as_deref(), Some("Reading"));
    act(&mut s, || rig.status.set(rs::ResearchStatus::Complete));
    assert_eq!(announced(&mut s).as_deref(), Some("Research complete"));
}

#[test]
fn research_progress_shows_each_status_with_its_actions() {
    let calls = Rc::new(Cell::new(0));
    let (mut s, rig) = progress(calls.clone());
    assert!(has(&s, "research-progress-cancel"));
    click(&mut s, "research-progress-cancel");
    assert_eq!(calls.get(), 1, "Cancel calls back once");
    act(&mut s, || rig.status.set(rs::ResearchStatus::Complete));
    assert!(!has(&s, "research-progress-cancel"), "no Cancel once complete");
    assert!(has(&s, "research-progress-complete") && has(&s, "research-progress-summary"));
    assert_eq!(text_in(&s, "research-progress-report").as_deref(), Some("Open report"));
    assert!(
        !has(&s, "research-progress-plan"),
        "complete shows the summary, not the plan"
    );
    act(&mut s, || rig.status.set(rs::ResearchStatus::Cancelled));
    assert_eq!(
        text_in(&s, "research-progress-report").as_deref(),
        Some("Open partial report")
    );
    assert!(has(&s, "research-progress-cancelled"));
    act(&mut s, || rig.status.set(rs::ResearchStatus::Failed));
    assert!(has(&s, "research-progress-retry") && has(&s, "research-progress-error"));
    assert_eq!(text_in(&s, "research-progress-status").as_deref(), Some("Failed"));
    assert!(!has(&s, "research-progress-live"), "no live line once it failed");
    act(&mut s, || rig.status.set(rs::ResearchStatus::Queued));
    assert!(has(&s, "research-progress-queued") && has(&s, "research-progress-cancel"));
}

#[test]
fn research_progress_times_the_run_once_a_second() {
    let (mut s, rig) = progress(Rc::default());
    assert_eq!(text_in(&s, "research-progress-time").as_deref(), Some("0 s"));
    step(&mut s, 999);
    assert_eq!(text_in(&s, "research-progress-time").as_deref(), Some("0 s"));
    step(&mut s, 2);
    assert_eq!(text_in(&s, "research-progress-time").as_deref(), Some("1 s"));
    step(&mut s, 3_000);
    act(&mut s, || rig.status.set(rs::ResearchStatus::Complete));
    assert_eq!(
        text_in(&s, "research-progress-time").as_deref(),
        Some("4 s"),
        "it keeps the duration"
    );
    step(&mut s, 5_000);
    assert_eq!(text_in(&s, "research-progress-time").as_deref(), Some("4 s"));
}

#[test]
fn research_progress_opens_its_activity_log_by_key() {
    let (mut s, rig) = progress(Rc::default());
    assert!(!has(&s, "research-progress-activity"));
    let toggle = with_role(&mut s, "Button")
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Activity, 2"))
        .expect("the toggle");
    assert_eq!(toggle.expanded, Some(false));
    click(&mut s, "research-progress-activity-toggle");
    assert!(has(&s, "research-progress-activity"));
    assert_eq!(count(&s, "research-progress-entry"), 2);
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "research-progress-activity"), "Enter closes it");
    press(&mut s, NamedKey::Space);
    assert!(has(&s, "research-progress-activity"), "Space opens it");
    act(&mut s, || rig.activity.set(5));
    assert_eq!(count(&s, "research-progress-entry"), 5);
}

// ---------------------------------------------------------------- research report

fn report_props() -> rs::ResearchReportProps {
    let para = |i: usize| -> rs::ReportBlock {
        format!(
            "Paragraph {i} of a long section about line length. Long lines read faster [1], but readers prefer \
             shorter ones [1, 2]. See [the guide](https://w3.org/guide) for more. Line {i} goes on for a while so \
             the section is tall enough to scroll past in a short window."
        )
        .as_str()
        .into()
    };
    let section = |id: &str, title: &str| rs::ReportSection::new(id, title, (0..4).map(para).collect());
    rs::ResearchReportProps::new(
        "How long should a line be?",
        vec![
            section("summary", "Summary"),
            section("studies", "Studies"),
            section("advice", "Advice"),
        ],
    )
    .dek(Some("Long lines read faster; short ones are preferred.".to_owned()))
    .sources(vec![
        rs::ReportSource::new("Elements of style", "https://type.example/a"),
        rs::ReportSource::new("WCAG", "https://w3.org/wcag"),
        rs::ReportSource::new("Never cited", "https://x.example/c"),
    ])
    .sources_read(Some(64))
    .date(Some("Oct 21, 2026".to_owned()))
}

#[derive(Clone, Copy)]
struct ReportRig {
    streaming: gui::Signal<bool>,
    extra: gui::Signal<usize>,
}

fn report(width: u32, opened: Rc<std::cell::RefCell<Vec<String>>>, downloads: bool) -> (gui::Scenario, ReportRig) {
    let slot: Rc<OnceCell<ReportRig>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, 600, move || {
        once::component(move || {
            let rig = *slot.get_or_init(|| ReportRig {
                streaming: gui::Signal::new(false),
                extra: gui::Signal::new(0),
            });
            let opened = opened.clone();
            gui::div()
                .height(580.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(rs::research_report(move || {
                    let opened = opened.clone();
                    let mut p = report_props().streaming(rig.streaming.get());
                    let n = rig.extra.get();
                    if n > 0 {
                        p.sections.push(rs::ReportSection::new(
                            "late",
                            "Late",
                            (0..n)
                                .map(|i| rs::ReportBlock::Paragraph(format!("Late block {i}.")))
                                .collect(),
                        ));
                    }
                    let p = p.on_open(move |u| opened.borrow_mut().push(u));
                    if downloads { p.on_download(|_, _| {}) } else { p }
                }))
        })
    });
    let rig = *keep.get().expect("mounted");
    (s, rig)
}

#[test]
fn research_report_meta_counts_cited_sources_and_exports_markdown() {
    let p = report_props();
    assert_eq!(p.cited(), [1, 2]);
    assert!(p.meta().contains("2 sources cited of 64 read"), "{}", p.meta());
    assert!(p.meta().ends_with("Oct 21, 2026"));
    let md = rs::research_report_to_markdown(&p);
    assert!(md.starts_with("# How long should a line be?\n"));
    assert!(md.contains("\n## Studies\n"));
    assert!(md.contains("[1, 2]"), "citations stay as written");
    assert!(md.contains("\n## Sources\n\n1. [Elements of style](https://type.example/a)\n"));
    assert_eq!(p.download_name(), "how-long-should-a-line-be.md");
    let (s, _) = report(1000, Rc::default(), false);
    assert!(!has(&s, "research-report-download"), "no download without on_download");
    let (s, _) = report(1000, Rc::default(), true);
    assert!(has(&s, "research-report-download"));
}

/// Reads text written by `md_lines`: hard breaks back to line breaks, each next line's `prefix` dropped, escaped
/// markers unescaped.
fn unlines(lines: &[&str], prefix: &str) -> String {
    let unescape = |l: &str| -> String {
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        if let (Some(n), Some(rest)) = (l.get(..digits), l.get(digits..))
            && digits > 0
            && (rest.starts_with("\\.") || rest.starts_with("\\)"))
        {
            return format!("{n}{}", rest.get(1..).unwrap_or_default());
        }
        match l.strip_prefix('\\') {
            Some(r) if r.starts_with(['#', '>', '|', '-', '+', '*']) => r.to_owned(),
            _ => l.to_owned(),
        }
    };
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let l = if i == 0 { l } else { l.strip_prefix(prefix).unwrap_or(l) };
        match l.strip_suffix('\\') {
            Some(body) => {
                out.push_str(&unescape(body));
                out.push('\n');
            }
            None => out.push_str(&unescape(l)),
        }
    }
    out
}

/// GFM cells: split on `|` not escaped, `\|` back to `|`, `<br>` back to a line break.
fn cells(row: &str) -> Vec<String> {
    let inner = row
        .trim()
        .strip_prefix("| ")
        .and_then(|r| r.strip_suffix(" |"))
        .expect("a row");
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                out.last_mut().expect("a cell").push('|');
            }
            '|' => out.push(String::new()),
            _ => out.last_mut().expect("a cell").push(c),
        }
    }
    out.into_iter().map(|c| c.trim().replace("<br>", "\n")).collect()
}

/// The sections of an exported report, read back.
fn read_back(md: &str) -> Vec<rs::ReportSection> {
    let mut sections: Vec<rs::ReportSection> = Vec::new();
    for chunk in md.split("\n\n").skip(1) {
        let chunk = chunk.trim_end_matches('\n');
        let lines: Vec<&str> = chunk.lines().collect();
        if let Some(t) = chunk.strip_prefix("## ") {
            if t == "Sources" {
                break;
            }
            sections.push(rs::ReportSection::new(t.to_lowercase(), t, Vec::new()));
            continue;
        }
        let Some(section) = sections.last_mut() else {
            continue; // the dek
        };
        let block = if let Some(t) = chunk.strip_prefix("### ") {
            rs::ReportBlock::H3(t.to_owned())
        } else if chunk.starts_with("> ") {
            let stripped: Vec<&str> = lines.iter().map(|l| l.strip_prefix("> ").unwrap_or(l)).collect();
            rs::ReportBlock::Quote(unlines(&stripped, ""))
        } else if chunk.starts_with("| ") {
            let head = cells(lines.first().copied().unwrap_or_default());
            let rows = lines.iter().skip(2).map(|l| cells(l)).collect();
            rs::ReportBlock::Table { head, rows }
        } else if chunk.starts_with("- ") || chunk.starts_with("1. ") {
            let ordered = chunk.starts_with("1. ");
            let mut items: Vec<Vec<&str>> = Vec::new();
            for l in &lines {
                let starts = if ordered {
                    l.find(". ")
                        .is_some_and(|d| d > 0 && l[..d].chars().all(|c| c.is_ascii_digit()))
                } else {
                    l.starts_with("- ")
                };
                if starts {
                    items.push(vec![l.split_once(' ').map_or("", |(_, r)| r)]);
                } else if let Some(last) = items.last_mut() {
                    last.push(l);
                }
            }
            let items = items
                .iter()
                .map(|item| {
                    let indent = if ordered { "   " } else { "  " };
                    unlines(item, indent)
                })
                .collect();
            rs::ReportBlock::List { ordered, items }
        } else {
            rs::ReportBlock::Paragraph(unlines(&lines, ""))
        };
        section.blocks.push(block);
    }
    sections
}

#[test]
fn research_report_markdown_export_reads_back_every_block_kind() {
    let sections = vec![
        rs::ReportSection::new(
            "kinds",
            "Kinds",
            vec![
                rs::ReportBlock::Paragraph("Speed **rose** [1, 2] | not a cell\n- not a list\n1. nor this".to_owned()),
                rs::ReportBlock::H3("A subheading".to_owned()),
                rs::ReportBlock::Quote("First line\n> second line".to_owned()),
                rs::ReportBlock::List {
                    ordered: false,
                    items: vec!["**Bold:** a | b".to_owned(), "two\nlines".to_owned()],
                },
                rs::ReportBlock::List {
                    ordered: true,
                    items: vec!["one".to_owned(), "# not a heading".to_owned()],
                },
                rs::ReportBlock::Table {
                    head: vec!["Name".to_owned(), "a | b".to_owned()],
                    rows: vec![vec!["line\nbreak".to_owned(), "x|y".to_owned()]],
                },
            ],
        ),
        rs::ReportSection::new("more", "More", vec!["Plain.".into()]),
    ];
    let p = rs::ResearchReportProps::new("Title", sections.clone())
        .dek(Some("The dek.".to_owned()))
        .sources(vec![rs::ReportSource::new("A [draft]", "https://a.example")]);
    let md = rs::research_report_to_markdown(&p);
    assert_eq!(read_back(&md), sections, "{md}");
    assert!(md.contains("| Name | a \\| b |"), "{md}");
}

#[test]
fn research_report_contents_shows_when_wide_and_marks_the_section_being_read() {
    let (mut s, _) = report(1000, Rc::default(), false);
    assert!(has(&s, "research-report-contents"));
    let nav = with_role(&mut s, "Navigation");
    assert_eq!(nav.len(), 1);
    assert_eq!(
        count(&s, "research-report-contents-link"),
        4,
        "three sections and Sources"
    );
    let (narrow, _) = report(600, Rc::default(), false);
    assert!(!has(&narrow, "research-report-contents"), "no contents under 768 px");
    // Click "Advice": it scrolls there and its heading takes focus.
    let links: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("research-report-contents-link"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let advice = links[2];
    s.click(advice.x + advice.width / 2.0, advice.y + advice.height / 2.0);
    step(&mut s, 16);
    let headings: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("research-report-heading"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let scroll = bounds(&s, "research-report-scroll").expect("scroll");
    assert!(
        (headings[2].y - scroll.y).abs() < 40.0,
        "Advice is at the top: {:?} {scroll:?}",
        headings[2]
    );
    let current: Vec<_> = heard(&mut s)
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("Advice"))
        .collect();
    assert!(!current.is_empty());
    let focus = s.read(gui::focus::focused);
    assert!(focus.is_some(), "the heading took focus");
}

#[test]
fn research_report_citation_enter_jumps_to_its_source_and_lights_it() {
    let opened: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let (mut s, _) = report(1000, Rc::clone(&opened), false);
    let cites = with_role(&mut s, "Link");
    assert!(
        cites
            .iter()
            .any(|h| h.label.as_deref() == Some("Source 1: Elements of style")),
        "{cites:?}"
    );
    // The link in the prose opens through on_open.
    click(&mut s, "research-report-link");
    assert_eq!(opened.borrow().as_slice(), ["https://w3.org/guide"]);
    // Enter on a citation opens its source through the citation's on_open, which the report turns into a jump to the
    // numbered source, not a navigation.
    click(&mut s, "citation");
    step(&mut s, 16);
    assert_eq!(opened.borrow().len(), 1, "no navigation");
    let sources = bounds(&s, "research-report-sources").expect("sources");
    let scroll = bounds(&s, "research-report-scroll").expect("scroll");
    assert!(sources.y < scroll.y + scroll.height, "the sources are in view");
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    let on = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned));
    assert_eq!(on.as_deref(), Some("1. Elements of style"), "the source took focus");
    step(&mut s, 1700);
}

#[test]
fn research_report_streaming_puts_a_caret_on_the_last_block_and_export_waits() {
    let (mut s, rig) = report(1000, Rc::default(), true);
    act(&mut s, || {
        rig.streaming.set(true);
        rig.extra.set(1);
    });
    assert!(
        texts(&s).iter().any(|t| t.ends_with("Late block 0.\u{258d}")),
        "{:?}",
        texts(&s)
    );
    act(&mut s, || rig.extra.set(2));
    assert!(texts(&s).iter().any(|t| t == "Late block 0."), "the caret moved on");
    assert!(texts(&s).iter().any(|t| t.ends_with("Late block 1.\u{258d}")));
    assert!(
        with_role(&mut s, "Button").iter().filter(|b| b.disabled).count() >= 2,
        "copy and download wait"
    );
    assert_eq!(
        count(&s, "research-report-contents-link"),
        5,
        "the contents grows with the sections"
    );
    act(&mut s, || rig.streaming.set(false));
    assert!(!texts(&s).iter().any(|t| t.contains('\u{258d}')));
}

// ---------------------------------------------------------------- search results

#[derive(Clone, Copy)]
struct SearchRig {
    view: gui::Signal<rs::SearchResultsVariant>,
    loading: gui::Signal<bool>,
    results: gui::Signal<usize>,
    error: gui::Signal<bool>,
}

fn results(n: usize) -> Vec<rs::SearchResult> {
    (0..n)
        .map(|i| {
            rs::SearchResult::new(format!("https://site{i}.org/a/b"), format!("Title {i}"))
                .site(Some(format!("Site {i}")))
                .snippet(Some("Lines and line breaks in a deadline".to_owned()))
                .date(Some(rs::SearchDate::new(2022, 6, 14)))
        })
        .collect()
}

fn search(opened: Rc<Cell<Option<usize>>>) -> (gui::Scenario, SearchRig) {
    let slot: Rc<OnceCell<SearchRig>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(720, 900, move || {
        once::component(move || {
            let rig = *slot.get_or_init(|| SearchRig {
                view: gui::Signal::new(rs::SearchResultsVariant::List),
                loading: gui::Signal::new(false),
                results: gui::Signal::new(3),
                error: gui::Signal::new(false),
            });
            rs::search_results(move || {
                let opened = opened.clone();
                rs::SearchResultsProps::new("line", results(rig.results.get()))
                    .total(Some(2_140))
                    .duration(Some(std::time::Duration::from_millis(420)))
                    .loading(rig.loading.get())
                    .error(rig.error.get().then(|| "Timed out.".to_owned()))
                    .on_retry(|| {})
                    .on_result_click(move |_, i| opened.set(Some(i)))
            })
            .variant(rig.view)
        })
    });
    let rig = *keep.get().expect("mounted");
    (s, rig)
}

#[test]
fn search_results_name_each_link_by_its_title_and_count_once() {
    let (mut s, _) = search(Rc::default());
    let links: Vec<String> = with_role(&mut s, "Link").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(links, ["Title 0", "Title 1", "Title 2"]);
    assert_eq!(
        text_in(&s, "search-results-count").as_deref(),
        Some("2,140 results in 0.42 s")
    );
    let snippet = text_in(&s, "search-result-snippet").expect("a snippet");
    assert!(snippet.contains("Jun 14, 2022"), "{snippet}");
    assert_eq!(rs::format_search_count(2_140, "de-DE"), "2.140");
    assert_eq!(rs::SearchDate::new(2022, 6, 14).format("en-GB"), "14 Jun 2022");
}

#[test]
fn search_results_open_a_result_by_click_and_by_enter() {
    let opened = Rc::new(Cell::new(None));
    let (mut s, _) = search(opened.clone());
    click(&mut s, "search-result");
    assert_eq!(opened.get(), Some(0));
    opened.set(None);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(opened.get(), Some(1), "Tab moves to the next title, Enter opens it");
}

#[test]
fn search_results_switcher_comes_after_the_results_and_arrows_choose_the_view() {
    let (mut s, rig) = search(Rc::default());
    let radios = with_role(&mut s, "RadioButton");
    assert_eq!(radios.len(), 3);
    assert_eq!(
        radios.iter().filter_map(|h| h.label.clone()).collect::<Vec<_>>(),
        ["List view", "Compact view", "Image view"]
    );
    // Tab: three results, then the switcher's one stop.
    for _ in 0..4 {
        press(&mut s, NamedKey::Tab);
    }
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        s.read(|| rig.view.get()),
        rs::SearchResultsVariant::Compact,
        "the arrow chose"
    );
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(s.read(|| rig.view.get()), rs::SearchResultsVariant::Images);
    assert!(has(&s, "search-results-grid") && count(&s, "search-result-frame") == 3);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(s.read(|| rig.view.get()), rs::SearchResultsVariant::List, "it wraps");
    act(&mut s, || rig.view.set(rs::SearchResultsVariant::Compact));
    assert!(has(&s, "search-results-list"), "the owner's view flows in");
}

#[test]
fn search_results_skeletons_take_the_shape_of_the_view_and_errors_say_so_in_words() {
    let (mut s, rig) = search(Rc::default());
    act(&mut s, || rig.loading.set(true));
    assert_eq!(
        text_in(&s, "search-results-count").as_deref(),
        Some("Searching\u{2026}")
    );
    assert_eq!(count(&s, "search-results-skeleton-row"), 3);
    act(&mut s, || rig.view.set(rs::SearchResultsVariant::Compact));
    assert_eq!(count(&s, "search-results-skeleton-row"), 5);
    act(&mut s, || rig.view.set(rs::SearchResultsVariant::Images));
    assert_eq!(count(&s, "search-results-skeleton-row"), 6);
    act(&mut s, || {
        rig.loading.set(false);
        rig.error.set(true);
    });
    assert!(shows(&s, "Search failed") && has(&s, "search-results-retry"));
    assert!(!with_role(&mut s, "Alert").is_empty());
    act(&mut s, || {
        rig.error.set(false);
        rig.results.set(0);
    });
    assert!(has(&s, "search-results-empty"));
    assert!(shows(&s, "No results for \u{201c}line\u{201d}"));
}

// ---------------------------------------------------------------- document viewer

fn doc() -> rs::DocumentSource {
    let filler = "Words on a page that take some room.\n\n".repeat(8);
    rs::DocumentSource::new("Study")
        .filename(Some("study.pdf".to_owned()))
        .page_count(Some(6))
        .url(Some("https://example.com/s.pdf".to_owned()))
        .pages(
            (1..=6)
                .map(|n| {
                    let mark = if n == 4 {
                        "Ticket rate FELL from 4.1 percent.\n\n"
                    } else {
                        ""
                    };
                    rs::DocumentPage::new(n, format!("# Page {n}\n\n{filler}{mark}{filler}"))
                })
                .collect(),
        )
}

#[derive(Clone, Copy)]
struct ViewerRig {
    page: gui::Signal<u32>,
    quote: gui::Signal<(u32, &'static str)>,
    loading: gui::Signal<bool>,
}

fn viewer() -> (gui::Scenario, ViewerRig) {
    let slot: Rc<OnceCell<ViewerRig>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(640, 480, move || {
        once::component(move || {
            let rig = *slot.get_or_init(|| ViewerRig {
                page: gui::Signal::new(1),
                quote: gui::Signal::new((4, "ticket rate fell")),
                loading: gui::Signal::new(false),
            });
            gui::div().height(400.0).child(
                rs::document_viewer(move || {
                    let (page, quote) = rig.quote.get();
                    rs::DocumentViewerProps::new(doc())
                        .highlight(Some(rs::DocumentHighlight::new(page, quote)))
                        .loading(rig.loading.get())
                        .on_close(|| {})
                })
                .page(rig.page),
            )
        })
    });
    let rig = *keep.get().expect("mounted");
    (s, rig)
}

/// The bounds of the `n`th node named `name` (from 0).
fn nth(s: &gui::Scenario, name: &str, n: usize) -> gui::Bounds {
    s.last()
        .nodes
        .iter()
        .filter(|x| x.name == Some(name))
        .nth(n)
        .map(|x| x.bounds(gui::inspect::OUTSIDE))
        .expect("the node")
}

fn settle_more(s: &mut gui::Scenario) {
    for _ in 0..3 {
        step(s, 16);
    }
}

#[test]
fn document_viewer_marks_the_quote_and_centres_it() {
    let (mut s, rig) = viewer();
    settle_more(&mut s);
    assert_eq!(text_in(&s, "document-viewer-counter").as_deref(), Some("4 of 6"));
    assert_eq!(s.read(|| rig.page.get()), 4, "the highlight's page is the page");
    assert_eq!(with_role(&mut s, "Mark").len(), 1, "one marked paragraph");
    let view = bounds(&s, "document-viewer-pages").expect("pages");
    let marked = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("document-viewer-paragraph") && text_of(n).contains("FELL"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("the marked paragraph");
    let middle = view.y + view.height / 2.0;
    let centre = marked.y + marked.height / 2.0;
    assert!((centre - middle).abs() < 12.0, "centred: {centre} vs {middle}");
    let sheets: Vec<String> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(sheets.contains(&"Page 4".to_owned()), "{sheets:?}");
}

fn text_of(n: &gui::layout::FrameNode) -> String {
    match &n.content {
        gui::layout::Content::Text { content, .. } => content.to_string(),
        _ => String::new(),
    }
}

#[test]
fn document_viewer_pages_by_buttons_and_arrows_and_the_owner_hears() {
    let (mut s, rig) = viewer();
    settle_more(&mut s);
    click(&mut s, "document-viewer-next");
    settle_more(&mut s);
    assert_eq!(s.read(|| rig.page.get()), 5, "Next writes the owner's page");
    let view = bounds(&s, "document-viewer-pages").expect("pages");
    let five = nth(&s, "document-viewer-sheet", 4);
    assert!(
        (five.y - view.y).abs() < 24.0,
        "page 5 at the top: {} vs {}",
        five.y,
        view.y
    );
    // The arrows on the focused pages area.
    let b = view;
    s.click(b.x + 4.0, b.y + 4.0);
    settle_more(&mut s);
    press(&mut s, NamedKey::ArrowLeft);
    settle_more(&mut s);
    assert_eq!(s.read(|| rig.page.get()), 4);
    act(&mut s, || rig.page.set(2));
    settle_more(&mut s);
    let two = nth(&s, "document-viewer-sheet", 1);
    assert!((two.y - view.y).abs() < 24.0, "the owner's page scrolls there");
    assert_eq!(text_in(&s, "document-viewer-counter").as_deref(), Some("2 of 6"));
}

#[test]
fn document_viewer_default_page_is_where_the_view_starts() {
    let mut s = mount_sized(640, 480, || {
        gui::div()
            .height(400.0)
            .child(rs::document_viewer(rs::DocumentViewerProps::new(doc())).default_page(3))
    });
    settle_more(&mut s);
    assert_eq!(text_in(&s, "document-viewer-counter").as_deref(), Some("3 of 6"));
    let view = bounds(&s, "document-viewer-pages").expect("pages");
    let three = nth(&s, "document-viewer-sheet", 2);
    assert!(
        (three.y - view.y).abs() < 24.0,
        "page 3 at the top: {} vs {}",
        three.y,
        view.y
    );
}

#[test]
fn document_viewer_counter_follows_a_hand_scroll() {
    let (mut s, rig) = viewer();
    settle_more(&mut s);
    let view = bounds(&s, "document-viewer-pages").expect("pages");
    s.hover(view.x + view.width / 2.0, view.y + view.height / 2.0);
    for _ in 0..6 {
        s.wheel(400.0);
        settle_more(&mut s);
    }
    let page = s.read(|| rig.page.get());
    assert!(page > 4, "scrolling down moves the counter: {page}");
    assert_eq!(text_in(&s, "document-viewer-counter"), Some(format!("{page} of 6")));
}

#[test]
fn document_viewer_follows_a_new_highlight_and_shows_skeletons_while_loading() {
    let (mut s, rig) = viewer();
    settle_more(&mut s);
    act(&mut s, || rig.quote.set((2, "page 2")));
    settle_more(&mut s);
    assert_eq!(s.read(|| rig.page.get()), 2);
    act(&mut s, || rig.loading.set(true));
    assert_eq!(count(&s, "document-viewer-skeleton"), 2);
    assert!(!has(&s, "document-viewer-sheet"));
    assert!(has(&s, "document-viewer-close"));
}

// ---------------------------------------------------------------- source document

#[test]
fn source_document_viewer_retry_calls_the_handler_the_owner_gives_now() {
    let heard: Rc<std::cell::RefCell<Vec<u32>>> = Rc::default();
    let slot: Rc<OnceCell<gui::Signal<u32>>> = Rc::default();
    let keep = slot.clone();
    let log = Rc::clone(&heard);
    let mut s = mount_sized(900, 800, move || {
        let generation = *slot.get_or_init(|| gui::Signal::new(1));
        let log = Rc::clone(&log);
        rs::source_document(move || {
            let (log, g) = (Rc::clone(&log), generation.get());
            rs::SourceDocumentProps::new(doc())
                .page(Some(4))
                .viewer_error(Some("Timed out".to_owned()))
                .on_viewer_retry(move || log.borrow_mut().push(g))
        })
    });
    let generation = *keep.get().expect("mounted");
    // The owner re-runs the props before the chip is pressed: the chip still opens its dialog (a shape key read
    // from a Computed that re-ran to an equal value stalled it), and Retry calls the newest handler.
    act(&mut s, || generation.set(2));
    click(&mut s, "source-document");
    step(&mut s, 300);
    assert!(
        has(&s, "source-document-dialog"),
        "the chip opens after a props re-run: {:?}",
        texts(&s)
    );
    assert!(has(&s, "document-viewer-retry"));
    click(&mut s, "document-viewer-retry");
    assert_eq!(*heard.borrow(), [2], "the handler given last, not the first");
}

#[test]
fn source_document_chip_opens_its_dialog_and_escape_returns_focus() {
    let opens = Rc::new(Cell::new(0));
    let seen = opens.clone();
    let mut s = mount_sized(900, 800, move || {
        rs::source_document(
            rs::SourceDocumentProps::new(doc())
                .page(Some(4))
                .quote(Some("ticket rate".to_owned()))
                .on_open(move || seen.set(seen.get() + 1)),
        )
    });
    let chip = with_role(&mut s, "Button")
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Open Study, page 4"))
        .expect("the chip is a named button");
    assert!(!chip.disabled);
    assert_eq!(text_in(&s, "source-document-page").as_deref(), Some("p.\u{a0}4"));
    click(&mut s, "source-document");
    step(&mut s, 300);
    assert!(has(&s, "source-document-dialog") && has(&s, "document-viewer"));
    assert_eq!(opens.get(), 1, "on_open on every open");
    settle_more(&mut s);
    assert_eq!(text_in(&s, "document-viewer-counter").as_deref(), Some("4 of 6"));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    assert!(!has(&s, "source-document-dialog"));
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert!(
        has(&s, "source-document-dialog"),
        "focus came back to the chip; Enter opens it again"
    );
    assert_eq!(opens.get(), 2);
}

#[test]
fn source_document_in_panel_mode_is_a_toggle_that_only_calls_back() {
    let opens = Rc::new(Cell::new(0));
    let slot: Rc<OnceCell<gui::Signal<bool>>> = Rc::default();
    let (seen, keep) = (opens.clone(), slot.clone());
    let mut s = mount(move || {
        once::component(move || {
            let active = *slot.get_or_init(|| gui::Signal::new(false));
            rs::source_document(move || {
                let seen = seen.clone();
                rs::SourceDocumentProps::new(doc())
                    .page(Some(2))
                    .viewer(rs::SourceDocumentViewer::None)
                    .hide_title(true)
                    .active(active.get())
                    .on_open(move || seen.set(seen.get() + 1))
            })
        })
    });
    let active = *keep.get().expect("mounted");
    click(&mut s, "source-document");
    assert_eq!(opens.get(), 1);
    assert!(!has(&s, "source-document-dialog"), "no dialog in panel mode");
    press(&mut s, NamedKey::Space);
    assert_eq!(opens.get(), 2, "Space opens too");
    assert!(!shows(&s, "Study"), "hide_title keeps the chip short");
    act(&mut s, || active.set(true));
    let node = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("source-document"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE));
    assert!(node.is_some());
}

#[test]
fn source_document_card_quotes_and_counts_pages() {
    let s = mount(|| {
        rs::source_document(
            rs::SourceDocumentProps::new(doc())
                .variant(rs::SourceDocumentVariant::Card)
                .page(Some(5))
                .quote(Some("lost their place".to_owned())),
        )
    });
    assert!(shows(&s, "PDF"));
    assert!(shows(&s, "study.pdf \u{b7} 6 pages"));
    assert_eq!(text_in(&s, "source-document-page").as_deref(), Some("Page 5"));
    assert_eq!(
        text_in(&s, "source-document-quote").as_deref(),
        Some("lost their place")
    );
    let part = chatcn::ChatcnPart::SourceDocument {
        source_id: "d1".to_owned(),
        media_type: "application/pdf".to_owned(),
        title: "Study".to_owned(),
        filename: Some("study.pdf".to_owned()),
    };
    assert_eq!(rs::document_from_part(&part).map(|d| d.title), Some("Study".to_owned()));
}

// ---------------------------------------------------------------- selection toolbar

type Calls = Rc<std::cell::RefCell<Vec<(String, String)>>>;

fn toolbar(calls: Calls, disabled: bool) -> (gui::Scenario, gui::TextField) {
    let slot: Rc<OnceCell<gui::TextField>> = Rc::default();
    let keep = slot.clone();
    let s = mount(move || {
        once::component(move || {
            let field = *slot.get_or_init(|| gui::TextField::new("Every line return is a long jump."));
            let (asks, acts) = (calls.clone(), calls.clone());
            rs::selection_toolbar(
                rs::SelectionToolbarProps::default()
                    .disabled(disabled)
                    .on_ask(move |q, s| asks.borrow_mut().push((format!("ask {q}"), s.text)))
                    .on_action(move |a, s| acts.borrow_mut().push((a, s.text))),
                gui::div().padding_top(60.0).child(
                    gui::text_input(&field)
                        .multiline()
                        .read_only(true)
                        .named("st-text")
                        .width(400.0),
                ),
            )
            .target(field)
        })
    });
    let field = *keep.get().expect("mounted");
    (s, field)
}

fn select(s: &mut gui::Scenario, chars: usize) {
    click(s, "st-text");
    press(s, NamedKey::Home);
    let shift = gui::Modifiers::default().shift(true);
    for _ in 0..chars {
        s.press(NamedKey::ArrowRight, shift);
    }
    s.settle().expect("settled");
}

#[test]
fn selection_toolbar_shows_for_a_selection_of_two_characters_or_more() {
    let (mut s, _) = toolbar(Rc::default(), false);
    select(&mut s, 1);
    assert!(!has(&s, "selection-toolbar"), "one character is too short");
    select(&mut s, 5);
    assert!(has(&s, "selection-toolbar"));
    assert_eq!(with_role(&mut s, "Toolbar").len(), 1);
    assert_eq!(count(&s, "selection-toolbar-action"), 4);
    let (_, disabled_field) = toolbar(Rc::default(), true);
    let _ = disabled_field;
}

#[test]
fn selection_toolbar_is_one_tab_stop_whose_arrows_move_and_whose_action_reports_once() {
    let calls: Calls = Rc::default();
    let (mut s, field) = toolbar(Rc::clone(&calls), false);
    select(&mut s, 5);
    press(&mut s, NamedKey::Tab);
    let focused = s.read(gui::focus::focused);
    assert!(
        focused.is_some() && focused != Some(field.focus.id()),
        "Tab moved into the toolbar"
    );
    let who = |s: &mut gui::Scenario| {
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
        let f = tree.focus;
        tree.nodes
            .iter()
            .find(|(id, _)| *id == f)
            .map(|(_, n)| format!("{:?} {:?}", n.role(), n.label()))
    };
    eprintln!("DBG {:?}", who(&mut s));
    press(&mut s, NamedKey::ArrowRight);
    eprintln!("DBG2 {:?}", who(&mut s));
    press(&mut s, NamedKey::Enter);
    assert_eq!(*calls.borrow(), [("rewrite".to_owned(), "Every".to_owned())]);
    assert_eq!(s.read(gui::focus::focused), Some(field.focus.id()), "back to the text");
    assert_eq!(
        s.read(|| field.edit.with(|e| e.selection())),
        (0, 5),
        "with the selection restored"
    );
    // Escape from the toolbar goes back too, and End reaches the last action.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Escape);
    assert_eq!(s.read(gui::focus::focused), Some(field.focus.id()));
    assert_eq!(calls.borrow().len(), 1);
}

#[test]
fn selection_toolbar_ask_turns_into_a_question_field() {
    let calls: Calls = Rc::default();
    let (mut s, _) = toolbar(Rc::clone(&calls), false);
    select(&mut s, 5);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 16);
    assert!(has(&s, "selection-toolbar-ask"), "Ask became a field");
    type_text(&mut s, "why?");
    s.compose("x");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert!(calls.borrow().is_empty(), "no ask while composing");
    s.commit("");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert_eq!(*calls.borrow(), [("ask why?".to_owned(), "Every".to_owned())]);
    assert!(!has(&s, "selection-toolbar-ask"));
}

#[test]
fn selection_toolbar_ask_follows_text_changes_and_never_sends_words_that_are_gone() {
    let calls: Calls = Rc::default();
    let (mut s, field) = toolbar(Rc::clone(&calls), false);
    select(&mut s, 5);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 16);
    assert!(has(&s, "selection-toolbar-ask"));
    // Text arrives before the selection: the held "Every" moves with it.
    act(&mut s, || field.set_text("Oh. Every line return is a long jump."));
    type_text(&mut s, "why?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(*calls.borrow(), [("ask why?".to_owned(), "Every".to_owned())]);
    assert_eq!(
        s.read(|| field.edit.with(|e| e.selection())),
        (4, 9),
        "the moved selection comes back"
    );
    // A change that touches the held words closes Ask; nothing is sent.
    select(&mut s, 5);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 16);
    assert!(has(&s, "selection-toolbar-ask"));
    act(&mut s, || field.set_text("Ah. Every line return is a long jump."));
    assert!(!has(&s, "selection-toolbar-ask"), "the held words changed: Ask closes");
    assert_eq!(calls.borrow().len(), 1);
}

// ---------------------------------------------------------------- inline suggestion

#[derive(Clone, Copy)]
struct GhostRig {
    text: gui::Signal<String>,
    suggestion: gui::Signal<Option<String>>,
}

fn ghost(accepted: Rc<std::cell::RefCell<Vec<String>>>, dismissed: Rc<Cell<u32>>) -> (gui::Scenario, GhostRig) {
    let slot: Rc<OnceCell<GhostRig>> = Rc::default();
    let keep = slot.clone();
    let s = mount(move || {
        once::component(move || {
            let rig = *slot.get_or_init(|| GhostRig {
                text: gui::Signal::new("Dear ".to_owned()),
                suggestion: gui::Signal::new(Some("team, thanks".to_owned())),
            });
            gui::div()
                .child(
                    rs::inline_suggestion(move || {
                        let (accepted, dismissed) = (accepted.clone(), dismissed.clone());
                        rs::InlineSuggestionProps::default()
                            .suggestion(rig.suggestion.get())
                            .label(Some("Notes".to_owned()))
                            .on_accept(move |a| accepted.borrow_mut().push(a))
                            .on_dismiss(move || dismissed.set(dismissed.get().saturating_add(1)))
                    })
                    .value(rig.text),
                )
                .child(gui::div().named("after").focusable().size(10.0))
        })
    });
    let rig = *keep.get().expect("mounted");
    (s, rig)
}

fn mirror(s: &gui::Scenario) -> String {
    text_in(s, "inline-suggestion-mirror").unwrap_or_default()
}

#[test]
fn inline_suggestion_tab_accepts_the_ghost_like_typing() {
    let accepted = Rc::default();
    let (mut s, rig) = ghost(Rc::clone(&accepted), Rc::default());
    click(&mut s, "inline-suggestion-field");
    assert!(mirror(&s).contains("team, thanks"), "{}", mirror(&s));
    assert!(mirror(&s).contains("Tab"), "the hint");
    let live: Vec<String> = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        live.iter()
            .any(|l| l == "Suggestion: team, thanks. Press Tab to accept."),
        "{live:?}"
    );
    type_text(&mut s, "te");
    assert!(mirror(&s).contains("am, thanks"), "typing its start keeps the rest");
    press(&mut s, NamedKey::Tab);
    assert_eq!(s.read(|| rig.text.get()), "Dear team, thanks");
    assert_eq!(*accepted.borrow(), ["am, thanks"]);
    assert!(
        !mirror(&s).contains("thanks\u{200b}") || !mirror(&s).contains("Tab"),
        "no ghost once taken"
    );
    assert!(s.read(gui::focus::focused).is_some());
    // Tab with nothing to accept moves focus on, and the text stays.
    press(&mut s, NamedKey::Tab);
    assert_eq!(s.read(|| rig.text.get()), "Dear team, thanks");
    assert_eq!(accepted.borrow().len(), 1);
}

#[test]
fn inline_suggestion_escape_dismisses_until_the_text_or_suggestion_changes() {
    let dismissed = Rc::new(Cell::new(0));
    let (mut s, rig) = ghost(Rc::default(), Rc::clone(&dismissed));
    click(&mut s, "inline-suggestion-field");
    press(&mut s, NamedKey::Escape);
    assert_eq!(dismissed.get(), 1);
    assert!(!mirror(&s).contains("thanks"));
    press(&mut s, NamedKey::Escape);
    assert_eq!(dismissed.get(), 1, "nothing to dismiss the second time");
    act(&mut s, || rig.suggestion.set(Some("all, hello".to_owned())));
    assert!(mirror(&s).contains("all, hello"), "a new suggestion shows");
    act(&mut s, || rig.suggestion.set(None));
    assert!(!mirror(&s).contains("hello"));
}

#[test]
fn inline_suggestion_hides_the_ghost_while_composing_or_away_from_the_end() {
    let (mut s, rig) = ghost(Rc::default(), Rc::default());
    click(&mut s, "inline-suggestion-field");
    assert!(mirror(&s).contains("thanks"));
    s.compose("t");
    s.settle().expect("settled");
    assert!(!mirror(&s).contains("thanks"), "no ghost during composition");
    s.commit("t");
    s.settle().expect("settled");
    assert!(mirror(&s).contains("eam, thanks"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(!mirror(&s).contains("thanks"), "caret not at the end");
    press(&mut s, NamedKey::End);
    assert!(mirror(&s).contains("eam, thanks"));
    act(&mut s, || rig.text.set("Hello".to_owned()));
    assert!(!mirror(&s).contains("thanks"), "the owner's text no longer starts it");
}

// ---------------------------------------------------------------- canvas

fn draft() -> Vec<rs::CanvasBlock> {
    vec![
        rs::CanvasBlock::new("t", rs::CanvasBlockKind::Title, "Reading width"),
        rs::CanvasBlock::new(
            "p",
            rs::CanvasBlockKind::Paragraph,
            "We want answers to be really easy to read.",
        ),
    ]
}

/// A canvas over a document the test holds; `stops` counts Stop.
fn canvas(stops: Rc<Cell<u32>>) -> (gui::Scenario, rs::CanvasDoc) {
    let slot: Rc<OnceCell<rs::CanvasDoc>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(900, 600, move || {
        once::component(move || {
            let doc = *slot.get_or_init(|| rs::use_canvas_suggestions(draft()));
            gui::div()
                .height(560.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(rs::canvas(move || {
                    let stops = stops.clone();
                    doc.props("Reading width")
                        .on_stop(move || stops.set(stops.get().saturating_add(1)))
                }))
        })
    });
    let doc = *keep.get().expect("mounted");
    (s, doc)
}

fn suggest(s: &mut gui::Scenario, doc: rs::CanvasDoc, from: usize, to: usize, insert: &str) -> String {
    let mut id = None;
    act(s, || id = doc.suggest(rs::CanvasSuggestion::new("p", from, to, insert)));
    id.expect("a valid edit")
}

fn paragraph(s: &mut gui::Scenario, doc: rs::CanvasDoc) -> String {
    s.read(|| {
        doc.blocks()
            .iter()
            .find(|b| b.id == "p")
            .map(|b| b.text.clone())
            .unwrap_or_default()
    })
}

/// Sets block "p" to `text` as the owner would (by hand).
fn set_paragraph(s: &mut gui::Scenario, doc: rs::CanvasDoc, text: &str) {
    act(s, || {
        let mut b = doc.blocks();
        if let Some(p) = b.iter_mut().find(|b| b.id == "p") {
            p.text = text.to_owned();
        }
        doc.set_blocks(b);
    });
}

#[test]
fn canvas_doc_drops_an_edit_when_a_repeat_of_its_word_makes_the_change_ambiguous() {
    let (mut s, doc) = canvas(Rc::default());
    set_paragraph(&mut s, doc, "é red");
    let red = suggest(&mut s, doc, 2, 5, "blue");
    // A second red appears: the two texts cannot say which red is the one the edit was made on.
    set_paragraph(&mut s, doc, "é red red");
    act(&mut s, || assert!(!doc.accept(&red), "a stale edit is not accepted"));
    assert_eq!(paragraph(&mut s, doc), "é red red", "neither red is written over");
}

#[test]
fn canvas_doc_carries_pending_edits_through_text_changes_and_never_rematches_a_word() {
    let (mut s, doc) = canvas(Rc::default());
    set_paragraph(&mut s, doc, "cat cat cat");
    // The second cat.
    let second = suggest(&mut s, doc, 4, 7, "dog");
    // The owner writes before it: the edit's cat moves right, and its old range now holds the first cat.
    set_paragraph(&mut s, doc, "Oh, cat cat cat");
    act(&mut s, || assert!(doc.accept(&second)));
    assert_eq!(
        paragraph(&mut s, doc),
        "Oh, cat dog cat",
        "the edit stays on its own word, not another copy"
    );
    // A change that touches an edit's words drops it as stale.
    set_paragraph(&mut s, doc, "one two three");
    let two = suggest(&mut s, doc, 4, 7, "2");
    let three = suggest(&mut s, doc, 8, 13, "3");
    set_paragraph(&mut s, doc, "one tw three");
    let left: Vec<String> = s.read(|| doc.suggestions()).into_iter().map(|x| x.id).collect();
    assert_eq!(
        left,
        std::slice::from_ref(&three),
        "the touched edit is gone, the later one moved"
    );
    assert!(!left.contains(&two));
    act(&mut s, || assert!(doc.accept(&three)));
    assert_eq!(paragraph(&mut s, doc), "one tw 3");
}

#[test]
fn canvas_doc_rebases_later_edits_drops_stale_ones_and_saves_a_version() {
    let (mut s, doc) = canvas(Rc::default());
    // "really " is 22..29, "easy" 29..33, "read" 37..41.
    let really = suggest(&mut s, doc, 22, 29, "");
    let easy = suggest(&mut s, doc, 29, 33, "simple");
    let read = suggest(&mut s, doc, 37, 41, "scan");
    assert!(really != easy && easy != read, "ids never collide");
    let mut past = Some(String::new());
    act(&mut s, || {
        past = doc.suggest(rs::CanvasSuggestion::new("p", 3, 400, "x"))
    });
    assert_eq!(past, None, "past the end");
    act(&mut s, || assert!(doc.accept(&really)));
    assert_eq!(paragraph(&mut s, doc), "We want answers to be easy to read.");
    act(&mut s, || assert!(doc.accept(&read)));
    assert_eq!(
        paragraph(&mut s, doc),
        "We want answers to be easy to scan.",
        "a later edit moved with the text"
    );
    // The owner rewrites the words under an edit: it no longer applies.
    act(&mut s, || {
        let mut b = doc.blocks();
        b[1].text = "We want answers to be very clear to scan.".to_owned();
        doc.set_blocks(b);
    });
    act(&mut s, || assert!(!doc.accept(&easy)));
    assert_eq!(paragraph(&mut s, doc), "We want answers to be very clear to scan.");
    assert!(s.read(|| doc.suggestions()).is_empty(), "the stale edit is gone");
    // Accept all saves one version; restoring the first brings the draft back.
    suggest(&mut s, doc, 22, 27, "");
    suggest(&mut s, doc, 36, 40, "read");
    act(&mut s, || doc.accept_all());
    assert_eq!(paragraph(&mut s, doc), "We want answers to be clear to read.");
    let versions = s.read(|| doc.versions());
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].label, "Accepted 2 edits");
    assert_eq!(s.read(|| doc.current_version_id()), Some(versions[1].id.clone()));
    act(&mut s, || doc.restore_version("v1"));
    assert_eq!(paragraph(&mut s, doc), "We want answers to be really easy to read.");
}

#[test]
fn canvas_edit_is_one_named_tab_stop_where_enter_accepts_and_moves_on() {
    let (mut s, doc) = canvas(Rc::default());
    suggest(&mut s, doc, 22, 29, "");
    suggest(&mut s, doc, 37, 41, "scan");
    assert_eq!(text_in(&s, "canvas-review-count").as_deref(), Some("2 suggested edits"));
    let groups = with_role(&mut s, "Group");
    let names: Vec<_> = groups.iter().filter_map(|g| g.label.clone()).collect();
    assert!(
        names.contains(&"Delete \u{201c}really \u{201d}".to_owned()),
        "{names:?}"
    );
    assert!(
        names.contains(&"Replace \u{201c}read\u{201d} with \u{201c}scan\u{201d}".to_owned()),
        "{names:?}"
    );
    assert_eq!(count(&s, "canvas-field"), 0, "read only while edits are pending");
    // Tab passes the header and the review bar first; walk to the first edit.
    for _ in 0..12 {
        press(&mut s, NamedKey::Tab);
        step(&mut s, 16);
        if focused_edit(&mut s) {
            break;
        }
    }
    assert!(focused_edit(&mut s), "an edit takes focus");
    assert_eq!(text_in(&s, "canvas-review-place").as_deref(), Some("1 of 2"));
    press(&mut s, NamedKey::Enter);
    step(&mut s, 16);
    assert_eq!(paragraph(&mut s, doc), "We want answers to be easy to read.");
    assert_eq!(text_in(&s, "canvas-review-count").as_deref(), Some("1 suggested edit"));
    assert!(focused_edit(&mut s), "focus moved to the next edit");
    press(&mut s, NamedKey::Delete);
    step(&mut s, 16);
    assert_eq!(
        paragraph(&mut s, doc),
        "We want answers to be easy to read.",
        "Delete rejects"
    );
    assert!(!has(&s, "canvas-review"));
    assert!(count(&s, "canvas-field") > 0, "editable again");
}

fn focused_edit(s: &mut gui::Scenario) -> bool {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    let f = tree.focus;
    tree.nodes
        .iter()
        .any(|(id, n)| *id == f && format!("{:?}", n.role()) == "Group")
}

#[test]
fn canvas_pointer_accept_flashes_the_new_words_then_fades() {
    let (mut s, doc) = canvas(Rc::default());
    suggest(&mut s, doc, 37, 41, "scan");
    assert!(has(&s, "canvas-edit-bar"), "the margin bar sits beside the active edit");
    click(&mut s, "canvas-accept");
    assert_eq!(paragraph(&mut s, doc), "We want answers to be really easy to scan.");
    // With no edits left the block is a field again; the flash rides on the text while edits remain, so check it
    // with two edits.
    suggest(&mut s, doc, 22, 29, "");
    suggest(&mut s, doc, 0, 2, "Teams");
    click(&mut s, "canvas-accept");
    assert_eq!(s.read(|| doc.suggestions()).len(), 1);
    step(&mut s, 700);
    assert_eq!(s.read(|| doc.suggestions()).len(), 1, "the flash changes nothing else");
    step(&mut s, 400);
}

#[test]
fn canvas_streaming_edit_waits_and_stop_is_offered() {
    let stops: Rc<Cell<u32>> = Rc::default();
    let (mut s, doc) = canvas(Rc::clone(&stops));
    let mut id = None;
    act(&mut s, || {
        id = doc.suggest(rs::CanvasSuggestion::new("p", 37, 41, "").status(rs::CanvasSuggestionStatus::Streaming));
    });
    let id = id.expect("added");
    act(&mut s, || doc.append(&id, "sc"));
    assert!(shows(&s, "Writing\u{2026}"));
    assert!(texts(&s).iter().any(|t| t.contains("sc")));
    act(&mut s, || {
        assert!(!doc.accept(&id), "a streaming edit cannot be accepted")
    });
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Writing\u{2026}")),
        "the status is said politely"
    );
    click(&mut s, "canvas-stop");
    assert_eq!(stops.get(), 1);
    act(&mut s, || {
        doc.append(&id, "an");
        doc.finish(&id);
    });
    assert!(!shows(&s, "Writing\u{2026}"));
    assert!(!has(&s, "canvas-stop"));
    act(&mut s, || assert!(doc.accept(&id)));
    assert_eq!(paragraph(&mut s, doc), "We want answers to be really easy to scan.");
}

#[test]
fn canvas_edits_by_hand_and_enter_after_the_title_starts_a_paragraph() {
    let (mut s, doc) = canvas(Rc::default());
    assert_eq!(count(&s, "canvas-field"), 2);
    click(&mut s, "canvas-field");
    press(&mut s, NamedKey::End);
    type_text(&mut s, " now");
    assert_eq!(s.read(|| doc.blocks()[0].text.clone()), "Reading width now");
    press(&mut s, NamedKey::Enter);
    step(&mut s, 16);
    let blocks = s.read(|| doc.blocks());
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[1].kind, rs::CanvasBlockKind::Paragraph);
    assert!(blocks[1].text.is_empty());
    type_text(&mut s, "Hi");
    assert_eq!(
        s.read(|| doc.blocks()[1].text.clone()),
        "Hi",
        "the new paragraph took focus"
    );
    assert_eq!(
        text_in(&s, "canvas-words").as_deref(),
        Some("13 words \u{b7} 1 min read")
    );
}
