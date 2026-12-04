//! Agents window: every coding agent you run, wherever it runs. A sidebar groups the agents by where they run
//! (this machine, cloud sandboxes, SSH hosts), each on its own branch and worktree; the main area shows them as tabs
//! or as a grid of panes. A pane shows the agent's status, its activity as it streams in, a band asking to approve
//! what a waiting agent wants to do, a failure with how to fix it, and a footer with its clock, diff, tokens and cost.
//!
//! The sidebar is a navigation landmark with a group per place; the agent shown is marked current, and Up, Down,
//! Home and End move between agents. The tab strip moves with Left and Right. Tab goes on into the pane: Stop,
//! Approve, Review changes. Every status is its own glyph and its name in words, never colour alone; waiting agents
//! say Needs you. An offline place dims its agents and offers Reconnect. In a narrow window the sidebar becomes a
//! menu in the toolbar. New activity rises 4 px as it fades in over 180 ms (the fade alone under reduced motion); the
//! feed follows the newest line only while you are at its end; a running line shimmers.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{Row, dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    AriaCurrent, Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Live, Model, NamedKey, Role, Signal, div,
    icon, text, text_bound,
};
use shadcn::{MessageScrollerDefaultScrollPosition, MessageScrollerProps, ShimmerExt};

use crate::code::glyphs;
use crate::code::parts::{bar, counts, ghost, outline, pressed, solid};
use crate::code::{format_cents, format_clock, format_tokens};
use crate::motion;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Below this window width the sidebar becomes a menu in the toolbar.
const NARROW: f32 = 640.0;

/// Where an agent is in its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentRunState {
    /// Waiting for a slot.
    Queued,
    /// Working.
    #[default]
    Running,
    /// Waiting on you: an approval or an answer.
    Waiting,
    /// Finished, ready to review.
    Done,
    /// Stopped with an error.
    Failed,
    /// Stopped by you.
    Stopped,
}

impl AgentRunState {
    /// The status in words.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Done => "Ready to review",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
        }
    }
}

/// What kind of place an agent runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LocationKind {
    /// This machine.
    #[default]
    Local,
    /// A cloud sandbox.
    Cloud,
    /// A host reached over SSH.
    Ssh,
}

/// A place agents run in.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentLocation {
    /// Stable id: the agents' `location`.
    pub id: String,
    /// Its name: `This laptop`, `build-02`.
    pub name: String,
    /// What kind of place it is.
    pub kind: LocationKind,
    /// Not reachable: its agents dim and Reconnect is offered.
    pub offline: bool,
}

impl AgentLocation {
    /// Place `id`, named `name`, of `kind`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: LocationKind) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            offline: false,
        }
    }

    setters!(offline: bool,);
}

/// What an activity line records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ActivityKind {
    /// A search: its text is the query.
    Search,
    /// A file read: its text is the path.
    Read,
    /// A thought, in prose.
    Thought,
    /// A file edited: its text is the path.
    Edit,
    /// A file created: its text is the path.
    Create,
    /// A command run: its text is the command.
    Run,
    /// A message to you, in prose.
    #[default]
    Message,
}

impl ActivityKind {
    /// The verb before the line's text, done or under way; none for prose.
    #[must_use]
    pub const fn verb(self, running: bool) -> Option<&'static str> {
        Some(match (self, running) {
            (Self::Search, false) => "Searched for",
            (Self::Search, true) => "Searching for",
            (Self::Read, false) => "Read",
            (Self::Read, true) => "Reading",
            (Self::Edit, false) => "Edited",
            (Self::Edit, true) => "Editing",
            (Self::Create, false) => "Created",
            (Self::Create, true) => "Creating",
            (Self::Run, false) => "Ran",
            (Self::Run, true) => "Running",
            (Self::Thought | Self::Message, _) => return None,
        })
    }

    const fn glyph(self) -> Icon {
        match self {
            Self::Search => Icon::Search,
            Self::Read => Icon::FileText,
            Self::Thought => Icon::Route,
            Self::Edit => Icon::FilePen,
            Self::Create => Icon::FilePlus,
            Self::Run => Icon::SquareTerminal,
            Self::Message => Icon::MessageCircleDashed,
        }
    }
}

/// One line of an agent's activity.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentActivity {
    /// Stable id within the agent.
    pub id: String,
    /// What it records.
    pub kind: ActivityKind,
    /// The query, path or command (set in mono), or the prose of a thought or message.
    pub text: String,
    /// What came of it: `+6 -3`, `32 passed`, `exit 1`.
    pub result: Option<String>,
    /// Under way: the line shimmers.
    pub running: bool,
    /// It failed: its glyph is red.
    pub failed: bool,
}

impl AgentActivity {
    /// Line `id`: `kind` on `text`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ActivityKind, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(result: Option<String>, running: bool, failed: bool,);

    /// The line in words: `Edited src/a.ts +6 -3`.
    #[must_use]
    pub fn words(&self) -> String {
        let mut w = self
            .kind
            .verb(self.running)
            .map_or_else(String::new, |v| format!("{v} "));
        w.push_str(&self.text);
        if let Some(r) = &self.result {
            w.push(' ');
            w.push_str(r);
        }
        w
    }
}

/// What a waiting agent asks to do.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentRequest {
    /// The question: `Run a migration on staging?`.
    pub title: String,
    /// The command or change it would run.
    pub command: Option<String>,
}

impl AgentRequest {
    /// A request asking `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            command: None,
        }
    }

    setters!(command: Option<String>,);
}

/// One agent.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct WorkspaceAgent {
    /// Stable id.
    pub id: String,
    /// Its task.
    pub title: String,
    /// Where it is in its run.
    pub status: AgentRunState,
    /// The id of the place it runs in.
    pub location: String,
    /// Its branch.
    pub branch: String,
    /// Its worktree on disk.
    pub worktree: String,
    /// When it started, on `gui::clock`: while it runs its clock counts from here.
    pub started_at: Option<Duration>,
    /// How long it ran, in seconds, for one not running (or running with no start).
    pub elapsed: u64,
    /// What it did, oldest first.
    pub activity: Vec<AgentActivity>,
    /// What it asks you to approve, while waiting.
    pub request: Option<AgentRequest>,
    /// Why it failed and how to fix it.
    pub error: Option<String>,
    /// Lines added.
    pub additions: usize,
    /// Lines removed.
    pub deletions: usize,
    /// Tokens used.
    pub tokens: u64,
    /// What it cost, in cents.
    pub cost_cents: u64,
}

