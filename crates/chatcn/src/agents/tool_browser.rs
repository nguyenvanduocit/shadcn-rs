//! Browser tool: a browser agent at work. The steps it takes (open, click, type, scroll, ...) as an ordered list,
//! each with its icon, its verb ("Clicking" while it runs, "Click" once done) and what it acts on, and beside them
//! a thumbnail of the page with the cursor where it last acted. The thumbnail opens the screenshot full size in a
//! titled dialog.
//!
//! The plan streams in as the tool input; progress arrives as output (`url`, `title`, `steps` with their
//! statuses), so the header keeps its live state while the session runs. Typed secrets show as dots only.
//!
//! gui decodes no image URL: a screenshot is pixels ([`BrowserScreen::Image`]) or an element drawn in its box
//! ([`BrowserScreen::View`]); a URL in the output is not fetched.

use std::rc::Rc;

use gui::component::{dynamic_view, each, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::{Animation, Calc, Computed, Element, Icon, ImageSource, Role, div, icon, image, text_bound};
use shadcn::ShimmerExt;

use crate::Json;
use crate::agents::glyphs;
use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::contract::ToolDisplayState;
use crate::motion;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::theme::{ChatcnHandle, Radii};

/// The tool names the browser renderer draws.
pub const TOOL_BROWSER_NAMES: &[&str] = &[
    "browser",
    "browser_action",
    "browser_use",
    "computer_browser",
    "browser_navigate",
    "browser_click",
    "browser_type",
    "browser_hover",
    "browser_select_option",
    "browser_press_key",
    "browser_scroll",
    "browser_wait_for",
    "browser_take_screenshot",
    "browser_navigate_back",
];

/// The thumbnail's width.
const THUMB_WIDTH: f32 = 240.0;
/// The full size view's width.
const FULL_WIDTH: f32 = 592.0;
/// The cursor's glide to a new point, in milliseconds.
const GLIDE_MS: f32 = 450.0;

/// What a step does: picks its icon and its verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BrowserStepKind {
    /// Open an address.
    #[default]
    Navigate,
    /// Go back a page.
    Back,
    /// Click something.
    Click,
    /// Hover over something.
    Hover,
    /// Type into a field.
    Type,
    /// Pick an option.
    Select,
    /// Press a key chord.
    Key,
    /// Scroll.
    Scroll,
    /// Wait for something.
    Wait,
    /// Take a screenshot.
    Screenshot,
}

