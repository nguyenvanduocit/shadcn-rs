//! Voice first composer: a composer where talking comes first. A large mic becomes the live waveform, the words
//! appear as they are said, and one tap switches to typing without losing any of them.
//!
//! The mic is one object in two shapes: at rest a round ink button; pressed, the circle stretches into a pill holding
//! the elapsed time, the live waveform and a stop square, so the thing pressed is the thing listening. It is a toggle
//! (`aria-pressed`) named Start talking or Stop listening; opening it is said once, politely, and the transcript is
//! not said word by word. Settled words show in ink, those still being heard in gray. Type, or Enter or a tap on the
//! words, switches to the keyboard with everything said so far (the unsettled words too) and the caret at the end;
//! Talk switches back and opens the mic. Send while listening closes the mic and sends what was said. Escape closes
//! the mic keeping the words, and otherwise stops a streaming reply. A blocked mic is an alert that says how to fix
//! it, and Type stays available.
//!
//! Capture and recognition stay in the app (gui reads no microphone): it appends final words to the value, passes
//! the in-flight words as `interim` and a level from 0 to 1. Its errors are [`DictationError`]s, as for
//! [`dictation_button`](super::dictation_button), whose 32 px square cannot be reused here: this mic is a 48 px
//! circle that grows into the pill holding the time and waveform. Text mode is [`prompt_input`].
//!
//! Motion: the circle widens into the pill over 280 ms on the kit's ease out; the time, waveform and stop fade in
//! 75 ms later. Reduced motion snaps the shape, keeps the fades and holds the waveform at rest.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Live, Model, NamedKey, Role, Signal, TextField, Toggled, div, icon, text, text_bound,
};

use super::dictation_button::DictationError;
use super::glyphs;
use super::prompt_input::{PromptEditor, PromptInputProps, prompt_input, prompt_input_button, prompt_input_submit};
use super::send_button::{SendButtonProps, SendStatus, send_button};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Talking or typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VoiceMode {
    /// The mic and the words.
    #[default]
    Voice,
    /// The text field.
    Text,
}

/// What a send carries.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoiceFirstSubmit {
    /// What was said or typed.
    pub text: String,
    /// Whether the last words were spoken or typed.
    pub via: VoiceMode,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoiceFirstLabels {
    /// Shown before anything is said.
    pub placeholder: String,
    /// The mic's name at rest.
    pub start: String,
    /// The mic's name while listening.
    pub stop: String,
    /// Said as the mic opens, and under it.
    pub listening: String,
    /// Under the mic while the last words settle.
    pub finishing: String,
    /// Under the mic when words are in.
    pub add_more: String,
    /// The switch to the keyboard.
    pub type_: String,
    /// The switch back to the mic.
    pub talk: String,
    /// The words' description: what Enter on them does.
    pub edit: String,
    /// A refused microphone.
    pub blocked: String,
}

impl Default for VoiceFirstLabels {
    fn default() -> Self {
        Self {
            placeholder: "Tap the mic and say what you need\u{2026}".to_owned(),
            start: "Start talking".to_owned(),
            stop: "Stop listening".to_owned(),
            listening: "Listening".to_owned(),
            finishing: "Finishing the transcript".to_owned(),
            add_more: "Tap the mic to add more".to_owned(),
            type_: "Type".to_owned(),
            talk: "Talk".to_owned(),
            edit: "Press Enter to type".to_owned(),
            blocked: "The microphone is blocked. Allow it in the browser\u{2019}s site settings, or type instead."
                .to_owned(),
        }
    }
}

/// What the voice first composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct VoiceFirstComposerProps {
    /// The composer: status (Stop in Send's place), disabled, `on_stop` and the rest. Its placeholder is the text
    /// mode's; its `on_submit` is not used: sends go to [`on_submit`](Self::on_submit).
    pub input: PromptInputProps,
    /// Words heard but not settled.
    pub interim: Value<String>,
    /// The input level, 0 to 1.
    pub level: Value<f32>,
    /// The last words are settling after the mic closed.
    pub processing: Value<bool>,
    /// Why the mic cannot listen; replaces the transcript.
    pub error: Value<Option<DictationError>>,
    /// Every string.
    pub labels: VoiceFirstLabels,
    /// Called with the text and how its last words came.
    pub on_submit: Option<Callback<VoiceFirstSubmit>>,
}

