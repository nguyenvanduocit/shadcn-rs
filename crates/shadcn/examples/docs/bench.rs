//! `docs --bench`: how fast each page draws and whether it gives back what
//! it takes, judged against a frame budget.
//!
//! Each page runs in a measuring scenario at the shots' size and scale:
//! - **script**: every frame its script draws, cold caches included;
//! - **steady**: [`ROUNDS`] rounds of [`Options::frames`] more frames of the
//!   page at rest (before, between and after the walks below), each one a
//!   display refresh after the last: what a frame costs when nothing on the
//!   page changes. At rest it builds nothing, lays out 0 nodes, records 0
//!   chunks and encodes 0 (the instructions it still retires are the passes
//!   that ask whether anything changed, the compositor's apply and compose,
//!   hover, the report and the profile record). `--phases` says where they go;
//! - **walk**: the pointer rests on each pointer target in view (up to
//!   [`TARGETS`]) while motion plays, then leaves and the page comes to rest.
//!   The first walk warms what loads once (a fallback font a tooltip's text
//!   needs) and is reported; a second walk shows the page again what it has
//!   already shown, so after it the caches and heap must hold what they held
//!   after the first, within [`GROWTH`]. A page a walk leaves showing other
//!   nodes than the one before it (a hover that changed its state) is not
//!   judged for growth.
//!
//! A page FAILs when its steady 95th percentile is past the budget or the walk
//! leaves more held than it found. `--json=PATH` writes a line per page for
//! tools; `--baseline=PATH` compares with such a file from an earlier run and
//! names each page whose best round's median moved past the noise ([`NOISE`]),
//! a slower one counting as a FAIL, as does a page that allocates more per
//! frame or has no row in the baseline: the before and after of a change,
//! headless. The best round, not all frames, because a whole round can land
//! on a slower core (Apple silicon's efficiency cores) and double its times. Run it on a release build: a debug build's
//! times say nothing about the app's.
//!
//! Beside time, each round counts retired instructions per frame where the OS
//! lets it ([`gui::instructions`], ADR-0023: the thread on Linux, the process
//! on macOS). When both runs have them, `--baseline` compares the best
//! round's instructions instead of its time, past [`INSTRUCTION_NOISE`]: a
//! core's speed does not move them.

use std::path::PathBuf;
use std::time::Duration;

use gui::heap::Heap;
use gui::inspect::{Footprint, FrameReport, Spread, bytes, ms};
use gui::instructions::Instructions;
use gui::{Bounds, Scenario, ScenarioError};

use crate::verdict::field;
use crate::{Page, selected};

