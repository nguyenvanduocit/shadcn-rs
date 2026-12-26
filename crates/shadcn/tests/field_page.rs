//! The automatic page of field data (ADR-0051 3.6, D315): the outermost
//! `Tabs`, `Sidebar` or conversation names the page, with no code in the
//! app, and an explicit `gui::profile::page` wins. Read as a consumer reads
//! it: the page id of each frame record and the interner's names.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use gui::hash::Map;
use gui::prelude::*;
use gui::profile::{Feed, NameDelta, PageLabel, SiteName, page, page_clear, pool};
use gui::{Bind, Scenario, Signal, div};
use shadcn::{SidebarMenuButtonProps, SidebarProps, sidebar_menu, sidebar_provider, tabs};

/// What the app's consumer knows of the pages: names by id, and the page
/// of the newest frame record.
struct Probe {
    feed: Feed,
    pages: Map<u16, PageLabel>,
    sites: Map<u32, (u32, SiteName)>,
    now: u16,
    /// The page of every frame record read so far.
    shown: Vec<u16>,
}

impl Probe {
    /// Attach a pool to this thread (each test runs on its own).
    fn new() -> Self {
        let (sink, feed) = pool();
        sink.attach();
        Self {
            feed,
            pages: Map::default(),
            sites: Map::default(),
            now: 0,
            shown: Vec::new(),
        }
    }