impl Default for VoiceFirstComposerProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default(),
            interim: Value::Fixed(String::new()),
            level: Value::Fixed(0.0),
            processing: Value::Fixed(false),
            error: Value::Fixed(None),
            labels: VoiceFirstLabels::default(),
            on_submit: None,
        }
    }
}

impl VoiceFirstComposerProps {
    setters!(input: PromptInputProps, labels: VoiceFirstLabels);

    /// Set [`interim`](Self::interim): a value or a closure.
    #[must_use]
    pub fn interim<M>(mut self, interim: impl IntoValue<String, M>) -> Self {
        self.interim = interim.into_value();
        self
    }

    /// Set [`level`](Self::level): a value or a closure.
    #[must_use]
    pub fn level<M>(mut self, level: impl IntoValue<f32, M>) -> Self {
        self.level = level.into_value();
        self
    }

    /// Set [`processing`](Self::processing): a value or a closure.
    #[must_use]
    pub fn processing<M>(mut self, processing: impl IntoValue<bool, M>) -> Self {
        self.processing = processing.into_value();
        self
    }

    /// Set [`error`](Self::error): a value or a closure.
    #[must_use]
    pub fn error<M>(mut self, error: impl IntoValue<Option<DictationError>, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(VoiceFirstSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }
}

/// A voice first composer being built.
#[must_use]
pub struct VoiceFirstComposer {
    props: VoiceFirstComposerProps,
    text: Option<Model<String>>,
    default_text: String,
    on_value_change: Option<Callback<String>>,
    listening: Bind<bool>,
    mode: Bind<VoiceMode>,
    tools: Option<Part>,
    attachments: Option<(Value<bool>, Part)>,
}

/// A part built where it shows.
type Part = Rc<dyn Fn() -> Element>;

/// A composer where talking comes first.
pub fn voice_first_composer(props: VoiceFirstComposerProps) -> VoiceFirstComposer {
    VoiceFirstComposer {
        props,
        text: None,
        default_text: String::new(),
        on_value_change: None,
        listening: Bind::default_value(false),
        mode: Bind::default_value(VoiceMode::Voice),
        tools: None,
        attachments: None,
    }
}

impl VoiceFirstComposer {
    /// Text mode's toolbar, after Talk.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Above the words (and above the text in text mode), shown while `shown` holds.
    pub fn attachments<M, E: IntoElement>(
        mut self,
        shown: impl IntoValue<bool, M>,
        part: impl Fn() -> E + 'static,
    ) -> Self {
        self.attachments = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }

    /// What was said or typed is the caller's, both ways (its recognizer appends final words).
    pub fn model(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// What was said starts as `text`.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = text.into();
        self
    }

    /// Hears the text change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.on_value_change = Some(f.into());
        self
    }

    /// The mic is open: the caller's, both ways.
    pub fn listening(mut self, listening: impl Into<Model<bool>>) -> Self {
        self.listening = self.listening.with_model(listening);
        self
    }

    /// The mic starts open or not, kept by the element.
    pub fn default_listening(mut self, listening: bool) -> Self {
        self.listening = self.listening.with_default(listening);
        self
    }

    /// Hears the mic pressed open or closed: start or stop capture here.
    pub fn on_listening_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.listening = self.listening.on_change(f);
        self
    }

    /// Talking or typing is the caller's, both ways.
    pub fn mode(mut self, mode: impl Into<Model<VoiceMode>>) -> Self {
        self.mode = self.mode.with_model(mode);
        self
    }

    /// Starts talking or typing, kept by the element.
    pub fn default_mode(mut self, mode: VoiceMode) -> Self {
        self.mode = self.mode.with_default(mode);
        self
    }

    /// Hears the mode change.
    pub fn on_mode_change(mut self, f: impl Into<Callback<VoiceMode>>) -> Self {
        self.mode = self.mode.on_change(f);
        self
    }
}

/// How many level samples the waveform shows.
const BARS: usize = 24;

/// What the parts share. `Clone`.
#[derive(Clone)]
struct Voice {
    c: ChatcnHandle,
    props: Rc<VoiceFirstComposerProps>,
    text: Model<String>,
    controlled: bool,
    listening: once::UseModel<bool>,
    mode: once::UseModel<VoiceMode>,
    /// Seconds since the mic opened.
    elapsed: Signal<u64>,
    /// The last levels, oldest first.
    levels: Signal<Vec<f32>>,
    /// Focus the field once text mode mounts.
    focus_text: Signal<bool>,
    tools: Option<Part>,
    attachments: Option<(Value<bool>, Part)>,
}