impl WorkspaceAgent {
    /// Agent `id` on `title`, `status`, running in place `location` on `branch`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        status: AgentRunState,
        location: impl Into<String>,
        branch: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status,
            location: location.into(),
            branch: branch.into(),
            ..Self::default()
        }
    }

    setters!(
        worktree: String,
        started_at: Option<Duration>,
        elapsed: u64,
        activity: Vec<AgentActivity>,
        request: Option<AgentRequest>,
        error: Option<String>,
        additions: usize,
        deletions: usize,
        tokens: u64,
        cost_cents: u64,
    );

    /// Whether it waits on you.
    #[must_use]
    pub fn needs_you(&self) -> bool {
        self.status == AgentRunState::Waiting
    }

    /// Its clock in seconds at clock time `now`: from `started_at` while it runs, else `elapsed`.
    #[must_use]
    pub fn seconds_at(&self, now: Duration) -> u64 {
        match (self.status, self.started_at) {
            (AgentRunState::Running, Some(from)) => now.saturating_sub(from).as_secs(),
            _ => self.elapsed,
        }
    }

    fn ticks(&self) -> bool {
        self.status == AgentRunState::Running && self.started_at.is_some()
    }

    /// What its approval band answers: the same request asked again is the same answer.
    fn asked(&self) -> Option<String> {
        self.request
            .as_ref()
            .filter(|_| self.needs_you())
            .map(|r| format!("{}\u{1f}{}", r.title, r.command.clone().unwrap_or_default()))
    }
}

/// How the main area shows the agents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentsView {
    /// One agent at a time, chosen by a tab.
    #[default]
    Tabs,
    /// Every agent at once.
    Grid,
}

/// What an agents window shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentsWindowProps {
    /// The agents.
    pub agents: Vec<WorkspaceAgent>,
    /// The places they run in, in sidebar order.
    pub locations: Vec<AgentLocation>,
    /// Not loaded: a sidebar skeleton.
    pub loading: bool,
    /// The window's height.
    pub height: f32,
}

impl Default for AgentsWindowProps {
    fn default() -> Self {
        Self {
            agents: Vec::new(),
            locations: Vec::new(),
            loading: false,
            height: 640.0,
        }
    }
}

impl AgentsWindowProps {
    setters!(agents: Vec<WorkspaceAgent>, locations: Vec<AgentLocation>, loading: bool, height: f32,);

    /// `agents` running in `locations`.
    #[must_use]
    pub fn new(agents: Vec<WorkspaceAgent>, locations: Vec<AgentLocation>) -> Self {
        Self {
            agents,
            locations,
            ..Self::default()
        }
    }

    /// The sidebar's groups in order: each place with its agents, then a group for each place an agent names that
    /// is not listed (named by its id), so every agent is reachable.
    #[must_use]
    pub fn groups(&self) -> Vec<(AgentLocation, Vec<WorkspaceAgent>)> {
        let mut places = self.locations.clone();
        for a in &self.agents {
            if !places.iter().any(|l| l.id == a.location) {
                places.push(AgentLocation::new(
                    a.location.clone(),
                    a.location.clone(),
                    LocationKind::Local,
                ));
            }
        }
        places
            .into_iter()
            .map(|l| {
                let mine = self.agents.iter().filter(|a| a.location == l.id).cloned().collect();
                (l, mine)
            })
            .collect()
    }

    /// The agents' ids in sidebar order.
    #[must_use]
    pub fn order(&self) -> Vec<String> {
        self.groups()
            .into_iter()
            .flat_map(|(_, agents)| agents.into_iter().map(|a| a.id))
            .collect()
    }

    /// How many agents wait on you.
    #[must_use]
    pub fn needing_you(&self) -> usize {
        self.agents.iter().filter(|a| a.needs_you()).count()
    }

    fn place(&self, id: &str) -> Option<&AgentLocation> {
        self.locations.iter().find(|l| l.id == id)
    }
}

/// A pane the caller draws for an agent: handed the agent (tracked) and whether it is a compact grid pane.
pub type RenderPane = Rc<dyn Fn(Computed<WorkspaceAgent>, bool) -> Element>;

/// An agents window being built.
#[must_use]
pub struct AgentsWindow {
    props: Value<AgentsWindowProps>,
    value: Bind<String>,
    view: Bind<AgentsView>,
    hands: Hands,
}

/// The app's handlers. Not props: set once when the window is built.
#[derive(Clone, Default)]
struct Hands {
    approve: Option<Callback<String>>,
    deny: Option<Callback<String>>,
    stop: Option<Callback<String>>,
    retry: Option<Callback<String>>,
    review: Option<Callback<String>>,
    new_agent: Option<Callback<()>>,
    reconnect: Option<Callback<String>>,
    pane: Option<RenderPane>,
}

/// An agents window of `props` (a value, or a closure that reads the agents as they stream).
pub fn agents_window<M>(props: impl IntoValue<AgentsWindowProps, M>) -> AgentsWindow {
    AgentsWindow {
        props: props.into_value(),
        value: Bind::default(),
        view: Bind::default(),
        hands: Hands::default(),
    }
}

impl AgentsWindow {
    /// The agent shown is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The agent shown at first (else the first in the sidebar).
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears the agent shown change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Tabs or grid is the caller's, both ways.
    pub fn view(mut self, model: impl Into<Model<AgentsView>>) -> Self {
        self.view = self.view.with_model(model);
        self
    }

    /// Tabs or grid at first (tabs if not given).
    pub fn default_view(mut self, view: AgentsView) -> Self {
        self.view = self.view.with_default(view);
        self
    }

    /// Hears the view change.
    pub fn on_view_change(mut self, f: impl Into<Callback<AgentsView>>) -> Self {
        self.view = self.view.on_change(f);
        self
    }

    /// Hears Approve on a waiting agent's request, with its id; once per request.
    pub fn on_approve(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.approve = Some(Callback::new(f));
        self
    }

    /// Hears Deny on a waiting agent's request, with its id; once per request.
    pub fn on_deny(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.deny = Some(Callback::new(f));
        self
    }

    /// Shows Stop on a running agent; hears it once per run.
    pub fn on_stop(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.stop = Some(Callback::new(f));
        self
    }

    /// Shows Retry on a failed agent; hears it once per failure.
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.retry = Some(Callback::new(f));
        self
    }

    /// Shows Review changes on a finished agent.
    pub fn on_review(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.review = Some(Callback::new(f));
        self
    }

    /// Shows New agent in the sidebar and the empty state.
    pub fn on_new_agent(mut self, f: impl Fn() + 'static) -> Self {
        self.hands.new_agent = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Reconnect on an offline place; hears its id.
    pub fn on_reconnect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.hands.reconnect = Some(Callback::new(f));
        self
    }

    /// Draws each pane with `f` instead of the default: handed the agent (tracked) and whether it is a compact grid
    /// pane.
    pub fn render_pane(mut self, f: impl Fn(Computed<WorkspaceAgent>, bool) -> Element + 'static) -> Self {
        self.hands.pane = Some(Rc::new(f));
        self
    }
}

/// An action the window reported once, until its agent moves on.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Sent {
    /// Approve or Deny on the request with this key.
    Answer(String),
    /// Stop or Retry while the agent had this status.
    Action(AgentRunState),
}

