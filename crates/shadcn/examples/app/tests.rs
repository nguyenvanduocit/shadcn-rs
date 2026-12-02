//! The app's flows, each a scenario read from the real output: the frame's
//! nodes and their text, never the app's signals. Every scenario runs with
//! the cold check on (each step matches a cold build); `GUI_COLD_CHECK=1`
//! turns it on for the scenarios' own frames as well.

use std::time::Duration;

use gui::inspect::OUTSIDE;
use gui::layout::{Content, FrameNode};
use gui::{Bounds, Modifiers, NamedKey, Scenario};

use crate::data::{Customer, ROWS, customer, money};
use crate::shell::Route;
use crate::{SIZE, shell};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

// ---------------------------------------------------------------- helpers

/// The app in a scenario. Scenarios run side by side: ENGFIX (issue 114) fixed
/// the chunk cold check under parallel tests, so no process-wide lock is needed.
fn scenario() -> Scenario {
    let mut s = Scenario::measuring(shell::app, SIZE.0, SIZE.1, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    s
}

/// ⌘ on macOS, Ctrl elsewhere.
fn primary() -> Modifiers {
    Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

fn settle(s: &mut Scenario) {
    s.settle().expect("settled");
}

fn key(s: &mut Scenario, k: NamedKey) {
    s.press(k, Modifiers::default());
    settle(s);
}

fn type_text(s: &mut Scenario, text: &str) {
    s.type_text(text);
    settle(s);
}

fn click_text(s: &mut Scenario, label: &str) {
    s.click_text(label).unwrap_or_else(|e| panic!("click {label:?}: {e}"));
    settle(s);
}

fn text_of(n: &FrameNode) -> Option<&str> {
    match &n.content {
        Content::Text { content, .. } => Some(content),
        _ => None,
    }
}

/// Whether a visible node shows exactly `label`.
fn shows(s: &Scenario, label: &str) -> bool {
    gui::inspect::find_text(&s.last().nodes, label).is_some()
}

/// Whether a visible node's text holds `part`.
fn shows_part(s: &Scenario, part: &str) -> bool {
    s.last()
        .nodes
        .iter()
        .any(|n| !n.look.invisible && text_of(n).is_some_and(|t| t.contains(part)))
}

/// The text of the first visible node named `name`'s descendants, joined.
fn text_in(s: &Scenario, name: &str) -> String {
    let nodes = &s.last().nodes;
    let Some(at) = nodes.iter().position(|n| n.name == Some(name)) else {
        return String::new();
    };
    nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| !n.look.invisible && within(nodes, *i, at))
        .filter_map(|(_, n)| text_of(n))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether node `i` is node `at` or inside it.
fn within(nodes: &[FrameNode], i: usize, at: usize) -> bool {
    std::iter::successors(Some(i), |&n| nodes.get(n).and_then(|n| n.parent)).any(|n| n == at)
}

fn bounds_of(s: &Scenario, name: &str) -> Bounds {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .map(|n| n.bounds(OUTSIDE))
        .unwrap_or_else(|| panic!("no node named {name:?}"))
}

/// Scroll the page (as a wheel over it does) until the node named `name`
/// is inside the window.
fn reveal(s: &mut Scenario, name: &str) {
    let height = f32::from(u16::try_from(SIZE.1).unwrap_or(u16::MAX));
    for _ in 0..10 {
        let b = bounds_of(s, name);
        let dy = if b.y + b.height > height - 8.0 {
            b.y + b.height - height + 48.0
        } else if b.y < 64.0 {
            b.y - 96.0
        } else {
            return;
        };
        let page = bounds_of(s, "page");
        s.hover(page.x + 8.0, page.y + page.height / 2.0);
        s.wheel(dy);
        settle(s);
    }
}

/// Click the centre of the first node named `name`, scrolled into view.
fn click_named(s: &mut Scenario, name: &str) {
    reveal(s, name);
    let b = bounds_of(s, name);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    settle(s);
}

/// The visible rows of the data table, top to bottom, each its cells' text
/// left to right.
fn table_rows(s: &Scenario) -> Vec<Vec<String>> {
    let nodes = &s.last().nodes;
    let body = bounds_of(s, "data-body");
    let mut rows: Vec<(f32, usize)> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == Some("data-row") && !n.look.invisible)
        .map(|(i, n)| (n.bounds(OUTSIDE).y, i))
        // In view: its top inside the body's box.
        .filter(|&(y, _)| y >= body.y - 1.0 && y < body.y + body.height)
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, at)| {
            let mut cells: Vec<(f32, String)> = nodes
                .iter()
                .enumerate()
                .filter(|(i, n)| !n.look.invisible && within(nodes, *i, at))
                .filter_map(|(_, n)| text_of(n).map(|t| (n.bounds(OUTSIDE).x, t.to_owned())))
                .collect();
            cells.sort_by(|a, b| a.0.total_cmp(&b.0));
            cells.into_iter().map(|(_, t)| t).collect()
        })
        .collect()
}

