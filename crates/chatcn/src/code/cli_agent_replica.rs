//! CLI agent replica: a terminal coding agent's session drawn as UI, for docs and launch videos. The welcome box,
//! the prompt, tool lines with their results under an elbow, inline diffs, the plan as a checklist, approval
//! prompts and the turning star status line. Render a session from `lines`, or play a `script` of timed steps: a
//! step adds a line, or replaces the earlier line with its id, so a tool can go from running to done. Text stays
//! sharp at any zoom and copies as plain text.
//!
//! The session is a log with live updates off; it says once when a played session finishes. Tool status, diff
//! lines and plan items read in words. Pause, Replay, Copy and +N lines are buttons. Lines append with no per
//! character effect; the star turns through six glyphs every 120 ms in a fixed cell and its label shimmers. Under
//! reduced motion a script shows finished at once and the star holds still.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Scope, Signal, div, icon, text, text_bound};
use shadcn::ShimmerExt;

use crate::agents::{DiffKind, DiffLine};
use crate::code::parts::{announcer, icon_action};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a tool call is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CliToolState {
    /// Running.
    #[default]
    Running,
    /// Done.
    Done,
    /// Failed.
    Failed,
}

/// Where a plan item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CliTodoState {
    /// Not started.
    #[default]
    Pending,
    /// Under way.
    Active,
    /// Done.
    Done,
}

/// What a line of the session is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliLineKind {
    /// What the person typed.
    Prompt(String),
    /// The agent's words.
    Text(String),
    /// A tool call and its result lines.
    Tool {
        /// The tool (`Read`).
        name: String,
        /// Its arguments as shown (`src/retry.ts`).
        args: String,
        /// Where it is.
        state: CliToolState,
        /// Its result lines.
        result: Vec<String>,
    },
    /// An edit to a file.
    Diff {
        /// The file.
        path: String,
        /// Its lines.
        lines: Vec<DiffLine>,
    },
    /// The plan.
    Todo(Vec<(String, CliTodoState)>),
    /// A question waiting on the person, with its options and the one taken.
    Approval {
        /// The question.
        question: String,
        /// What it asks about (the command).
        detail: String,
        /// The options.
        options: Vec<String>,
        /// The one taken.
        chosen: Option<usize>,
    },
    /// A notice from the tool itself.
    Notice(String),
}

/// One line of the session.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliLine {
    /// Stable id; a later line with the same id replaces it.
    pub id: String,
    /// What it is.
    pub kind: CliLineKind,
}

impl CliLine {
    /// Line `id` of `kind`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: CliLineKind) -> Self {
        Self { id: id.into(), kind }
    }

    /// The line as plain text, as it copies.
    #[must_use]
    pub fn plain(&self) -> String {
        match &self.kind {
            CliLineKind::Prompt(t) => format!("> {t}"),
            CliLineKind::Text(t) | CliLineKind::Notice(t) => format!("\u{25CF} {t}"),
            CliLineKind::Tool { name, args, result, .. } => {
                let mut s = format!("\u{25CF} {name}({args})");
                for r in result {
                    s.push_str(&format!("\n  \u{23BF} {r}"));
                }
                s
            }
            CliLineKind::Diff { path, lines } => {
                let mut s = format!("\u{25CF} Update({path})");
                for l in lines {
                    let sign = match l.kind {
                        DiffKind::Added => '+',
                        DiffKind::Removed => '-',
                        DiffKind::Context => ' ',
                    };
                    s.push_str(&format!("\n    {sign} {}", l.text));
                }
                s
            }
            CliLineKind::Todo(items) => items
                .iter()
                .map(|(t, st)| {
                    format!(
                        "  {} {t}",
                        if *st == CliTodoState::Done {
                            "\u{2612}"
                        } else {
                            "\u{2610}"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            CliLineKind::Approval {
                question,
                detail,
                options,
                ..
            } => {
                let mut s = format!("? {question}\n  {detail}");
                for (i, o) in options.iter().enumerate() {
                    s.push_str(&format!("\n  {}. {o}", i.saturating_add(1)));
                }
                s
            }
        }
    }
}

/// The status line: what the agent is doing, for how long and how many tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliActivity {
    /// What it is doing (`Thinking`).
    pub label: String,
    /// For how long.
    pub elapsed_ms: u64,
    /// Tokens so far.
    pub tokens: u64,
}

impl CliActivity {
    /// `label` for `elapsed_ms` over `tokens`.
    #[must_use]
    pub fn new(label: impl Into<String>, elapsed_ms: u64, tokens: u64) -> Self {
        Self {
            label: label.into(),
            elapsed_ms,
            tokens,
        }
    }
}

/// One timed step of a script.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliStep {
    /// Wait before it.
    pub delay_ms: u64,
    /// The line it adds or replaces.
    pub line: Option<CliLine>,
    /// The status line after it (none: no status line).
    pub activity: Option<CliActivity>,
}

impl CliStep {
    /// After `delay_ms`, add or replace `line`.
    #[must_use]
    pub fn line(delay_ms: u64, line: CliLine) -> Self {
        Self {
            delay_ms,
            line: Some(line),
            activity: None,
        }
    }

    /// The same, with the status line showing `activity`.
    #[must_use]
    pub fn with_activity(mut self, activity: CliActivity) -> Self {
        self.activity = Some(activity);
        self
    }
}

/// The frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CliVariant {
    /// A window with a title bar.
    #[default]
    Window,
    /// Bare lines.
    Plain,
}