impl BrowserStepKind {
    /// Its verb while it runs and once it ran: ("Clicking", "Click").
    #[must_use]
    pub const fn verbs(self) -> (&'static str, &'static str) {
        match self {
            Self::Navigate => ("Opening", "Open"),
            Self::Back => ("Going back", "Go back"),
            Self::Click => ("Clicking", "Click"),
            Self::Hover => ("Hovering", "Hover"),
            Self::Type => ("Typing", "Type"),
            Self::Select => ("Selecting", "Select"),
            Self::Key => ("Pressing", "Press"),
            Self::Scroll => ("Scrolling", "Scroll"),
            Self::Wait => ("Waiting", "Wait"),
            Self::Screenshot => ("Taking a screenshot", "Screenshot"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Navigate => Icon::Globe,
            Self::Back => Icon::ArrowLeft,
            Self::Click => glyphs::mouse_pointer_click(),
            Self::Hover => glyphs::mouse_pointer(),
            Self::Type => glyphs::type_text(),
            Self::Select => glyphs::text_cursor_input(),
            Self::Key => glyphs::keyboard(),
            Self::Scroll => glyphs::arrow_down_up(),
            Self::Wait => glyphs::hourglass(),
            Self::Screenshot => glyphs::camera(),
        }
    }

    /// The kind a browser tool's action names (Playwright, browser-use and Stagehand words: `goto`, `fill`,
    /// `press`, `scroll_down`, `browser_click`), and the scroll direction it carries.
    #[must_use]
    pub fn parse(action: &str) -> Option<(Self, Option<&'static str>)> {
        let a = action.trim().to_lowercase().replace(['-', ' '], "_");
        let a = a.strip_prefix("browser_").unwrap_or(&a);
        Some(match a {
            "navigate" | "goto" | "go_to" | "go_to_url" | "open" | "open_url" | "open_tab" | "visit" | "load" => {
                (Self::Navigate, None)
            }
            "back" | "go_back" | "navigate_back" => (Self::Back, None),
            "click" | "tap" | "click_element" | "click_element_by_index" | "act" | "double_click" => {
                (Self::Click, None)
            }
            "hover" | "hover_element" => (Self::Hover, None),
            "type" | "fill" | "input" | "input_text" | "type_text" | "fill_form" => (Self::Type, None),
            "select" | "select_option" | "select_dropdown_option" | "choose" => (Self::Select, None),
            "key" | "press" | "press_key" | "keypress" | "send_keys" | "keyboard" => (Self::Key, None),
            "scroll" => (Self::Scroll, None),
            "scroll_down" => (Self::Scroll, Some("down")),
            "scroll_up" => (Self::Scroll, Some("up")),
            "wait" | "wait_for" | "wait_for_selector" | "wait_for_navigation" => (Self::Wait, None),
            "screenshot" | "take_screenshot" | "capture" => (Self::Screenshot, None),
            _ => return None,
        })
    }
}

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BrowserStepStatus {
    /// Not run yet.
    #[default]
    Pending,
    /// Running now.
    Running,
    /// Done.
    Done,
    /// It failed.
    Error,
}

impl BrowserStepStatus {
    /// Its word for a reader: "Done", "In progress", "Failed", "Not run".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Not run",
            Self::Running => "In progress",
            Self::Done => "Done",
            Self::Error => "Failed",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s.to_lowercase().as_str() {
            "pending" | "queued" | "waiting" => Self::Pending,
            "running" | "active" | "in_progress" | "in-progress" => Self::Running,
            "done" | "complete" | "completed" | "success" | "ok" => Self::Done,
            "error" | "failed" | "failure" => Self::Error,
            _ => return None,
        })
    }
}

/// One step of a browser session.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BrowserStep {
    /// What it does.
    pub kind: BrowserStepKind,
    /// What it acts on, as a person would say it: "Sign in", "Email".
    pub target: Option<String>,
    /// The address, for a navigate step.
    pub url: Option<String>,
    /// The typed text or the picked option.
    pub text: Option<String>,
    /// The key chord, for a key step: "Enter", "Meta+K".
    pub key: Option<String>,
    /// The scroll direction: "down".
    pub direction: Option<String>,
    /// Typed text shows as dots.
    pub secret: bool,
    /// Where it acts, 0 to 1 from the left; moves the cursor there.
    pub x: Option<f32>,
    /// Where it acts, 0 to 1 from the top.
    pub y: Option<f32>,
    /// Where it is; from the tool's state when `None`.
    pub status: Option<BrowserStepStatus>,
    /// Replaces the words written from the fields.
    pub label: Option<String>,
}

impl BrowserStep {
    setters!(
        kind: BrowserStepKind,
        target: Option<String>,
        url: Option<String>,
        text: Option<String>,
        key: Option<String>,
        direction: Option<String>,
        secret: bool,
        status: Option<BrowserStepStatus>,
        label: Option<String>,
    );