/// The most pointer targets a page's walk rests on; the rest are counted, not walked.
const TARGETS: usize = 24;
/// Frames drawn, 50 ms apart, while the pointer rests on one target: past
/// tw-animate's 150 ms, so what a hover starts plays to its end.
const WALK_FRAMES: u32 = 4;
/// What a second walk may leave held past what the first left.
const GROWTH: u64 = 256 * 1024;
/// Rounds of steady frames; the fastest round's median is what runs compare.
const ROUNDS: usize = 3;
/// One display refresh at 60 Hz: how far apart steady frames are (D070).
const REFRESH: Duration = Duration::from_nanos(16_666_667);
/// Every page, and the most allocations a steady frame's commit may make on
/// it (D080, replacing D072's two-page list): the higher of K4GREEN's two
/// full runs (docs/m10/runs/K4GREEN/r1-bench-all{,-2}.output), plus twice
/// the run-to-run difference where the runs differed (sidebar, terminal,
/// test-results, trace). Kept here, not in the baseline json, so a new
/// baseline cannot raise a cap; a page with no row fails. Caps only go
/// down: a change that lowers a page's commit lowers its row with it. The
/// non-zero ones go to 0 for still pages once the bench tells moving pages
/// from still ones (the K5 issue D080 filed).
const COMMIT_CAPS: &[(&str, u64)] = &[
    ("accordion", 8),
    ("alert", 0),
    ("alert-dialog", 2),
    ("aspect-ratio", 0),
    ("attachment", 2),
    ("avatar", 2),
    ("badge", 0),
    ("breadcrumb", 0),
    ("bubble", 0),
    ("button", 3),
    ("button-group", 12),
    ("calendar", 351),
    ("card", 0),
    ("carousel", 135),
    ("chart", 202),
    ("chat", 1),
    ("checkbox", 2),
    ("code-block", 771),
    ("collapsible", 0),
    ("combobox", 10),
    ("command", 124),
    ("context-menu", 0),
    ("dialog", 8),
    ("drawer", 143),
    ("dropdown-menu", 7),
    ("empty", 0),
    ("field", 0),
    ("file-tree", 0),
    ("form", 103),
    ("form_formisch", 3),
    ("form_stepper", 0),
    ("form_tanstack", 3),
    ("form_vee", 3),
    ("hover-card", 0),
    ("input", 110),
    ("input-group", 124),
    ("input-otp", 0),
    ("item", 0),
    ("kbd", 4),
    ("label", 0),
    ("marker", 3),
    ("menubar", 8),
    ("message", 0),
    ("message-scroller", 24),
    ("native-select", 1),
    ("navigation-menu", 7),
    ("number-field", 111),
    ("pagination", 2),
    ("pin-input", 0),
    ("plan", 1),
    ("popover", 2),
    ("progress", 0),
    ("prompt-input", 117),
    ("questionnaire", 11),
    ("radio-group", 1),
    ("range-calendar", 1),
    ("reasoning", 0),
    ("resizable", 0),
    ("scroll-area", 0),
    ("scroll-fade", 2),
    ("select", 10),
    ("separator", 0),
    ("sheet", 8),
    ("shimmer", 0),
    ("sidebar", 41),
    ("skeleton", 9),
    ("slider", 1),
    ("sonner", 7),
    ("spinner", 24),
    ("stack-trace", 0),
    ("stepper", 2),
    ("subagent", 570),
    ("switch", 2),
    ("table", 1),
    ("tabs", 0),
    ("tags-input", 0),
    ("terminal", 540),
    ("test-results", 648),
    ("textarea", 1),
    ("toggle", 0),
    ("toggle-group", 0),
    ("tool", 0),
    ("tooltip", 12),
    ("trace", 44),
    ("typography", 0),
];
/// Uncounted frames before each steady round: the compositor's timeline
/// keeps 250 ms of presented frames, 15 refreshes, and one more (D070).
const WARM_FRAMES: u32 = 16;
/// More times a page that reads slower than the baseline is measured.
const CONFIRM: usize = 2;
/// How far a best round's median may move from the baseline's before it counts:
/// this share of it and this much time, both. Unchanged code moved up to 35%
/// between runs on an Apple silicon Mac mini (a 3.4ms page), so only a change past both is named.
const NOISE: (f64, Duration) = (0.40, Duration::from_millis(1));
/// How far a best round's instructions per frame may move before it counts:
/// this share of the baseline's plus this many. Calibrated on an Apple M4
/// (docs/baseline-2026-11-24.md): three runs of the same tree moved a page's
/// best round by at most 2.7% and 5 601 instructions, so the share is three
/// times the worst and the floor covers the small pages' absolute jitter.
const INSTRUCTION_NOISE: (f64, u64) = (0.08, 3_000);

/// What `--bench` judges by and where it writes.
#[derive(Clone, Debug)]
pub struct Options {
    /// The steady 95th percentile a page must stay within.
    pub budget: Duration,
    /// Frames drawn at rest after the script.
    pub frames: u32,
    /// Where to write a JSON line per page.
    pub json: Option<PathBuf>,
    /// An earlier run's JSON to compare with.
    pub baseline: Option<PathBuf>,
    /// Print where a steady frame's instructions go, by phase, for each
    /// page: one more round of steady frames, each phase counting itself
    /// ([`gui::testing::phase`]). Not part of the page's own numbers.
    pub phases: bool,
}