/// What a CLI agent replica shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CliAgentReplicaProps {
    /// The lines, before any script.
    pub lines: Vec<CliLine>,
    /// The status line.
    pub activity: Option<CliActivity>,
    /// Timed steps played after the lines.
    pub script: Vec<CliStep>,
    /// Play the script on mount.
    pub auto_play: bool,
    /// Start over when it ends.
    pub looped: bool,
    /// Playback speed.
    pub speed: f32,
    /// The tool's name.
    pub title: String,
    /// Its version.
    pub version: Option<String>,
    /// The working directory.
    pub cwd: Option<String>,
    /// The model, under the input.
    pub model: Option<String>,
    /// Show the welcome box.
    pub welcome: bool,
    /// The empty input's hint; none hides the input.
    pub placeholder: Option<String>,
    /// The line under the input.
    pub hint: Option<String>,
    /// The frame.
    pub variant: CliVariant,
    /// Result lines shown before +N lines.
    pub fold: usize,
    /// A fixed height that scrolls.
    pub height: Option<f32>,
}

impl Default for CliAgentReplicaProps {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            activity: None,
            script: Vec::new(),
            auto_play: true,
            looped: false,
            speed: 1.0,
            title: "agent".to_owned(),
            version: None,
            cwd: None,
            model: None,
            welcome: true,
            placeholder: Some("Describe a change\u{2026}".to_owned()),
            hint: Some("? for shortcuts".to_owned()),
            variant: CliVariant::Window,
            fold: 4,
            height: None,
        }
    }
}

impl CliAgentReplicaProps {
    setters!(
        lines: Vec<CliLine>,
        activity: Option<CliActivity>,
        script: Vec<CliStep>,
        auto_play: bool,
        looped: bool,
        speed: f32,
        title: String,
        version: Option<String>,
        cwd: Option<String>,
        model: Option<String>,
        welcome: bool,
        placeholder: Option<String>,
        hint: Option<String>,
        variant: CliVariant,
        fold: usize,
        height: Option<f32>,
    );
}

/// The lines after `played` steps of the script: each step adds its line or replaces the one with its id.
#[must_use]
pub fn played_lines(lines: &[CliLine], script: &[CliStep], played: usize) -> Vec<CliLine> {
    let mut out = lines.to_vec();
    for step in script.iter().take(played) {
        if let Some(l) = &step.line {
            match out.iter_mut().find(|o| o.id == l.id) {
                Some(o) => *o = l.clone(),
                None => out.push(l.clone()),
            }
        }
    }
    out
}

/// A CLI agent replica being built.
#[must_use]
pub struct CliAgentReplica {
    props: Value<CliAgentReplicaProps>,
    on_end: Option<Callback<()>>,
}

/// A CLI agent replica of `props`.
pub fn cli_agent_replica<M>(props: impl IntoValue<CliAgentReplicaProps, M>) -> CliAgentReplica {
    CliAgentReplica {
        props: props.into_value(),
        on_end: None,
    }
}

impl CliAgentReplica {
    /// Hears the script end.
    pub fn on_end(mut self, f: impl Fn() + 'static) -> Self {
        self.on_end = Some(Callback::new(move |()| f()));
        self
    }
}