    /// A step of `kind`.
    #[must_use]
    pub fn new(kind: BrowserStepKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    /// Open `url`.
    #[must_use]
    pub fn navigate(url: impl Into<String>) -> Self {
        Self::new(BrowserStepKind::Navigate).url(Some(url.into()))
    }

    /// Click `target`.
    #[must_use]
    pub fn click(target: impl Into<String>) -> Self {
        Self::new(BrowserStepKind::Click).target(Some(target.into()))
    }

    /// Type `text` into `target`.
    #[must_use]
    pub fn type_into(target: impl Into<String>, text: impl Into<String>) -> Self {
        Self::new(BrowserStepKind::Type)
            .target(Some(target.into()))
            .text(Some(text.into()))
    }

    /// Press `key`.
    #[must_use]
    pub fn press(key: impl Into<String>) -> Self {
        Self::new(BrowserStepKind::Key).key(Some(key.into()))
    }

    /// Scroll `direction` to `target`.
    #[must_use]
    pub fn scroll(direction: impl Into<String>, target: Option<String>) -> Self {
        Self::new(BrowserStepKind::Scroll)
            .direction(Some(direction.into()))
            .target(target)
    }

    /// Wait for `target`.
    #[must_use]
    pub fn wait_for(target: impl Into<String>) -> Self {
        Self::new(BrowserStepKind::Wait).target(Some(target.into()))
    }

    /// Acts at (`x`, `y`), each 0 to 1.
    #[must_use]
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.x = Some(x.clamp(0.0, 1.0));
        self.y = Some(y.clamp(0.0, 1.0));
        self
    }

    /// A step from a tool's JSON: `{ kind | action | type, target | element | selector, url, text | value, key,
    /// direction, secret, x, y, status, label }`. `None` when it names no kind this reads.
    #[must_use]
    pub fn from_json(v: &Json) -> Option<Self> {
        let action = text_field(Some(v), &["kind", "action", "type", "name", "method"])?;
        Self::from_action(&action, v)
    }

    /// A step of the action `action` (a kind word), its fields from `v`.
    #[must_use]
    pub fn from_action(action: &str, v: &Json) -> Option<Self> {
        let (kind, dir) = BrowserStepKind::parse(action)?;
        let v = Some(v);
        let number = |keys: &[&str]| {
            field(v, keys)
                .and_then(Json::as_f64)
                .map(|n| n.clamp(0.0, 1.0))
                .and_then(|n| format!("{n}").parse::<f32>().ok())
        };
        Some(Self {
            kind,
            target: text_field(
                v,
                &["target", "element", "selector", "ref", "description", "instruction"],
            ),
            url: text_field(v, &["url", "href"]),
            text: text_field(v, &["text", "value", "option"]),
            key: text_field(v, &["key", "keys"]),
            direction: text_field(v, &["direction"]).or_else(|| dir.map(str::to_owned)),
            secret: field(v, &["secret", "sensitive", "password"])
                .and_then(Json::as_bool)
                .unwrap_or(false),
            x: number(&["x"]),
            y: number(&["y"]),
            status: text_field(v, &["status", "state"]).and_then(|s| BrowserStepStatus::parse(&s)),
            label: text_field(v, &["label"]),
        })
    }

    /// The verb and the words after it, as the row shows them: ("Click", "Settings"), ("Type", "“Harbor Goods”
    /// into Team name"). A secret's text is dots.
    #[must_use]
    pub fn words(&self, running: bool) -> (String, String) {
        let (now, done) = self.kind.verbs();
        let verb = if running { now } else { done }.to_owned();
        if let Some(label) = &self.label {
            return (String::new(), label.clone());
        }
        let target = self.target.clone().unwrap_or_default();
        let text = |t: &Option<String>| {
            if self.secret {
                "••••••••".to_owned()
            } else {
                t.clone().unwrap_or_default()
            }
        };
        let rest = match self.kind {
            BrowserStepKind::Navigate => host_path(self.url.as_deref().unwrap_or(&target)),
            BrowserStepKind::Type => joined(&format!("“{}”", text(&self.text)), "into", &target),
            BrowserStepKind::Select => joined(&format!("“{}”", text(&self.text)), "in", &target),
            BrowserStepKind::Key => self.key.clone().unwrap_or(target),
            BrowserStepKind::Scroll => joined(self.direction.as_deref().unwrap_or(""), "to", &target),
            BrowserStepKind::Wait => {
                if target.is_empty() {
                    String::new()
                } else {
                    format!("for {target}")
                }
            }
            BrowserStepKind::Back | BrowserStepKind::Screenshot => String::new(),
            BrowserStepKind::Click | BrowserStepKind::Hover => target,
        };
        (verb, rest)
    }
}