impl Options {
    /// The options in `args` (`--budget=MS`, `--frames=N`, `--json=PATH`,
    /// `--baseline=PATH`) and the arguments left.
    pub fn parse(args: &[String]) -> Result<(Self, Vec<String>), String> {
        let mut options = Self {
            budget: Duration::from_millis(16),
            frames: 30,
            json: None,
            baseline: None,
            phases: false,
        };
        let mut rest = Vec::new();
        for a in args {
            if a == "--phases" {
                options.phases = true;
            } else if let Some(v) = a.strip_prefix("--budget=") {
                let budget: f64 = v
                    .parse()
                    .map_err(|_| format!("--budget takes milliseconds, not {v:?}"))?;
                options.budget = Duration::try_from_secs_f64(budget / 1000.0).map_err(|e| format!("--budget: {e}"))?;
            } else if let Some(v) = a.strip_prefix("--json=") {
                options.json = Some(PathBuf::from(v));
            } else if let Some(v) = a.strip_prefix("--baseline=") {
                options.baseline = Some(PathBuf::from(v));
            } else if let Some(v) = a.strip_prefix("--frames=") {
                options.frames = v.parse().map_err(|_| format!("--frames takes a count, not {v:?}"))?;
            } else {
                rest.push(a.clone());
            }
        }
        Ok((options, rest))
    }
}

struct StageMedians {
    build: Duration,
    layout: Duration,
    paint: Duration,
}

#[derive(Clone, Copy)]
struct AllocationMedians {
    allocations: usize,
    allocated: u64,
}

/// One page measured.
struct Bench {
    page: &'static str,
    script: Spread,
    script_frames: usize,
    steady: Spread,
    /// The fastest round's median frame.
    best: Duration,
    /// The round with the fewest instructions per frame: that many.
    instructions: Option<u64>,
    /// The steady frames' median per stage.
    stages: StageMedians,
    /// The steady frames' median allocations and bytes allocated.
    allocations: Option<AllocationMedians>,
    /// The most allocations a steady frame's commit made (the compositor's
    /// compose and draw): 0, or the page FAILs (D070).
    commit: Option<u64>,
    rest: Footprint,
    walked: usize,
    targets: usize,
    /// What the first walk left held past the page at rest before it: heap.
    warmed: Option<i128>,
    /// What the second walk left held past the first: images, heap; `None`
    /// when the walks left the page showing different nodes.
    growth: Option<(i128, Option<i128>)>,
}

impl Bench {
    fn over_budget(&self, options: &Options) -> bool {
        self.steady.p95 > options.budget
    }

    fn grew(&self) -> bool {
        let past = |n: i128| n > i128::from(GROWTH);
        self.growth
            .is_some_and(|(images, heap)| past(images) || heap.is_some_and(past))
    }

    /// The most a steady frame's commit may allocate here (D070, D080);
    /// `None` for a page [`COMMIT_CAPS`] has no row for.
    fn commit_cap(&self) -> Option<u64> {
        COMMIT_CAPS
            .iter()
            .find(|(page, _)| *page == self.page)
            .map(|&(_, cap)| cap)
    }

    /// A steady frame's commit allocated past its cap, or the page has no
    /// cap (D070, D080).
    fn commit_allocates(&self) -> bool {
        match self.commit_cap() {
            None => true,
            Some(cap) => self.commit.is_some_and(|n| n > cap),
        }
    }