/// The window's state behind its parts. `Copy`.
#[derive(Clone, Copy)]
struct Win {
    c: ChatcnHandle,
    data: Computed<AgentsWindowProps>,
    value: once::UseModel<String>,
    view: once::UseModel<AgentsView>,
    /// The clock time the running clocks count to, a second at a time.
    now: Signal<Duration>,
    /// Reports made, by agent id.
    sent: Signal<BTreeMap<String, Sent>>,
    /// The sidebar agent that should take focus.
    want_side: Signal<Option<String>>,
    /// The tab that should take focus.
    want_tab: Signal<Option<String>>,
    /// The narrow menu is open.
    menu: Signal<bool>,
}

impl Win {
    /// The agent shown: the one chosen while it exists, else the first in the sidebar.
    fn active(self) -> Option<String> {
        let v = self.value.get().filter(|v| !v.is_empty());
        self.data.with(|p| {
            v.filter(|v| p.agents.iter().any(|a| &a.id == v))
                .or_else(|| p.order().into_iter().next())
        })
    }

    fn is_active(self, id: &str) -> bool {
        self.active().as_deref() == Some(id)
    }

    fn grid(self) -> bool {
        self.view.get().unwrap_or_default() == AgentsView::Grid
    }

    fn pick(self, id: String) {
        self.value.set(id);
    }

    fn agent(self, id: &str) -> Option<WorkspaceAgent> {
        self.data.with(|p| p.agents.iter().find(|a| a.id == id).cloned())
    }

    /// Move from `from` by `key` through `ids` (wrapping; Home and End to the ends); the id moved to.
    fn step(ids: &[String], from: &str, key: NamedKey) -> Option<String> {
        let at = ids.iter().position(|i| i == from)?;
        let last = ids.len().saturating_sub(1);
        let to = match key {
            NamedKey::ArrowDown | NamedKey::ArrowRight => {
                if at >= last {
                    0
                } else {
                    at.saturating_add(1)
                }
            }
            NamedKey::ArrowUp | NamedKey::ArrowLeft => at.checked_sub(1).unwrap_or(last),
            NamedKey::Home => 0,
            NamedKey::End => last,
            _ => return None,
        };
        ids.get(to).cloned()
    }

    /// Whether the action `what` on agent `id` was already reported for its state now.
    fn was_sent(self, id: &str, what: &Sent) -> bool {
        self.sent.with(|s| s.get(id) == Some(what))
    }

    /// Report `what` on agent `id` through `f`, once until the agent moves on.
    fn send(self, id: &str, what: Sent, f: Option<&Callback<String>>) {
        let Some(f) = f else { return };
        let now = gui::untrack(move || self.agent(id));
        let Some(a) = now else { return };
        let still = match &what {
            Sent::Answer(key) => a.asked().as_ref() == Some(key),
            Sent::Action(st) => a.status == *st,
        };
        if !still || gui::untrack(|| self.was_sent(id, &what)) {
            return;
        }
        self.sent.update(|s| {
            s.insert(id.to_owned(), what);
        });
        let _ = f.call(id.to_owned());
    }
}

impl IntoElement for AgentsWindow {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            view,
            hands,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let w = Win {
                c,
                data,
                value: once::use_model(value),
                view: once::use_model(view),
                now: Signal::new(clock::current_time()),
                sent: Signal::new(BTreeMap::new()),
                want_side: Signal::new(None),
                want_tab: Signal::new(None),
                menu: Signal::new(false),
            };
            ticker(w);
            // A report is kept only while its agent is still where it was when reported: a new request, a new
            // run or a new failure can be answered again, and an agent that left the data leaves no entry.
            let sent = w.sent;
            let _prune = gui::watch(
                move || {
                    data.with(|p| {
                        p.agents
                            .iter()
                            .map(|a| (a.id.clone(), a.status, a.asked()))
                            .collect::<Vec<_>>()
                    })
                },
                move |now: &Vec<(String, AgentRunState, Option<String>)>, _| {
                    let keep = |id: &String, what: &Sent| {
                        now.iter().any(|(i, st, asked)| {
                            i == id
                                && match what {
                                    Sent::Answer(key) => asked.as_ref() == Some(key),
                                    Sent::Action(was) => st == was,
                                }
                        })
                    };
                    if sent.with_untracked(|s| s.iter().any(|(id, what)| !keep(id, what))) {
                        sent.update(|s| s.retain(|id, what| keep(id, what)));
                    }
                },
            );
            let narrow = || gui::environment::window_size().is_some_and(|(width, _)| width < NARROW);
            let side_hands = hands.clone();
            div()
                .named("agents-window")
                .display(Display::Flex)
                .width(Length::Fraction(1.0))
                .height(move || data.with(|p| p.height))
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .text_color(move || c.get().fg)
                .child(show(move || !narrow(), move || sidebar(w, &side_hands, false)))
                .child(main(w, hands, narrow))
        })
        .into_element()
    }
}

/// One timer, once a second, while some agent runs with a start time; cancelled when none does.
fn ticker(w: Win) {
    let timer = Signal::new(None::<TimerId>);
    let live = move || w.data.with(|p| p.agents.iter().any(WorkspaceAgent::ticks));
    let stop = move || {
        // At cleanup the instance's signals may already be gone.
        if !timer.is_alive() {
            return;
        }
        if let Some(t) = timer.get_untracked() {
            clock::cancel(t);
        }
        timer.set(None);
    };
    let arm = move || {
        stop();
        w.now.set(clock::current_time());
        tick(w.now, timer);
    };
    if gui::untrack(live) {
        arm();
    }
    let _w = gui::watch(live, move |on, _| if *on { arm() } else { stop() });
    gui::on_cleanup(stop);
}

fn tick(now: Signal<Duration>, timer: Signal<Option<TimerId>>) {
    let t = clock::after(Duration::from_secs(1), move || {
        if !now.is_alive() {
            return;
        }
        now.set(clock::current_time());
        tick(now, timer);
    });
    timer.set(Some(t));
}

/// The sidebar: a navigation landmark with a group per place. In the narrow menu it fills the popover.
fn sidebar(w: Win, hands: &Hands, in_menu: bool) -> Div {
    let c = w.c;
    let data = w.data;
    let new_agent = hands.new_agent.clone();
    let reconnect = hands.reconnect.clone();
    div()
        .named(if in_menu {
            "agents-window-menu-list"
        } else {
            "agents-window-sidebar"
        })
        .role(Role::Navigation)
        .aria_label("Agents")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(if in_menu { 260.0 } else { 256.0 })
        .flex_shrink(0.0)
        .border_right(if in_menu { 0.0 } else { 1.0 })
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(48.0)
                .padding_left(16.0)
                .padding_right(10.0)
                .child(text("Agents").text_size(13.0).font_weight(600))
                .child(show(
                    move || data.with(AgentsWindowProps::needing_you) > 0,
                    move || {
                        text_bound(move || format!("{} need you", data.with(AgentsWindowProps::needing_you)))
                            .named("agents-window-need-you")
                            .text_size(11.5)
                            .font_weight(500)
                            .text_color(move || c.get().status.amber.fg)
                    },
                ))
                .child(div().flex_grow(1.0))
                .child(show(move || new_agent.is_some() && !data.with(|p| p.loading), {
                    let new_agent = hands.new_agent.clone();
                    move || {
                        let f = new_agent.clone();
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                            .named("agents-window-new")
                            .into_div()
                            .aria_label("New agent")
                            .text_color(move || c.get().fg_subtle)
                            .on_click(move |_| {
                                if let Some(f) = &f {
                                    let _ = f.call(());
                                }
                            })
                            .child(icon(Icon::Plus).size(14.0))
                    }
                })),
        )
        .child(
            show(
                move || data.with(|p| p.loading),
                move || {
                    [150.0, 110.0, 140.0, 100.0].into_iter().fold(
                        div()
                            .named("agents-window-skeleton")
                            .role(Role::Status)
                            .aria_label("Loading agents")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .padding_x(16.0)
                            .padding_top(8.0),
                        move |col, width| col.child(bar(c, width)),
                    )
                },
            )
            .or_else(move || {
                let reconnect = reconnect.clone();
                div()
                    .named("agents-window-groups")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(14.0)
                    .padding_x(8.0)
                    .padding_bottom(12.0)
                    .overflow_y(Overflow::Scroll)
                    .flex_grow(1.0)
                    .child(each(
                        move || data.with(AgentsWindowProps::groups),
                        |g: &(AgentLocation, Vec<WorkspaceAgent>)| g.0.id.clone(),
                        move |row| group(w, row, reconnect.clone(), in_menu),
                    ))
            }),
        )
}

