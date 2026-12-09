//! Playback of a recorded coding session.
use super::section::{Slot, Visibility, after, button, column, frame, live, section};
use gui::component::once::component;
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::{Callback, Element, Scope, Signal, div, text};
use std::time::Duration;

/// The role a line plays in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalAgentKind {
    /// A shell command.
    Command,
    /// An agent work step.
    Step,
    /// A note from the agent.
    Note,
    /// A patch excerpt.
    Diff,
    /// Command output.
    Output,
    /// A passing result.
    Pass,
    /// A failing result.
    Fail,
}

/// One scheduled line, with its delay relative to the previous line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalAgentBeat {
    /// Terminal entry type.
    pub kind: TerminalAgentKind,
    /// Text content.
    pub text: String,
    /// Delay in milliseconds.
    pub delay: u64,
}

/// Session and playback configuration.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroTerminalAgentProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Recorded terminal entries.
    pub session: Vec<TerminalAgentBeat>,
    /// Title shown in the terminal frame.
    pub window_title: String,
    /// Prompt text.
    pub prompt: String,
    /// Optional install command.
    pub install: Option<String>,
    /// Playback speed multiplier.
    pub speed: f64,
    /// Whether playback begins automatically.
    pub autoplay: bool,
    /// Stage height in logical pixels.
    pub height: f32,
    /// Label for the play action.
    pub play_label: String,
    /// Label for the skip action.
    pub skip_label: String,
    /// Label for the replay action.
    pub replay_label: String,
    /// Announcement made when playback completes.
    pub done_announcement: String,
    /// Called when playback completes.
    pub on_done: Option<Callback<()>>,
}

impl Default for HeroTerminalAgentProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            actions: None,
            session: Vec::new(),
            window_title: "Terminal".to_owned(),
            prompt: "$".to_owned(),
            install: None,
            speed: 1.0,
            autoplay: true,
            height: 460.0,
            play_label: "Play session".to_owned(),
            skip_label: "Skip to end".to_owned(),
            replay_label: "Replay session".to_owned(),
            done_announcement: "Session finished".to_owned(),
            on_done: None,
        }
    }
}

