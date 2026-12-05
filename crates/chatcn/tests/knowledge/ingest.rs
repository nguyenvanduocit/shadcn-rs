//! Knowledge ingestion and corpus: crawl progress, file library, corpus manager, source sync grid, ingestion
//! pipeline, chunk inspector, chunking config.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use chatcn::knowledge::*;
use gui::{NamedKey, Signal};

use super::support::*;

type Slot<T> = Rc<OnceCell<Signal<T>>>;
type Edits = Rc<RefCell<Vec<(String, Vec<CorpusGrant>)>>>;

/// A signal made inside the mount closure, kept across the cold check's rebuilds.
fn keep<T: Clone + PartialEq + 'static>(slot: &Slot<T>, first: impl FnOnce() -> T) -> Signal<T> {
    *slot.get_or_init(|| Signal::new(first()))
}

/// Set the kept signal from outside the mount.
fn put<T: Clone + PartialEq + 'static>(s: &mut gui::Scenario, slot: &Slot<T>, value: T) {
    let signal = s.read(|| slot.get().copied());
    act(s, move || {
        if let Some(signal) = signal {
            signal.set(value);
        }
    });
}

/// The name of the focused node.
fn focused_label(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

/// The live setting of the first node of `role`, as `Some(Polite)`.
fn live_of(s: &mut gui::Scenario, role: &str) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(_, n)| format!("{:?}", n.role()) == role)
        .map(|(_, n)| format!("{:?}", n.live()))
}

// --- source sync grid --------------------------------------------------------------------------------------------

const NOW: Duration = Duration::from_secs(86_400);

fn sync_sources() -> Vec<SyncSource> {
    vec![
        SyncSource::new("a", "Team drive", "Shared drive")
            .items(12_840)
            .last_sync_at(Some(NOW.saturating_sub(Duration::from_secs(720)))),
        SyncSource::new("b", "Wiki", "Wiki")
            .state(SyncState::Syncing)
            .items(3_204)
            .progress(Some(1_872)),
        SyncSource::new("c", "Tickets", "Tracker")
            .state(SyncState::Error)
            .items(5)
            .error(Some("Renew the token".into())),
    ]
}

#[test]
fn source_sync_grid_says_each_state_in_words_with_progress_in_items() {
    let mut s = mount(|| source_sync_grid(SourceSyncGridProps::default().sources(sync_sources()).now(Some(NOW))));
    assert_eq!(count(&s, "source-sync-card"), 3);
    assert!(shows(&s, "12,840"));
    assert!(shows(&s, "Synced") && shows(&s, "Syncing") && shows(&s, "Sync failed"));
    assert!(shows(&s, "Last synced 12 min ago"));
    assert!(shows(&s, "1,872 of 3,204"));
    assert!(shows(&s, "Renew the token"));
    let bars = with_role(&mut s, "ProgressIndicator");
    assert_eq!(
        bars.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Syncing Wiki")
    );
    assert!(!has(&s, "source-sync-resync"), "read only without a resync handler");
}

#[test]
fn source_sync_grid_reports_sync_now_once_until_the_state_changes() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let slot: Slot<Vec<SyncSource>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount(move || {
        let sources = keep(&kept, || vec![sync_sources().remove(0)]);
        source_sync_grid(move || {
            let seen = seen.clone();
            SourceSyncGridProps::default()
                .sources(sources.get())
                .now(Some(NOW))
                .on_resync(move |id| seen.borrow_mut().push(id))
        })
    });
    let named = with_role(&mut s, "Button");
    assert!(named.iter().any(|h| h.label.as_deref() == Some("Sync Team drive now")));
    click(&mut s, "source-sync-resync");
    click(&mut s, "source-sync-resync");
    assert_eq!(calls.borrow().as_slice(), ["a"]);
    put(
        &mut s,
        &slot,
        vec![sync_sources().remove(0).state(SyncState::Syncing).progress(Some(1))],
    );
    assert!(!has(&s, "source-sync-resync"), "no Sync now while syncing");
    put(&mut s, &slot, vec![sync_sources().remove(0)]);
    click(&mut s, "source-sync-resync");
    assert_eq!(calls.borrow().len(), 2, "a new state allows a new sync");
}

#[test]
fn source_sync_grid_follows_sources_and_handler_its_props_change_while_mounted() {
    let first = Rc::new(Cell::new(0));
    let second = Rc::new(Cell::new(0));
    let (f, g) = (first.clone(), second.clone());
    let slot: Slot<bool> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount(move || {
        let swapped = keep(&kept, || false);
        source_sync_grid(move || {
            let (f, g) = (f.clone(), g.clone());
            let on = swapped.get();
            SourceSyncGridProps::default()
                .sources(vec![sync_sources().remove(0).items(if on { 7 } else { 12_840 })])
                .now(Some(NOW))
                .on_resync(move |_| if on { g.set(g.get() + 1) } else { f.set(f.get() + 1) })
        })
    });
    put(&mut s, &slot, true);
    assert!(shows(&s, "7") && !shows(&s, "12,840"));
    click(&mut s, "source-sync-resync");
    assert_eq!((first.get(), second.get()), (0, 1), "the handler the props hold now");
}