/// A place's group: its glyph, name and count (or Reconnect when offline), then its agents.
fn group(
    w: Win,
    row: Row<(AgentLocation, Vec<WorkspaceAgent>), String>,
    reconnect: Option<Callback<String>>,
    in_menu: bool,
) -> Div {
    let c = w.c;
    let place = move || row.with_item(|(l, _)| l.clone());
    let offline = move || row.with_item(|(l, _)| l.offline);
    let can_reconnect = reconnect.is_some();
    div()
        .named("agents-window-group")
        .role(Role::Group)
        .aria_label(move || {
            let l = place();
            Some(if l.offline {
                format!("{}, offline", l.name)
            } else {
                l.name
            })
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(24.0)
                .padding_x(8.0)
                .text_size(11.5)
                .font_weight(500)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || row.with_item(|(l, _)| l.kind),
                    |k: &LocationKind| place_glyph(*k).size(13.0).aria_hidden(true),
                ))
                .child(
                    text_bound(move || place().name)
                        .aria_hidden(true)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .truncate(true),
                )
                .child(
                    show(
                        move || offline() && can_reconnect,
                        move || {
                            let f = reconnect.clone();
                            shadcn::button(shadcn::ButtonVariant::Link, shadcn::ButtonSize::Xs)
                                .named("agents-window-reconnect")
                                .into_div()
                                .aria_label(move || Some(format!("Reconnect {}", place().name)))
                                .height(20.0)
                                .padding_x(0.0)
                                .text_size(11.5)
                                .text_color(move || c.get().status.amber.fg)
                                .on_click(move |_| {
                                    if let Some(f) = &f {
                                        let _ = f.call(place().id);
                                    }
                                })
                                .child(text("Reconnect").aria_hidden(true))
                        },
                    )
                    .or_else(move || {
                        show(offline, move || {
                            text("Offline")
                                .named("agents-window-offline")
                                .aria_hidden(true)
                                .text_color(move || c.get().status.amber.fg)
                        })
                        .or_else(move || {
                            text_bound(move || row.with_item(|(_, a)| a.len().to_string()))
                                .aria_hidden(true)
                                .tabular_nums(true)
                        })
                    }),
                ),
        )
        .child(
            show(
                move || row.with_item(|(_, a)| a.is_empty()),
                move || {
                    text("No agents here.")
                        .named("agents-window-group-empty")
                        .padding_x(8.0)
                        .padding_y(4.0)
                        .text_size(11.5)
                        .text_color(move || c.get().fg_subtle)
                },
            )
            .or_else(move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .opacity(move || if offline() { 0.55 } else { 1.0 })
                    .child(each(
                        move || row.with_item(|(_, a)| a.clone()),
                        |a: &WorkspaceAgent| a.id.clone(),
                        move |agent| once::component(move || side_item(w, agent, in_menu)).into_element(),
                    ))
            }),
        )
}

/// A sidebar agent: its glyph, title, branch and what stands out (Needs you, the diff, the clock). The one shown is
/// current and the only tab stop; Up, Down, Home and End move between agents.
fn side_item(w: Win, row: Row<WorkspaceAgent, String>, in_menu: bool) -> Div {
    let c = w.c;
    let key = Signal::new(row.key());
    let focus = FocusHandle::new();
    let _f = gui::watch(
        move || key.with_untracked(|k| w.want_side.with(|x| x.as_deref() == Some(k.as_str()))),
        move |hit, _| {
            if *hit {
                focus.focus();
                w.want_side.set(None);
            }
        },
    );
    let on = move || key.with_untracked(|k| w.is_active(k));
    let status = move || row.with_item(|a| a.status);
    let choose = move || {
        w.pick(key.get_untracked());
        if in_menu {
            w.menu.set(false);
        }
    };
    div()
        .named("agents-window-agent")
        .role(Role::Link)
        .aria_current(move || on().then_some(AriaCurrent::Page))
        .aria_label(move || Some(row.with_item(|a| format!("{}, {}, {}", a.title, a.status.words(), a.branch))))
        .track_focus(focus)
        .focusable()
        .tab_stop(on)
        .on_click(move |_| choose())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                choose();
                return true;
            }
            for k in [NamedKey::ArrowUp, NamedKey::ArrowDown, NamedKey::Home, NamedKey::End] {
                if ev.is(k) {
                    let ids = w.data.with_untracked(AgentsWindowProps::order);
                    if let Some(to) = Win::step(&ids, &key.get_untracked(), k) {
                        w.pick(to.clone());
                        w.want_side.set(Some(to));
                    }
                    return true;
                }
            }
            false
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .background(move || on().then(|| c.get().fill_active))
        .child(status_mark(c, status, 14.0).margin_top(2.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || row.with_item(|a| a.title.clone()))
                        .aria_hidden(true)
                        .text_size(12.5)
                        .font_weight(500)
                        .nowrap(true)
                        .truncate(true),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(
                            text_bound(move || row.with_item(|a| a.branch.clone()))
                                .aria_hidden(true)
                                .font_family(move || c.mono())
                                .text_size(11.5)
                                .text_color(move || c.get().fg_muted)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .nowrap(true)
                                .truncate(true),
                        )
                        .child(dynamic_view(
                            move || match status() {
                                AgentRunState::Waiting => 0_u8,
                                AgentRunState::Done => 1,
                                _ => 2,
                            },
                            move |k: &u8| match k {
                                0 => text("Needs you")
                                    .named("agents-window-needs-you")
                                    .aria_hidden(true)
                                    .text_size(11.5)
                                    .font_weight(500)
                                    .text_color(move || c.get().status.amber.fg)
                                    .flex_shrink(0.0)
                                    .into_element(),
                                1 => counts(c, move || row.with_item(|a| (a.additions, a.deletions)))
                                    .aria_hidden(true)
                                    .text_size(11.5)
                                    .into_element(),
                                _ => text_bound(move || {
                                    let now = w.now.get();
                                    format_clock(row.with_item(|a| a.seconds_at(now)))
                                })
                                .named("agents-window-clock")
                                .aria_hidden(true)
                                .font_family(move || c.mono())
                                .text_size(11.5)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted)
                                .flex_shrink(0.0)
                                .into_element(),
                            },
                        )),
                ),
        )
}