/// The toggled state of every node of `role`, as assistive technology is
/// told it.
fn toggles(s: &mut Scenario, role: accesskit::Role) -> Vec<accesskit::Toggled> {
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "app", &mut ts);
    tree.nodes
        .iter()
        .filter(|(_, n)| n.role() == role)
        .filter_map(|(_, n)| n.toggled())
        .collect()
}

/// How many data rows are built at all, in view or not.
fn built_rows(s: &Scenario) -> usize {
    s.last().nodes.iter().filter(|n| n.name == Some("data-row")).count()
}

fn go(s: &mut Scenario, route: Route) {
    click_named(s, route.id());
}

/// Counts include dispatch and the following real frame.
#[derive(Default)]
struct Work {
    setups: u64,
    unmounts: u64,
    bindings: u64,
    alloc: u64,
}

impl Work {
    fn step(&mut self, s: &mut Scenario, edit: impl FnOnce(&mut Scenario)) {
        let before = gui::component::stats();
        let (report, heap) = gui::heap::measure(|| {
            edit(s);
            s.frame("edit").expect("frame")
        });
        let after = gui::component::stats();
        self.setups = self
            .setups
            .checked_add(after.setups.checked_sub(before.setups).expect("monotonic setups"))
            .expect("setup count");
        self.unmounts = self
            .unmounts
            .checked_add(after.unmounts.checked_sub(before.unmounts).expect("monotonic unmounts"))
            .expect("unmount count");
        self.bindings = self.bindings.checked_add(report.bindings).expect("binding count");
        self.alloc = self
            .alloc
            .checked_add(heap.expect("counting allocator").allocations)
            .expect("allocation count");
        assert!(!report.setups.contains(&"app-shell"), "shell remounted");
    }

    fn print(&self, case: &str) {
        println!(
            "\nAPP-MEASURE {case}: setups {} unmounts {} bindings {} alloc {}",
            self.setups, self.unmounts, self.bindings, self.alloc
        );
    }
}

fn measure_app(rows: u32, print: bool) -> [u64; 2] {
    let mut s = Scenario::measuring(move || shell::with_customers(rows), SIZE.0, SIZE.1, 1.0).expect("app");
    assert!(s.frame("mount").expect("frame").setups.contains(&"app-shell"));
    let mut nav = Work::default();
    let mut route = |s: &mut Scenario, title| nav.step(s, |s| s.click_text(title).expect("route"));
    route(&mut s, "Form");
    click_named(&mut s, "name");
    let mut typing = Work::default();
    typing.step(&mut s, |s| s.type_text("A"));
    assert!(shows(&s, "A"));
    assert_eq!((typing.setups, typing.unmounts, typing.bindings), (0, 0, 0));
    route(&mut s, "Data");
    let mut sort = Work::default();
    sort.step(&mut s, |s| s.click_text("Name").expect("sort"));
    assert!(shows(&s, "Name ↑"));
    click_named(&mut s, "filter");
    let mut filter = Work::default();
    filter.step(&mut s, |s| s.type_text("Olivia Smith"));
    assert!(built_rows(&s) > 0 && built_rows(&s) < 100);
    let row = table_rows(&s)[0][2].clone();
    let mut dialog = Work::default();
    dialog.step(&mut s, |s| s.click_text(&row).expect("row"));
    assert!(shows(&s, "Close"));
    dialog.step(&mut s, |s| s.press(NamedKey::Escape, Modifiers::default()));
    assert!(!shows(&s, "Close"));
    route(&mut s, "Dashboard");
    assert!(shows(&s, "Revenue"));
    settle(&mut s);
    let mut steady = Work::default();
    steady.step(&mut s, |_| {});
    assert_eq!(steady.bindings, 0);
    let [sort_alloc, filter_alloc] = [sort.alloc, filter.alloc];
    if print {
        for (case, work) in [
            ("navigate", nav),
            ("type", typing),
            ("sort", sort),
            ("filter", filter),
            ("dialog", dialog),
            ("steady", steady),
        ] {
            work.print(case);
        }
    }
    [sort_alloc, filter_alloc]
}