// --- crawl progress ----------------------------------------------------------------------------------------------

fn crawl_pages() -> Vec<CrawlPage> {
    vec![
        CrawlPage::new("r", "/", 0)
            .state(CrawlPageState::Fetched)
            .at(Some(Duration::from_secs(1))),
        CrawlPage::new("a", "/guides", 1)
            .parent(Some("r".into()))
            .state(CrawlPageState::Fetched)
            .at(Some(Duration::from_secs(2))),
        CrawlPage::new("b", "/faq", 1)
            .parent(Some("r".into()))
            .state(CrawlPageState::Skipped)
            .reason(Some("Blocked by robots.txt".into()))
            .at(Some(Duration::from_secs(3))),
        CrawlPage::new("c", "/out", 1)
            .parent(Some("r".into()))
            .state(CrawlPageState::Skipped)
            .reason(Some("Blocked by robots.txt".into()))
            .at(Some(Duration::from_secs(4))),
        CrawlPage::new("d", "/guides/a", 2).parent(Some("a".into())),
        CrawlPage::new("e", "/guides/b", 2)
            .parent(Some("a".into()))
            .state(CrawlPageState::Fetching),
    ]
}

#[test]
fn crawl_progress_counts_depths_and_groups_skips_by_reason() {
    let mut s = mount_sized(900, 900, || {
        crawl_progress(
            CrawlProgressProps::default()
                .root("docs.test".into())
                .pages(crawl_pages()),
        )
    });
    assert!(shows(&s, "Crawling"));
    assert_eq!(count(&s, "crawl-progress-depth"), 3, "start plus two rings");
    assert!(shows(&s, "1 / 1") && shows(&s, "1 / 3") && shows(&s, "0 / 2"));
    assert!(shows(&s, "Why pages were skipped"));
    assert!(shows(&s, "Blocked by robots.txt"));
    let map = with_role(&mut s, "Image");
    assert_eq!(
        map.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Crawl map, 33% fetched, 2 depths")
    );
    // The log: fetching first, then the latest change, each line naming its state.
    let lines: Vec<String> = heard(&mut s)
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Fetching ") || l.starts_with("Skipped ") || l.starts_with("Fetched "))
        .collect();
    assert_eq!(
        lines.first().map(String::as_str),
        Some("Fetching /guides/b"),
        "lines: {lines:?}"
    );
    assert_eq!(
        lines.get(1).map(String::as_str),
        Some("Skipped /out, Blocked by robots.txt")
    );
}

#[test]
fn crawl_progress_counts_pages_deeper_than_max_depth_in_the_total() {
    let mut s = mount_sized(900, 900, || {
        crawl_progress(
            CrawlProgressProps::default()
                .root("docs.test".into())
                .pages(crawl_pages())
                .max_depth(Some(1)),
        )
    });
    let map = with_role(&mut s, "Image");
    assert_eq!(
        map.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Crawl map, 33% fetched, 1 depth"),
        "2 of 6 pages fetched, the two at depth 2 included"
    );
    assert!(
        shows(&s, "1 / 5"),
        "the outer ring counts the deeper pages: {:?}",
        texts(&s)
    );
}

#[test]
fn crawl_progress_log_is_quiet_while_crawling_and_speaks_once_paused() {
    let slot: Slot<CrawlStatus> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 900, move || {
        let status = keep(&kept, || CrawlStatus::Crawling);
        crawl_progress(move || CrawlProgressProps::default().pages(crawl_pages()).status(status.get()))
    });
    assert_eq!(live_of(&mut s, "Log").as_deref(), Some("Some(Off)"));
    put(&mut s, &slot, CrawlStatus::Paused);
    assert_eq!(live_of(&mut s, "Log").as_deref(), Some("Some(Polite)"));
    assert!(shows(&s, "Paused"));
}

#[test]
fn crawl_progress_controls_follow_status_and_call_the_live_handler() {
    let paused = Rc::new(Cell::new(0));
    let stopped = Rc::new(Cell::new(0));
    let (p, q) = (paused.clone(), stopped.clone());
    let slot: Slot<CrawlStatus> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 900, move || {
        let status = keep(&kept, || CrawlStatus::Crawling);
        crawl_progress(move || {
            let (p, q) = (p.clone(), q.clone());
            CrawlProgressProps::default()
                .pages(crawl_pages())
                .status(status.get())
                .on_pause(move || p.set(p.get() + 1))
                .on_resume(|| {})
                .on_stop(move || q.set(q.get() + 1))
        })
    });
    // Tab reaches pause, then stop, then the log.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(paused.get(), 1);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(stopped.get(), 1);
    put(&mut s, &slot, CrawlStatus::Paused);
    assert!(!has(&s, "crawl-progress-pause") && has(&s, "crawl-progress-resume"));
    put(&mut s, &slot, CrawlStatus::Done);
    assert!(!has(&s, "crawl-progress-resume") && !has(&s, "crawl-progress-stop"));
    assert!(shows(&s, "Crawl finished"));
}