impl HeroTerminalAgentProps {
    setters!(title: String, description: String, actions: Option<Slot>, session: Vec<TerminalAgentBeat>,
        window_title: String, prompt: String, install: Option<String>, speed: f64, autoplay: bool,
        height: f32, play_label: String, skip_label: String, replay_label: String, done_announcement: String);
    /// Set the done callback.
    pub fn on_done(mut self, action: impl Fn() + 'static) -> Self {
        self.on_done = Some(Callback::new(move |()| action()));
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Playback {
    Ready,
    Playing,
    Done,
}

#[derive(Clone)]
struct Session {
    scope: Scope,
    phase: Signal<Playback>,
    shown: Signal<usize>,
    timer: Signal<Option<gui::clock::TimerId>>,
    beats: std::rc::Rc<[TerminalAgentBeat]>,
    speed: f64,
    visibility: Visibility,
    deadline: Signal<u64>,
    remaining: Signal<Option<u64>>,
    done: Option<Callback<()>>,
}

impl Session {
    fn finish(&self) {
        self.cancel();
        self.remaining.set(None);
        self.shown.set(self.beats.len());
        self.phase.set(Playback::Done);
        if let Some(done) = &self.done {
            done.call(());
        }
    }

    fn cancel(&self) {
        if let Some(timer) = self.timer.get_untracked() {
            gui::clock::cancel(timer);
            self.timer.set(None);
        }
    }

    fn hold(&self) {
        if self.timer.get_untracked().is_some() {
            let remaining = self
                .deadline
                .get_untracked()
                .saturating_sub(gui::clock::current_nanos())
                .div_ceil(1_000_000);
            self.cancel();
            self.remaining.set(Some(remaining));
        }
    }

    fn advance(&self) {
        let index = self.shown.get_untracked();
        let Some(beat) = self.beats.get(index) else {
            self.finish();
            return;
        };
        if self.visibility.share() <= 0.0 || self.timer.get_untracked().is_some() {
            return;
        }
        let next = self.clone();
        let delay = self
            .remaining
            .get_untracked()
            .unwrap_or_else(|| {
                let delay = Duration::from_millis(beat.delay).div_f64(self.speed).as_millis();
                u64::try_from(delay).unwrap_or(u64::MAX)
            })
            .max(1);
        self.remaining.set(None);
        self.deadline
            .set(gui::clock::current_nanos().saturating_add(delay.saturating_mul(1_000_000)));
        self.timer.set(Some(after(self.scope, delay, move || {
            next.timer.set(None);
            next.shown.set(index.saturating_add(1));
            next.advance();
        })));
    }

    fn play(&self) {
        self.cancel();
        self.remaining.set(None);
        self.shown.set(0);
        self.phase.set(Playback::Playing);
        if gui::environment::reduced_motion() {
            self.finish();
        } else {
            self.advance();
        }
    }
}

/// Mount the terminal hero.
#[must_use]
pub fn hero_terminal_agent(props: HeroTerminalAgentProps) -> Element {
    component(move || {
        let p = props;
        let phase = Signal::new(Playback::Ready);
        let shown = Signal::new(0);
        let beats: std::rc::Rc<[_]> = p.session.into();
        let visibility = Visibility::new();
        let session = Session {
            scope: Scope::new(),
            phase,
            shown,
            timer: Signal::new(None),
            beats: beats.clone(),
            speed: if p.speed.is_finite() {
                p.speed.clamp(0.01, 100.0)
            } else {
                1.0
            },
            visibility,
            deadline: Signal::new(0),
            remaining: Signal::new(None),
            done: p.on_done,
        };
        let autoplay = p.autoplay;
        let visibility_session = session.clone();
        let _visibility = gui::watch(
            move || visibility.share() > 0.0,
            move |shown, _| {
                if !*shown {
                    visibility_session.hold();
                } else if phase.get_untracked() == Playback::Playing {
                    visibility_session.advance();
                } else if autoplay && phase.get_untracked() == Playback::Ready {
                    visibility_session.play();
                }
            },
        );
        let initial = session.clone();
        gui::on_mounted(move || {
            if autoplay && visibility.share() > 0.0 && phase.get_untracked() == Playback::Ready {
                initial.play();
            }
        });
        let c = crate::use_chatcn();
        let prompt = p.prompt;
        let height = p.height;
        let list = ListState::new(24.0);
        let following = Signal::new(true);
        list.on_layout(move |layout| {
            if layout.wheeled {
                following.set(layout.extent - layout.top - f64::from(layout.viewport) < 16.0);
            }
            false
        });
        let _follow = gui::watch(
            move || shown.get(),
            move |count, previous| {
                if *count == 0 {
                    following.set(true);
                    list.scroll_to_row(0);
                } else if *count > *previous && following.get_untracked() {
                    list.scroll_to_end();
                }
            },
        );
        let log = virtual_each_in(
            &list,
            move || u64::try_from(shown.get()).unwrap_or(u64::MAX),
            |index| index,
            move |row| {
                let index = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
                let Some(beat) = beats.get(index) else { return div() };
                let content = match beat.kind {
                    TerminalAgentKind::Command => format!("{prompt} {}", beat.text),
                    TerminalAgentKind::Pass => format!("Passed · {}", beat.text),
                    TerminalAgentKind::Fail => format!("Failed · {}", beat.text),
                    _ => beat.text.clone(),
                };
                let root = div().padding_y(4.0);
                if beat.kind == TerminalAgentKind::Diff {
                    return root.child(crate::code::diff_viewer(
                        crate::code::DiffViewerProps::default()
                            .patch(Some(content))
                            .view_toggle(false),
                    ));
                }
                let kind = beat.kind;
                let mut line = text(content).text_color(move || match kind {
                    TerminalAgentKind::Pass => c.get().status.green.fg,
                    TerminalAgentKind::Fail => c.get().status.red.fg,
                    TerminalAgentKind::Output => c.get().fg_muted,
                    _ => c.get().fg,
                });
                if kind != TerminalAgentKind::Note {
                    line = line.font_family(move || c.mono());
                }
                root.child(line).child(gui::component::show(
                    move || {
                        kind == TerminalAgentKind::Step
                            && phase.get() == Playback::Playing
                            && shown.get() == index.saturating_add(1)
                    },
                    || crate::conversation::thinking_indicator(crate::conversation::ThinkingIndicatorProps::default()),
                ))
            },
            |viewport| {
                viewport
                    .role(gui::Role::Log)
                    .aria_label(Some("Agent session".to_owned()))
            },
        )
        .height(height);
        let announcement = p.done_announcement;
        let mut stage = column(12.0);
        if let Some(install) = p.install {
            let copier = crate::hooks::use_copy();
            stage = stage.child(super::section::row(8.0).child(text(install.clone())).child(button(
                "hero-terminal-agent-copy",
                move || if copier.copied() { "Copied" } else { "Copy" }.to_owned(),
                move || copier.copy(install.clone()),
            )));
        }
        let play = p.play_label;
        let skip = p.skip_label;
        let replay = p.replay_label;
        stage = stage
            .child(
                frame()
                    .on_measured(move |gui::Placed { bounds, .. }| visibility.update(bounds))
                    .child(text(p.window_title))
                    .child(log),
            )
            .child(button(
                "hero-terminal-agent-play",
                move || match phase.get() {
                    Playback::Ready => play.clone(),
                    Playback::Playing => skip.clone(),
                    Playback::Done => replay.clone(),
                },
                move || {
                    if phase.get_untracked() == Playback::Playing {
                        session.finish();
                    } else {
                        session.play();
                    }
                },
            ))
            .child(live(move || {
                if phase.get() == Playback::Done {
                    announcement.clone()
                } else {
                    String::new()
                }
            }));
        section(&p.title, &p.description, p.actions.as_ref(), stage, true, true, false)
    })
    .into_element()
}
