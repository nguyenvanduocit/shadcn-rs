//! Helpers every chatcn scenario test shares: mount an element headless under the themes, find nodes by name or
//! text, read the accessibility tree, press, type and step the clock.
//!
//! Each `tests/<category>.rs` starts with `mod support;` and `use support::*;`. Every scenario also runs with
//! `GUI_COLD_CHECK=1` (each frame checked against a cold rebuild): no test turns that off.

#![allow(dead_code, reason = "each test file uses some of the helpers")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a helper that cannot do its step fails the test that called it"
)]

use std::time::Duration;

use gui::{IntoElement, Modifiers, NamedKey, Scenario, ScenarioError};

/// What the reader hears of one node.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Its platform role by name (`"Button"`, `"Status"`).
    pub role: String,
    /// Its name.
    pub label: Option<String>,
    /// Disabled or `aria-disabled`.
    pub disabled: bool,
    /// Its expanded state, when it has one.
    pub expanded: Option<bool>,
    /// Hidden from the reader.
    pub hidden: bool,
    /// `aria-sort`, by name (`"Ascending"`).
    pub sort: Option<String>,
    /// `aria-keyshortcuts`.
    pub keys: Option<String>,
    /// How many nodes it controls (`aria-controls`) that are shown.
    pub controls: usize,
}

/// `view` mounted headless in a 640×480 window under the default shadcn theme and chatcn's ink preset.
pub fn mount<E: IntoElement>(view: impl FnOnce() -> E + Clone + 'static) -> Scenario {
    mount_sized(640, 480, view)
}

/// [`mount`] in a `width`×`height` window.
pub fn mount_sized<E: IntoElement>(width: u32, height: u32, view: impl FnOnce() -> E + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                chatcn::theme::install(chatcn::Preset::Ink.into());
                view().into_element()
            })
        },
        width,
        height,
        1.0,
    )
    .expect("a headless scenario");
    s.settle().expect("mounted");
    s
}

/// The bounds of the first node named `name`.
pub fn bounds(s: &Scenario, name: &str) -> Option<gui::Bounds> {
    s.last()
        .walk()
        .find(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
}

/// Whether a node named `name` is in the last frame.
pub fn has(s: &Scenario, name: &str) -> bool {
    bounds(s, name).is_some()
}

/// How many nodes named `name` the last frame has.
pub fn count(s: &Scenario, name: &str) -> usize {
    s.last().walk().filter(|n| n.name == Some(name)).count()
}

/// Every text run of the last frame, in tree order.
pub fn texts(s: &Scenario) -> Vec<String> {
    s.last()
        .walk()
        .filter_map(|n| match &n.content {
            gui::layout::Content::Text { content, .. } => Some(content.to_string()),
            _ => None,
        })
        .collect()
}

/// The text runs inside the first node named `name` (itself included), joined by spaces.
pub fn text_in(s: &Scenario, name: &str) -> Option<String> {
    let nodes = &s.last().walk().cloned().collect::<Vec<_>>();
    let root = nodes.iter().position(|n| n.name == Some(name))?;
    let under = |mut i: usize| loop {
        if i == root {
            return true;
        }
        match nodes.get(i).and_then(|n| n.parent) {
            Some(p) => i = p,
            None => return false,
        }
    };
    let runs: Vec<String> = nodes
        .iter()
        .enumerate()
        .filter(|(i, _)| under(*i))
        .filter_map(|(_, n)| match &n.content {
            gui::layout::Content::Text { content, .. } => Some(content.to_string()),
            _ => None,
        })
        .collect();
    Some(runs.join(" "))
}

/// Whether some text run of the last frame is exactly `text`.
pub fn shows(s: &Scenario, text: &str) -> bool {
    texts(s).iter().any(|t| t == text)
}

/// The accessibility tree of the last frame, node by node.
pub fn heard(s: &mut Scenario) -> Vec<Heard> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .map(|(_, n)| Heard {
            role: format!("{:?}", n.role()),
            label: n.label().map(str::to_owned),
            disabled: n.is_disabled(),
            expanded: n.is_expanded(),
            hidden: n.is_hidden(),
            sort: n.sort_direction().map(|d| format!("{d:?}")),
            keys: n.keyboard_shortcut().map(str::to_owned),
            controls: n.controls().len(),
        })
        .collect()
}

/// The nodes of `role` (a platform role by name) the reader hears.
pub fn with_role(s: &mut Scenario, role: &str) -> Vec<Heard> {
    heard(s).into_iter().filter(|h| h.role == role).collect()
}

/// Click the first node named `name` and let the frame settle.
pub fn click(s: &mut Scenario, name: &str) {
    let b = bounds(s, name).unwrap_or_else(|| panic!("a node named {name}"));
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

/// Press `key` and let the frame settle.
pub fn press(s: &mut Scenario, key: NamedKey) {
    s.press(key, Modifiers::default());
    s.settle().expect("settled");
}

/// Type `text` into what has focus and let the frame settle.
pub fn type_text(s: &mut Scenario, text: &str) {
    s.type_text(text);
    s.settle().expect("settled");
}

/// Let `ms` milliseconds pass on the scenario's clock (the timers due on the way run) and settle.
pub fn step(s: &mut Scenario, ms: u64) {
    s.wait(Duration::from_millis(ms));
    s.settle().expect("settled");
}

/// Write through `f` (a signal the test holds) as one turn, and settle.
pub fn act(s: &mut Scenario, f: impl FnOnce()) {
    s.act("test", f);
    s.settle().expect("settled");
}

/// A scenario error as a test failure.
pub fn ok<T>(r: Result<T, ScenarioError>) -> T {
    r.unwrap_or_else(|e| panic!("{e}"))
}