/// The player: steps played, paused, and the timer id outside the graph. Its timers are owned by the instance's
/// scope, so one armed from a click outlives the button that asked (Replay leaves as the session restarts) and
/// all go when the instance unmounts.
#[derive(Clone)]
struct Player {
    scope: Scope,
    data: Computed<CliAgentReplicaProps>,
    played: Signal<usize>,
    paused: Signal<bool>,
    said: Signal<String>,
    timer: Rc<Cell<Option<TimerId>>>,
    on_end: Option<Callback<()>>,
    reduced: bool,
}

impl Player {
    fn total(&self) -> usize {
        self.data.with_untracked(|p| p.script.len())
    }

    fn cancel(&self) {
        if let Some(t) = self.timer.take() {
            clock::cancel(t);
        }
    }

    fn arm(&self) {
        self.cancel();
        if !self.scope.is_alive() || self.paused.get_untracked() {
            return;
        }
        let at = self.played.get_untracked();
        if at >= self.total() {
            return;
        }
        let (delay, speed) = self.data.with_untracked(|p| {
            (
                p.script.get(at).map_or(0, |s| s.delay_ms),
                if p.speed > 0.0 { p.speed } else { 1.0 },
            )
        });
        let wait = Duration::from_millis(delay).div_f32(speed);
        let me = self.clone();
        let id = self.scope.run(|| {
            clock::after(wait, move || {
                if me.scope.is_alive() {
                    me.step();
                }
            })
        });
        self.timer.set(Some(id));
    }

    /// One step played.
    fn step(&self) {
        let me = self;
        {
            me.timer.set(None);
            let next = me.played.get_untracked().saturating_add(1);
            me.played.set(next);
            if next >= me.total() {
                me.said.set("The session finished".to_owned());
                if let Some(f) = &me.on_end {
                    let _ = f.call(());
                }
                if me.data.with_untracked(|p| p.looped) {
                    me.played.set(0);
                    me.arm();
                }
            } else {
                me.arm();
            }
        }
    }

    fn replay(&self) {
        self.paused.set(false);
        self.played.set(0);
        self.said.set(String::new());
        self.arm();
    }

    fn toggle(&self) {
        let now = !self.paused.get_untracked();
        self.paused.set(now);
        if now {
            self.cancel();
        } else {
            self.arm();
        }
    }

    /// The script changed after mount. One that only grew keeps what played and goes on with the new steps (a
    /// player that waited at the end, or never had steps, starts its timer); any other is a new session, started
    /// over as on mount. Reduced motion, or no auto play, shows it finished at once.
    fn rescript(&self, new: &[CliStep], old: &[CliStep]) {
        let still = self.reduced || !self.data.with_untracked(|p| p.auto_play);
        let grew = new.len() >= old.len() && new.get(..old.len()) == Some(old);
        if grew {
            let at = self.played.get_untracked();
            if still && at >= old.len() {
                self.played.set(new.len());
            } else if self.timer.get().is_none() && at < new.len() {
                self.said.set(String::new());
                self.arm();
            }
            return;
        }
        self.cancel();
        self.said.set(String::new());
        self.played.set(if still { new.len() } else { 0 });
        self.arm();
    }
}