impl Voice {
    fn listening(&self) -> bool {
        self.listening.get().unwrap_or(false)
    }

    fn status(&self) -> SendStatus {
        crate::read(&self.props.input.status)
    }

    fn disabled(&self) -> bool {
        crate::read(&self.props.input.disabled)
    }

    fn error(&self) -> Option<DictationError> {
        crate::read(&self.props.error)
    }

    fn processing(&self) -> bool {
        crate::read(&self.props.processing)
    }

    /// Everything said so far, the unsettled words too (tracked).
    fn said(&self) -> String {
        let settled = self.text.get();
        let interim = crate::read(&self.props.interim);
        match (settled.trim().is_empty(), interim.trim().is_empty()) {
            (_, true) => settled,
            (true, false) => interim.trim().to_owned(),
            (false, false) => format!("{} {}", settled.trim_end(), interim.trim()),
        }
    }

    /// Whether the mic can be pressed (tracked).
    fn mic_ready(&self) -> bool {
        !self.disabled() && self.error().is_none() && !self.processing() && self.status() == SendStatus::Idle
    }

    fn set_listening(&self, on: bool) {
        if gui::untracked(|| self.listening()) != on {
            self.listening.set(on);
        }
    }

    /// The mic's press.
    fn toggle(&self) {
        if !gui::untracked(|| self.mic_ready()) {
            return;
        }
        let on = !gui::untracked(|| self.listening());
        self.set_listening(on);
    }

    /// To the keyboard, with everything said and the caret at the end.
    fn to_text(&self) {
        let all = gui::untracked(|| self.said());
        self.set_listening(false);
        self.text.set(all);
        self.focus_text.set(true);
        self.mode.set(VoiceMode::Text);
    }

    /// Back to the mic, opening it.
    fn to_voice(&self) {
        self.mode.set(VoiceMode::Voice);
        if gui::untracked(|| self.mic_ready()) {
            self.set_listening(true);
        }
    }

    /// Send `text`, said `via`.
    fn send(&self, text: String, via: VoiceMode) {
        if let Some(f) = &self.props.on_submit {
            let _ = f.call(VoiceFirstSubmit { text, via });
        }
        if self.props.input.clear_on_submit && !self.controlled {
            self.text.set(String::new());
        }
    }

    /// Send from the mic: close it, send what was said.
    fn send_voice(&self) {
        let all = gui::untracked(|| self.said());
        if all.trim().is_empty() || gui::untracked(|| self.disabled()) {
            return;
        }
        self.set_listening(false);
        self.send(all, VoiceMode::Voice);
    }
}