#[test]
fn crawl_progress_retries_an_unreachable_site() {
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let mut s = mount_sized(900, 900, move || {
        crawl_progress(
            CrawlProgressProps::default()
                .pages(vec![
                    CrawlPage::new("r", "/", 0)
                        .state(CrawlPageState::Failed)
                        .reason(Some("DNS".into())),
                ])
                .status(CrawlStatus::Error)
                .error(Some("Check the address".into()))
                .on_retry(move || seen.set(seen.get() + 1)),
        )
    });
    assert!(shows(&s, "Crawl stopped") && shows(&s, "Check the address"));
    click(&mut s, "crawl-progress-retry");
    assert_eq!(calls.get(), 1);
}

#[test]
fn crawl_progress_log_keeps_its_limit_and_shows_waiting_when_empty() {
    let s = mount_sized(900, 900, || {
        crawl_progress(
            CrawlProgressProps::default()
                .pages(vec![CrawlPage::new("r", "/", 0)])
                .max_depth(Some(3)),
        )
    });
    assert!(shows(&s, "Waiting for the first page."));
    assert_eq!(count(&s, "crawl-progress-depth"), 4);
    let many: Vec<CrawlPage> = (0..500)
        .map(|i| CrawlPage::new(format!("p{i}"), format!("/p{i}"), 1).state(CrawlPageState::Fetched))
        .collect();
    let s = mount_sized(900, 900, move || {
        crawl_progress(CrawlProgressProps::default().pages(many).log_limit(200))
    });
    // 200 lines are kept; the window builds a bounded slice of them (gui sizes the first window by its 600 px
    // estimate plus overscan, not by the 8-line fit; filed), never all 200.
    let lines = count(&s, "crawl-progress-line");
    assert!(
        lines > 0 && lines <= 64,
        "the log builds only the lines in view, built {lines}"
    );
    assert!(!shows(&s, "Waiting for the first page."));
}

// --- corpus manager ----------------------------------------------------------------------------------------------

const DAY: u64 = 86_400;

fn corpus_groups() -> Vec<CorpusGroup> {
    vec![
        CorpusGroup::new("r", "Field research").members(Some(9)),
        CorpusGroup::new("o", "Night operations").members(Some(24)),
    ]
}

fn corpus() -> Vec<CorpusCollection> {
    let now = Duration::from_secs(30 * DAY);
    vec![
        CorpusCollection::new("a", "Research")
            .documents(1_284)
            .size(2_400_000_000)
            .indexed_at(Some(now.saturating_sub(Duration::from_secs(7_200))))
            .access(vec![CorpusGrant::new("r", CorpusAccessLevel::Owner)]),
        CorpusCollection::new("b", "Handbook")
            .documents(10)
            .indexed_at(Some(now.saturating_sub(Duration::from_secs(11 * DAY))))
            .access(vec![CorpusGrant::new("o", CorpusAccessLevel::View)]),
        CorpusCollection::new("c", "Contracts").documents(1),
    ]
}

#[test]
fn corpus_manager_marks_stale_failed_and_private_in_words() {
    let mut s = mount_sized(900, 700, || {
        corpus_manager(
            CorpusManagerProps::default()
                .collections(corpus())
                .groups(corpus_groups())
                .now(Some(Duration::from_secs(30 * DAY))),
        )
    });
    assert!(shows(&s, "Indexed 2 h ago") && shows(&s, "Indexed 11 d ago"));
    assert_eq!(
        count(&s, "corpus-manager-stale"),
        1,
        "only the handbook ran out of its window"
    );
    assert!(shows(&s, "Stale"));
    assert_eq!(count(&s, "corpus-manager-private"), 1);
    assert!(shows(&s, "3 collections, 1,295 documents, 2.4 GB"));
    let toggles: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter(|h| h.label.as_deref().is_some_and(|l| l.starts_with("Manage access")))
        .collect();
    assert_eq!(toggles.len(), 3);
    assert_eq!(
        toggles.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Manage access to Research, 1 group")
    );
    assert_eq!(
        toggles.get(2).and_then(|h| h.label.clone()).as_deref(),
        Some("Manage access to Contracts, private")
    );
    assert!(!has(&s, "corpus-manager-reindex"), "no Reindex without a handler");
}

