mod measure;
use crate::showcase::data::{Customer, ROWS, customer, money};
use gui::inspect::OUTSIDE;
use gui::layout::{Content, Frame, FrameNode};
use gui::prelude::*;
use gui::{Bounds, Modifiers, NamedKey, Scenario, div};
use std::time::Duration;
const SIZE: (u32, u32) = (1280, 800);

fn fixture(page: &'static str) -> Scenario {
    let (_, body) = crate::showcase::example(page).expect("worked example");
    let mut scene = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                div()
                    .size(pct(100.0))
                    .child(body())
                    .when(page == "form", |d| d.child(shadcn::toaster()))
                    .into_element()
            })
            .into_element()
        },
        SIZE.0,
        SIZE.1,
        1.0,
    )
    .expect("page");
    scene.check_cold(true);
    settle(&mut scene);
    scene
}

fn gallery_fixture(page: &str, width: u16, height: u16) -> Scenario {
    let page = crate::pages::ALL.iter().find(|p| p.name == page).expect("page");
    let mut scene = Scenario::measuring(page.scenario_root(), width.into(), height.into(), 1.0).expect("gallery");
    gallery_resize(&mut scene, width, height);
    scene
}

fn gallery_resize(scene: &mut Scenario, width: u16, height: u16) {
    scene.resize(width.into(), height.into()).expect("resize");
    scene.act("window size", || {
        gui::environment::set_window_size((width.into(), height.into()));
    });
    settle(scene);
}

#[test]
fn gallery_api_key_label_focuses_password_input() {
    let mut scene = gallery_fixture("input", 480, 800);
    click_text(&mut scene, "API Key");
    assert!(scene.last().walk().any(|node| {
        matches!(&node.content, Content::Input { placeholder, focused: true, .. } if **placeholder == *"sk-...")
    }));
}

/// Issue 1219: the listbox around a tags field is behaviour alone. A command's own popover fill showed as a page-wide
/// box behind the field, and its rounded clip cut the field's border at the left corners.
#[test]
fn gallery_tags_listbox_paints_and_clips_nothing_around_its_field() {
    let scene = gallery_fixture("tags-input", 960, 640);
    let root = scene
        .last()
        .walk()
        .find(|n| n.name == Some("command"))
        .expect("the listbox");
    let fill = root.look.background.filter(|c| *c != gui::Color::TRANSPARENT);
    let clips = Some(root.bounds(OUTSIDE));
    let clipped = scene.last().walk().filter(|n| n.clip(OUTSIDE) == clips).count();
    assert_eq!((fill, clipped), (None, 0));
}

#[test]
fn gallery_sidebar_follows_window_height() {
    let mut scene = gallery_fixture("sidebar", 1280, 900);
    for height in [900, 720] {
        gallery_resize(&mut scene, 1280, height);
        let frame = scene.last();
        let demo = frame
            .walk()
            .find(|n| n.name == Some("SidebarDemo.vue"))
            .and_then(|n| frame.index_of(n.id))
            .expect("demo");
        let wrapper = frame
            .walk()
            .find(|n| n.name == Some("sidebar-wrapper") && within(frame, n, demo))
            .expect("sidebar wrapper");
        assert_eq!(wrapper.bounds(OUTSIDE).height, f32::from(height));
    }
}

#[test]
fn gallery_button_size_switches_at_sm() {
    let mut scene = gallery_fixture("button", 639, 900);
    for width in [639, 640] {
        gallery_resize(&mut scene, width, 900);
        let frame = scene.last();
        let demo = frame
            .walk()
            .find(|n| n.name == Some("ButtonSize.vue"))
            .and_then(|n| frame.index_of(n.id))
            .expect("demo");
        let groups = ["Extra Small", "Small", "Default", "Large"].map(|label| {
            frame
                .walk()
                .find(|n| text_of(n) == Some(label) && within(frame, n, demo))
                .expect("button label")
                .bounds(OUTSIDE)
        });
        for [a, b] in groups.array_windows() {
            if width < 640 {
                assert!(a.bottom() < b.y);
            } else {
                assert!(a.right() < b.x && a.bottom() > b.y);
            }
        }
    }
}

fn every_customer() -> Vec<Customer> {
    (0..ROWS).map(customer).collect()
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
    s.last()
        .walk()
        .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), label).is_some())
        .is_some()
}