/// `a word b`, or `a` alone when `b` is empty.
fn joined(a: &str, word: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (_, true) => a.to_owned(),
        (true, false) => b.to_owned(),
        (false, false) => format!("{a} {word} {b}"),
    }
}

/// `https://host/path?q` as `host/path`.
fn host_path(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    rest.trim_end_matches('/').to_owned()
}

/// An element drawn in the screenshot's box.
#[derive(Clone)]
pub struct BrowserView(Rc<dyn Fn() -> Element>);

impl BrowserView {
    /// A view `f` builds.
    pub fn new<E: IntoElement>(f: impl Fn() -> E + 'static) -> Self {
        Self(Rc::new(move || f().into_element()))
    }
}

impl std::fmt::Debug for BrowserView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BrowserView")
    }
}

impl PartialEq for BrowserView {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What the page looks like.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowserScreen {
    /// Its pixels.
    Image(ImageSource),
    /// An element sized to fill the box.
    View(BrowserView),
}

// Both kinds compare by identity (shared pixels, the same view), so equality is total.
impl Eq for BrowserScreen {}

/// What a browser session shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolBrowserProps {
    /// The actions in order.
    pub steps: Vec<BrowserStep>,
    /// The current page; the last navigate step's address when `None`.
    pub url: Option<String>,
    /// The page's title, shown in the full size view.
    pub page_title: Option<String>,
    /// What is on screen.
    pub screenshot: Option<BrowserScreen>,
    /// The thumbnail's name; "Screenshot of <url>" when `None`.
    pub screenshot_alt: Option<String>,
    /// Where the cursor is, each 0 to 1; the current step's point when `None`.
    pub cursor: Option<(f32, f32)>,
    /// The screenshot's width over its height. 16 / 10 by default.
    pub aspect_ratio: f32,
    /// The page loading bar; on while a navigate step runs when `None`.
    pub loading: Option<bool>,
    /// The lifecycle it shares with a tool call.
    pub call: ToolCallProps,
}

impl Default for ToolBrowserProps {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            url: None,
            page_title: None,
            screenshot: None,
            screenshot_alt: None,
            cursor: None,
            aspect_ratio: 16.0 / 10.0,
            loading: None,
            call: ToolCallProps::new("browser", ToolDisplayState::InputAvailable),
        }
    }
}

impl ToolBrowserProps {
    setters!(
        steps: Vec<BrowserStep>,
        url: Option<String>,
        page_title: Option<String>,
        screenshot: Option<BrowserScreen>,
        screenshot_alt: Option<String>,
        cursor: Option<(f32, f32)>,
        aspect_ratio: f32,
        loading: Option<bool>,
    );
    tool_setters!();

    /// A session of `steps` in `state`.
    #[must_use]
    pub fn new(steps: Vec<BrowserStep>, state: ToolDisplayState) -> Self {
        Self {
            steps,
            call: ToolCallProps::new("browser", state),
            ..Self::default()
        }
    }