/// The elapsed time as `m:ss`.
fn clock_face(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

impl IntoElement for VoiceFirstComposer {
    fn into_element(self) -> Element {
        let Self {
            props,
            text: text_model,
            default_text,
            on_value_change,
            listening,
            mode,
            tools,
            attachments,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let given = text_model.clone().unwrap_or_else(|| Model::local(default_text.clone()));
            let v = Voice {
                c,
                props: Rc::new(props.clone()),
                text: match on_value_change.clone() {
                    Some(f) => given.on_change(f),
                    None => given,
                },
                controlled: text_model.is_some(),
                listening: once::use_model(listening.clone()),
                mode: once::use_model(mode.clone()),
                elapsed: Signal::new(0),
                levels: Signal::new(Vec::new()),
                focus_text: Signal::new(false),
                tools: tools.clone(),
                attachments: attachments.clone(),
            };
            // The time runs while the mic is open, a tick a second.
            // The timer id and whether the composer is gone live outside the reactive graph: a cleanup runs after
            // the scope's signals are freed, so it cannot read a signal.
            let timer: Rc<Cell<Option<TimerId>>> = Rc::new(Cell::new(None));
            let gone = Rc::new(Cell::new(false));
            let (clock_v, open_v) = (v.clone(), v.clone());
            let tick: Rc<dyn Fn()> = {
                let gone = Rc::clone(&gone);
                Rc::new(move || {
                    if !gone.get() {
                        clock_v.elapsed.update(|s| *s = s.saturating_add(1));
                    }
                })
            };
            // One timer at most: whatever changes, the old one goes and, listening, the next second is due.
            let run = {
                let (timer, gone) = (Rc::clone(&timer), Rc::clone(&gone));
                move |on: bool| {
                    if let Some(id) = timer.take() {
                        clock::cancel(id);
                    }
                    if on && !gone.get() {
                        let tick = Rc::clone(&tick);
                        timer.set(Some(clock::after(Duration::from_secs(1), move || tick())));
                    }
                }
            };
            let (elapsed, levels) = (v.elapsed, v.levels);
            let _open = gui::watch(
                move || open_v.listening(),
                move |on, _| {
                    if *on {
                        elapsed.set(0);
                        levels.set(Vec::new());
                    }
                },
            );
            let next_v = v.clone();
            let first = run.clone();
            let _ticks = gui::watch(
                move || (next_v.listening(), next_v.elapsed.get()),
                move |(on, _), _| run(*on),
            );
            first(gui::untracked(|| v.listening()));
            gui::on_cleanup(move || {
                gone.set(true);
                if let Some(id) = timer.take() {
                    clock::cancel(id);
                }
            });
            // The waveform keeps the last levels.
            let level_v = v.clone();
            let level = props.level.clone();
            let _levels = gui::watch(
                move || crate::read(&level).to_bits(),
                move |bits, _| {
                    if gui::untracked(|| level_v.listening()) {
                        let l = f32::from_bits(*bits).clamp(0.0, 1.0);
                        level_v.levels.update(|ls| {
                            ls.push(l);
                            if ls.len() > BARS {
                                ls.remove(0);
                            }
                        });
                    }
                },
            );
            let (key_v, said_v, which_v, view_v) = (v.clone(), v.clone(), v.clone(), v);
            let said_label = props.labels.listening;
            div()
                .named("voice-first-composer")
                .width(pct(100.0))
                .on_key_down(move |ev| {
                    if !ev.is(NamedKey::Escape) {
                        return false;
                    }
                    if gui::untracked(|| key_v.listening()) {
                        key_v.set_listening(false);
                        return true;
                    }
                    // Otherwise it stops a reply; text mode's composer does that itself.
                    let voice = gui::untracked(|| key_v.mode.get().unwrap_or_default()) == VoiceMode::Voice;
                    if voice && gui::untracked(|| key_v.status()) != SendStatus::Idle {
                        if let Some(f) = &key_v.props.input.on_stop {
                            let _ = f.call(());
                        }
                        return true;
                    }
                    false
                })
                .child(
                    div()
                        .named("voice-first-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || {
                            Some(if said_v.listening() {
                                said_label.clone()
                            } else {
                                String::new()
                            })
                        })
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(dynamic_view(
                    move || which_v.mode.get().unwrap_or_default(),
                    move |m| match m {
                        VoiceMode::Voice => voice_view(&view_v).into_element(),
                        VoiceMode::Text => text_view(&view_v),
                    },
                ))
        })
        .into_element()
    }
}

/// Text mode: the prompt input on the same text, Talk at the toolbar's start.
fn text_view(v: &Voice) -> Element {
    let field = TextField::new(v.text.get_untracked());
    let focus = v.focus_text;
    // Once mounted (a render writes nothing it did not make): the caret goes into the field when Type asked.
    gui::component::on_mounted(move || {
        if focus.get_untracked() {
            focus.set(false);
            field.focus.focus();
        }
    });
    let (send_v, talk_v) = (v.clone(), v.clone());
    let talk_label = v.props.labels.talk.clone();
    let tools = v.tools.clone();
    let composer = prompt_input(
        v.props
            .input
            .clone()
            .on_submit(move |p| send_v.send(p.text, VoiceMode::Text)),
    )
    .model(v.text.clone())
    .editor(PromptEditor::default().field(field))
    .tools(move || {
        let t = talk_v.clone();
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .child(
                prompt_input_button(glyphs::mic(), talk_label.clone())
                    .with_label()
                    .named("voice-first-talk")
                    .on_click(move || t.to_voice()),
            )
            .when_some(tools.clone(), |d, f| d.child(f()))
    })
    .actions(prompt_input_submit);
    match v.attachments.clone() {
        Some((shown, part)) => composer.attachments(move || crate::read(&shown), move || part()),
        None => composer,
    }
    .into_element()
}

