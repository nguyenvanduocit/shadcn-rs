//! A scripted voice agent with a host-provided audio bridge.
use super::section::{Slot, Visibility, after, button, column, frame, live, row, section};
use gui::component::once::component;
use gui::prelude::*;
use gui::{Callback, Element, Scope, Signal, text_bound};
use std::rc::Rc;

/// A caption and its time on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroVoiceTurn {
    /// Text content.
    pub text: String,
    /// Whether the agent is speaking this turn.
    pub agent: bool,
    /// Duration in milliseconds.
    pub duration: u64,
    /// Whether microphone activity can interrupt this turn.
    pub barge_in: Option<String>,
}

/// The state drawn by a voice orb.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeroVoiceOrbState {
    /// Whether the agent is speaking.
    pub speaking: bool,
    /// Whether the microphone is active.
    pub listening: bool,
    /// Current microphone level.
    pub level: f32,
}

/// A factory for an orb whose state is read from a binding.
pub type HeroVoiceOrb = Rc<dyn Fn(gui::value::Value<HeroVoiceOrbState>) -> Element>;

/// Script, copy and optional host audio hooks.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroVoiceProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Recorded voice turns.
    pub script: Vec<HeroVoiceTurn>,
    /// Display name for the agent.
    pub agent_name: String,
    /// Optional custom voice orb renderer.
    pub orb: Option<HeroVoiceOrb>,
    /// Whether to show a microphone control.
    pub mic: bool,
    /// Recorded turns available after microphone input.
    pub mic_replies: Vec<String>,
    /// Whether sound is enabled initially.
    pub sound: bool,
    /// Whether playback begins automatically.
    pub autoplay: bool,
    /// Help content shown with the demo.
    pub hint: Option<Slot>,
    /// Whether to use the centered layout.
    pub centered: bool,
    /// Host-reported fraction visible, from zero to one.
    pub visible_fraction: gui::value::Value<f32>,
    /// Host-provided microphone level.
    pub mic_level: gui::value::Value<f32>,
    /// Called when the microphone is toggled.
    pub on_microphone: Option<Callback<bool>>,
    /// Called when a spoken turn starts.
    pub on_speak: Option<Callback<String>>,
    /// Called when speech stops.
    pub on_silence: Option<Callback<()>>,
}
impl Default for HeroVoiceProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            actions: None,
            script: Vec::new(),
            agent_name: "Assistant".to_owned(),
            orb: None,
            mic: true,
            mic_replies: Vec::new(),
            sound: true,
            autoplay: true,
            hint: None,
            centered: false,
            visible_fraction: gui::value::Value::Fixed(1.0),
            mic_level: gui::value::Value::Fixed(0.0),
            on_microphone: None,
            on_speak: None,
            on_silence: None,
        }
    }
}
impl HeroVoiceProps {
    setters!(title: String, description: String, actions: Option<Slot>, script: Vec<HeroVoiceTurn>,
        agent_name: String, orb: Option<HeroVoiceOrb>, mic: bool, mic_replies: Vec<String>, sound: bool,
        autoplay: bool, hint: Option<Slot>, centered: bool);
    /// Set the visible fraction binding.
    pub fn visible_fraction<M>(mut self, value: impl gui::value::IntoValue<f32, M>) -> Self {
        self.visible_fraction = value.into_value();
        self
    }
    /// Set the mic level binding.
    pub fn mic_level<M>(mut self, value: impl gui::value::IntoValue<f32, M>) -> Self {
        self.mic_level = value.into_value();
        self
    }
    /// Set the microphone callback.
    pub fn on_microphone(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.on_microphone = Some(Callback::new(action));
        self
    }
    /// Set the speak callback.
    pub fn on_speak(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_speak = Some(Callback::new(action));
        self
    }
    /// Set the silence callback.
    pub fn on_silence(mut self, action: impl Fn() + 'static) -> Self {
        self.on_silence = Some(Callback::new(move |()| action()));
        self
    }
}