#[test]
#[ignore = "score.py --measure"]
fn app_measure() {
    // The view scans records for matches. Its allocation count must be
    // identical at both scales, independently of which visible rows move.
    let all = every_customer();
    for query in ["", "Olivia Smith"] {
        let allocations = |records: &[Customer]| {
            let (_, heap) = gui::heap::measure(|| {
                crate::data::shown(
                    records,
                    query,
                    crate::data::Sort {
                        column: crate::data::Column::Name,
                        ascending: true,
                    },
                )
            });
            heap.expect("counting allocator").allocations
        };
        assert_eq!(allocations(&all[..10_000]), allocations(&all));
    }
    let small = measure_app(10_000, false);
    let large = measure_app(ROWS, true);
    for (a, b) in small.into_iter().zip(large) {
        assert!(a.abs_diff(b) < 1000, "viewport work changed with row count: {a} -> {b}");
    }
}

/// The referee's table: every customer, made again here.
fn every_customer() -> Vec<Customer> {
    (0..ROWS).map(customer).collect()
}

// ---------------------------------------------------------------- shell

/// The window's root builds: the shell, its sidebar and the dashboard.
#[test]
fn the_root_builds() {
    let s = scenario();
    for r in Route::ALL {
        assert!(shows(&s, r.title()), "{} in the sidebar", r.title());
    }
    assert!(shows(&s, "Total Revenue"), "the dashboard is the first page");
}

/// The sidebar goes to every page and back; the breadcrumb follows.
#[test]
fn sidebar_navigates_between_all_pages() {
    let mut s = scenario();
    go(&mut s, Route::Form);
    assert!(shows(&s, "New member"), "the form page");
    assert!(!shows(&s, "Total Revenue"), "the dashboard is gone");
    assert!(text_in(&s, "app-header").contains("Form"), "the breadcrumb names it");
    go(&mut s, Route::Data);
    assert!(shows(&s, "Customers"), "the data page");
    assert_eq!(text_in(&s, "data-count"), format!("{ROWS} of {ROWS} customers"));
    assert!(text_in(&s, "app-header").contains("Data"));
    go(&mut s, Route::Dashboard);
    assert!(shows(&s, "Total Revenue"));
    assert!(!shows(&s, "Customers"));
}

#[test]
fn collapsing_and_expanding_the_sidebar_resizes_the_page() {
    let mut s = scenario();
    let width = bounds_of(&s, "page").width;
    click_named(&mut s, "sidebar-trigger");
    s.wait(Duration::from_millis(500));
    settle(&mut s);
    assert!(bounds_of(&s, "page").width > width);
    click_named(&mut s, "sidebar-trigger");
    s.wait(Duration::from_millis(500));
    settle(&mut s);
    assert_eq!(bounds_of(&s, "page").width, width);
}

// ---------------------------------------------------------------- dashboard

/// The dashboard's tabs: Overview shows the chart, Activity the list.
#[test]
fn tabs_switch_between_overview_and_activity() {
    let mut s = scenario();
    assert!(shows(&s, "Revenue") && !shows(&s, "Recent Activity"));
    click_text(&mut s, "Activity");
    assert!(shows(&s, "Recent Activity"), "the activity panel");
    assert!(!shows(&s, "Revenue"), "the overview panel is hidden");
    click_text(&mut s, "Overview");
    assert!(shows(&s, "Revenue") && !shows(&s, "Recent Activity"));
}

fn open_context_menu(s: &mut Scenario) {
    let b = bounds_of(s, "activity-area");
    s.secondary_click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    settle(s);
}

/// The activity's context menu: right-click opens it at the pointer, a
/// choice runs and closes it, Escape closes it.
#[test]
fn context_menu_opens_chooses_and_closes() {
    let mut s = scenario();
    click_text(&mut s, "Activity");
    assert!(!shows(&s, "Export CSV"));
    open_context_menu(&mut s);
    assert!(shows(&s, "Export CSV") && shows(&s, "Archive all"), "the menu is open");
    click_text(&mut s, "Export CSV");
    assert!(!shows(&s, "Archive all"), "a choice closes the menu");
    assert!(shows(&s, "Last action: Export CSV"), "the choice ran");
    assert!(shows(&s, "Export CSV: done"), "a toast says so");
    open_context_menu(&mut s);
    assert!(shows(&s, "Archive all"));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Archive all"), "Escape closes it");
    assert!(shows(&s, "Last action: Export CSV"), "nothing else ran");
}