impl IntoElement for CliAgentReplica {
    fn into_element(self) -> Element {
        let Self { props, on_end } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let reduced = motion::reduced();
            // The script is read live: one supplied or changed after mount plays (see `Player::rescript`), and
            // the controls follow its length.
            let total = move || data.with(|p| p.script.len());
            let first = data.with_untracked(|p| p.script.len());
            let start = if reduced || !data.with_untracked(|p| p.auto_play) {
                first
            } else {
                0
            };
            let player = Player {
                scope: Scope::new(),
                data,
                played: Signal::new(start),
                paused: Signal::new(false),
                said: Signal::new(String::new()),
                timer: Rc::default(),
                on_end,
                reduced,
            };
            if start < first {
                player.arm();
            }
            let rescript = player.clone();
            let _script = gui::watch(
                move || data.with(|p| p.script.clone()),
                move |new: &Vec<CliStep>, old: &Vec<CliStep>| rescript.rescript(new, old),
            );
            let played = player.played;
            let paused = player.paused;
            let lines = move || data.with(|p| played_lines(&p.lines, &p.script, played.get()));
            let activity = move || {
                let n = played.get();
                data.with(|p| {
                    if p.script.is_empty() {
                        p.activity.clone()
                    } else if n >= p.script.len() {
                        None
                    } else {
                        p.script.iter().take(n).next_back().and_then(|s| s.activity.clone())
                    }
                })
            };
            let copier = use_copy();
            let window = data.with_untracked(|p| p.variant == CliVariant::Window);
            let has_script = move || total() > 0;
            let (p1, p2) = (player.clone(), player.clone());
            let controls = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .child(show(has_script, move || {
                    let (p1, p2) = (p1.clone(), p2.clone());
                    div()
                        .display(Display::Flex)
                        .gap(2.0)
                        .child(show(
                            move || played.get() < total(),
                            move || {
                                let p = p1.clone();
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                                    .named("cli-agent-pause")
                                    .into_div()
                                    .aria_label(move || Some(if paused.get() { "Play" } else { "Pause" }.to_owned()))
                                    .text_color(move || c.get().fg_subtle)
                                    .on_click(move |_| p.toggle())
                                    .child(
                                        show(move || paused.get(), || icon(crate::code::glyphs::play()).size(13.0))
                                            .or_else(|| icon(crate::code::glyphs::pause()).size(13.0)),
                                    )
                            },
                        ))
                        .child(show(
                            move || played.get() >= total(),
                            move || {
                                let p = p2.clone();
                                icon_action(c, "cli-agent-replay", Icon::RotateCcw, "Replay")
                                    .on_click(move |_| p.replay())
                            },
                        ))
                }))
                .child(
                    icon_action(c, "cli-agent-copy", Icon::Copy, "Copy the session").on_click(move |_| {
                        let all = gui::untrack(lines)
                            .iter()
                            .map(CliLine::plain)
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        copier.copy(all);
                    }),
                );
            let body = div()
                .named("cli-agent-session")
                .role(Role::Log)
                .aria_label("Agent session")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .padding(16.0)
                .font_family(move || c.mono())
                .text_size(13.0)
                .line_height(20.0)
                .text_color(move || c.get().fg)
                .when_some(data.with_untracked(|p| p.height), |d, h| {
                    d.height(h).overflow_y(Overflow::Scroll)
                })
                .child(show(move || data.with(|p| p.welcome), move || welcome(c, data)))
                .child(each(lines, |l: &CliLine| l.id.clone(), move |row| line(c, data, row)))
                .child(show(
                    move || activity().is_some(),
                    move || status_line(c, activity, reduced),
                ))
                .child(show(
                    move || data.with(|p| p.placeholder.is_some()),
                    move || input_box(c, data),
                ));
            let frame = div()
                .named("cli-agent-replica")
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(announcer("cli-agent-said", move || player.said.get()));
            if window {
                frame
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.xl)
                    .background(move || c.get().card)
                    .overflow(Overflow::Hidden)
                    .child(
                        div()
                            .named("cli-agent-titlebar")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .height(40.0)
                            .padding_left(14.0)
                            .padding_right(8.0)
                            .border_bottom(1.0)
                            .border_color(move || c.get().border)
                            .text_size(12.5)
                            .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                            .child(
                                text_bound(move || data.with(|p| p.cwd.clone().unwrap_or_default()))
                                    .font_family(move || c.mono())
                                    .text_color(move || c.get().fg_muted)
                                    .flex_grow(1.0),
                            )
                            .child(controls),
                    )
                    .child(body)
                    .into_element()
            } else {
                frame
                    .child(
                        div()
                            .display(Display::Flex)
                            .justify_content(Justify::End)
                            .child(controls),
                    )
                    .child(body)
                    .into_element()
            }
        })
        .into_element()
    }
}

/// `elapsed_ms` as the status line says it: tenths under ten seconds, whole seconds after.
fn seconds(ms: u64) -> String {
    if ms < 10_000 {
        format!("{}.{} s", ms / 1_000, (ms % 1_000) / 100)
    } else {
        format!("{} s", ms / 1_000)
    }
}