/// A place's glyph: a laptop, a cloud or a server.
fn place_glyph(kind: LocationKind) -> gui::IconElement {
    icon(match kind {
        LocationKind::Local => glyphs::laptop(),
        LocationKind::Cloud => Icon::Cloud,
        LocationKind::Ssh => glyphs::server(),
    })
}

/// An agent's status as its glyph, in its tint. Decorative: the words say it.
fn status_mark(c: ChatcnHandle, s: impl Fn() -> AgentRunState + Copy + 'static, size: f32) -> Div {
    div()
        .named("agents-window-mark")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(size)
        .flex_shrink(0.0)
        .icon_size(size)
        .text_color(move || status_ink(c, s()))
        .child(dynamic_view(s, move |s: &AgentRunState| {
            let el = match s {
                AgentRunState::Queued => icon(Icon::CircleDashed).into_element(),
                AgentRunState::Running => shadcn::spinner().size(size).into_element(),
                AgentRunState::Waiting => icon(glyphs::hand()).into_element(),
                AgentRunState::Done => icon(Icon::CircleCheck).into_element(),
                AgentRunState::Failed => icon(Icon::CircleX).into_element(),
                AgentRunState::Stopped => icon(glyphs::circle_stop()).into_element(),
            };
            div().animation(motion::swap_in(0.9)).child(el)
        }))
}

fn status_ink(c: ChatcnHandle, s: AgentRunState) -> gui::Color {
    let t = c.get();
    match s {
        AgentRunState::Running => t.status.blue.fg,
        AgentRunState::Waiting => t.status.amber.fg,
        AgentRunState::Done => t.status.green.fg,
        AgentRunState::Failed => t.status.red.fg,
        AgentRunState::Queued | AgentRunState::Stopped => t.fg_subtle,
    }
}