// ---------------------------------------------------------------- header

/// The account menu: opens, a choice runs and closes it, Escape closes it.
#[test]
fn dropdown_menu_opens_chooses_and_closes() {
    let mut s = scenario();
    assert!(!shows(&s, "My Account"));
    click_named(&mut s, "account");
    assert!(shows(&s, "My Account") && shows(&s, "Billing"), "the menu is open");
    click_text(&mut s, "Billing");
    assert!(!shows(&s, "My Account"), "a choice closes the menu");
    assert!(shows(&s, "Billing is up to date"), "the choice raised its toast");
    click_named(&mut s, "account");
    assert!(shows(&s, "My Account"));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "My Account"), "Escape closes it");
    click_named(&mut s, "account");
    click_text(&mut s, "Profile");
    assert!(shows(&s, "New member"), "Profile goes to the form");
}

/// ⌘K opens the palette; typing filters it; Enter runs the command (it
/// navigates and raises a toast); Escape closes it.
#[test]
fn command_palette_filters_runs_and_closes() {
    let mut s = scenario();
    assert!(!shows(&s, "Command palette"));
    s.shortcut('k', primary());
    settle(&mut s);
    assert!(shows(&s, "Command palette"), "⌘K opens it");
    assert!(shows(&s, "Go to Form") && shows(&s, "Go to Data") && shows(&s, "Show a toast"));
    type_text(&mut s, "data");
    assert!(shows(&s, "Go to Data"), "the match stays");
    assert!(
        !shows(&s, "Go to Form") && !shows(&s, "Show a toast"),
        "the rest is filtered out"
    );
    key(&mut s, NamedKey::Enter);
    assert!(!shows(&s, "Command palette"), "running a command closes it");
    assert!(shows(&s, "Customers"), "it went to the data page");
    assert!(shows(&s, "Opened Data"), "and said so");
    s.shortcut('k', primary());
    settle(&mut s);
    assert!(shows(&s, "Command palette"));
    assert!(shows(&s, "Go to Form"), "it opens with its search empty");
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Command palette"), "Escape closes it");
    // The header's search button opens it too.
    click_named(&mut s, "search");
    assert!(shows(&s, "Command palette"));
    type_text(&mut s, "zzz");
    assert!(shows(&s, "No results found."));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Command palette"));
}