/// Whether a visible node's text holds `part`.
fn shows_part(s: &Scenario, part: &str) -> bool {
    s.last()
        .walk()
        .any(|n| !n.look.invisible && text_of(n).is_some_and(|t| t.contains(part)))
}

/// The text of the first visible node named `name`'s descendants, joined.
fn text_in(s: &Scenario, name: &str) -> String {
    let frame = s.last();
    let Some(at) = frame
        .walk()
        .find(|n| n.name == Some(name))
        .and_then(|n| frame.index_of(n.id))
    else {
        return String::new();
    };
    frame
        .walk()
        .filter(|n| !n.look.invisible && within(frame, n, at))
        .filter_map(text_of)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn verdict_captures_the_autoplay_carousel_before_its_first_tick() {
    let page = crate::pages::ALL
        .iter()
        .find(|p| p.name == "carousel")
        .expect("carousel");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shadcn-verdict");
    let mut s = crate::verdict::scenario(page, &dir).expect("capture");
    assert_eq!(s.read(gui::environment::window_size), Some((1280.0, 900.0)));
    assert_eq!(text_in(&s, "CarouselPlugin.vue"), "1");
    // The plugin is below the reference viewport. Show the whole capture to let autoplay resume.
    let canvas = s.last().viewport(OUTSIDE);
    s.act("show the carousel", || {
        gui::environment::set_window_size((canvas.width, canvas.height));
    });
    settle(&mut s);
    s.rest(Duration::from_millis(2500)).expect("first autoplay tick");
    let moving = text_in(&s, "CarouselPlugin.vue");
    assert!(moving.split_whitespace().any(|slide| slide == "2"));
}

/// Whether node `i` is node `at` or inside it.
fn within(frame: &Frame, node: &FrameNode, at: usize) -> bool {
    frame
        .index_of(node.id)
        .is_some_and(|i| frame.ancestors(i).any(|n| n == at))
}

/// Where the node named `name` is in the window: under a scroller a frame
/// node's bounds are in its content space (ADR-0048), and a click or a
/// reveal needs window coordinates.
fn bounds_of(s: &Scenario, name: &str) -> Bounds {
    let frame = s.last();
    frame
        .walk()
        .find(|n| n.name == Some(name))
        .map(|n| gui::testing::window_bounds(frame, n))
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
        let page = bounds_of(s, "showcase");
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
    let frame = s.last();
    let body = bounds_of(s, "data-body");
    let mut rows: Vec<(f32, usize)> = frame
        .walk()
        .filter(|n| n.name == Some("data-row") && !n.look.invisible)
        // In window coordinates, as the body's box (ADR-0048).
        .filter_map(|n| Some((gui::testing::window_bounds(frame, n).y, frame.index_of(n.id)?)))
        // In view: its top inside the body's box.
        .filter(|&(y, _)| y >= body.y - 1.0 && y < body.y + body.height)
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, at)| {
            let mut cells: Vec<(f32, String)> = frame
                .walk()
                .filter(|n| !n.look.invisible && within(frame, n, at))
                .filter_map(|n| text_of(n).map(|t| (gui::testing::window_bounds(frame, n).x, t.to_owned())))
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
    s.last().walk().filter(|n| n.name == Some("data-row")).count()
}

/// The dashboard's tabs: Overview shows the chart, Activity the list.
#[test]
fn tabs_switch_between_overview_and_activity() {
    let mut s = fixture("tabs");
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
    let mut s = fixture("tabs");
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

fn docs_scene() -> Scenario {
    let root = std::rc::Rc::<dyn Fn() -> gui::Element>::from(crate::docs::app());
    let mut scene = Scenario::measuring(move || root(), 1440, 900, 1.0).expect("docs");
    settle(&mut scene);
    scene
}

fn named_click(s: &mut Scenario, name: &str) {
    let b = bounds_of(s, name);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    settle(s);
}

fn shortcut(s: &mut Scenario) {
    s.shortcut(
        'k',
        Modifiers::default()
            .command(cfg!(target_os = "macos"))
            .control(!cfg!(target_os = "macos")),
    );
    settle(s);
}

fn search_page(s: &mut Scenario, name: &str) {
    shortcut(s);
    type_text(s, name);
    key(s, NamedKey::Enter);
    assert!(text_in(s, "docs-header").contains(name));
}

#[test]
fn introduction_links_to_component_pages() {
    let s = docs_scene();
    assert!(text_in(&s, "docs-header").contains("Introduction"));
    assert!(text_in(&s, "docs-main").contains("The colour tokens every component reads"));
    for name in [
        "Tabs",
        "Form",
        "Table",
        "Input Group",
        "Chat",
        "Chart",
        "Input OTP",
        "Carousel",
    ] {
        assert!(text_in(&s, "sidebar").contains(name), "{name}");
    }
}

#[test]
fn dropdown_menu_selects_billing_then_escape_keeps_the_selection() {
    let mut s = docs_scene();
    search_page(&mut s, "Dropdown Menu");
    crate::docs::click_toc(&mut s, "Demo").expect("account menu demo");
    settle(&mut s);
    assert!(!shows(&s, "My Account"));
    click_text(&mut s, "Open");
    assert!(shows(&s, "My Account") && shows(&s, "Billing"));
    click_text(&mut s, "Billing");
    assert!(shows_part(&s, "Last action: Billing."));
    assert!(!shows(&s, "My Account"));
    assert!(shows(&s, "Billing is up to date"));
    click_text(&mut s, "Open");
    assert!(shows(&s, "My Account"));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "My Account"));
    assert!(shows_part(&s, "Last action: Billing."));
    click_text(&mut s, "Open");
    click_text(&mut s, "Profile");
    assert!(text_in(&s, "docs-header").contains("Form"));
    assert!(shows(&s, "New member"));
    named_click(&mut s, "name");
    type_text(&mut s, "Ada");
    assert!(shows(&s, "Ada"));
}