#[derive(Clone)]
struct Call {
    scope: Scope,
    turns: Rc<[HeroVoiceTurn]>,
    index: Signal<usize>,
    playing: Signal<bool>,
    caption: Signal<String>,
    announced: Signal<String>,
    speaking: Signal<bool>,
    host_speaking: Rc<std::cell::Cell<bool>>,
    sound: Signal<bool>,
    timer: Signal<Option<gui::clock::TimerId>>,
    name: String,
    speak: Option<Callback<String>>,
    silence: Option<Callback<()>>,
}
impl Call {
    fn stop(&self) {
        if let Some(id) = self.timer.get_untracked() {
            gui::clock::cancel(id);
        }
        self.timer.set(None);
        self.playing.set(false);
        self.speaking.set(false);
        self.silence_host();
    }

    fn silence_host(&self) {
        if self.host_speaking.replace(false)
            && let Some(silence) = &self.silence
        {
            silence.call(());
        }
    }

    fn speak_host(&self, text: String) {
        if self.sound.get_untracked()
            && let Some(speak) = &self.speak
        {
            self.host_speaking.set(true);
            speak.call(text);
        }
    }

    fn play(&self) {
        self.stop();
        if !self.scope.is_alive() || self.turns.is_empty() {
            return;
        }
        self.index.set(0);
        self.announced.set(String::new());
        self.playing.set(true);
        self.advance();
    }

    fn advance(&self) {
        let index = self.index.get_untracked();
        let Some(turn) = self.turns.get(index) else {
            self.stop();
            return;
        };
        let caption = if turn.agent {
            format!("{}: {}", self.name, turn.text)
        } else {
            format!("Caller: {}", turn.text)
        };
        self.caption.set(caption.clone());
        self.speaking.set(turn.agent);
        let next = self.clone();
        let agent = turn.agent;
        self.timer.set(Some(after(self.scope, turn.duration, move || {
            if agent {
                next.announced.set(caption.clone());
            }
            next.index.set(index.saturating_add(1));
            next.advance();
        })));
        if turn.agent {
            self.speak_host(turn.text.clone());
        }
    }

    fn interrupt(&self) {
        let line = self
            .turns
            .get(self.index.get_untracked())
            .and_then(|turn| turn.barge_in.clone());
        self.stop();
        if self.scope.is_alive() {
            self.caption.set(line.unwrap_or_else(|| "Call interrupted".to_owned()));
        }
    }
}