/// The main area: the toolbar (the narrow menu, the tab strip or the count, the view switch) over the panes.
fn main(w: Win, hands: Hands, narrow: fn() -> bool) -> Div {
    let c = w.c;
    let data = w.data;
    let any = move || data.with(|p| !p.loading && !p.agents.is_empty());
    let menu_hands = hands.clone();
    let empty_hands = hands.clone();
    div()
        .named("agents-window-main")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .min_width(0.0)
        .child(
            div()
                .named("agents-window-toolbar")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .height(48.0)
                .flex_shrink(0.0)
                .padding_x(8.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(show(narrow, move || {
                    let hands = menu_hands.clone();
                    popover(
                        outline("agents-window-menu")
                            .aria_label(move || {
                                let n = data.with(AgentsWindowProps::needing_you);
                                Some(if n > 0 {
                                    format!("Agents, {n} need you")
                                } else {
                                    "Agents".to_owned()
                                })
                            })
                            .child(icon(Icon::PanelLeft).size(14.0))
                            .child(text("Agents").aria_hidden(true)),
                        move |p| p.width(260.0).padding(0.0).child(sidebar(w, &hands, true)),
                    )
                    .open(Model::bind(w.menu))
                }))
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .overflow(Overflow::Hidden)
                        .child(show(move || any() && !w.grid(), move || tab_strip(w)))
                        .child(show(
                            move || any() && w.grid(),
                            move || {
                                text_bound(move || {
                                    let n = data.with(|p| p.agents.len());
                                    format!("{n} {}", if n == 1 { "agent" } else { "agents" })
                                })
                                .named("agents-window-count")
                                .padding_x(8.0)
                                .text_size(12.5)
                                .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(view_switch(w)),
        )
        .child(
            div()
                .named("agents-window-body")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_height(0.0)
                .child(show(
                    move || data.with(|p| !p.loading && p.agents.is_empty()),
                    move || empty_state(w, empty_hands.new_agent.clone()),
                ))
                .child(show(move || any() && !w.grid(), {
                    let hands = hands.clone();
                    move || {
                        let hands = hands.clone();
                        dynamic_view(
                            move || w.active().unwrap_or_default(),
                            move |id: &String| {
                                let id = id.clone();
                                let agent = Computed::new(move || w.agent(&id).unwrap_or_default());
                                pane(w, agent, false, &hands)
                            },
                        )
                    }
                }))
                .child(show(move || any() && w.grid(), move || grid(w, hands.clone()))),
        )
}

/// The tab strip: one tab per agent, in sidebar order, the shown one selected; Left and Right move.
fn tab_strip(w: Win) -> Div {
    let c = w.c;
    div()
        .named("agents-window-tabs")
        .role(Role::TabList)
        .aria_label("Agents")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .child(each(
            move || {
                w.data.with(|p| {
                    let order = p.order();
                    order
                        .iter()
                        .filter_map(|id| p.agents.iter().find(|a| &a.id == id).cloned())
                        .collect::<Vec<_>>()
                })
            },
            |a: &WorkspaceAgent| a.id.clone(),
            move |row| once::component(move || tab(w, row)).into_element(),
        ))
        .text_color(move || c.get().fg_muted)
}

fn tab(w: Win, row: Row<WorkspaceAgent, String>) -> Div {
    let c = w.c;
    let key = Signal::new(row.key());
    let focus = FocusHandle::new();
    let _f = gui::watch(
        move || key.with_untracked(|k| w.want_tab.with(|x| x.as_deref() == Some(k.as_str()))),
        move |hit, _| {
            if *hit {
                focus.focus();
                w.want_tab.set(None);
            }
        },
    );
    let on = move || key.with_untracked(|k| w.is_active(k));
    let i = Interaction::new();
    div()
        .named("agents-window-tab")
        .interaction(i)
        .role(Role::Tab)
        .aria_selected(move || Some(on()))
        .aria_label(move || Some(row.with_item(|a| format!("{}, {}", a.title, a.status.words()))))
        .track_focus(focus)
        .focusable()
        .tab_stop(on)
        .on_click(move |_| w.pick(key.get_untracked()))
        .on_key_down(move |ev| {
            for k in [NamedKey::ArrowLeft, NamedKey::ArrowRight, NamedKey::Home, NamedKey::End] {
                if ev.is(k) {
                    let ids = w.data.with_untracked(AgentsWindowProps::order);
                    if let Some(to) = Win::step(&ids, &key.get_untracked(), k) {
                        w.pick(to.clone());
                        w.want_tab.set(Some(to));
                    }
                    return true;
                }
            }
            false
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(32.0)
        .padding_x(10.0)
        .max_width(220.0)
        .min_width(0.0)
        .flex_shrink(1.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .background(move || on().then(|| c.get().fill_active))
        .text_color(move || {
            if on() || i.hovered() {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(status_mark(c, move || row.with_item(|a| a.status), 13.0))
        .child(
            text_bound(move || row.with_item(|a| a.title.clone()))
                .aria_hidden(true)
                .text_size(12.5)
                .font_weight(500)
                .nowrap(true)
                .truncate(true)
                .min_width(0.0),
        )
}

/// Tabs or grid: two pressed-state buttons with their glyphs.
fn view_switch(w: Win) -> Div {
    let c = w.c;
    let choice = move |name: &'static str, label: &'static str, view: AgentsView| {
        let on = move || w.view.get().unwrap_or_default() == view;
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
            .named(name)
            .into_div()
            .aria_label(label)
            .aria_pressed(move || pressed(on()))
            .background(move || on().then(|| c.get().card))
            .border(1.0)
            .border_color(move || if on() { c.get().border } else { gui::Color::TRANSPARENT })
            .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
            .on_click(move |_| w.view.set(view))
            .child(
                icon(if view == AgentsView::Grid {
                    glyphs::layout_grid()
                } else {
                    glyphs::panel_top()
                })
                .size(14.0),
            )
    };
    div()
        .named("agents-window-view")
        .role(Role::Group)
        .aria_label("View")
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(choice("agents-window-view-tabs", "Tabs", AgentsView::Tabs))
        .child(choice("agents-window-view-grid", "Grid", AgentsView::Grid))
}

/// No agents: what to do next, and New agent when the app offers it.
fn empty_state(w: Win, new_agent: Option<Callback<()>>) -> Div {
    let c = w.c;
    let has_new = new_agent.is_some();
    div()
        .named("agents-window-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(10.0)
        .flex_grow(1.0)
        .padding(24.0)
        .child(
            text("No agents running")
                .role(Role::Heading)
                .text_size(15.0)
                .font_weight(600),
        )
        .child(
            text("Start an agent on a task. Each agent gets its own branch and worktree, so their changes stay apart.")
                .text_size(13.0)
                .max_width(380.0)
                .text_align(TextAlign::Center)
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || has_new,
            move || {
                let f = new_agent.clone();
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("agents-window-empty-new")
                    .aria_label("New agent")
                    .into_div()
                    .margin_top(6.0)
                    .on_click(move |_| {
                        if let Some(f) = &f {
                            let _ = f.call(());
                        }
                    })
                    .child(icon(Icon::Plus).size(14.0))
                    .child(text("New agent"))
            },
        ))
}

/// Every agent at once, two panes a row; a pane's title opens its tab.
fn grid(w: Win, hands: Hands) -> Div {
    div()
        .named("agents-window-grid")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_content(Justify::Start)
        .gap(8.0)
        .padding(8.0)
        .flex_grow(1.0)
        .min_height(0.0)
        .overflow_y(Overflow::Scroll)
        .child(each(
            move || {
                w.data.with(|p| {
                    p.order()
                        .iter()
                        .filter_map(|id| p.agents.iter().find(|a| &a.id == id).cloned())
                        .collect::<Vec<_>>()
                })
            },
            |a: &WorkspaceAgent| a.id.clone(),
            move |row| {
                let hands = hands.clone();
                once::component(move || {
                    let agent = Computed::new(move || row.with_item(Clone::clone));
                    div()
                        .named("agents-window-cell")
                        .display(Display::Flex)
                        .flex_grow(1.0)
                        .flex_basis(Length::Fraction(0.45))
                        .min_width(300.0)
                        .height(300.0)
                        .child(pane(w, agent, true, &hands))
                })
                .into_element()
            },
        ))
}

/// An agent's pane: its header (and actions, full size), the activity feed, the approval band, the failure and the
/// footer. A compact grid pane is a card whose title opens its tab.
fn pane(w: Win, agent: Computed<WorkspaceAgent>, compact: bool, hands: &Hands) -> Element {
    if let Some(f) = &hands.pane {
        return f(agent, compact);
    }
    let c = w.c;
    let id = move || agent.with(|a| a.id.clone());
    let status = move || agent.with(|a| a.status);
    let shown = move || agent.with(|a| w.is_active(&a.id));
    let body = div()
        .named("agents-window-pane")
        .role(Role::Region)
        .aria_label(move || Some(agent.with(|a| a.title.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .min_width(0.0)
        .min_height(0.0)
        .child(pane_head(w, agent, compact, hands))
        .child(feed(w, agent))
        .child(show(move || agent.with(|a| a.asked().is_some()), {
            let hands = hands.clone();
            move || approval(w, agent, &hands)
        }))
        .child(show(
            move || agent.with(|a| a.error.is_some()),
            move || {
                div()
                    .named("agents-window-error")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .padding_x(16.0)
                    .padding_y(10.0)
                    .flex_shrink(0.0)
                    .background(move || c.get().status.red.bg)
                    .border_top(1.0)
                    .border_color(move || c.get().status.red.border)
                    .text_size(12.5)
                    .child(
                        icon(Icon::CircleAlert)
                            .size(14.0)
                            .margin_top(1.0)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(
                        text_bound(move || agent.with(|a| a.error.clone().unwrap_or_default()))
                            .flex_grow(1.0)
                            .min_width(0.0),
                    )
            },
        ))
        .child(footer(w, agent));
    if !compact {
        return body.into_element();
    }
    body.border(1.0)
        .radius(move || c.get().radius.lg)
        .overflow(Overflow::Hidden)
        .border_color(move || {
            let t = c.get();
            if shown() {
                t.fg
            } else if status() == AgentRunState::Waiting {
                t.status.amber.border
            } else {
                t.border
            }
        })
        .on_click(move |_| w.pick(gui::untrack(id)))
        .into_element()
}

/// The pane's head: glyph, title, status in words, branch (and, full size, worktree, place and the action).
fn pane_head(w: Win, agent: Computed<WorkspaceAgent>, compact: bool, hands: &Hands) -> Div {
    let c = w.c;
    let status = move || agent.with(|a| a.status);
    let title = text_bound(move || agent.with(|a| a.title.clone()))
        .text_size(13.5)
        .font_weight(600)
        .nowrap(true)
        .truncate(true)
        .min_width(0.0);
    let title: Element = if compact {
        div()
            .named("agents-window-pane-title")
            .role(Role::Button)
            .aria_label(move || Some(agent.with(|a| format!("Open {} as a tab", a.title))))
            .focusable()
            .cursor(Cursor::Pointer)
            .min_width(0.0)
            .on_click(move |_| {
                w.pick(gui::untrack(move || agent.with(|a| a.id.clone())));
                w.view.set(AgentsView::Tabs);
            })
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                    w.pick(gui::untrack(move || agent.with(|a| a.id.clone())));
                    w.view.set(AgentsView::Tabs);
                    return true;
                }
                false
            })
            .child(title.aria_hidden(true))
            .into_element()
    } else {
        title
            .named("agents-window-pane-title")
            .role(Role::Heading)
            .into_element()
    };
    let meta = move |name: &'static str, glyph: Icon, value: fn(&WorkspaceAgent) -> String| {
        div()
            .named(name)
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .min_width(0.0)
            .child(icon(glyph).size(12.0).aria_hidden(true))
            .child(
                text_bound(move || agent.with(value))
                    .font_family(move || c.mono())
                    .nowrap(true)
                    .truncate(true)
                    .min_width(0.0),
            )
    };
    let line = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_width(0.0)
        .text_size(11.5)
        .text_color(move || c.get().fg_muted)
        .child(
            text_bound(move || status().words().to_owned())
                .named("agents-window-status")
                .font_weight(500)
                .flex_shrink(0.0)
                .text_color(move || match status() {
                    AgentRunState::Queued | AgentRunState::Stopped => c.get().fg_muted,
                    s => status_ink(c, s),
                }),
        )
        .child(meta("agents-window-branch", Icon::GitBranch, |a| a.branch.clone()));
    let line = if compact {
        line
    } else {
        line.child(show(
            move || agent.with(|a| !a.worktree.is_empty()),
            move || meta("agents-window-worktree", Icon::Folder, |a| a.worktree.clone()),
        ))
        .child(show(
            move || agent.with(|a| !a.location.is_empty()),
            move || {
                div()
                    .named("agents-window-place")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .flex_shrink(0.0)
                    .child(dynamic_view(
                        move || {
                            w.data
                                .with(|p| agent.with(|a| p.place(&a.location).map(|l| l.kind)).unwrap_or_default())
                        },
                        |k: &LocationKind| place_glyph(*k).size(12.0).aria_hidden(true),
                    ))
                    .child(text_bound(move || {
                        w.data.with(|p| {
                            agent.with(|a| {
                                p.place(&a.location)
                                    .map_or_else(|| a.location.clone(), |l| l.name.clone())
                            })
                        })
                    }))
            },
        ))
    };
    let head = div()
        .named("agents-window-pane-head")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(if compact { 12.0 } else { 16.0 })
        .padding_y(10.0)
        .flex_shrink(0.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(status_mark(c, status, 14.0).margin_top(2.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(3.0)
                        .min_width(0.0)
                        .child(title)
                        .child(line),
                ),
        );
    if compact {
        return head;
    }
    head.child(actions(w, agent, hands))
}

/// Stop while running, Retry after a failure, Review changes when done: each only if the app hears it.
fn actions(w: Win, agent: Computed<WorkspaceAgent>, hands: &Hands) -> Div {
    let status = move || agent.with(|a| a.status);
    let id = move || gui::untrack(move || agent.with(|a| a.id.clone()));
    let (stop, retry, review) = (hands.stop.clone(), hands.retry.clone(), hands.review.clone());
    let (has_stop, has_retry, has_review) = (stop.is_some(), retry.is_some(), review.is_some());
    let once_more = move |st: AgentRunState| agent.with(|a| w.was_sent(&a.id, &Sent::Action(st)));
    div()
        .display(Display::Flex)
        .gap(6.0)
        .flex_shrink(0.0)
        .child(show(
            move || has_stop && status() == AgentRunState::Running,
            move || {
                let f = stop.clone();
                outline("agents-window-stop")
                    .aria_label("Stop")
                    .unavailable(move || once_more(AgentRunState::Running))
                    .on_click(move |_| w.send(&id(), Sent::Action(AgentRunState::Running), f.as_ref()))
                    .child(icon(Icon::Square).size(12.0))
                    .child(text("Stop"))
            },
        ))
        .child(show(
            move || has_retry && status() == AgentRunState::Failed,
            move || {
                let f = retry.clone();
                outline("agents-window-retry")
                    .aria_label("Retry")
                    .unavailable(move || once_more(AgentRunState::Failed))
                    .on_click(move |_| w.send(&id(), Sent::Action(AgentRunState::Failed), f.as_ref()))
                    .child(icon(Icon::RotateCcw).size(13.0))
                    .child(text("Retry"))
            },
        ))
        .child(show(
            move || has_review && status() == AgentRunState::Done,
            move || {
                let f = review.clone();
                solid("agents-window-review")
                    .aria_label("Review changes")
                    .on_click(move |_| {
                        if let Some(f) = &f {
                            let _ = f.call(id());
                        }
                    })
                    .child(icon(glyphs::git_pull_request()).size(13.0))
                    .child(text("Review changes"))
            },
        ))
}

/// The activity feed: a log that follows its newest line while the reader is at its end.
fn feed(w: Win, agent: Computed<WorkspaceAgent>) -> Element {
    let c = w.c;
    let scroll = MessageScrollerProps::default()
        .auto_scroll(true)
        .default_scroll_position(MessageScrollerDefaultScrollPosition::End);
    div()
        .named("agents-window-feed")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .min_height(0.0)
        .child(shadcn::message_scroller_provider(scroll, move |scroller| {
            let viewport = scroller
                .viewport(
                    move || agent.with(|a| a.activity.clone()),
                    |line: &AgentActivity| (line.id.as_str(), false),
                    move |_row, line| activity_line(c, line),
                )
                .viewport(move |v| {
                    v.named("agents-window-log")
                        .role(Role::Log)
                        .aria_live(Live::Polite)
                        .aria_label("Activity")
                        .padding_x(16.0)
                        .padding_y(10.0)
                });
            shadcn::message_scroller().child(viewport)
        }))
        .into_element()
}

/// One activity line: its glyph, the verb, the query, path or command in mono and what came of it. A running line
/// shimmers; a new one rises 4 px as it fades in.
fn activity_line(c: ChatcnHandle, line: Computed<AgentActivity>) -> Div {
    let rise = if motion::reduced() {
        motion::fade_in(motion::POPOVER)
    } else {
        Animation::new(
            vec![Keyframe::new(
                0.0,
                Pose::default().opacity(Some(0.0)).translate_y(Some(gui::Calc::px(4.0))),
            )],
            motion::POPOVER,
            motion::EASE_OUT,
        )
    };
    let prose = move || line.with(|l| l.kind.verb(false).is_none());
    div()
        .named("agents-window-line")
        .aria_label(move || Some(line.with(AgentActivity::words)))
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .padding_y(6.0)
        .text_size(12.5)
        .animation(rise)
        .child(dynamic_view(
            move || line.with(|l| l.kind),
            move |k: &ActivityKind| {
                icon(k.glyph())
                    .size(14.0)
                    .aria_hidden(true)
                    .margin_top(2.0)
                    .text_color(move || {
                        if line.with(|l| l.failed) {
                            c.get().status.red.fg
                        } else {
                            c.get().fg_subtle
                        }
                    })
            },
        ))
        .child(
            show(
                move || line.with(|l| l.running),
                move || line_text(c, line, prose).shimmer(motion::shimmer()),
            )
            .or_else(move || line_text(c, line, prose)),
        )
}

fn line_text(c: ChatcnHandle, line: Computed<AgentActivity>, prose: impl Fn() -> bool + Copy + 'static) -> Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_wrap(true)
        .column_gap(6.0)
        .min_width(0.0)
        .child(show(
            move || !prose(),
            move || {
                text_bound(move || line.with(|l| l.kind.verb(l.running).unwrap_or_default().to_owned()))
                    .text_color(move || c.get().fg)
            },
        ))
        .child(
            show(prose, move || {
                text_bound(move || line.with(|l| l.text.clone())).text_color(move || c.get().fg)
            })
            .or_else(move || {
                text_bound(move || line.with(|l| l.text.clone()))
                    .font_family(move || c.mono())
                    .text_color(move || c.get().fg_muted)
            }),
        )
        .child(show(
            move || line.with(|l| l.result.is_some()),
            move || {
                text_bound(move || line.with(|l| l.result.clone().unwrap_or_default()))
                    .font_family(move || c.mono())
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// The band on a waiting agent: what it asks, Deny and Approve, each reported once for that request.
fn approval(w: Win, agent: Computed<WorkspaceAgent>, hands: &Hands) -> Div {
    let c = w.c;
    let (approve, deny) = (hands.approve.clone(), hands.deny.clone());
    let (has_approve, has_deny) = (approve.is_some(), deny.is_some());
    let asked = move || agent.with(WorkspaceAgent::asked).unwrap_or_default();
    let id = move || gui::untrack(move || agent.with(|a| a.id.clone()));
    let answered = move || {
        let key = asked();
        agent.with(|a| w.was_sent(&a.id, &Sent::Answer(key)))
    };
    let answer = move |f: Option<&Callback<String>>| {
        let key = gui::untrack(asked);
        w.send(&id(), Sent::Answer(key), f);
    };
    div()
        .named("agents-window-approval")
        .role(Role::Group)
        .aria_label(move || Some(agent.with(|a| a.request.as_ref().map(|r| r.title.clone()).unwrap_or_default())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .flex_shrink(0.0)
        .background(move || c.get().status.amber.bg)
        .border_top(1.0)
        .border_color(move || c.get().status.amber.border)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || agent.with(|a| a.request.as_ref().map(|r| r.title.clone()).unwrap_or_default()))
                        .text_size(12.5)
                        .font_weight(500),
                )
                .child(show(
                    move || agent.with(|a| a.request.as_ref().is_some_and(|r| r.command.is_some())),
                    move || {
                        text_bound(move || {
                            agent.with(|a| a.request.as_ref().and_then(|r| r.command.clone()).unwrap_or_default())
                        })
                        .font_family(move || c.mono())
                        .text_size(11.5)
                        .text_color(move || c.get().fg_muted)
                        .nowrap(true)
                        .truncate(true)
                    },
                )),
        )
        .child(show(
            move || has_deny,
            move || {
                let f = deny.clone();
                ghost("agents-window-deny")
                    .aria_label("Deny")
                    .unavailable(answered)
                    .on_click(move |_| answer(f.as_ref()))
                    .child(text("Deny"))
            },
        ))
        .child(show(
            move || has_approve,
            move || {
                let f = approve.clone();
                solid("agents-window-approve")
                    .aria_label("Approve")
                    .unavailable(answered)
                    .on_click(move |_| answer(f.as_ref()))
                    .child(text("Approve"))
            },
        ))
}

/// The footer: the clock, the diff, the tokens and the cost.
fn footer(w: Win, agent: Computed<WorkspaceAgent>) -> Div {
    let c = w.c;
    div()
        .named("agents-window-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .height(36.0)
        .flex_shrink(0.0)
        .padding_x(16.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(11.5)
        .tabular_nums(true)
        .text_color(move || c.get().fg_muted)
        .child(
            text_bound(move || {
                let now = w.now.get();
                format_clock(agent.with(|a| a.seconds_at(now)))
            })
            .named("agents-window-pane-clock")
            .font_family(move || c.mono()),
        )
        .child(show(
            move || agent.with(|a| a.additions > 0 || a.deletions > 0),
            move || counts(c, move || agent.with(|a| (a.additions, a.deletions))).text_size(11.5),
        ))
        .child(text_bound(move || {
            format!("{} tokens", agent.with(|a| format_tokens(a.tokens)))
        }))
        .child(div().flex_grow(1.0))
        .child(
            text_bound(move || agent.with(|a| format_cents(a.cost_cents)))
                .named("agents-window-cost")
                .aria_label(move || Some(format!("Cost {}", agent.with(|a| format_cents(a.cost_cents))))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agents() -> AgentsWindowProps {
        AgentsWindowProps::new(
            vec![
                WorkspaceAgent::new("b", "B", AgentRunState::Waiting, "cloud", "agent/b"),
                WorkspaceAgent::new("a", "A", AgentRunState::Done, "laptop", "agent/a"),
                WorkspaceAgent::new("x", "X", AgentRunState::Running, "elsewhere", "agent/x"),
            ],
            vec![
                AgentLocation::new("laptop", "This laptop", LocationKind::Local),
                AgentLocation::new("cloud", "Cloud sandboxes", LocationKind::Cloud),
            ],
        )
    }

    #[test]
    fn order_follows_the_places_and_keeps_agents_of_unlisted_places() {
        let p = agents();
        assert_eq!(p.order(), vec!["a", "b", "x"]);
        let groups = p.groups();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups.get(2).map(|g| g.0.name.as_str()), Some("elsewhere"));
        assert_eq!(p.needing_you(), 1);
    }

    #[test]
    fn steps_wrap_and_home_end_reach_the_ends() {
        let ids: Vec<String> = ["a", "b", "c"].map(str::to_owned).to_vec();
        assert_eq!(Win::step(&ids, "c", NamedKey::ArrowDown).as_deref(), Some("a"));
        assert_eq!(Win::step(&ids, "a", NamedKey::ArrowUp).as_deref(), Some("c"));
        assert_eq!(Win::step(&ids, "b", NamedKey::ArrowRight).as_deref(), Some("c"));
        assert_eq!(Win::step(&ids, "b", NamedKey::Home).as_deref(), Some("a"));
        assert_eq!(Win::step(&ids, "a", NamedKey::End).as_deref(), Some("c"));
        assert_eq!(Win::step(&ids, "z", NamedKey::End), None);
    }

    #[test]
    fn a_running_clock_counts_from_its_start_and_a_finished_one_keeps_its_time() {
        let a =
            WorkspaceAgent::new("a", "A", AgentRunState::Running, "l", "b").started_at(Some(Duration::from_secs(10)));
        assert_eq!(a.seconds_at(Duration::from_secs(75)), 65);
        let done = a.clone().status_done().elapsed(42);
        assert_eq!(done.seconds_at(Duration::from_secs(75)), 42);
        let line = AgentActivity::new("1", ActivityKind::Edit, "src/a.ts").result(Some("+6 -3".to_owned()));
        assert_eq!(line.words(), "Edited src/a.ts +6 -3");
        assert_eq!(
            AgentActivity::new("2", ActivityKind::Run, "pnpm test")
                .running(true)
                .words(),
            "Running pnpm test"
        );
    }

    impl WorkspaceAgent {
        fn status_done(mut self) -> Self {
            self.status = AgentRunState::Done;
            self
        }
    }
}