#[test]
fn sidebar_navigates_and_updates_breadcrumb() {
    let mut s = docs_scene();
    let sidebar_link = |s: &mut Scenario, label| {
        let panel = bounds_of(s, "sidebar-content");
        let middle = panel.y + panel.height / 2.0;
        let (_, y) = s.locate(label).expect("sidebar link");
        if y < panel.y || y >= panel.y + panel.height {
            s.hover(panel.x + panel.width / 2.0, middle);
            assert!(s.wheel(y - middle));
            settle(s);
        }
        click_text(s, label);
    };
    for name in ["Theming", "Introduction", "Button"] {
        sidebar_link(&mut s, name);
        assert!(text_in(&s, "docs-header").contains(name));
    }
    sidebar_link(&mut s, "Form");
    assert!(shows(&s, "New member"));
    sidebar_link(&mut s, "Table");
    assert_eq!(text_in(&s, "data-count"), "100000 of 100000 customers");
    assert!(!shows(&s, "New member"));
    sidebar_link(&mut s, "Introduction");
    assert!(text_in(&s, "docs-main").contains("The colour tokens every component reads"));
    assert!(!shows(&s, "Customers"));
}

#[test]
fn collapsing_and_expanding_resizes_the_page() {
    let mut s = docs_scene();
    let width = bounds_of(&s, "docs-main").width;
    named_click(&mut s, "sidebar-trigger");
    s.wait(Duration::from_millis(500));
    settle(&mut s);
    assert!(bounds_of(&s, "docs-main").width > width);
    named_click(&mut s, "sidebar-trigger");
    s.wait(Duration::from_millis(500));
    settle(&mut s);
    assert_eq!(bounds_of(&s, "docs-main").width, width);
}

#[test]
fn command_palette_filters_runs_and_reopens_empty() {
    let mut s = docs_scene();
    shortcut(&mut s);
    type_text(&mut s, "Carousel");
    let matches = text_in(&s, "docs-palette");
    assert!(matches.contains("Carousel") && !matches.contains("Introduction") && !matches.contains("Show a toast"));
    key(&mut s, NamedKey::Enter);
    assert!(text_in(&s, "docs-palette").is_empty());
    assert!(shows(&s, "Opened Carousel"));
    assert!(text_in(&s, "docs-header").contains("Carousel"));
    for (command, feedback) in [
        ("Show a toast", "Hello from the command palette"),
        ("Sign out", "Signed out"),
    ] {
        shortcut(&mut s);
        type_text(&mut s, command);
        assert!(text_in(&s, "docs-palette").contains(command));
        key(&mut s, NamedKey::Enter);
        assert!(text_in(&s, "docs-palette").is_empty());
        assert!(shows(&s, feedback));
    }
    named_click(&mut s, "docs-search");
    assert!(text_in(&s, "docs-palette").contains("Introduction"));
    type_text(&mut s, "zzzzzz");
    assert!(shows(&s, "No results found."));
    key(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "No results found."));
}