/// Voice mode: the words, then Type, the mic and Send.
fn voice_view(v: &Voice) -> Div {
    let c = v.c;
    let (type_v, send_v, stop_v, empty_v, st_v, foot_v) =
        (v.clone(), v.clone(), v.clone(), v.clone(), v.clone(), v.clone());
    let off = v.clone();
    let on_stop = v.props.input.on_stop.clone();
    div()
        .named("voice-first-surface")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .width(pct(100.0))
        .padding(16.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .when_some(v.attachments.clone(), |d, (shown, part)| {
            d.child(show(move || crate::read(&shown), move || part()))
        })
        .child(dynamic_view(move || foot_v.error(), {
            let v = v.clone();
            move |e| match e {
                Some(e) => problem(&v, *e).into_element(),
                None => words(&v).into_element(),
            }
        }))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .min_height(76.0)
                .child(
                    div().flex_grow(1.0).flex_basis(0.0).padding_top(8.0).child(
                        prompt_input_button(glyphs::keyboard(), v.props.labels.type_.clone())
                            .with_label()
                            .named("voice-first-type")
                            .disabled(move || off.disabled())
                            .on_click(move || type_v.to_text()),
                    ),
                )
                .child(mic(v))
                .child(
                    div()
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .padding_top(8.0)
                        .display(Display::Flex)
                        .justify_content(Justify::End)
                        .child(send_button(
                            SendButtonProps::default()
                                .status(move || st_v.status())
                                .empty(move || empty_v.said().trim().is_empty() || empty_v.disabled())
                                .on_send(move || send_v.send_voice())
                                .on_stop(move || {
                                    let _ = &stop_v;
                                    if let Some(f) = &on_stop {
                                        let _ = f.call(());
                                    }
                                }),
                        )),
                ),
        )
}

/// What was said, settled in ink and unsettled in gray; Enter or a tap switches to typing.
fn words(v: &Voice) -> Div {
    let c = v.c;
    let (name_v, settled_v, interim_v, empty_v, go_v, off_v, dim_v) = (
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
    );
    let placeholder = v.props.labels.placeholder.clone();
    let edit = v.props.labels.edit.clone();
    let i = Interaction::new();
    div()
        .named("voice-first-words")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || {
            let s = name_v.said();
            Some(if s.trim().is_empty() { placeholder.clone() } else { s })
        })
        .aria_description(edit)
        .unavailable(move || off_v.disabled())
        .min_height(56.0)
        .padding_x(2.0)
        .radius(move || c.get().radius.md)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Text)
        .text_size(16.0)
        .opacity(move || if dim_v.disabled() { 0.6 } else { 1.0 })
        .on_click(move |_| go_v.to_text())
        .child(show(move || empty_v.said().trim().is_empty(), {
            let p = v.props.labels.placeholder.clone();
            move || text(p.clone()).text_color(move || c.get().fg_subtle)
        }))
        .child(
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(5.0)
                .child(
                    text_bound(move || settled_v.text.get())
                        .named("voice-first-settled")
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || crate::read(&interim_v.props.interim))
                        .named("voice-first-interim")
                        .text_color(move || c.get().fg_subtle),
                ),
        )
}