#[test]
fn corpus_manager_opens_access_by_key_and_reports_each_edit() {
    let edits: Edits = Rc::new(RefCell::new(Vec::new()));
    let seen = edits.clone();
    let mut s = mount_sized(900, 700, move || {
        corpus_manager(
            CorpusManagerProps::default()
                .collections(corpus())
                .groups(corpus_groups())
                .now(Some(Duration::from_secs(30 * DAY)))
                .on_access_change(move |id, access| seen.borrow_mut().push((id, access))),
        )
    });
    assert!(!has(&s, "corpus-manager-editor"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "corpus-manager-editor"));
    assert_eq!(
        with_role(&mut s, "Button").first().and_then(|h| h.expanded),
        Some(true),
        "the disclosure says it is open"
    );
    assert!(shows(&s, "Field research") && shows(&s, "9 people"));
    // Tab moves to the level select; an arrow changes the level.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowUp);
    click(&mut s, "corpus-manager-remove");
    let got = edits.borrow().clone();
    assert_eq!(
        got.last(),
        Some(&("a".to_owned(), Vec::new())),
        "remove reports the list without the group"
    );
    assert!(
        got.first()
            .is_some_and(|(id, a)| id == "a" && a.first().is_some_and(|g| g.level == CorpusAccessLevel::Edit)),
        "the arrow moved Owner to Can edit: {got:?}"
    );
    press(&mut s, NamedKey::Space);
    assert!(has(&s, "corpus-manager-editor"), "remove kept the list open");
}

#[test]
fn corpus_manager_reports_reindex_once_until_the_state_changes() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let slot: Slot<Vec<CorpusCollection>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let list = keep(&kept, || vec![corpus().remove(1)]);
        corpus_manager(move || {
            let seen = seen.clone();
            CorpusManagerProps::default()
                .collections(list.get())
                .now(Some(Duration::from_secs(30 * DAY)))
                .on_reindex(move |id| seen.borrow_mut().push(id))
        })
    });
    click(&mut s, "corpus-manager-reindex");
    click(&mut s, "corpus-manager-reindex");
    assert_eq!(calls.borrow().as_slice(), ["b"]);
    put(
        &mut s,
        &slot,
        vec![corpus().remove(1).state(CorpusIndexState::Indexing).progress(Some(40))],
    );
    assert!(!has(&s, "corpus-manager-reindex") && shows(&s, "Reindexing 40%"));
    let bar = with_role(&mut s, "ProgressIndicator");
    assert_eq!(
        bar.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Reindexing Handbook")
    );
    put(
        &mut s,
        &slot,
        vec![
            corpus()
                .remove(1)
                .state(CorpusIndexState::Failed)
                .error(Some("Token ran out".into())),
        ],
    );
    assert!(shows(&s, "Index failed") && shows(&s, "Token ran out"));
    click(&mut s, "corpus-manager-reindex");
    assert_eq!(calls.borrow().len(), 2);
}

#[test]
fn corpus_manager_follows_a_controlled_editor_and_props_that_change_while_mounted() {
    let slot: Slot<Option<String>> = Rc::new(OnceCell::new());
    let names: Slot<bool> = Rc::new(OnceCell::new());
    let (kept, kept_names) = (slot.clone(), names.clone());
    let mut s = mount_sized(900, 700, move || {
        let open = keep(&kept, || None);
        let renamed = keep(&kept_names, || false);
        corpus_manager(move || {
            let mut list = corpus();
            if renamed.get()
                && let Some(c) = list.first_mut()
            {
                c.name = "Renamed".into();
            }
            CorpusManagerProps::default().collections(list).groups(corpus_groups())
        })
        .editing(open)
    });
    put(&mut s, &slot, Some("b".into()));
    assert!(has(&s, "corpus-manager-editor") && shows(&s, "Night operations"));
    assert_eq!(
        count(&s, "corpus-manager-level-text"),
        1,
        "read only shows the level in words"
    );
    put(&mut s, &names, true);
    assert!(
        shows(&s, "Renamed") && has(&s, "corpus-manager-editor"),
        "a rename keeps the open list"
    );
}

// --- ingestion pipeline ------------------------------------------------------------------------------------------

fn job() -> Vec<IngestionFile> {
    vec![
        IngestionFile::new("a", "policy.pdf", 2_000_000)
            .status(IngestionStatus::Running)
            .stage(Some(IngestionStage::Embed))
            .progress(Some(0.5))
            .pages(Some(10))
            .chunks(Some(40))
            .embedded(Some(20))
            .durations(vec![(IngestionStage::Parse, Duration::from_millis(2_100))]),
        IngestionFile::new("b", "scan.pdf", 1_000_000)
            .status(IngestionStatus::Failed)
            .stage(Some(IngestionStage::Parse))
            .error(Some("Turn on OCR.".into())),
        IngestionFile::new("c", "notes.md", 1_000),
    ]
}