/// Mount the voice hero.
#[must_use]
pub fn hero_voice(props: HeroVoiceProps) -> Element {
    component(move || {
        let p = props;
        let call = Call {
            scope: Scope::new(),
            turns: p.script.into(),
            index: Signal::new(0),
            playing: Signal::new(false),
            caption: Signal::new(String::new()),
            announced: Signal::new(String::new()),
            speaking: Signal::new(false),
            host_speaking: Rc::new(std::cell::Cell::new(false)),
            sound: Signal::new(false),
            timer: Signal::new(None),
            name: p.agent_name.clone(),
            speak: p.on_speak,
            silence: p.on_silence,
        };
        let unmount = call.clone();
        gui::on_unmounted(move || unmount.silence_host());
        let mic = Signal::new(false);
        let auto = Signal::new(false);
        let viewport = Visibility::new();
        let visible = p.visible_fraction;
        let threshold = move || p.autoplay && viewport.share().min(crate::read(&visible)) >= 1.0 / 3.0;
        let play_once = {
            let call = call.clone();
            move || {
                if !auto.get_untracked() && !mic.get_untracked() {
                    auto.set(true);
                    call.play();
                }
            }
        };
        let initial = threshold.clone();
        let start = play_once.clone();
        gui::on_mounted(move || {
            if initial() {
                start();
            }
        });
        let _visible = gui::watch(threshold, move |visible, _| {
            if *visible {
                play_once();
            }
        });
        let playing = call.playing;
        let speaking = call.speaking;
        let sound = call.sound;
        let caption = call.caption;
        let announced = call.announced;
        let mic_level = p.mic_level;
        let level = move || {
            if mic.get() {
                crate::read(&mic_level).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let above = Signal::new(false);
        let reply_index = Signal::new(0_usize);
        let replies = p.mic_replies;
        let watch_call = call.clone();
        let _meter = gui::watch(level.clone(), move |level, _| {
            if !mic.get_untracked() {
                above.set(false);
                return;
            }
            if *level >= 0.08 {
                above.set(true);
            } else if above.get_untracked() {
                above.set(false);
                let index = reply_index.get_untracked();
                if let Some(reply) = replies.get(index).or_else(|| replies.first()) {
                    reply_index.set(if index.saturating_add(1) >= replies.len() {
                        0
                    } else {
                        index.saturating_add(1)
                    });
                    caption.set(reply.clone());
                    announced.set(reply.clone());
                    watch_call.speak_host(reply.clone());
                }
            }
        });
        let c = crate::use_chatcn();
        let orb_state = move || HeroVoiceOrbState {
            speaking: speaking.get(),
            listening: mic.get(),
            level: level(),
        };
        let orb = if let Some(orb) = p.orb {
            orb(gui::value::Value::Bound(Rc::new(orb_state)))
        } else {
            let border_state = orb_state.clone();
            gui::div()
                .width(120.0)
                .height(120.0)
                .radius(60.0)
                .aria_hidden(true)
                .border(move || 2.0 + border_state().level * 10.0)
                .border_color(move || c.get().primary)
                .background(move || {
                    if orb_state().speaking {
                        c.get().accent
                    } else {
                        c.get().inset
                    }
                })
                .into_element()
        };
        let play_call = call.clone();
        let mut controls = row(8.0).child(
            button(
                "hero-voice-replay",
                || "Replay".to_owned(),
                move || {
                    if !mic.get_untracked() {
                        play_call.play();
                    }
                },
            )
            .disabled(move || mic.get()),
        );
        if p.sound {
            let mute = call.clone();
            controls = controls.child(button(
                "hero-voice-sound",
                move || if sound.get() { "Mute sound" } else { "Turn on sound" }.to_owned(),
                move || {
                    let enabled = !sound.get_untracked();
                    sound.set(enabled);
                    if !enabled {
                        mute.silence_host();
                    }
                },
            ));
        }
        if p.mic
            && let Some(on_microphone) = p.on_microphone
        {
            let release = on_microphone.clone();
            gui::on_unmounted(move || {
                if mic.is_alive() && mic.get_untracked() {
                    release.call(false);
                }
            });
            let mic_call = call.clone();
            controls = controls.child(button(
                "hero-voice-microphone",
                move || {
                    if mic.get() {
                        "Use scripted call"
                    } else {
                        "Use my microphone"
                    }
                    .to_owned()
                },
                move || {
                    let enabled = !mic.get_untracked();
                    mic.set(enabled);
                    mic_call.stop();
                    if mic_call.scope.is_alive() {
                        on_microphone.call(enabled);
                    }
                },
            ));
        }
        let mut stage = frame()
            .on_measured(move |gui::Placed { bounds, .. }| viewport.update(bounds))
            .align_items(Align::Center)
            .child(
                button(
                    "hero-voice-orb",
                    move || if playing.get() { "Interrupt demo" } else { "Play demo" }.to_owned(),
                    move || {
                        if playing.get_untracked() {
                            call.interrupt();
                        } else {
                            call.play();
                        }
                    },
                )
                .disabled(move || mic.get())
                .child(orb),
            )
            .child(controls)
            .child(
                column(6.0)
                    .child(gui::div().named("hero-voice-caption").child(text_bound(move || {
                        if mic.get() {
                            format!("Microphone level only. Nothing is recorded. {}", caption.get())
                        } else {
                            caption.get()
                        }
                    })))
                    .child(live(move || announced.get())),
            );
        if let Some(hint) = p.hint {
            stage = stage.child(hint());
        }
        section(
            &p.title,
            &p.description,
            p.actions.as_ref(),
            stage,
            true,
            !p.centered,
            false,
        )
    })
    .into_element()
}