    /// Read what the last frames wrote; the page now.
    fn page(&mut self) -> Page {
        let (pages, sites) = (&mut self.pages, &mut self.sites);
        self.feed.names(|n| match n {
            NameDelta::Page { id, name } => {
                pages.insert(id, name);
            }
            NameDelta::Site { id, parent, name } => {
                sites.insert(id, (parent, name));
            }
            _ => {}
        });
        let mut now = self.now;
        let shown = &mut self.shown;
        self.feed.drain(|block, _| {
            if let Some(&[lo, hi]) = block.get(4..6).and_then(|b| <&[u8; 2]>::try_from(b).ok()) {
                now = u16::from_le_bytes([lo, hi]);
                shown.push(now);
            }
        });
        self.now = now;
        match self.pages.get(&now) {
            _ if now == 0 => Page::None,
            Some(PageLabel::Named(n)) => Page::Named(n),
            Some(PageLabel::Site(site)) => {
                let (mut path, mut at) = (Vec::new(), *site);
                // Site 0 is the root: it has no name of its own.
                while at != 0
                    && path.len() < 64
                    && let Some((parent, name)) = self.sites.get(&at)
                {
                    path.push(name.name());
                    at = *parent;
                }
                path.reverse();
                Page::Site(path.join(">"))
            }
            _ => Page::None,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Page {
    None,
    Named(&'static str),
    Site(String),
}

fn scenario(view: impl Fn() -> gui::Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(view, 480, 320, 1.0).expect("a scenario");
    if gui::app::cold_check_asked() {
        s.check_cold(true);
    }
    s.settle().expect("settled");
    s
}

fn two_tabs(a: &'static str, b: &'static str, inner: Option<gui::Element>) -> gui::Element {
    tabs(Bind::default_value(a), move |cx| {
        let inner = inner.clone();
        vec![
            // The trigger's text is not its value: a page named by the text fails.
            cx.list(|list| vec![list.trigger(a, format!("Go {a}")), list.trigger(b, format!("Go {b}"))]),
            cx.content(a)
                .child(inner.unwrap_or_else(|| gui::text("panel a").into_element()))
                .finish(),
            cx.content(b).child("panel b").finish(),
        ]
    })
    .into_element()
}

/// A chat with no router has one page and a visible turn keeps its local
/// state as other turns enter and leave the virtual window.
#[test]
fn scrolling_a_chat_keeps_the_page_and_the_open_turn() -> Result<(), gui::ScenarioError> {
    let mut probe = Probe::new();
    let mut s = scenario(|| {
        shadcn::message_scroller_provider(shadcn::MessageScrollerProps::default(), |state| {
            let turns = state.viewport(
                (0..100).map(|i| i.to_string()).collect::<Vec<_>>(),
                |key: &String| (key, false),
                |_, key| {
                    let expanded = Signal::new(false);
                    div()
                        .height(40.0)
                        .on_click(move |_| expanded.set(true))
                        .child(gui::text_bound(move || {
                            if expanded.get() {
                                format!("open {}", key.get())
                            } else {
                                key.get()
                            }
                        }))
                },
            );
            turns.gap(0.0)
        })
        .into_element()
    });
    let chat = probe.page();
    assert!(
        matches!(&chat, Page::Site(site) if site.ends_with("message_scroller_provider")),
        "{chat:?}"
    );
    s.click_text("94")?;
    s.settle()?;
    let mut y = s.locate("open 94")?.1;
    for _ in 0..4 {
        s.wheel(-40.0);
        s.settle()?;
        let next = s.locate("open 94")?.1;
        assert!(next > y && next < 320.0, "turn moved from {y} to {next}");
        y = next;
        assert_eq!(probe.page(), chat);
    }
    s.act("name the route", || page("Thread"));
    s.frame("explicit page")?;
    assert_eq!(probe.page(), Page::Named("Thread"));
    Ok(())
}

/// Switching tabs changes the page; a tab named by a `&'static str` is named by it, never by its text.
#[test]
fn switching_tabs_changes_the_page() {
    let mut probe = Probe::new();
    let mut s = scenario(|| two_tabs("alpha", "beta", None));
    assert_eq!(probe.page(), Page::Named("alpha"));
    s.click_text("Go beta").expect("click");
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("beta"));
    s.click_text("Go alpha").expect("click");
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("alpha"));
}

/// A value that is not a static name labels the page by its panel's site.
#[test]
fn a_value_that_is_not_a_name_is_labelled_by_the_panel_site() {
    let mut probe = Probe::new();
    let mut s = scenario(|| {
        tabs(Bind::default_value(0u8), |cx| {
            vec![
                cx.list(|list| vec![list.trigger(0u8, "Zero"), list.trigger(1u8, "One")]),
                cx.content(0u8).child("zero").finish(),
                cx.content(1u8).child("one").finish(),
            ]
        })
        .into_element()
    });
    let first = probe.page();
    assert!(matches!(&first, Page::Site(p) if !p.contains("Zero")), "{first:?}");
    s.click_text("One").expect("click");
    s.settle().expect("settled");
    let second = probe.page();
    assert!(matches!(&second, Page::Site(p) if !p.contains("One")), "{second:?}");
}

/// Tabs nested in a panel do not override the outer one, whatever their order.
#[test]
fn nested_tabs_do_not_override_the_outer_one() {
    let mut probe = Probe::new();
    let mut s = scenario(|| two_tabs("outer-a", "outer-b", Some(two_tabs("inner-x", "inner-y", None))));
    assert_eq!(probe.page(), Page::Named("outer-a"));
    s.click_text("Go inner-y").expect("click");
    s.settle().expect("settled");
    assert_eq!(
        probe.page(),
        Page::Named("outer-a"),
        "the inner selection does not show"
    );
    s.click_text("Go outer-b").expect("click");
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("outer-b"));
    s.click_text("Go outer-a").expect("click");
    s.settle().expect("settled");
    // The inner tabs mounted again, later than the outer claim: the outer still wins.
    assert_eq!(probe.page(), Page::Named("outer-a"));
    // No frame record ever carried an inner page (a name interned is not a page shown).
    let inner = probe
        .shown
        .iter()
        .filter(|id| matches!(probe.pages.get(id), Some(PageLabel::Named(n)) if n.starts_with("inner")))
        .count();
    assert_eq!(inner, 0, "an inner claim showed through in a frame");
}

/// An explicit page wins over the automatic one until it is cleared.
#[test]
fn an_explicit_page_wins() {
    let mut probe = Probe::new();
    let mut s = scenario(|| two_tabs("alpha", "beta", None));
    assert_eq!(probe.page(), Page::Named("alpha"));
    s.act("explicit", || page("Settings"));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("Settings"));
    s.click_text("Go beta").expect("click");
    s.settle().expect("settled");
    assert_eq!(
        probe.page(),
        Page::Named("Settings"),
        "a tab switch does not override it"
    );
    s.act("clear", page_clear);
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("beta"));
}

/// Unmounting the tabs clears the page.
#[test]
fn unmounting_the_tabs_clears_the_page() {
    let mut probe = Probe::new();
    let shown = Signal::new(true);
    let mut s = scenario(move || {
        div()
            .child(gui::component::show(
                move || shown.get(),
                || two_tabs("alpha", "beta", None),
            ))
            .child("footer")
            .into_element()
    });
    assert_eq!(probe.page(), Page::Named("alpha"));
    s.act("unmount", || shown.set(false));
    s.settle().expect("settled");
    s.act("redraw", || {});
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::None);
}