#[test]
fn ingestion_pipeline_rail_sums_stages_and_tracks_name_their_stage() {
    let mut s = mount_sized(900, 800, || {
        ingestion_pipeline(
            IngestionPipelineProps::default()
                .files(job())
                .collection(Some("handbook".into()))
                .model(Some("embed-1".into())),
        )
    });
    assert!(shows(&s, "Indexing 3 files") && shows(&s, "into handbook · embed-1"));
    let stages: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(stages.contains(&"Upload, 2 of 3 files".to_owned()), "{stages:?}");
    assert!(stages.contains(&"Chunk, 1 of 3 files".to_owned()));
    assert!(stages.contains(&"Embed, 0 of 3 files".to_owned()));
    assert!(shows(&s, "1 failed"), "the parse stage counts its failure");
    let tracks: Vec<String> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(tracks.first().map(String::as_str), Some("Stage 4 of 5, Embed, 50%"));
    assert!(shows(&s, "Embedding · 20 of 40 vectors") && shows(&s, "Queued"));
    assert!(shows(&s, "Parse failed. ") && shows(&s, "Turn on OCR."));
}

#[test]
fn ingestion_pipeline_opens_stage_details_by_key() {
    let mut s = mount_sized(900, 800, || {
        ingestion_pipeline(IngestionPipelineProps::default().files(job()))
    });
    assert!(!has(&s, "ingestion-pipeline-details"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "ingestion-pipeline-details"), 1);
    assert!(shows(&s, "10 pages · 2.1s"), "{:?}", texts(&s));
    press(&mut s, NamedKey::Space);
    assert!(!has(&s, "ingestion-pipeline-details"));
}

#[test]
fn ingestion_pipeline_reports_retry_and_cancel_once_per_status() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let slot: Slot<Vec<IngestionFile>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 800, move || {
        let files = keep(&kept, job);
        let (r, k) = (seen.clone(), seen);
        ingestion_pipeline(move || {
            let (r, k) = (r.clone(), k.clone());
            IngestionPipelineProps::default()
                .files(files.get())
                .on_retry(move |id| r.borrow_mut().push(format!("retry {id}")))
                .on_cancel(move |id| k.borrow_mut().push(format!("cancel {id}")))
        })
    });
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"Retry scan.pdf".to_owned()) && names.contains(&"Cancel policy.pdf".to_owned()));
    click(&mut s, "ingestion-pipeline-retry");
    click(&mut s, "ingestion-pipeline-retry");
    click(&mut s, "ingestion-pipeline-cancel");
    click(&mut s, "ingestion-pipeline-cancel");
    assert_eq!(calls.borrow().as_slice(), ["retry b", "cancel a"]);
    let mut next = job();
    if let Some(b) = next.get_mut(1) {
        b.status = IngestionStatus::Canceled;
    }
    put(&mut s, &slot, next);
    click(&mut s, "ingestion-pipeline-retry");
    assert_eq!(calls.borrow().len(), 3, "a new status allows a new retry");
}

#[test]
fn ingestion_pipeline_reports_retry_all_and_cancel_all_once_per_status() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let slot: Slot<Vec<IngestionFile>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 800, move || {
        let files = keep(&kept, job);
        let (r, k) = (seen.clone(), seen.clone());
        ingestion_pipeline(move || {
            let (r, k) = (r.clone(), k.clone());
            IngestionPipelineProps::default()
                .files(files.get())
                .on_retry_all(move || r.borrow_mut().push("retry all"))
                .on_cancel_all(move || k.borrow_mut().push("cancel all"))
        })
    });
    click(&mut s, "ingestion-pipeline-retry-all");
    click(&mut s, "ingestion-pipeline-retry-all");
    click(&mut s, "ingestion-pipeline-cancel-all");
    click(&mut s, "ingestion-pipeline-cancel-all");
    assert_eq!(calls.borrow().as_slice(), ["retry all", "cancel all"]);
    let mut next = job();
    if let Some(a) = next.first_mut() {
        a.status = IngestionStatus::Queued;
    }
    put(&mut s, &slot, next);
    click(&mut s, "ingestion-pipeline-cancel-all");
    assert_eq!(calls.borrow().len(), 3, "a new status allows a new cancel all");
}

#[test]
fn ingestion_pipeline_announces_failures_and_the_finish_never_progress() {
    let slot: Slot<Vec<IngestionFile>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 800, move || {
        let files = keep(&kept, job);
        ingestion_pipeline(move || IngestionPipelineProps::default().files(files.get()))
    });
    assert_eq!(
        text_in(&s, "ingestion-pipeline-announce").as_deref(),
        Some("scan.pdf failed at Parse")
    );
    let mut more = job();
    if let Some(a) = more.first_mut() {
        a.progress = Some(0.9);
    }
    put(&mut s, &slot, more);
    assert_eq!(
        text_in(&s, "ingestion-pipeline-announce").as_deref(),
        Some("scan.pdf failed at Parse")
    );
    let done: Vec<IngestionFile> = job()
        .into_iter()
        .map(|f| {
            if f.id == "b" {
                f
            } else {
                f.status(IngestionStatus::Done)
            }
        })
        .collect();
    put(&mut s, &slot, done);
    assert_eq!(
        text_in(&s, "ingestion-pipeline-announce").as_deref(),
        Some("scan.pdf failed at Parse. Ingestion finished")
    );
    assert!(shows(&s, "Indexed 3 files"));
}