/// The status line. It is its own instance so the star turns only while it shows, and stops when it goes.
fn status_line(c: ChatcnHandle, activity: impl Fn() -> Option<CliActivity> + Copy + 'static, reduced: bool) -> Element {
    once::component(move || {
        let star = Signal::new(0_usize);
        if !reduced {
            spin(Scope::new(), star);
        }
        div()
            .named("cli-agent-activity")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .child(
                text_bound(move || {
                    ["\u{00B7}", "\u{2722}", "\u{2733}", "\u{2736}", "\u{273B}", "\u{273D}"]
                        .get(star.get() % 6)
                        .copied()
                        .unwrap_or("*")
                        .to_owned()
                })
                .aria_hidden(true)
                .width(12.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().status.amber.fg),
            )
            .child(
                text_bound(move || activity().map(|a| format!("{}\u{2026}", a.label)).unwrap_or_default())
                    .shimmer(motion::shimmer()),
            )
            .child(
                text_bound(move || {
                    activity()
                        .map(|a| {
                            format!(
                                "({} \u{00B7} \u{2193} {} tokens \u{00B7} esc to interrupt)",
                                seconds(a.elapsed_ms),
                                crate::code::format_tokens(a.tokens)
                            )
                        })
                        .unwrap_or_default()
                })
                .text_color(move || c.get().fg_subtle),
            )
    })
    .into_element()
}

/// Turn the star every 120 ms while mounted.
/// Its timers belong to `scope`, the status line's, so they go when the line does.
fn spin(scope: Scope, star: Signal<usize>) {
    let _ = scope.run(|| {
        clock::after(Duration::from_millis(120), move || {
            if scope.is_alive() {
                star.update(|s| *s = s.wrapping_add(1));
                spin(scope, star);
            }
        })
    });
}