    /// A session from its tool call props. The input is `{ steps | actions: [...] }` or one action
    /// (`{ action: "click", element: "Sign in" }`, or the action in the tool's name: `browser_click`); the output
    /// may carry `url`, `title` and `steps` with live statuses, which win over the input's.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let out = call.output.as_ref();
        let list = |v: Option<&Json>| -> Option<Vec<BrowserStep>> {
            let items = field(v, &["steps", "actions", "plan"])?.as_array()?;
            Some(items.iter().filter_map(BrowserStep::from_json).collect())
        };
        let single = || {
            let v = input.as_ref()?;
            BrowserStep::from_json(v).or_else(|| BrowserStep::from_action(&call.name, v))
        };
        let steps = list(out)
            .or_else(|| list(input.as_ref()))
            .or_else(|| single().map(|s| vec![s]))
            .unwrap_or_default();
        Self {
            steps,
            url: text_field(out, &["url", "current_url"]),
            page_title: text_field(out, &["title", "page_title"]),
            cursor: None,
            call: call.clone(),
            ..Self::default()
        }
    }

    /// Each step's status: its own, else from the tool's state (running: earlier steps done, the last one
    /// running; done: all done; failed: the last one failed; otherwise none run).
    #[must_use]
    pub fn statuses(&self) -> Vec<BrowserStepStatus> {
        let s = self.call.state;
        let denied = self.call.decision.as_ref().is_some_and(|d| !d.approved);
        let last = self.steps.len().saturating_sub(1);
        let any_running = self
            .steps
            .iter()
            .any(|st| st.status == Some(BrowserStepStatus::Running));
        self.steps
            .iter()
            .enumerate()
            .map(|(i, st)| {
                st.status.unwrap_or(match s {
                    ToolDisplayState::OutputAvailable => BrowserStepStatus::Done,
                    ToolDisplayState::OutputError if i == last => BrowserStepStatus::Error,
                    ToolDisplayState::OutputError => BrowserStepStatus::Done,
                    ToolDisplayState::InputAvailable | ToolDisplayState::ApprovalResponded if !denied => {
                        if any_running {
                            BrowserStepStatus::Pending
                        } else if i == last {
                            BrowserStepStatus::Running
                        } else {
                            BrowserStepStatus::Done
                        }
                    }
                    _ => BrowserStepStatus::Pending,
                })
            })
            .collect()
    }

    /// The step running now.
    #[must_use]
    pub fn running_step(&self) -> Option<usize> {
        self.statuses().iter().position(|s| *s == BrowserStepStatus::Running)
    }

    /// The page shown: [`Self::url`], else the last navigate step's address.
    #[must_use]
    pub fn shown_url(&self) -> String {
        self.url
            .clone()
            .or_else(|| {
                self.steps
                    .iter()
                    .rev()
                    .find(|s| s.kind == BrowserStepKind::Navigate)
                    .and_then(|s| s.url.clone())
            })
            .unwrap_or_default()
    }

    /// The cursor: [`Self::cursor`], else the point of the running step or, before it, the last step with one.
    #[must_use]
    pub fn shown_cursor(&self) -> Option<(f32, f32)> {
        self.cursor.or_else(|| {
            let upto = self.running_step().unwrap_or(self.steps.len().saturating_sub(1));
            self.steps
                .iter()
                .take(upto.saturating_add(1))
                .rev()
                .find_map(|s| s.x.zip(s.y))
        })
    }

    /// Whether the loading bar shows: [`Self::loading`], else while a navigate step runs.
    #[must_use]
    pub fn shown_loading(&self) -> bool {
        self.loading.unwrap_or_else(|| {
            self.running_step()
                .and_then(|i| self.steps.get(i))
                .is_some_and(|s| s.kind == BrowserStepKind::Navigate)
        })
    }

    fn alt(&self) -> String {
        self.screenshot_alt
            .clone()
            .unwrap_or_else(|| format!("Screenshot of {}", host_path(&self.shown_url())))
    }
}

/// A step as a row shows it.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// Its place in the plan: steps carry no id, and a plan only grows at its end.
    at: usize,
    step: BrowserStep,
    status: BrowserStepStatus,
}

// A step's points are finite fractions, so equality is total.
impl Eq for Row {}