#[test]
fn ingestion_pipeline_pause_follows_the_paused_prop_and_empty_offers_add() {
    let slot: Slot<bool> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let heard_pause = Rc::new(RefCell::new(Vec::new()));
    let seen = heard_pause.clone();
    let mut s = mount_sized(900, 800, move || {
        let paused = keep(&kept, || false);
        ingestion_pipeline(move || {
            let seen = seen.clone();
            IngestionPipelineProps::default()
                .files(job())
                .paused(paused.get())
                .on_paused_change(move |p| seen.borrow_mut().push(p))
        })
    });
    assert!(shows(&s, "Pause"));
    click(&mut s, "ingestion-pipeline-pause");
    assert_eq!(heard_pause.borrow().as_slice(), [true]);
    put(&mut s, &slot, true);
    assert!(shows(&s, "Resume") && shows(&s, "Paused"));
    let added = Rc::new(Cell::new(0));
    let a = added.clone();
    let mut s =
        mount(move || ingestion_pipeline(IngestionPipelineProps::default().on_add_files(move || a.set(a.get() + 1))));
    click(&mut s, "ingestion-pipeline-add");
    assert_eq!(added.get(), 1);
}

// --- file library ------------------------------------------------------------------------------------------------

fn library() -> Vec<LibraryFile> {
    vec![
        LibraryFile::new("1", "quarterly-research-readout-night-routes.pdf", 4_200_000).chats(38),
        LibraryFile::new("2", "ridership.xlsx", 812_000).kind(Some("Sheet".into())),
        LibraryFile::new("3", "scan.pdf", 1_000)
            .state(LibraryFileState::Failed)
            .error(Some("Turn on OCR, then reindex.".into())),
    ]
}

#[test]
fn file_library_names_keep_the_extension_and_say_index_state_in_words() {
    let mut s = mount_sized(900, 700, || file_library(FileLibraryProps::default().files(library())));
    assert!(shows(&s, "3 files, 5.0 MB, 2 indexed"), "{:?}", texts(&s));
    assert!(
        texts(&s).iter().any(|t| t.ends_with(".pdf") && t.contains('…')),
        "cut in the middle"
    );
    assert!(shows(&s, "4.2 MB · Cited in 38 chats") && shows(&s, "Failed"));
    let boxes: Vec<String> = with_role(&mut s, "CheckBox")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(boxes.first().map(String::as_str), Some("Select all"));
    assert!(
        boxes.contains(&"ridership.xlsx".to_owned()),
        "each box is named with its file"
    );
}

#[test]
fn file_library_selection_swaps_the_toolbar_and_reports_bulk_actions() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let mut s = mount_sized(900, 700, move || {
        file_library(
            FileLibraryProps::default()
                .files(library())
                .on_action(move |a, ids| seen.borrow_mut().push((a, ids))),
        )
    });
    assert!(has(&s, "file-library-view") && !has(&s, "file-library-bulk"));
    click(&mut s, "file-library-check");
    assert!(shows(&s, "1 selected") && has(&s, "file-library-bulk") && !has(&s, "file-library-view"));
    let all = with_role(&mut s, "CheckBox");
    assert!(all.first().is_some_and(|h| h.label.as_deref() == Some("Select all")));
    click(&mut s, "file-library-bulk-action");
    assert_eq!(
        calls.borrow().first(),
        Some(&(LibraryAction::Reindex, vec!["1".to_owned()]))
    );
    click(&mut s, "file-library-all");
    assert!(shows(&s, "3 selected"));
    click(&mut s, "file-library-clear");
    assert!(!has(&s, "file-library-bulk"));
}

#[test]
fn file_library_reports_a_bulk_action_once_per_id_set() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let mut s = mount_sized(900, 700, move || {
        file_library(
            FileLibraryProps::default()
                .files(library())
                .on_action(move |a, ids| seen.borrow_mut().push((a, ids))),
        )
    });
    click(&mut s, "file-library-check");
    click(&mut s, "file-library-bulk-action");
    click(&mut s, "file-library-bulk-action");
    assert_eq!(calls.borrow().len(), 1, "a double press reports once");
    click(&mut s, "file-library-all");
    click(&mut s, "file-library-bulk-action");
    assert_eq!(calls.borrow().len(), 2, "another id set reports again");
}