/// A toast comes when an action runs and goes once its time is up.
#[test]
fn a_toast_appears_and_goes_away() {
    let mut s = scenario();
    s.shortcut('k', primary());
    settle(&mut s);
    type_text(&mut s, "toast");
    key(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Hello from the command palette"), "the toast is up");
    s.wait(Duration::from_millis(3000));
    settle(&mut s);
    assert!(shows(&s, "Hello from the command palette"), "still up after 3s");
    s.wait(Duration::from_millis(3000));
    settle(&mut s);
    assert!(
        !shows(&s, "Hello from the command palette"),
        "gone after its 4s and its exit"
    );
}

// ---------------------------------------------------------------- form

/// Submitting the empty form shows every rule's error and a toast; fixing
/// each control (text, long text, select, combobox, radio, checkbox, switch,
/// slider, date) and submitting again sends it.
#[test]
fn form_validates_then_submits() {
    let mut s = scenario();
    // Mid-November 2026 in every local time zone.
    s.act("November calendar fixture", || {
        gui::clock::set_wall_time(std::time::UNIX_EPOCH + Duration::from_secs(1_795_204_800))
    });
    go(&mut s, Route::Form);
    click_named(&mut s, "submit");
    for error in [
        "Name must be at least 2 characters.",
        "Enter a valid email address.",
        "Bio must be at least 10 characters.",
        "Pick a role.",
        "Pick a framework.",
        "Pick a plan.",
        "Pick a start date.",
        "You must accept the terms.",
    ] {
        assert!(shows(&s, error), "{error:?} is shown");
    }
    assert!(shows(&s, "Fix the errors in the form"), "a toast says why");

    // Text: an error goes as its field is fixed (it is checked again).
    click_named(&mut s, "name");
    type_text(&mut s, "Ada Lovelace");
    assert!(!shows(&s, "Name must be at least 2 characters."));
    click_named(&mut s, "email");
    let editor = s.read(gui::focus::focused).expect("email focused");
    type_text(&mut s, "ada@");
    assert!(shows(&s, "Enter a valid email address."), "still invalid");
    type_text(&mut s, "example.com");
    assert_eq!(s.read(gui::focus::focused), Some(editor));
    assert!(!shows(&s, "Enter a valid email address."));
    click_named(&mut s, "bio");
    type_text(&mut s, "Mathematician and writer.");
    assert!(!shows(&s, "Bio must be at least 10 characters."));

    // Select.
    click_text(&mut s, "Select a role");
    assert!(shows(&s, "Viewer"), "the select is open");
    click_text(&mut s, "Editor");
    assert!(!shows(&s, "Viewer"), "picking closes it");
    assert!(
        text_in(&s, "select-trigger").contains("Editor"),
        "the trigger shows the pick"
    );
    assert!(!shows(&s, "Pick a role."));

    // Combobox: search, then pick.
    click_named(&mut s, "combobox-trigger");
    assert!(shows(&s, "Astro"), "the combobox is open");
    type_text(&mut s, "svel");
    assert!(shows(&s, "SvelteKit") && !shows(&s, "Astro"), "the search filters");
    click_text(&mut s, "SvelteKit");
    assert!(text_in(&s, "combobox-trigger").contains("SvelteKit"));
    assert!(!shows(&s, "Pick a framework."));

    click_text(&mut s, "Pro");
    assert!(!shows(&s, "Pick a plan."), "the radio picked a plan");

    // Date picker: open, pick the 12th, it closes and shows the day.
    click_text(&mut s, "Pick a date");
    assert!(shows(&s, "12"), "the calendar is open");
    click_text(&mut s, "12");
    assert!(shows(&s, "November 12, 2026"));
    assert!(!shows(&s, "Pick a start date."));

    // Slider: a press halfway along moves the value.
    assert_eq!(text_in(&s, "seats-value"), "5 seats");
    let b = bounds_of(&s, "seats");
    s.click(b.x + b.width * 0.5, b.y + b.height / 2.0);
    settle(&mut s);
    let seats = text_in(&s, "seats-value");
    assert_ne!(seats, "5 seats", "the slider moved");

    // Switch: on by default; a press turns it off and back on.
    use accesskit::{Role, Toggled};
    assert_eq!(toggles(&mut s, Role::Switch), [Toggled::True]);
    click_named(&mut s, "newsletter");
    assert_eq!(toggles(&mut s, Role::Switch), [Toggled::False]);
    click_text(&mut s, "Send me the newsletter");
    assert_eq!(toggles(&mut s, Role::Switch), [Toggled::True]);

    // Checkbox.
    assert_eq!(toggles(&mut s, Role::CheckBox), [Toggled::False]);
    click_text(&mut s, "Accept the terms and conditions");
    assert_eq!(toggles(&mut s, Role::CheckBox), [Toggled::True]);
    assert!(!shows(&s, "You must accept the terms."));

    click_named(&mut s, "submit");
    assert!(
        shows(&s, "Profile saved for Ada Lovelace"),
        "the toast says it was sent"
    );
    assert!(shows(&s, "Sent 1 time(s)"));
    assert!(!shows_part(&s, "must"), "no error is left");

    click_named(&mut s, "newsletter");
    assert_eq!(toggles(&mut s, Role::Switch), [Toggled::False]);
    click_named(&mut s, "reset");
    assert_eq!(text_in(&s, "seats-value"), "5 seats");
    assert_eq!(toggles(&mut s, Role::Switch), [Toggled::True]);
    assert_eq!(toggles(&mut s, Role::CheckBox), [Toggled::False]);
    assert!(shows(&s, "Select a role") && shows(&s, "Pick a date"));
    assert!(shows(&s, "Sent 1 time(s)"));
}

#[test]
fn picker_opens_at_the_current_month() {
    let mut s = scenario();
    let day = s.read(shadcn::CalendarDate::today);
    go(&mut s, Route::Form);
    click_text(&mut s, "Pick a date");
    assert!(shows(&s, &format!("{} {}", day.month_name(), day.year())));
}

#[derive(Debug)]
struct Submitted(String);

/// A clean report has no incident to reproduce. The isolated field fixture
/// faults only after the typed value reaches the real submit handler.
pub(super) fn field_submit_probe(name: &str) {
    if std::env::var_os("APP_FIELD_FIXTURE").is_some() {
        std::panic::panic_any(Submitted(name.to_owned()));
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "test driver isolates the replay clock and reads the recorder's sealed disk output"
)]
fn field_replays_a_form_submission() {
    use gui::compositor::input_log::Event;
    use std::{fs, path::Path, process::Command, time::Instant};

    if std::env::var_os("APP_FIELD_FIXTURE").is_none() {
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", "tests::field_replays_a_form_submission", "--nocapture"])
            .env("APP_FIELD_FIXTURE", "1")
            .output()
            .expect("isolated replay process");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    // The isolated child owns this hook. Signatures omit both the panic
    // payload and the source line, so observe them independently in each run.
    let (send, observed) = std::sync::mpsc::channel();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(value) = info.payload().downcast_ref::<Submitted>()
            && let Some(at) = info.location()
        {
            // A hook can outlive the driver during process teardown.
            drop(send.send((value.0.clone(), format!("{}:{}", at.file(), at.line()))));
        }
        previous(info);
    }));
    let submit_location = |phase: &str| {
        let (value, location) = observed
            .try_recv()
            .unwrap_or_else(|_| panic!("{phase} did not reach the submit probe"));
        assert_eq!(value, "Ada", "{phase} submitted a different value");
        assert!(observed.try_recv().is_err(), "{phase} submitted twice");
        location
    };
    let size = (1280, 1100);
    let mut reference = Scenario::measuring(shell::app, size.0, size.1, 1.0).expect("reference");
    settle(&mut reference);
    let form = reference.locate("Form").expect("route");
    reference.click(form.0, form.1);
    settle(&mut reference);
    let name = reference.locate("Ada Lovelace").expect("name");
    let submit = reference.locate("Submit").expect("submit");
    drop(reference);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/app-field-{}", std::process::id()));
    fs::create_dir(&dir).expect("new fixture directory");
    let config = gui::field::FieldConfig::new(&dir, gui::field::app!()).with_full_content();
    let mut app = gui::offscreen(
        || shell::app,
        gui::RunOptions::default().field(Some(config)),
        size,
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen recorder");
    let wait = |ready: &mut dyn FnMut() -> bool| {
        let start = Instant::now();
        while !ready() {
            assert!(start.elapsed() < Duration::from_secs(15), "field recording timed out");
            std::thread::sleep(Duration::from_millis(8));
        }
    };
    wait(&mut || app.presented().commit > 0);
    let click = |app: &mut gui::window::Offscreen, (x, y)| {
        app.send(Event::Moved(x, y));
        app.send(Event::Primary(true));
        app.send(Event::Primary(false));
    };
    click(&mut app, form);
    wait(&mut || {
        app.presented()
            .texts
            .iter()
            .any(|(_, text)| matches!(text.as_ref(), gui::compositor::ShownText::Field { multiline: true, .. }))
    });
    click(&mut app, name);
    app.send(Event::Commit("Ada".to_owned()));
    wait(&mut || {
        app.presented().texts.iter().any(|(_, text)| {
            matches!(
                text.as_ref(), gui::compositor::ShownText::Field { content, .. } if content.as_ref() == "Ada"
            )
        })
    });
    click(&mut app, submit);
    let report = || {
        fs::read_dir(&dir).expect("reports").flatten().find_map(|entry| {
            fs::read_to_string(entry.path())
                .ok()
                .filter(|log| log.contains(" incident panic "))
        })
    };
    wait(&mut || report().is_some());
    drop(app);
    wait(&mut || report().is_some_and(|log| log.lines().last() == Some("end clean")));
    let log = report().expect("sealed report");
    fs::remove_dir_all(dir).expect("remove owned fixture");
    let location = submit_location("recording");
    let (offset, incident) = log
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(" incident panic "))
        .expect("panic incident");
    assert!(
        incident.contains(&format!(" location \"{location}\"")),
        "unexpected panic: {incident}"
    );
    let signature =
        u64::from_str_radix(incident.split_whitespace().nth(3).expect("signature"), 16).expect("hex signature");
    let result = gui::field::replay(&log, || shell::app);
    assert_eq!(submit_location("replay"), location);
    assert_eq!(
        result,
        gui::field::Replayed::Reproduced {
            signature,
            line: offset.checked_add(1).expect("log line")
        },
        "{log}"
    );
}