    fn grade(&self, options: &Options) -> &'static str {
        if self.over_budget(options) || self.grew() || self.commit_allocates() {
            "FAIL"
        } else {
            "PASS"
        }
    }

    /// One JSON object on one line, for tools and `--baseline`.
    fn json(&self, options: &Options) -> String {
        let millis = |d: Duration| format!("{:.3}", d.as_secs_f64() * 1000.0);
        let mut line = format!(
            r#"{{"page":"{}","grade":"{}","steady_p50_ms":{},"steady_p95_ms":{},"best_p50_ms":{},"build_ms":{},"layout_ms":{},"paint_ms":{},"script_p95_ms":{},"nodes":{},"image_bytes":{}"#,
            self.page,
            self.grade(options),
            millis(self.steady.p50),
            millis(self.steady.p95),
            millis(self.best),
            millis(self.stages.build),
            millis(self.stages.layout),
            millis(self.stages.paint),
            millis(self.script.p95),
            self.rest.nodes,
            self.rest.raster_bytes(),
        );
        if let (Some(a), Some(h)) = (self.allocations, self.rest.heap) {
            line.push_str(&format!(
                r#","allocations":{},"allocated_bytes":{},"heap_bytes":{}"#,
                a.allocations, a.allocated, h.live
            ));
        }
        if let Some(n) = self.instructions {
            line.push_str(&format!(r#","best_instructions":{n}"#));
        }
        if let Some(n) = self.commit {
            line.push_str(&format!(r#","commit_allocations":{n}"#));
        }
        if let Some((images, heap)) = self.growth {
            line.push_str(&format!(r#","growth_image_bytes":{images}"#));
            if let Some(heap) = heap {
                line.push_str(&format!(r#","growth_heap_bytes":{heap}"#));
            }
        }
        line.push('}');
        line
    }

    fn line(&self, options: &Options) -> String {
        let grade = self.grade(options);
        let allocations = self.allocations.map_or_else(
            || "heap not counted".to_owned(),
            |h| format!("{} allocations {}/frame", h.allocations, bytes(h.allocated)),
        );
        let allocations = match self.commit {
            Some(n) => {
                let cap = self
                    .commit_cap()
                    .map_or_else(|| "no cap row (D080)".to_owned(), |cap| format!("cap {cap}"));
                format!("{allocations} (commit at most {n}, {cap})")
            }
            None => allocations,
        };
        let heap = self
            .rest
            .heap
            .map_or_else(String::new, |h| format!(", heap {}", bytes(h.live)));
        let again = self.growth.map_or_else(
            || "not judged, the walks left different nodes".to_owned(),
            |(images, heap)| {
                let heap = heap.map_or_else(String::new, |g| format!(", heap {}", signed(g)));
                format!("images {}{heap}", signed(images))
            },
        );
        let warmed = self
            .warmed
            .map_or_else(String::new, |g| format!(" (the first warmed heap {})", signed(g)));
        let instructions = self
            .instructions
            .map_or_else(String::new, |n| format!(" {:.2}M instr", u64_to_f64(n) / 1e6));
        format!(
            "{grade:<5}{:<22} steady p50 {} p95 {} best round {}{instructions} (build {} layout {} paint {})  script p95 {} over {}  {allocations}  holds {} nodes, images {}{heap}  walk {}/{}{warmed}, again: {again}",
            self.page,
            ms(self.steady.p50),
            ms(self.steady.p95),
            ms(self.best),
            ms(self.stages.build),
            ms(self.stages.layout),
            ms(self.stages.paint),
            ms(self.script.p95),
            self.script_frames,
            self.rest.nodes,
            bytes(u64::try_from(self.rest.raster_bytes()).unwrap_or(u64::MAX)),
            self.walked,
            self.targets,
        )
    }
}

#[expect(clippy::as_conversions, reason = "a count shown, f64 holds it closely enough")]
fn u64_to_f64(n: u64) -> f64 {
    n as f64
}

fn signed(n: i128) -> String {
    let size = bytes(u64::try_from(n.unsigned_abs()).unwrap_or(u64::MAX));
    if n < 0 { format!("-{size}") } else { format!("+{size}") }
}

/// The median of `f` over `reports`.
fn median(reports: &[FrameReport], f: impl Fn(&FrameReport) -> Duration) -> Duration {
    Spread::of(reports.iter().map(f)).p50
}

/// Measure every page in `only` (all when empty) and print a line per page
/// and the summary; `Ok(false)` when any FAILs.
pub fn bench(only: &[String], options: &Options) -> Result<bool, ScenarioError> {
    if cfg!(debug_assertions) {
        eprintln!("bench: a debug build; its times say nothing about a release build's");
    }
    if let Some(unknown) = only
        .iter()
        .find(|o| !crate::pages::ALL.iter().any(|p| p.name == o.as_str()))
    {
        return Err(ScenarioError::Io(std::io::Error::other(format!(
            "bench: no page {unknown:?}"
        ))));
    }
    match Instructions::start() {
        Ok(c) => println!("instructions counted: {}", c.scope()),
        Err(why) => println!("instructions not counted: {why}; runs compare by time"),
    }
    let before = match &options.baseline {
        Some(path) => baseline(path)?,
        None => Vec::new(),
    };
    let mut benches = Vec::new();
    for p in selected(only) {
        let mut b = page(p, options)?;
        // A page that reads slower is measured again: a whole run can land on a slower core.
        let was = before.iter().find(|w| w.page == p.name);
        for _ in 0..CONFIRM {
            if was.is_none_or(|was| moved(was, &b) != Some(true)) {
                break;
            }
            let again = page(p, options)?;
            if (again.instructions, again.best) < (b.instructions, b.best) {
                b = again;
            }
        }
        println!("{}", b.line(options));
        benches.push(b);
    }
    if let Some(path) = &options.json {
        let lines: Vec<String> = benches.iter().map(|b| b.json(options)).collect();
        std::fs::write(path, format!("[\n{}\n]\n", lines.join(",\n")))?;
    }
    let slower = match &options.baseline {
        Some(path) => compare(&benches, &before, path, only.is_empty()),
        None => 0,
    };
    let failed = benches
        .iter()
        .filter(|b| b.over_budget(options) || b.grew() || b.commit_allocates())
        .count();
    let p95 = Spread::of(benches.iter().map(|b| b.steady.p95));
    let worst = benches.iter().max_by_key(|b| b.steady.p95).map_or("-", |b| b.page);
    println!(
        "\nbench over {} pages: steady p95 median {}, worst {} ({worst}); {failed} FAIL (budget {} p95, growth past {} after a second walk, a steady commit past its cap); walks rest on at most {TARGETS} targets in view each",
        benches.len(),
        ms(p95.p50),
        ms(p95.max),
        ms(options.budget),
        bytes(GROWTH),
    );
    Ok(failed == 0 && slower == 0)
}

/// One page of an earlier run: its best round's median and instructions, and
/// the allocations and bytes a steady frame made (identical between runs of
/// the same code, so any increase counts).
struct Was {
    page: String,
    best: Duration,
    instructions: Option<u64>,
    allocations: Option<usize>,
    allocated: Option<u64>,
}

/// The best rounds a `--json` file at `path` holds, by page.
fn baseline(path: &std::path::Path) -> Result<Vec<Was>, ScenarioError> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .filter_map(|l| {
            let p50: f64 = field(l, "best_p50_ms")?.parse().ok()?;
            Some(Was {
                page: field(l, "page")?.to_owned(),
                best: Duration::try_from_secs_f64(p50 / 1000.0).ok()?,
                instructions: field(l, "best_instructions").and_then(|n| n.parse().ok()),
                allocations: field(l, "allocations").and_then(|n| n.parse().ok()),
                allocated: field(l, "allocated_bytes").and_then(|n| n.parse().ok()),
            })
        })
        .collect())
}

/// Whether `now` is slower (`Some(true)`) or faster than `was`: by
/// instructions past [`INSTRUCTION_NOISE`] when both counted them, else by
/// time past [`NOISE`].
fn moved(was: &Was, now: &Bench) -> Option<bool> {
    if let (Some(a), Some(b)) = (was.instructions, now.instructions) {
        let allowed = u64_to_f64(a) * INSTRUCTION_NOISE.0 + u64_to_f64(INSTRUCTION_NOISE.1);
        return (u64_to_f64(a.abs_diff(b)) > allowed).then_some(b > a);
    }
    let by = now.best.abs_diff(was.best);
    let share = by.as_secs_f64() / was.best.as_secs_f64().max(1e-9);
    (share > NOISE.0 && by > NOISE.1).then_some(now.best > was.best)
}

/// What `now` allocates per steady frame past `was`: a count, or bytes, that
/// went up. Both are exact between runs of the same code, so no tolerance.
fn allocates_more(was: &Was, now: &Bench) -> Option<String> {
    let heap = now.allocations?;
    let count = was.allocations.filter(|&n| heap.allocations > n);
    let size = was.allocated.filter(|&n| heap.allocated > n);
    (count.is_some() || size.is_some()).then(|| {
        format!(
            "{} -> {} allocations, {} -> {} bytes a frame",
            was.allocations.unwrap_or(heap.allocations),
            heap.allocations,
            was.allocated.unwrap_or(heap.allocated),
            heap.allocated
        )
    })
}

/// Print each page whose best round moved past [`NOISE`] from `before` (read
/// from `path`) or that allocates more, and the count; returns how many got
/// slower, a page `before` has no row for counted among them, and, when `full`
/// (every page was asked for), a page of `before` that was not measured.
fn compare(benches: &[Bench], before: &[Was], path: &std::path::Path, full: bool) -> usize {
    let (mut slower, mut faster, mut compared) = (0_usize, 0_usize, 0_usize);
    println!("\nagainst {}:", path.display());
    if full {
        for w in before.iter().filter(|w| !benches.iter().any(|b| b.page == w.page)) {
            slower = slower.saturating_add(1);
            println!("{:<7}{:<22} is in the baseline but was not measured", "SLOWER", w.page);
        }
    }
    for b in benches {
        let Some(w) = before.iter().find(|w| w.page == b.page) else {
            slower = slower.saturating_add(1);
            println!("{:<7}{:<22} has no row in the baseline: add it", "SLOWER", b.page);
            continue;
        };
        let was = w.best;
        compared = compared.saturating_add(1);
        if let Some(more) = allocates_more(w, b) {
            slower = slower.saturating_add(1);
            println!("{:<7}{:<22} allocates more: {more}", "SLOWER", b.page);
            continue;
        }
        let word = match moved(w, b) {
            None => continue,
            Some(true) => {
                slower = slower.saturating_add(1);
                "SLOWER"
            }
            Some(false) => {
                faster = faster.saturating_add(1);
                "FASTER"
            }
        };
        let share = b.best.abs_diff(was).as_secs_f64() / was.as_secs_f64().max(1e-9);
        let instructions = match (w.instructions, b.instructions) {
            (Some(a), Some(n)) => format!(
                ", instructions {:.2}M -> {:.2}M ({}{:.1}%)",
                u64_to_f64(a) / 1e6,
                u64_to_f64(n) / 1e6,
                if n > a { "+" } else { "-" },
                u64_to_f64(a.abs_diff(n)) / u64_to_f64(a.max(1)) * 100.0
            ),
            _ => String::new(),
        };
        println!(
            "{word:<7}{:<22} best round p50 {} -> {} ({}{:.0}%){instructions}",
            b.page,
            ms(was),
            ms(b.best),
            if b.best > was { "+" } else { "-" },
            share * 100.0
        );
    }
    println!(
        "{compared} pages compared: {slower} SLOWER (each measured up to {CONFIRM} more times, the fastest kept; more allocations or bytes a frame, or no baseline row, count too), {faster} FASTER, the rest within {:.0}% + {} of the instructions or, where not counted, {:.0}% or {} of the time",
        INSTRUCTION_NOISE.0 * 100.0,
        INSTRUCTION_NOISE.1,
        NOISE.0 * 100.0,
        ms(NOISE.1)
    );
    slower
}

fn page(p: &'static Page, options: &Options) -> Result<Bench, ScenarioError> {
    let mut s = Scenario::measuring(p.scenario_root(), 960, 640, 2.0)?;
    (p.script)(&mut s)?;
    let script = s.take_reports();

    s.rest(Duration::from_secs(2))?;
    s.take_reports();
    let mut counter = Instructions::start().ok();
    let mut per_frame = Vec::new();
    let mut rounds = vec![steady_round(&mut s, options.frames, &mut counter, &mut per_frame)?];
    let rest = s.footprint();

    let viewport = s.last().viewport(gui::inspect::OUTSIDE);
    let all = s.last().pointer_targets();
    let targets: Vec<Bounds> = all
        .iter()
        .filter(|b| viewport.contains(b.x + b.width / 2.0, b.y + b.height / 2.0))
        .take(TARGETS)
        .copied()
        .collect();
    walk(&mut s, &targets)?;
    let warm = s.footprint();
    rounds.push(steady_round(&mut s, options.frames, &mut counter, &mut per_frame)?);
    walk(&mut s, &targets)?;
    let after = s.footprint();
    rounds.push(steady_round(&mut s, options.frames, &mut counter, &mut per_frame)?);
    debug_assert_eq!(rounds.len(), ROUNDS);
    if options.phases {
        phase_round(p.name, &mut s, options.frames)?;
    }
    let best = rounds
        .iter()
        .map(|r| median(r, |f| f.timings.total()))
        .min()
        .unwrap_or_default();
    let steady = rounds.concat();

    let heaps: Vec<Heap> = steady.iter().filter_map(|r| r.footprint.heap).collect();
    let allocations = (!heaps.is_empty()).then(|| AllocationMedians {
        allocations: Spread::of(heaps.iter().map(|h| h.allocations)).p50,
        allocated: Spread::of(heaps.iter().map(|h| h.allocated)).p50,
    });
    let raster = |f: &Footprint| i128::try_from(f.raster_bytes()).unwrap_or(i128::MAX);
    let heap_growth = |after: &Footprint, before: &Footprint| {
        after
            .heap
            .zip(before.heap)
            .map(|(a, b)| i128::from(a.live).saturating_sub(i128::from(b.live)))
    };
    Ok(Bench {
        page: p.name,
        script: Spread::of(script.iter().map(|r| r.timings.total())),
        script_frames: script.len(),
        steady: Spread::of(steady.iter().map(|r| r.timings.total())),
        best,
        instructions: per_frame.iter().copied().min(),
        stages: StageMedians {
            build: median(&steady, |r| r.timings.build),
            layout: median(&steady, |r| r.timings.layout),
            paint: median(&steady, |r| r.timings.paint),
        },
        allocations,
        commit: steady
            .iter()
            .filter_map(|r| r.footprint.committed.map(|c| c.allocations))
            .max(),
        rest,
        walked: targets.len(),
        targets: all.len(),
        warmed: heap_growth(&warm, &rest),
        growth: (after.nodes == warm.nodes)
            .then(|| (raster(&after).saturating_sub(raster(&warm)), heap_growth(&after, &warm))),
    })
}

/// `frames` frames of the page as it stands, their reports; the
/// instructions they retired per frame go to `per_frame` when counted.
fn steady_round(
    s: &mut Scenario,
    frames: u32,
    counter: &mut Option<Instructions>,
    per_frame: &mut Vec<u64>,
) -> Result<Vec<FrameReport>, ScenarioError> {
    // At a display's pace (D070): each steady frame one refresh after the
    // last, as on screen, so the compositor's timeline of presented frames
    // keeps what the last 250 ms showed and recycles the rest; a frozen
    // clock would keep every frame (up to 64), each a fresh snapshot. The
    // first frames fill that timeline and are not counted.
    for _ in 0..WARM_FRAMES {
        s.wait(REFRESH);
        s.settle()?;
    }
    s.take_reports();
    let before = counter.as_mut().and_then(Instructions::read);
    for _ in 0..frames {
        s.wait(REFRESH);
        s.settle()?;
    }
    let after = counter.as_mut().and_then(Instructions::read);
    if let (Some(a), Some(b)) = (before, after) {
        per_frame.push(b.saturating_sub(a).checked_div(u64::from(frames)).unwrap_or(0));
    }
    Ok(s.take_reports())
}

/// One more round of `frames` steady frames, each phase of the frame counting
/// its own instructions per frame ([`gui::testing::phase`]): a `PHASES` line
/// of the page, `name`, with `phase instructions` pairs, each a frame's mean
/// less the cost of the counter's own reads. The marked frames are not part
/// of the page's numbers: their reads add instructions of their own.
fn phase_round(name: &str, s: &mut Scenario, frames: u32) -> Result<(), ScenarioError> {
    use gui::testing::phase;
    for _ in 0..WARM_FRAMES {
        s.wait(REFRESH);
        s.settle()?;
    }
    if let Err(why) = phase::arm() {
        println!("phases not counted: {why}");
        return Ok(());
    }
    for _ in 0..frames {
        s.wait(REFRESH);
        s.settle()?;
    }
    let spent = phase::take();
    let per_frame = |n: u64| n.checked_div(u64::from(frames)).unwrap_or(0);
    let mut line = format!("PHASES {name}:");
    for p in &spent.phases {
        line.push_str(&format!(" {} {}", p.name, per_frame(p.instructions)));
    }
    line.push_str(&format!(
        " total {} per_mark {}",
        per_frame(spent.total()),
        spent.per_mark
    ));
    println!("{line}");
    s.take_reports();
    Ok(())
}

/// Rest the pointer on each of `targets` while motion plays, then leave and
/// bring the page back to rest; the reports drawn on the way are dropped.
fn walk(s: &mut Scenario, targets: &[Bounds]) -> Result<(), ScenarioError> {
    s.play_motion();
    for b in targets {
        s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
        s.settle()?;
        for _ in 0..WALK_FRAMES {
            s.wait(Duration::from_millis(50));
            s.settle()?;
        }
        s.take_reports();
    }
    s.leave();
    s.still_motion();
    s.rest(Duration::from_secs(2))?;
    // The caches keep what the last two frames drew: two more frames of the
    // page at rest leave only what it shows.
    s.settle()?;
    s.settle()?;
    s.take_reports();
    Ok(())
}