#[test]
fn file_library_drawer_opened_by_the_app_takes_focus_and_closes_by_escape() {
    let slot: Slot<Option<String>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let open = keep(&kept, || None);
        file_library(FileLibraryProps::default().files(library()))
            .default_view(LibraryView::List)
            .open_id(open)
    });
    press(&mut s, NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Select all"));
    put(&mut s, &slot, Some("3".into()));
    assert!(has(&s, "file-library-drawer"));
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("scan.pdf"),
        "the drawer has focus"
    );
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "file-library-drawer"));
}

#[test]
fn file_library_opens_a_file_by_enter_and_closes_it_by_escape() {
    let mut s = mount_sized(900, 700, || {
        file_library(FileLibraryProps::default().files(library())).default_view(LibraryView::List)
    });
    assert!(!has(&s, "file-library-drawer"));
    // Tab: select all, the view switch (one stop), the first file's box, then its name.
    let mut seen = Vec::new();
    for _ in 0..3 {
        press(&mut s, NamedKey::Tab);
        seen.push(focused_label(&mut s).unwrap_or_default());
    }
    assert_eq!(
        seen,
        ["Select all", "List", "quarterly-research-readout-night-routes.pdf"]
    );
    press(&mut s, NamedKey::Space);
    assert!(shows(&s, "1 selected"), "Space toggles the focused box");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "file-library-drawer"));
    let dialogs = with_role(&mut s, "Dialog");
    assert_eq!(
        dialogs.first().and_then(|h| h.label.clone()).as_deref(),
        Some("quarterly-research-readout-night-routes.pdf")
    );
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "file-library-drawer"));
}

#[test]
fn file_library_view_switches_by_arrow_and_follows_files_its_props_change() {
    let slot: Slot<Vec<LibraryFile>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let files = keep(&kept, library);
        file_library(move || FileLibraryProps::default().files(files.get()))
            .default_selected(vec!["3".into()])
            .default_open_id(Some("3".into()))
    });
    assert!(has(&s, "file-library-card") && has(&s, "file-library-drawer"));
    assert!(shows(&s, "Turn on OCR, then reindex."));
    put(&mut s, &slot, library().into_iter().take(2).collect());
    assert!(!has(&s, "file-library-drawer"), "the open file left the data");
    assert!(!shows(&s, "1 selected"), "its selection went with it");
    click(&mut s, "file-library-view-option");
    press(&mut s, NamedKey::ArrowRight);
    assert!(has(&s, "file-library-row") && !has(&s, "file-library-card"));
}

#[test]
fn file_library_windows_a_large_library_and_disabled_is_read_only() {
    let many: Vec<LibraryFile> = (0..2_000)
        .map(|i| LibraryFile::new(format!("f{i}"), format!("file-{i}.pdf"), 10))
        .collect();
    let s = mount_sized(900, 700, move || {
        file_library(FileLibraryProps::default().files(many).max_height(400.0)).default_view(LibraryView::List)
    });
    assert!(count(&s, "file-library-row") < 40, "only the rows in view are built");
    let s = mount_sized(900, 700, || {
        file_library(
            FileLibraryProps::default()
                .files(library())
                .disabled(true)
                .on_action(|_, _| {}),
        )
    });
    assert!(!has(&s, "file-library-check") && !has(&s, "file-library-all"));
}

// --- chunk inspector ---------------------------------------------------------------------------------------------

const DOC: &str = "Alpha beta gamma delta.\n\nEpsilon zeta eta theta iota.\n\nKappa lambda mu.";

fn doc_chunks() -> Vec<Chunk> {
    vec![
        Chunk::new("a", 0, 23).tokens(Some(6)),
        Chunk::new("b", 18, 53).tokens(Some(40)),
        Chunk::new("c", 50, 70),
    ]
}

fn inspector(props: ChunkInspectorProps) -> ChunkInspectorProps {
    props
        .document(ChunkDocument::new("Greek", DOC).source(Some("docs/greek.md".into())))
        .chunks(doc_chunks())
}

#[test]
fn chunk_inspector_ruler_names_every_chunk_and_flags_the_limit_in_words() {
    let mut s = mount_sized(900, 700, || {
        chunk_inspector(inspector(ChunkInspectorProps::default().token_limit(Some(20))))
    });
    let ticks: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Chunk "))
        .collect();
    assert_eq!(
        ticks,
        [
            "Chunk 1, 6 tokens",
            "Chunk 2, 40 tokens, over the limit",
            "Chunk 3, 5 tokens"
        ]
    );
    assert!(shows(&s, "3 chunks · 17 avg tokens · 11% overlap"), "{:?}", texts(&s));
    assert!(has(&s, "chunk-inspector-none"), "nothing selected yet");
}