/// A blocked or failed mic: an alert that says how to fix it.
fn problem(v: &Voice, e: DictationError) -> Div {
    let c = v.c;
    let words = match e {
        DictationError::NotAllowed => v.props.labels.blocked.clone(),
        other => {
            let (title, fix) = other.hint();
            format!("{title}. {fix}")
        }
    };
    div()
        .named("voice-first-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .min_height(56.0)
        .text_size(14.0)
        .text_color(move || c.get().fg_muted)
        .child(
            div()
                .padding_top(2.0)
                .icon_size(14.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(gui::Icon::CircleAlert)),
        )
        .child(text(words))
}

/// The mic: a circle at rest that widens into the pill while listening; the caption under it.
fn mic(v: &Voice) -> Div {
    let c = v.c;
    let i = Interaction::new();
    let reduced = motion::reduced();
    let (name_v, pressed_v, ready_v, wide_v, bg_v, fg_v, press_v, face_v, cap_v, show_v) = (
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
        v.clone(),
    );
    let labels = v.props.labels.clone();
    let button = div()
        .named("voice-first-mic")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || {
            Some(if name_v.listening() {
                labels.stop.clone()
            } else {
                labels.start.clone()
            })
        })
        .aria_pressed(move || {
            Some(if pressed_v.listening() {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .unavailable(move || !ready_v.mic_ready() && !ready_v.listening())
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .height(48.0)
        .width(move || if wide_v.listening() { 228.0 } else { 48.0 })
        .radius(24.0)
        .overflow(Overflow::Hidden)
        .flex_shrink(0.0)
        .cursor(Cursor::Pointer)
        .background(move || {
            let t = c.get();
            if bg_v.error().is_some() {
                t.fill
            } else if bg_v.disabled() || bg_v.status() != SendStatus::Idle {
                t.fg_faint
            } else {
                t.primary
            }
        })
        .text_color(move || {
            if fg_v.error().is_some() {
                c.get().fg_subtle
            } else {
                c.get().primary_fg
            }
        })
        .icon_size(18.0)
        .when(!reduced, |d| {
            d.transition(Properties::WIDTH)
                .duration_ms(280.0)
                .ease(motion::EASE_OUT)
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| press_v.toggle())
        .child(dynamic_view(
            move || {
                if face_v.error().is_some() {
                    0_u8
                } else if face_v.processing() {
                    1
                } else if face_v.listening() {
                    2
                } else {
                    3
                }
            },
            {
                let v = v.clone();
                move |f| match f {
                    0 => icon(glyphs::mic_off()).into_element(),
                    1 => shadcn::spinner().size(18.0).into_element(),
                    2 => live(&v, reduced).into_element(),
                    _ => icon(glyphs::mic()).into_element(),
                }
            },
        ));
    let button = motion::pressable(button, i, motion::PRESS_SCALE);
    let labels = v.props.labels.clone();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(8.0)
        .child(button)
        .child(
            text_bound(move || {
                if cap_v.error().is_some() {
                    String::new()
                } else if cap_v.listening() {
                    labels.listening.clone()
                } else if cap_v.processing() {
                    labels.finishing.clone()
                } else if !cap_v.said().trim().is_empty() && show_v.status() == SendStatus::Idle {
                    labels.add_more.clone()
                } else {
                    String::new()
                }
            })
            .named("voice-first-caption")
            .aria_hidden(true)
            .text_size(11.0)
            .text_color(move || c.get().fg_subtle),
        )
}

/// Inside the pill: the time, the waveform and the stop square, fading in after the shape opens.
fn live(v: &Voice, reduced: bool) -> Div {
    let c = v.c;
    let (time_v, wave_v) = (v.clone(), v.clone());
    let bars = (0..BARS).map(move |n| {
        let w = wave_v.clone();
        div()
            .width(2.0)
            .radius(1.0)
            .background(move || c.get().primary_fg)
            .height(move || {
                if reduced {
                    return 10.0;
                }
                let ls = w.levels.get();
                let start = BARS.saturating_sub(ls.len());
                let l = n.checked_sub(start).and_then(|k| ls.get(k)).copied().unwrap_or(0.0);
                4.0 + 20.0 * l
            })
    });
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding_left(18.0)
        .padding_right(6.0)
        .width(228.0)
        .flex_shrink(0.0)
        .opacity(1.0)
        .animation(Animation::new(
            vec![gui::motion::Keyframe::new(
                0.0,
                gui::motion::Pose::default().opacity(Some(0.0)),
            )],
            0.15,
            motion::EASE_OUT,
        ))
        .delay_ms(75.0)
        .child(
            text_bound(move || clock_face(time_v.elapsed.get()))
                .named("voice-first-time")
                .text_size(12.0)
                .tabular_nums(true)
                .flex_shrink(0.0),
        )
        .child(
            div()
                .named("voice-first-wave")
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .height(24.0)
                .flex_grow(1.0)
                .children(bars.collect::<Vec<_>>()),
        )
        .child(
            div()
                .size(36.0)
                .radius(18.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .background(move || c.get().primary_fg.opacity(0.12))
                .child(div().size(12.0).radius(2.0).background(move || c.get().primary_fg)),
        )
}

#[cfg(test)]
mod tests {
    use super::clock_face;

    #[test]
    fn the_time_reads_minutes_and_two_digit_seconds() {
        assert_eq!(clock_face(5), "0:05");
        assert_eq!(clock_face(72), "1:12");
    }
}