/// A sidebar of two buttons, "Home" (0) and "Data" (1), active as `active`
/// says (any other number: none). The text of a button is not its name.
fn sidebar(active: Signal<u8>, named: bool) -> gui::Element {
    sidebar_hiding(active, named, Signal::new(99))
}

/// [`sidebar`], where 255 makes both buttons active, and the button `hide`
/// says is unmounted (the provider stays).
fn sidebar_hiding(active: Signal<u8>, named: bool, hide: Signal<u8>) -> gui::Element {
    sidebar_provider(Signal::new(true), SidebarProps::default(), move |cx| {
        let button = move |n: u8, label: &'static str| {
            let b = cx
                .menu_button(
                    SidebarMenuButtonProps::default().is_active(move || active.get() == n || active.get() == 255),
                )
                .on_click(move |_| active.set(n))
                .child(format!("Go {label}"));
            let b = if named { b.named(label) } else { b };
            // The button is made here (it needs the part scope) and mounted
            // by the `show`, so hiding it unmounts the button alone.
            let slot = std::rc::Rc::new(std::cell::Cell::new(Some(b)));
            cx.menu_item().child(gui::component::show(
                move || hide.get() != n,
                move || {
                    slot.take()
                        .map_or_else(|| div().into_element(), IntoElement::into_element)
                },
            ))
        };
        cx.layout(
            |d| d,
            [
                cx.panel(|d| d.child(sidebar_menu().child(button(0, "Home")).child(button(1, "Data")))),
                cx.inset(|d| d.child("content")),
            ],
        )
    })
    .into_element()
}

/// A sidebar's active menu button names the page by its `named(..)`, never its text.
#[test]
fn the_active_sidebar_button_names_the_page() {
    let mut probe = Probe::new();
    let active = Signal::new(0u8);
    let mut s = scenario(move || sidebar(active, true));
    assert_eq!(probe.page(), Page::Named("Home"));
    s.click_text("Go Data").expect("click");
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("Data"));
}

/// With no active button the sidebar names no page: its last one is cleared.
#[test]
fn inactive_sidebar_has_no_page() {
    let mut probe = Probe::new();
    let active = Signal::new(0u8);
    let mut s = scenario(move || sidebar(active, true));
    assert_eq!(probe.page(), Page::Named("Home"));
    s.act("deselect", || active.set(99));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::None, "no menu button is active");
    s.act("select", || active.set(1));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("Data"));
}

/// The active button moves in one act: the page becomes the new one, whichever
/// of the two buttons' effects runs first.
#[test]
fn moving_the_active_button_in_one_act_names_the_new_page() {
    let mut probe = Probe::new();
    let active = Signal::new(0u8);
    let mut s = scenario(move || sidebar(active, true));
    assert_eq!(probe.page(), Page::Named("Home"));
    s.act("home to data", || active.set(1));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("Data"));
    s.act("data to home", || active.set(0));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::Named("Home"));
}

/// The labelling button unmounts while active and the provider stays: no
/// page. With another active button left, that one names the page, whichever
/// of the two had labelled it last.
#[test]
fn a_label_does_not_outlive_its_unmounted_button() {
    let mut probe = Probe::new();
    let active = Signal::new(0u8);
    let hide = Signal::new(99u8);
    let mut s = scenario(move || sidebar_hiding(active, true, hide));
    assert_eq!(probe.page(), Page::Named("Home"));
    s.act("hide Home", || hide.set(0));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::None, "the only active button is gone");
    drop(s);

    for (gone, left) in [(0u8, "Data"), (1, "Home")] {
        let (active, hide) = (Signal::new(255u8), Signal::new(99u8));
        let mut s = scenario(move || sidebar_hiding(active, true, hide));
        let both = probe.page();
        assert!(matches!(both, Page::Named(_)), "{both:?}");
        s.act("hide one", || hide.set(gone));
        s.settle().expect("settled");
        assert_eq!(probe.page(), Page::Named(left), "the active button left names it");
    }
}

/// A button with no `named(..)` names the page by its site, not its text.
#[test]
fn an_unnamed_sidebar_button_is_labelled_by_its_site() {
    let mut probe = Probe::new();
    let active = Signal::new(0u8);
    let mut s = scenario(move || sidebar(active, false));
    let page = probe.page();
    assert!(matches!(&page, Page::Site(p) if !p.contains("Home")), "{page:?}");
    s.act("deselect", || active.set(99));
    s.settle().expect("settled");
    assert_eq!(probe.page(), Page::None);
}