#[test]
fn chunk_inspector_arrows_on_the_ruler_select_and_report_chunks() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let seen = heard.clone();
    let mut s = mount_sized(900, 700, move || {
        chunk_inspector(inspector(ChunkInspectorProps::default().token_limit(Some(20))))
            .on_selected_change(move |id| seen.borrow_mut().push(id))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "chunk-inspector-title").as_deref(), Some("Chunk 2"));
    assert!(has(&s, "chunk-inspector-over"), "over the limit in words");
    press(&mut s, NamedKey::End);
    assert_eq!(text_in(&s, "chunk-inspector-title").as_deref(), Some("Chunk 3"));
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "chunk-inspector-title").as_deref(), Some("Chunk 1"));
    assert_eq!(
        heard.borrow().as_slice(),
        [Some("b".to_owned()), Some("c".to_owned()), Some("a".to_owned())]
    );
    assert!(shows(&s, "5 with chunk 2"), "overlap with its neighbor in characters");
}

#[test]
fn chunk_inspector_neighbor_in_this_document_jumps_to_its_chunk() {
    let mut s = mount_sized(900, 700, || {
        chunk_inspector(inspector(ChunkInspectorProps::default().neighbors(vec![
            ChunkNeighbor::new("n1", 840, "Kappa lambda").chunk_id(Some("c".into())),
            ChunkNeighbor::new("n2", 700, "Elsewhere").source(Some("other.md".into())),
        ])))
        .default_selected_id(Some("a".into()))
    });
    assert!(shows(&s, "0.84") && shows(&s, "other.md") && shows(&s, "This document"));
    click(&mut s, "chunk-inspector-neighbor");
    assert_eq!(text_in(&s, "chunk-inspector-title").as_deref(), Some("Chunk 3"));
}

#[test]
fn chunk_inspector_states_and_props_that_change_while_mounted() {
    let retried = Rc::new(Cell::new(0));
    let r = retried.clone();
    let slot: Slot<bool> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let failing = keep(&kept, || true);
        chunk_inspector(move || {
            let r = r.clone();
            let p = inspector(ChunkInspectorProps::default()).on_retry_neighbors(move || r.set(r.get() + 1));
            if failing.get() {
                p.neighbors_error(Some("Store timed out".into()))
            } else {
                p.neighbors_loading(true)
            }
        })
        .default_selected_id(Some("b".into()))
    });
    assert!(shows(&s, "Store timed out"));
    click(&mut s, "chunk-inspector-neighbors-retry");
    assert_eq!(retried.get(), 1);
    put(&mut s, &slot, false);
    assert!(has(&s, "chunk-inspector-neighbors-loading") && !shows(&s, "Store timed out"));
    let s = mount(|| chunk_inspector(ChunkInspectorProps::default().loading(true)));
    assert!(has(&s, "chunk-inspector-loading"));
    let s = mount(|| chunk_inspector(ChunkInspectorProps::default().document(ChunkDocument::new("Empty", "text"))));
    assert!(has(&s, "chunk-inspector-empty"));
}

// --- chunking config ---------------------------------------------------------------------------------------------

const SAMPLE: &str = "# Refunds\n\nAsk within thirty days. Keep the receipt. Cards are refunded in five days.\n\nCash is refunded at once.";

#[test]
fn chunking_config_strategies_reorder_while_mounted_and_arrows_follow_the_new_order() {
    let slot: Slot<Vec<ChunkingStrategyOption>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(1_000, 800, move || {
        let strategies = keep(&kept, ChunkingStrategyOption::defaults);
        chunking_config(move || {
            ChunkingConfigProps::default()
                .sample(ChunkingSample::new("refunds.md", SAMPLE))
                .strategies(strategies.get())
        })
    });
    let mut reversed = ChunkingStrategyOption::defaults();
    reversed.reverse();
    put(&mut s, &slot, reversed);
    let names: Vec<String> = with_role(&mut s, "RadioButton")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(names, ["Fixed", "By heading", "Sentence", "Recursive"]);
    // Recursive is checked and now last: ArrowDown wraps to Fixed, then on to By heading, ArrowUp comes back.
    press(&mut s, NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Recursive"));
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Fixed"));
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(focused_label(&mut s).as_deref(), Some("By heading"));
    press(&mut s, NamedKey::ArrowUp);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Fixed"));
}

#[test]
fn chunking_config_reports_apply_once_until_the_value_or_applied_value_changes() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let mut s = mount_sized(1_000, 800, move || {
        chunking_config(
            ChunkingConfigProps::default()
                .sample(ChunkingSample::new("refunds.md", SAMPLE))
                .applied_value(Some(ChunkingValue::new(ChunkingStrategy::Fixed, 128, 0)))
                .on_apply(move |v| seen.borrow_mut().push(v)),
        )
    });
    click(&mut s, "chunking-config-apply");
    click(&mut s, "chunking-config-apply");
    assert_eq!(calls.borrow().len(), 1, "a double press applies once");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    click(&mut s, "chunking-config-apply");
    assert_eq!(calls.borrow().len(), 2, "a new value applies again");
    assert_eq!(
        calls.borrow().last().map(|v| v.strategy),
        Some(ChunkingStrategy::Sentence)
    );
}