fn welcome(c: ChatcnHandle, data: Computed<CliAgentReplicaProps>) -> Div {
    div()
        .named("cli-agent-welcome")
        .align_self(Align::Start)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .padding_x(14.0)
        .padding_y(8.0)
        .border(1.0)
        .border_color(move || c.get().border_strong)
        .radius(move || c.get().radius.md)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(
                    text_bound(move || data.with(|p| p.version.clone().map(|v| format!("v{v}")).unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(show(
            move || data.with(|p| p.cwd.is_some()),
            move || {
                text_bound(move || data.with(|p| format!("cwd: {}", p.cwd.clone().unwrap_or_default())))
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

fn input_box(c: ChatcnHandle, data: Computed<CliAgentReplicaProps>) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .named("cli-agent-input")
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(10.0)
                .height(32.0)
                .border(1.0)
                .border_color(move || c.get().border_strong)
                .radius(move || c.get().radius.md)
                .child(text(">").text_color(move || c.get().fg_subtle))
                .child(div().width(8.0).height(16.0).background(move || c.get().fg_muted))
                .child(
                    text_bound(move || data.with(|p| p.placeholder.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .display(Display::Flex)
                .padding_x(8.0)
                .text_size(12.5)
                .text_color(move || c.get().fg_muted)
                .child(text_bound(move || data.with(|p| p.hint.clone().unwrap_or_default())).flex_grow(1.0))
                .child(text_bound(move || data.with(|p| p.model.clone().unwrap_or_default()))),
        )
}

/// The dot before a line, in the tool state's ink.
fn dot(ink: impl Fn() -> gui::Color + 'static) -> gui::Text {
    text("\u{25CF}")
        .aria_hidden(true)
        .width(14.0)
        .flex_shrink(0.0)
        .text_color(ink)
}

fn line(c: ChatcnHandle, data: Computed<CliAgentReplicaProps>, row: Row<CliLine, String>) -> Element {
    // One view per kind; a line that changes kind under the same id builds its new view.
    gui::component::dynamic_view(
        move || row.with_item(|l| kind_index(&l.kind)),
        move |k| match *k {
            0 => text_bound(move || {
                row.with_item(|l| match &l.kind {
                    CliLineKind::Prompt(t) => format!("> {t}"),
                    _ => String::new(),
                })
            })
            .named("cli-agent-prompt")
            .padding_x(8.0)
            .padding_y(2.0)
            .background(move || c.get().fill)
            .into_element(),
            1 | 6 => div()
                .named("cli-agent-text")
                .display(Display::Flex)
                .child(dot(move || c.get().fg))
                .child(text_bound(move || {
                    row.with_item(|l| match &l.kind {
                        CliLineKind::Text(t) | CliLineKind::Notice(t) => t.clone(),
                        _ => String::new(),
                    })
                }))
                .into_element(),
            2 => tool_line(c, data, row).into_element(),
            3 => diff_line(c, row).into_element(),
            4 => todo_line(c, row).into_element(),
            _ => approval_line(c, row).into_element(),
        },
    )
    .into_element()
}

fn kind_index(k: &CliLineKind) -> u8 {
    match k {
        CliLineKind::Prompt(_) => 0,
        CliLineKind::Text(_) => 1,
        CliLineKind::Tool { .. } => 2,
        CliLineKind::Diff { .. } => 3,
        CliLineKind::Todo(_) => 4,
        CliLineKind::Approval { .. } => 5,
        CliLineKind::Notice(_) => 6,
    }
}

fn tool_line(c: ChatcnHandle, data: Computed<CliAgentReplicaProps>, row: Row<CliLine, String>) -> Div {
    let tool = move || {
        row.with_item(|l| match &l.kind {
            CliLineKind::Tool {
                name,
                args,
                state,
                result,
            } => (name.clone(), args.clone(), *state, result.clone()),
            _ => (String::new(), String::new(), CliToolState::Running, Vec::new()),
        })
    };
    let open = Signal::new(false);
    let fold = move || data.with(|p| p.fold.max(1));
    // A running tool with nothing back yet says so under its elbow.
    let shown = move || {
        let (_, _, state, r) = tool();
        let r = if r.is_empty() && state == CliToolState::Running {
            vec!["Running\u{2026}".to_owned()]
        } else {
            r
        };
        let n = if open.get() { r.len() } else { fold() };
        r.into_iter().take(n).enumerate().collect::<Vec<_>>()
    };
    let failed = move || tool().2 == CliToolState::Failed;
    let hidden = move || tool().3.len().saturating_sub(fold());
    div()
        .named("cli-agent-tool")
        .role(Role::Group)
        .aria_label(move || {
            let (name, args, state, _) = tool();
            let s = match state {
                CliToolState::Running => "running",
                CliToolState::Done => "done",
                CliToolState::Failed => "failed",
            };
            Some(format!("{name} {args}, {s}"))
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .child(dot(move || match tool().2 {
                    CliToolState::Running => c.get().fg_subtle,
                    CliToolState::Done => c.get().status.green.fg,
                    CliToolState::Failed => c.get().status.red.fg,
                }))
                .child(text_bound(move || tool().0).font_weight(600))
                .child(text_bound(move || format!("({})", tool().1)).text_color(move || c.get().fg_muted)),
        )
        .child(each(
            shown,
            |r: &(usize, String)| r.0,
            move |r| {
                div()
                    .display(Display::Flex)
                    .padding_left(14.0)
                    .text_color(move || {
                        if failed() {
                            c.get().status.red.fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .child(
                        // The elbow is drawn, not a glyph, so it holds in any monospace font.
                        div().width(22.0).flex_shrink(0.0).child(show(
                            move || r.with_item(|x| x.0 == 0),
                            move || {
                                div()
                                    .width(8.0)
                                    .height(10.0)
                                    .margin_left(4.0)
                                    .margin_top(3.0)
                                    .border_left(1.0)
                                    .border_bottom(1.0)
                                    .border_color(move || c.get().fg_subtle)
                            },
                        )),
                    )
                    .child(text_bound(move || r.with_item(|x| x.1.clone())))
            },
        ))
        .child(show(
            move || hidden() > 0 && !open.get(),
            move || {
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                    .named("cli-agent-more")
                    .into_div()
                    .aria_label(move || Some(format!("Show {} more lines", hidden())))
                    .margin_left(36.0)
                    .align_self(Align::Start)
                    .text_color(move || c.get().fg_subtle)
                    .on_click(move |_| open.set(true))
                    .child(text_bound(move || format!("+{} lines", hidden())))
            },
        ))
}

fn diff_line(c: ChatcnHandle, row: Row<CliLine, String>) -> Div {
    let path = move || {
        row.with_item(|l| match &l.kind {
            CliLineKind::Diff { path, .. } => path.clone(),
            _ => String::new(),
        })
    };
    let lines = move || {
        row.with_item(|l| match &l.kind {
            CliLineKind::Diff { lines, .. } => lines.clone(),
            _ => Vec::new(),
        })
    };
    let (add, del) = (
        move || lines().iter().filter(|l| l.kind == DiffKind::Added).count(),
        move || lines().iter().filter(|l| l.kind == DiffKind::Removed).count(),
    );
    div()
        .named("cli-agent-diff")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .child(dot(move || c.get().status.green.fg))
                .child(text("Update").font_weight(600))
                .child(text_bound(move || format!("({})", path())).text_color(move || c.get().fg_muted)),
        )
        .child(
            text_bound(move || {
                let (a, d) = (add(), del());
                format!(
                    "Updated {} with {a} addition{} and {d} removal{}",
                    path(),
                    if a == 1 { "" } else { "s" },
                    if d == 1 { "" } else { "s" }
                )
            })
            .padding_left(36.0)
            .text_color(move || c.get().fg_muted),
        )
        .child(
            crate::code::inline_hunk_review::line_list(c, lines, crate::code::inline_hunk_review::Edge::Diff)
                .margin_left(36.0)
                .margin_top(4.0),
        )
}

fn todo_line(c: ChatcnHandle, row: Row<CliLine, String>) -> Div {
    let items = move || {
        row.with_item(|l| match &l.kind {
            CliLineKind::Todo(items) => items.clone(),
            _ => Vec::new(),
        })
    };
    div()
        .named("cli-agent-todo")
        .role(Role::List)
        .aria_label("Plan")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_left(14.0)
        .child(each(
            items,
            |i: &(String, CliTodoState)| i.0.clone(),
            move |r| {
                let state = move || r.with_item(|i| i.1);
                div()
                    .named("cli-agent-todo-item")
                    .role(Role::ListItem)
                    .aria_label(move || {
                        let s = match state() {
                            CliTodoState::Pending => "to do",
                            CliTodoState::Active => "in progress",
                            CliTodoState::Done => "done",
                        };
                        Some(format!("{}, {s}", r.with_item(|i| i.0.clone())))
                    })
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(
                        text_bound(move || {
                            if state() == CliTodoState::Done {
                                "\u{2612}"
                            } else {
                                "\u{2610}"
                            }
                            .to_owned()
                        })
                        .aria_hidden(true)
                        .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || r.with_item(|i| i.0.clone()))
                            .aria_hidden(true)
                            .line_through(move || state() == CliTodoState::Done)
                            .font_weight(move || if state() == CliTodoState::Active { 600 } else { 400 })
                            .text_color(move || {
                                if state() == CliTodoState::Done {
                                    c.get().fg_subtle
                                } else {
                                    c.get().fg
                                }
                            }),
                    )
            },
        ))
}

fn approval_line(c: ChatcnHandle, row: Row<CliLine, String>) -> Div {
    let approval = move || {
        row.with_item(|l| match &l.kind {
            CliLineKind::Approval {
                question,
                detail,
                options,
                chosen,
            } => (question.clone(), detail.clone(), options.clone(), *chosen),
            _ => (String::new(), String::new(), Vec::new(), None),
        })
    };
    div()
        .named("cli-agent-approval")
        .role(Role::Group)
        .aria_label(move || Some(approval().0))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .padding_x(12.0)
        .padding_y(8.0)
        .border(1.0)
        .border_color(move || c.get().status.amber.border)
        .radius(move || c.get().radius.md)
        .child(text_bound(move || approval().0).text_color(move || c.get().status.amber.fg))
        .child(text_bound(move || approval().1).margin_bottom(4.0))
        .child(each(
            move || approval().2.into_iter().enumerate().collect::<Vec<_>>(),
            |o: &(usize, String)| o.0,
            move |r| {
                let chosen = move || approval().3 == Some(r.with_item(|o| o.0));
                text_bound(move || {
                    r.with_item(|(i, o)| {
                        format!(
                            "{} {}. {o}",
                            if chosen() { "\u{276F}" } else { " " },
                            i.saturating_add(1)
                        )
                    })
                })
                .text_color(move || {
                    if chosen() {
                        c.get().status.blue.fg
                    } else {
                        c.get().fg_muted
                    }
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_replaces_the_line_with_its_id() {
        let tool = |state| {
            CliLine::new(
                "t",
                CliLineKind::Tool {
                    name: "Read".to_owned(),
                    args: "a.ts".to_owned(),
                    state,
                    result: vec!["Read 64 lines".to_owned()],
                },
            )
        };
        let script = vec![
            CliStep::line(100, tool(CliToolState::Running)),
            CliStep::line(100, CliLine::new("x", CliLineKind::Text("Done.".to_owned()))),
            CliStep::line(100, tool(CliToolState::Done)),
        ];
        let lines = played_lines(&[CliLine::new("p", CliLineKind::Prompt("go".to_owned()))], &script, 3);
        assert_eq!(lines.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["p", "t", "x"]);
        assert_eq!(lines.get(1), Some(&tool(CliToolState::Done)));
        assert_eq!(
            tool(CliToolState::Done).plain(),
            "\u{25CF} Read(a.ts)\n  \u{23BF} Read 64 lines"
        );
    }
}
