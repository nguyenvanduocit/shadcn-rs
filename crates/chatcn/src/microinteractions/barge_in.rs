//! Barge in interaction.

use super::run_check::{note, pointer_motion, row};
use super::swipe_reply::fraction;
use super::wave_to_text::{WaveLevel, wave_bars};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal};
use std::time::Duration;

/// Who currently holds the floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BargeInSpeaker {
    /// Agent audio.
    Agent,
    /// User microphone.
    User,
    /// Neither is speaking.
    #[default]
    None,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct BargeInProps {
    /// speaker setting.
    pub speaker: BargeInSpeaker,
    /// agent level setting.
    pub agent_level: f64,
    /// user level setting.
    pub user_level: f64,
    /// agent source setting.
    pub agent_source: Option<WaveLevel>,
    /// user source setting.
    pub user_source: Option<WaveLevel>,
    /// agent name setting.
    pub agent_name: String,
    /// user name setting.
    pub user_name: String,
}
impl Default for BargeInProps {
    fn default() -> Self {
        Self {
            speaker: Default::default(),
            agent_level: Default::default(),
            user_level: Default::default(),
            agent_source: Default::default(),
            user_source: Default::default(),
            agent_name: "Agent".into(),
            user_name: "You".into(),
        }
    }
}
impl BargeInProps {
    setters!(speaker: BargeInSpeaker, agent_level: f64, user_level: f64, agent_source: Option<WaveLevel>, user_source: Option<WaveLevel>, agent_name: String, user_name: String);
}

/// Build the barge in.
pub fn barge_in<M>(props: impl IntoValue<BargeInProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let who = move || p.with(|p| p.speaker);
        let sample = crate::agents::parts::use_now(Duration::from_millis(50), move || {
            who() != BargeInSpeaker::None && !crate::motion::reduced()
        });
        let goal = |speaker| match speaker {
            BargeInSpeaker::Agent => 0.83,
            BargeInSpeaker::User => 0.17,
            BargeInSpeaker::None => 0.5,
        };
        let transition = Signal::new(None::<(Duration, f32, f32)>);
        let duration = Duration::from_millis(360);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || {
            transition.get().is_some() && !crate::motion::reduced()
        });
        let projected = move || {
            transition.get().map(|(at, from, target)| {
                let t = tick.get().saturating_sub(at).as_secs_f32() * 19.0;
                target + (from - target) * (1.0 + t) * (-t).exp()
            })
        };
        let _change = gui::watch(who, move |new, old| {
            timer.stop();
            if pointer_motion() {
                let from = projected().unwrap_or_else(|| goal(*old));
                transition.set(Some((gui::clock::current_time(), from, goal(*new))));
                timer.start(duration, move || transition.set(None));
            } else {
                transition.set(None);
            }
        });
        let split = move || {
            if crate::motion::reduced() {
                goal(who())
            } else {
                projected().unwrap_or_else(|| goal(who()))
            }
        };
        let words = move || {
            p.with(|p| match p.speaker {
                BargeInSpeaker::Agent => format!("{} is speaking", p.agent_name),
                BargeInSpeaker::User => format!("{} speaking · {} is listening", p.user_name, p.agent_name),
                BargeInSpeaker::None => "Quiet".into(),
            })
        };
        super::run_check::column()
            .named("barge-in")
            .child(
                row().child(
                    crate::data::parts::canvas(move || {
                        let t = if crate::motion::reduced() || who() == BargeInSpeaker::None {
                            0.0
                        } else {
                            sample.get().as_secs_f32()
                        };
                        let (agent, user) = p.with(|p| {
                            (
                                fraction(p.agent_source.as_ref().map_or(p.agent_level, WaveLevel::sample)),
                                fraction(p.user_source.as_ref().map_or(p.user_level, WaveLevel::sample)),
                            )
                        });
                        let share = split();
                        let ink = c.get();
                        let levels = [1.0; 40];
                        let mut left = wave_bars(&levels, 260.0, 30.0, ink.accent, |i, _| {
                            if i < share {
                                (0.08 + agent * 0.75 * (0.6 + 0.4 * (t * 14.0 + i * 33.0).sin())).min(1.0)
                            } else {
                                0.0
                            }
                        });
                        left.extend(wave_bars(&levels, 260.0, 30.0, ink.status.purple.fg, |i, _| {
                            if i >= share {
                                (0.08 + user * 0.75 * (0.6 + 0.4 * (t * 17.0 + i * 26.0).sin())).min(1.0)
                            } else {
                                0.0
                            }
                        }));
                        left
                    })
                    .width(260.0)
                    .height(30.0)
                    .aria_hidden(true),
                ),
            )
            .child(note(words).role(Role::Status).aria_live(gui::Live::Polite))
            .into_element()
    })
    .into_element()
}