impl ToolKind for ToolBrowserProps {
    const OPEN_WHILE_RUNNING: bool = true;

    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "browser".to_owned();
        }
        let running = p.state.is_running() && p.decision.as_ref().is_none_or(|d| d.approved);
        p.title = Some(
            if running {
                "Browsing"
            } else if p.state == ToolDisplayState::OutputAvailable {
                "Browsed"
            } else {
                "Browse"
            }
            .to_owned(),
        );
        p.detail = Some(host_path(&self.shown_url()));
        p.icon = Some(glyphs::monitor());
        if p.always_label.is_none() {
            p.always_label = Some("Always allow the browser".to_owned());
        }
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || {
                data.with(|p| {
                    let n = p.steps.len();
                    match p.running_step() {
                        _ if n == 0 => String::new(),
                        Some(i) if p.call.state.is_running() => format!("{} of {n}", i.saturating_add(1)),
                        _ if n == 1 => "1 step".to_owned(),
                        _ => format!("{n} steps"),
                    }
                })
            })
            .named("tool-browser-count")
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        let rows = move || {
            data.with(|p| {
                p.steps
                    .iter()
                    .zip(p.statuses())
                    .enumerate()
                    .map(|(at, (step, status))| Row {
                        at,
                        step: step.clone(),
                        status,
                    })
                    .collect::<Vec<_>>()
            })
        };
        div()
            .named("tool-browser")
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(16.0)
            .child(
                div()
                    .named("tool-browser-steps")
                    .role(Role::List)
                    .aria_label("Steps".to_owned())
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(each(rows, |r| r.at, move |row| step_row(c, row))),
            )
            .child(show(
                move || data.with(|p| p.screenshot.is_some()),
                move || thumbnail(c, data),
            ))
            .into_element()
    }
}