// ---------------------------------------------------------------- data

/// The table holds 100,000 rows but builds only a window of them.
#[test]
fn data_table_windows_its_rows() {
    let mut s = scenario();
    go(&mut s, Route::Data);
    let rows = table_rows(&s);
    assert!(!rows.is_empty(), "rows are shown");
    assert!(built_rows(&s) < 100, "{} rows built of {ROWS}", built_rows(&s));
    assert_eq!(rows.first().and_then(|r| r.first()).map(String::as_str), Some("#0"));
    let c = customer(0);
    assert_eq!(
        rows.first().cloned(),
        Some(vec![
            "#0".to_owned(),
            c.name,
            c.email,
            money(c.spent),
            c.status.label().to_owned()
        ])
    );
    // Scrolling far down shows later rows and still builds a window.
    let b = bounds_of(&s, "data-body");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    for _ in 0..20 {
        s.wheel(2000.0);
        settle(&mut s);
    }
    let first = table_rows(&s);
    let id = first
        .first()
        .and_then(|r| r.first())
        .and_then(|t| t.trim_start_matches('#').parse::<u32>().ok())
        .expect("a row in view");
    assert!(id > 100, "scrolled to row {id}");
    assert!(built_rows(&s) < 100, "{} rows built", built_rows(&s));
}