#[test]
fn round_trip_preserves_the_displayed_palette() {
    let mut s = docs_scene();
    search_page(&mut s, "Input OTP");
    click_text(&mut s, "Device pairing");
    let (x, y) = s.locate("Neutral").expect("theme selector");
    s.click(x, y);
    settle(&mut s);
    key(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Ocean blue"));
    search_page(&mut s, "Carousel");
    search_page(&mut s, "Input OTP");
    assert!(shows(&s, "Ocean blue"));
}

#[test]
fn a_toast_appears_and_expires_while_a_shortcut_opens_the_palette() {
    let mut s = docs_scene();
    search_page(&mut s, "Sonner");
    click_text(&mut s, "Show Toast");
    assert!(shows(&s, "Event has been created"));
    shortcut(&mut s);
    assert!(text_in(&s, "docs-palette").contains("Introduction"));
    s.wait(Duration::from_secs(3));
    settle(&mut s);
    assert!(shows(&s, "Event has been created"));
    s.wait(Duration::from_secs(3));
    settle(&mut s);
    assert!(!shows(&s, "Event has been created"));
}

/// Submitting the empty form shows every rule's error and a toast; fixing
/// each control (text, long text, select, combobox, radio, checkbox, switch,
/// slider, date) and submitting again sends it.
#[test]
fn form_validates_then_submits() {
    let mut s = fixture("form");
    let today = s.read(shadcn::CalendarDate::today);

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
    assert!(shows(&s, &format!("{} 12, {}", today.month_name(), today.year())));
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
    let mut s = fixture("form");
    let day = s.read(shadcn::CalendarDate::today);

    click_text(&mut s, "Pick a date");
    assert!(shows(&s, &format!("{} {}", day.month_name(), day.year())));
}

/// The table holds 100,000 rows but builds only a window of them.
#[test]
fn data_table_windows_its_rows() {
    let mut s = fixture("table");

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
    let mut s = fixture("table");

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
    let mut s = fixture("table");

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
    let mut s = fixture("table");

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
    let mut s = fixture("input-group");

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
    let mut s = fixture("chat");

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
    let mut s = fixture("chart");

    click_text(&mut s, "Zoom in");
    click_text(&mut s, "Next interval");
    assert!(shows(&s, "Requests 250001 through 500000"));
    click_text(&mut s, "Full series");
    assert!(shows(&s, "Requests 1 through 1000000"));
}

#[test]
fn pair_device_and_revoke() {
    let mut s = fixture("input-otp");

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
    let mut s = fixture("carousel");

    click_named(&mut s, "carousel-next");
    assert!(shows(&s, "Step 2 of 3"));
    click_named(&mut s, "carousel-next");
    assert!(shows(&s, "Step 3 of 3"));
}

#[test]
fn recorded_chart_ticks_fit_in_the_viewport() {
    let mut s = docs_scene();
    search_page(&mut s, "Chart");
    crate::docs::click_toc(&mut s, "Telemetry explorer").expect("telemetry example");
    settle(&mut s);

    let check = |s: &Scenario, labels: [&str; 2]| {
        let page = bounds_of(s, "showcase");
        let viewport = bounds_of(s, "docs-main");
        for label in labels {
            // In window coordinates, as the chart's and the reader's boxes.
            let frame = s.last();
            let tick = gui::testing::window_bounds(
                frame,
                frame
                    .walk()
                    .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), label).is_some())
                    .expect("request tick"),
            );
            assert!(
                tick.y >= page.y.max(viewport.y)
                    && tick.y + tick.height <= (page.y + page.height).min(viewport.y + viewport.height),
                "tick {label} at {tick:?} outside chart {page:?} or reader {viewport:?}"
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
    let mut s = fixture("carousel");
    for dark in [false, true] {
        s.act("scheme", move || {
            shadcn::use_theme().update(|t| {
                t.mode = if dark {
                    shadcn::ThemeMode::Dark
                } else {
                    shadcn::ThemeMode::Light
                }
            })
        });
        settle(&mut s);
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