/// One step: icon, verb, words, and a spinner while it runs. Heard as its words then its status.
fn step_row(c: ChatcnHandle, row: gui::component::Row<Row, usize>) -> gui::Div {
    let status = move || row.with_item(|r| r.status);
    let words = move || row.with_item(|r| r.step.words(r.status == BrowserStepStatus::Running));
    let red = move || c.get().status.red.fg;
    div()
        .named("tool-browser-step")
        .role(Role::ListItem)
        .aria_label(move || {
            let (verb, rest) = words();
            let text = [verb, rest]
                .into_iter()
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            Some(format!("{text}, {}", status().label()))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(24.0)
        .text_size(13.0)
        .opacity(move || {
            if status() == BrowserStepStatus::Pending {
                0.6
            } else {
                1.0
            }
        })
        .child(
            div()
                .aria_hidden(true)
                .size(16.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .icon_size(14.0)
                .text_color(move || {
                    if status() == BrowserStepStatus::Error {
                        red()
                    } else {
                        c.get().fg_subtle
                    }
                })
                .child(dynamic_view(
                    move || {
                        if status() == BrowserStepStatus::Error {
                            Icon::CircleX
                        } else {
                            row.with_item(|r| r.step.kind.icon())
                        }
                    },
                    |i: &Icon| icon(*i),
                )),
        )
        .child(dynamic_view(
            move || status() == BrowserStepStatus::Running,
            move |running: &bool| {
                let verb = text_bound(move || words().0)
                    .named("tool-browser-verb")
                    .font_weight(500)
                    .text_color(move || c.get().fg);
                if *running && !motion::reduced() {
                    verb.shimmer(motion::shimmer()).into_element()
                } else {
                    verb.into_element()
                }
            },
        ))
        .child(dynamic_view(
            move || {
                row.with_item(|r| {
                    if r.step.label.is_some() {
                        None
                    } else {
                        Some(r.step.kind)
                    }
                })
            },
            move |kind: &Option<BrowserStepKind>| {
                let words = text_bound(move || words().1).truncate(true);
                if *kind == Some(BrowserStepKind::Navigate) {
                    words
                        .named("tool-browser-words")
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .into_element()
                } else if *kind == Some(BrowserStepKind::Key) {
                    words
                        .named("tool-browser-key")
                        .padding_x(5.0)
                        .text_size(11.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.xs)
                        .text_color(move || c.get().fg_muted)
                        .into_element()
                } else {
                    words
                        .named("tool-browser-words")
                        .text_color(move || c.get().fg_muted)
                        .into_element()
                }
            },
        ))
        .child(show(
            move || status() == BrowserStepStatus::Running,
            move || shadcn::spinner().size(12.0).named("tool-browser-spinner"),
        ))
}

/// The thumbnail: the address bar, the page and the cursor, as a button that opens it full size.
fn thumbnail(c: ChatcnHandle, data: Computed<ToolBrowserProps>) -> Element {
    let title = move || data.with(|p| p.page_title.clone().unwrap_or_else(|| host_path(&p.shown_url())));
    let i = Interaction::new();
    let trigger = div()
        .named("tool-browser-thumb")
        .role(Role::Button)
        .aria_label(move || Some(data.with(ToolBrowserProps::alt)))
        .focusable()
        .interaction(i)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .flex_shrink(0.0)
        .child(screen(c, data, THUMB_WIDTH, "tool-browser-cursor"));
    dialog(DialogSize::Xl, text_bound(title), move |p| {
        p.named("tool-browser-full")
            .child(screen(c, data, FULL_WIDTH, "tool-browser-full-cursor"))
    })
    .trigger(trigger)
    .into_element()
}

/// The page in a box `width` wide: an address bar, the screenshot, the loading bar and the cursor.
fn screen(c: ChatcnHandle, data: Computed<ToolBrowserProps>, width: f32, cursor_name: &'static str) -> gui::Div {
    let height = move || width / data.with(|p| p.aspect_ratio.max(0.1));
    let cursor = move || data.with(ToolBrowserProps::shown_cursor);
    div()
        .width(width)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || Radii::concentric(c.get().radius.lg, 4.0))
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .child(
            div()
                .position(Position::Relative)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(24.0)
                .padding_x(8.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .icon_size(11.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(glyphs::lock()).aria_hidden(true))
                .child(
                    text_bound(move || data.with(|p| host_path(&p.shown_url())))
                        .font_family(move || c.mono())
                        .text_size(11.0)
                        .truncate(true),
                )
                .child(show(
                    move || data.with(ToolBrowserProps::shown_loading),
                    move || {
                        div()
                            .named("tool-browser-loading")
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .left(0.0)
                            .bottom(-1.0)
                            .height(2.0)
                            .width(width * 0.4)
                            .background(move || c.get().accent)
                            .animation((!motion::reduced()).then(|| {
                                Animation::new(
                                    vec![
                                        Keyframe::new(0.0, Pose::default().translate_x(Some(Calc::fraction(-1.0)))),
                                        Keyframe::new(1.0, Pose::default().translate_x(Some(Calc::fraction(2.5)))),
                                    ],
                                    1.2,
                                    motion::EASE_IN_OUT,
                                )
                                .infinite()
                            }))
                    },
                )),
        )
        .child(
            div()
                .position(Position::Relative)
                .width(width)
                .height(height)
                .overflow(Overflow::Hidden)
                .child(dynamic_view(
                    move || data.with(|p| p.screenshot.clone()),
                    move |shot: &Option<BrowserScreen>| match shot {
                        Some(BrowserScreen::Image(src)) => {
                            image(src.clone()).width(width).height(height).into_element()
                        }
                        Some(BrowserScreen::View(v)) => (v.0)(),
                        None => div().into_element(),
                    },
                ))
                .child(show(
                    move || cursor().is_some(),
                    move || {
                        div()
                            .named(cursor_name)
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .left(0.0)
                            .top(0.0)
                            .size(14.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().fg)
                            .translate_x(move || Calc::px(cursor().map_or(0.0, |(x, _)| x * width)))
                            .translate_y(move || Calc::px(cursor().map_or(0.0, |(_, y)| y * height())))
                            .transition(Properties::TRANSFORM)
                            .duration_ms(move || if motion::reduced() { 0.0 } else { GLIDE_MS })
                            .ease(motion::EASE_IN_OUT)
                            .child(icon(glyphs::mouse_pointer()))
                    },
                )),
        )
}

tool_builder!(
    ToolBrowser,
    ToolBrowserProps,
    tool_browser,
    tool_browser_part,
    "browser session"
);

/// The browser renderer under every name in [`TOOL_BROWSER_NAMES`].
#[must_use]
pub fn tool_browser_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_BROWSER_NAMES, |s| tool_browser_part(move || s.get()))
}