/// Sorting by a column orders the rows in view, both ways; the referee
/// orders every customer itself.
#[test]
fn data_table_sorts_by_column() {
    let mut s = scenario();
    go(&mut s, Route::Data);
    let all = every_customer();
    click_text(&mut s, "Name");
    let rows = table_rows(&s);
    let names: Vec<&str> = rows.iter().filter_map(|r| r.get(1)).map(String::as_str).collect();
    assert!(names.len() > 5, "{} rows in view", names.len());
    assert!(names.windows(2).all(|w| w[0] <= w[1]), "ascending: {names:?}");
    let first = all
        .iter()
        .min_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)))
        .expect("a customer");
    assert_eq!(
        rows.first().and_then(|r| r.first()).cloned(),
        Some(format!("#{}", first.id))
    );
    assert!(shows(&s, "Name ↑"));

    click_text(&mut s, "Name ↑");
    let rows = table_rows(&s);
    let names: Vec<&str> = rows.iter().filter_map(|r| r.get(1)).map(String::as_str).collect();
    assert!(names.windows(2).all(|w| w[0] >= w[1]), "descending: {names:?}");
    let last = all
        .iter()
        .max_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)))
        .expect("a customer");
    assert_eq!(
        rows.first().and_then(|r| r.first()).cloned(),
        Some(format!("#{}", last.id))
    );
    assert!(shows(&s, "Name ↓"));

    click_text(&mut s, "Spent");
    let rows = table_rows(&s);
    let top = all
        .iter()
        .min_by(|a, b| a.spent.cmp(&b.spent).then(a.id.cmp(&b.id)))
        .expect("a customer");
    assert_eq!(rows.first().and_then(|r| r.get(3)).cloned(), Some(money(top.spent)));
    assert_eq!(
        rows.first().and_then(|r| r.first()).cloned(),
        Some(format!("#{}", top.id))
    );
}

/// Filtering keeps the rows whose name or email holds the search; the count
/// is the referee's own.
#[test]
fn data_table_filters_by_text() {
    let mut s = scenario();
    go(&mut s, Route::Data);
    click_named(&mut s, "filter");
    type_text(&mut s, "Olivia Smith");
    let expected = every_customer()
        .iter()
        .filter(|c| c.name.to_lowercase().contains("olivia smith") || c.email.contains("olivia smith"))
        .count();
    assert!(expected > 0);
    assert_eq!(text_in(&s, "data-count"), format!("{expected} of {ROWS} customers"));
    let rows = table_rows(&s);
    assert!(!rows.is_empty());
    assert!(
        rows.iter().all(|r| r.get(1).is_some_and(|n| n == "Olivia Smith")),
        "every row in view matches: {rows:?}"
    );
    // Nothing matches.
    type_text(&mut s, "zzz");
    assert_eq!(text_in(&s, "data-count"), format!("0 of {ROWS} customers"));
    assert!(shows(&s, "No customers match."));
    assert!(table_rows(&s).is_empty());
}

/// A click on a row opens its dialog; Escape closes it, and so does its
/// Close button.
#[test]
fn data_row_opens_a_dialog_that_closes() {
    let mut s = scenario();
    go(&mut s, Route::Data);
    let c = customer(3);
    click_text(&mut s, &c.email);
    assert!(shows(&s, "Customer #3"), "the dialog is open on the row");
    assert!(text_in(&s, "customer-details").contains(&money(c.spent)));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Customer #3"), "Escape closes it");
    let c = customer(5);
    click_text(&mut s, &c.email);
    assert!(shows(&s, "Customer #5"), "another row opens it on that row");
    click_named(&mut s, "dialog-close");
    assert!(!shows(&s, "Customer #5"), "Close closes it");
}

#[test]
fn triage_and_reply() {
    let mut s = scenario();
    go(&mut s, Route::Inbox);
    click_text(&mut s, "Priority");
    assert!(!shows(&s, "Welcome packet"));
    click_text(&mut s, "Release window");
    click_named(&mut s, "input-group-control");
    type_text(&mut s, "Confirmed");
    click_text(&mut s, "Send reply");
    assert!(shows(&s, "You replied · Confirmed"));
}

#[test]
fn stream_finance_summary() {
    let mut s = scenario();
    go(&mut s, Route::Assistant);
    click_text(&mut s, "Generate summary");
    assert!(shows(&s, "Reading the ledger…"));
    s.wait(Duration::from_secs(1));
    settle(&mut s);
    assert!(shows(&s, "Revenue closed at $7,200 in June."));
    s.wait(Duration::from_secs(4));
    settle(&mut s);
    assert!(shows_part(&s, "monthly breakdown below."));
    assert!(!shows(&s, "Reading the ledger…"));
}

#[test]
fn change_telemetry_window() {
    let mut s = scenario();
    go(&mut s, Route::Analytics);
    click_text(&mut s, "Zoom in");
    click_text(&mut s, "Next interval");
    assert!(shows(&s, "Requests 250001 through 500000"));
    click_text(&mut s, "Full series");
    assert!(shows(&s, "Requests 1 through 1000000"));
}

#[test]
fn pair_device_and_revoke() {
    let mut s = scenario();
    go(&mut s, Route::Settings);
    click_named(&mut s, "dark-switch");
    click_named(&mut s, "input-otp-slot");
    type_text(&mut s, "832451");
    assert!(shows(&s, "Device paired"));
    click_text(&mut s, "Revoke pairing");
    click_text(&mut s, "Revoke");
    assert!(shows(&s, "Enter the six-digit pairing code"));
}

#[test]
fn walk_launch_plan() {
    let mut s = scenario();
    go(&mut s, Route::Onboarding);
    click_named(&mut s, "carousel-next");
    assert!(shows(&s, "Step 2 of 3"));
    click_named(&mut s, "carousel-next");
    assert!(shows(&s, "Step 3 of 3"));
}

#[test]
fn round_trip_preserves_the_displayed_palette() {
    let mut s = scenario();
    go(&mut s, Route::Settings);
    let (x, y) = s.locate("Neutral").expect("initial theme");
    s.click(x, y);
    key(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Ocean blue"));
    go(&mut s, Route::Inbox);
    go(&mut s, Route::Settings);
    assert!(
        shows(&s, "Ocean blue"),
        "returning to Settings must show the active palette"
    );
}

#[test]
fn recorded_chart_ticks_fit_in_the_viewport() {
    let mut s = scenario();
    go(&mut s, Route::Analytics);
    let check = |s: &Scenario, labels: [&str; 2]| {
        let page = bounds_of(s, "page");
        for label in labels {
            let tick = gui::inspect::find_text(&s.last().nodes, label)
                .expect("request tick")
                .bounds(OUTSIDE);
            assert!(
                tick.y >= page.y && tick.y + tick.height <= page.y + page.height,
                "tick {label} at {tick:?} outside page {page:?}"
            );
        }
    };
    check(&s, ["0k", "800k"]);
    click_text(&mut s, "Zoom in");
    click_text(&mut s, "Next interval");
    check(&s, ["250k", "450k"]);
}

#[test]
fn carousel_controls_flank_the_visible_card_in_both_schemes() {
    let mut s = scenario();
    for dark in [false, true] {
        if dark {
            go(&mut s, Route::Settings);
            click_named(&mut s, "dark-switch");
        }
        go(&mut s, Route::Onboarding);
        let card = bounds_of(&s, "card");
        let previous = bounds_of(&s, "carousel-previous");
        let next = bounds_of(&s, "carousel-next");
        assert!(previous.x + previous.width / 2.0 <= card.x && next.x + next.width / 2.0 >= card.x + card.width);
        for control in [previous, next] {
            let y = control.y + control.height / 2.0;
            assert!(
                (card.y..=card.y + card.height).contains(&y),
                "control {control:?} outside card {card:?}"
            );
        }
    }
}
