//! Pill composer: a compact pill that opens into the full composer when it gets focus and folds back with the draft
//! kept. Only the pill's 44 px are reserved: the open composer grows over the content above it (`anchor` Bottom) or
//! below it (Top). Closed, the pill shows the kept draft; while a reply streams it says so and carries Stop.
//!
//! Keys: Tab to the pill opens the composer with focus in it; `/` opens it from anywhere outside a text field;
//! Enter sends and Shift+Enter is a new line (never while an input method composes); Escape stops a streaming
//! reply first, then folds the composer back, keeping the draft, with focus on the pill (which does not reopen).
//! A send folds it too. While closed the composer is not mounted, so nothing hidden is reachable.
//!
//! The open composer is [`prompt_input`] with the same props; the draft is one model the pill and the composer share.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::{
    Bind, Callback, Element, FocusHandle, Icon, Key, Model, NamedKey, Role, Signal, TextField, div, icon, text_bound,
};

use super::prompt_input::{PromptEditor, PromptInputProps, prompt_input, prompt_input_submit};
use super::send_button::SendStatus;
use crate::motion;
use crate::theme::use_chatcn;

/// The edge the composer grows from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PillAnchor {
    /// It grows upward over the content (a thread's foot).
    #[default]
    Bottom,
    /// It grows downward.
    Top,
}

/// Where the pill sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PillAlign {
    /// In the middle.
    #[default]
    Center,
    /// At the start edge.
    Start,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PillComposerLabels {
    /// Added to the pill's name: what pressing it does.
    pub open: String,
    /// Before a kept draft in the pill's name.
    pub draft: String,
    /// The pill while a reply streams.
    pub writing: String,
    /// The pill's Stop.
    pub stop: String,
}

impl Default for PillComposerLabels {
    fn default() -> Self {
        Self {
            open: "Write a message".to_owned(),
            draft: "Draft".to_owned(),
            writing: "Writing a reply\u{2026}".to_owned(),
            stop: "Stop generating".to_owned(),
        }
    }
}

/// What the pill composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct PillComposerProps {
    /// The composer: placeholder, status, disabled, `on_submit`, `on_stop` and the rest.
    pub input: PromptInputProps,
    /// The edge it grows from.
    pub anchor: PillAnchor,
    /// Where the pill sits.
    pub align: PillAlign,
    /// The pill's width (it never passes the container's).
    pub pill_width: f32,
    /// Opens it from anywhere outside a text field; `None` turns it off.
    pub hotkey: Option<char>,
    /// The pill's leading glyph.
    pub icon: Icon,
    /// Every string.
    pub labels: PillComposerLabels,
}

impl Default for PillComposerProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default(),
            anchor: PillAnchor::default(),
            align: PillAlign::default(),
            pill_width: 320.0,
            hotkey: Some('/'),
            icon: Icon::Sparkles,
            labels: PillComposerLabels::default(),
        }
    }
}

impl PillComposerProps {
    setters!(
        input: PromptInputProps,
        anchor: PillAnchor,
        align: PillAlign,
        pill_width: f32,
        hotkey: Option<char>,
        icon: Icon,
        labels: PillComposerLabels,
    );
}

type Part = Rc<dyn Fn() -> Element>;

/// A pill composer being built.
#[must_use]
pub struct PillComposer {
    props: PillComposerProps,
    open: Bind<bool>,
    text: Option<Model<String>>,
    default_text: String,
    tools: Option<Part>,
    actions: Option<Part>,
    attachments: Option<(gui::value::Value<bool>, Part)>,
}

/// A pill that opens into the composer.
pub fn pill_composer(props: PillComposerProps) -> PillComposer {
    PillComposer {
        props,
        open: Bind::default_value(false),
        text: None,
        default_text: String::new(),
        tools: None,
        actions: None,
        attachments: None,
    }
}

impl PillComposer {
    /// Open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// It starts open (or not).
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears it open and fold.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// The draft is the caller's, both ways.
    pub fn model(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The draft starts as `text`.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = text.into();
        self
    }

    /// The toolbar's start.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Before Send.
    pub fn actions<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Above the text, shown while `shown` holds.
    pub fn attachments<M, E: IntoElement>(
        mut self,
        shown: impl gui::value::IntoValue<bool, M>,
        part: impl Fn() -> E + 'static,
    ) -> Self {
        self.attachments = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }
}

impl IntoElement for PillComposer {
    fn into_element(self) -> Element {
        let Self {
            props,
            open,
            text,
            default_text,
            tools,
            actions,
            attachments,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open = once::use_model(open);
            let draft = text.clone().unwrap_or_else(|| Model::local(default_text.clone()));
            let field = TextField::new(draft.get_untracked());
            let pill_focus = FocusHandle::new();
            // Set while focus comes back to the pill on a fold, so that focus does not open it again.
            let folding = Signal::new(false);
            let is_open = move || open.get().unwrap_or(false);
            let open_now = move || {
                if !open.get_untracked().unwrap_or(false) {
                    open.set(true);
                }
            };
            let fold = move || {
                folding.set(true);
                open.set(false);
                pill_focus.focus();
            };
            // Focus on the pill opens it (Tab, a click), except as a fold hands focus back.
            let _focus = gui::watch(
                move || pill_focus.is_focused(),
                move |focused, _| {
                    if *focused && !folding.get_untracked() {
                        open_now();
                    } else if !*focused {
                        folding.set(false);
                    }
                },
            );
            let status = props.input.status.clone();
            let streaming = move || crate::read(&status) != SendStatus::Idle;
            let disabled_v = props.input.disabled.clone();
            let placeholder = props.input.placeholder.clone();
            let labels = props.labels.clone();
            let width = props.pill_width;
            let glyph = props.icon;
            let bottom = props.anchor == PillAnchor::Bottom;
            let center = props.align == PillAlign::Center;
            let on_stop = props.input.on_stop.clone();
            let pill_draft = draft.clone();
            let pill_name = {
                let (draft, labels, placeholder) = (draft.clone(), labels.clone(), placeholder.clone());
                move || {
                    let d = draft.get();
                    Some(if d.trim().is_empty() {
                        format!("{}, {}", crate::read(&placeholder), labels.open)
                    } else {
                        format!("{}: {d}, {}", labels.draft, labels.open)
                    })
                }
            };
            let words = {
                let (labels, placeholder, streaming) = (labels.clone(), placeholder, streaming.clone());
                move || {
                    let d = pill_draft.get();
                    if streaming() {
                        labels.writing.clone()
                    } else if d.trim().is_empty() {
                        crate::read(&placeholder)
                    } else {
                        d.lines().next().unwrap_or_default().to_owned()
                    }
                }
            };
            let has_draft = {
                let draft = draft.clone();
                move || !draft.with(|d| d.trim().is_empty())
            };
            let pill = move || {
                let (pill_name, words, has_draft, on_stop, labels) = (
                    pill_name.clone(),
                    words.clone(),
                    has_draft.clone(),
                    on_stop.clone(),
                    labels.clone(),
                );
                let i = Interaction::new();
                let (d1, d2) = (disabled_v.clone(), disabled_v.clone());
                div()
                    .named("pill-composer-pill")
                    .interaction(i)
                    .track_focus(pill_focus)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(pill_name)
                    .aria_expanded(Some(false))
                    .disabled(move || crate::read(&d1))
                    .opacity(move || if crate::read(&d2) { 0.6 } else { 1.0 })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .height(44.0)
                    .width(width)
                    .max_width(pct(100.0))
                    .padding_left(16.0)
                    .padding_right(6.0)
                    .radius(22.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || if i.hovered() { c.get().fill_hover } else { c.get().card })
                    .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .text_size(14.0)
                    .cursor(Cursor::Text)
                    .transition(Properties::COLORS)
                    .duration_ms(motion::FAST * 1000.0)
                    .on_click(move |_| open_now())
                    .child(
                        div()
                            .aria_hidden(true)
                            .icon_size(16.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(glyph)),
                    )
                    .child(
                        text_bound(words)
                            .named("pill-composer-words")
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .nowrap(true)
                            .truncate(true)
                            .text_color(move || if has_draft() { c.get().fg } else { c.get().fg_subtle }),
                    )
                    .child(show(streaming.clone(), move || {
                        let f = on_stop.clone();
                        let si = Interaction::new();
                        div()
                            .named("pill-composer-stop")
                            .interaction(si)
                            .focusable()
                            .role(Role::Button)
                            .aria_label(labels.stop.clone())
                            .size(32.0)
                            .flex_shrink(0.0)
                            .radius(16.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .background(move || c.get().primary)
                            .ring(move || si.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                if let Some(f) = &f {
                                    let _ = f.call(());
                                }
                            })
                            .child(div().size(10.0).radius(2.0).background(move || c.get().primary_fg))
                    }))
            };
            let input = props.input.clone();
            let model = draft;
            let controlled = text.is_some();
            let (tools, actions, attachments) = (tools.clone(), actions.clone(), attachments.clone());
            let composer = move || {
                let on_submit = input.on_submit.clone();
                // The draft is ours when the caller gave none: clear it as an uncontrolled composer would.
                let clear = (!controlled && input.clear_on_submit).then(|| model.clone());
                let props = input.clone().on_submit(move |p| {
                    if let Some(f) = &on_submit {
                        let _ = f.call(p);
                    }
                    if let Some(m) = &clear {
                        m.set(String::new());
                    }
                    fold();
                });
                let mut p = prompt_input(props)
                    .model(model.clone())
                    .editor(PromptEditor::default().field(field));
                if let Some(t) = tools.clone() {
                    p = p.tools(move || t());
                }
                p = match actions.clone() {
                    Some(a) => p.actions(move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .child(a())
                            .child(prompt_input_submit())
                    }),
                    None => p,
                };
                if let Some((shown, part)) = attachments.clone() {
                    p = p.attachments(move || crate::read(&shown), move || part());
                }
                // Focus moves into the text once mounted (an effect: a render never writes focus).
                let _into = gui::Effect::new(move || field.focus.focus());
                let el = div()
                    .named("pill-composer-surface")
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .when(bottom, |d| d.bottom(0.0))
                    .when(!bottom, |d| d.top(0.0))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Escape) {
                            fold();
                            return true;
                        }
                        false
                    })
                    .child(p);
                if motion::reduced() {
                    el.animation(motion::fade_in(0.2))
                } else {
                    el.animation(motion::enter(motion::PANEL))
                }
            };
            let hotkey = props.hotkey;
            let root = div()
                .named("pill-composer")
                .position(Position::Relative)
                .width(pct(100.0))
                .height(44.0)
                .display(Display::Flex)
                .justify_content(if center { Justify::Center } else { Justify::Start })
                .when(bottom, |d| d.align_items(Align::End))
                .on_window_key(move |ev| {
                    let Some(k) = hotkey else {
                        return false;
                    };
                    if let Key::Character(ch) = &ev.key
                        && !ev.modifiers.primary()
                        && !ev.modifiers.alt
                        && !ev.modifiers.control
                        && ch.chars().eq(std::iter::once(k))
                        && !open.get_untracked().unwrap_or(false)
                    {
                        open_now();
                        return true;
                    }
                    false
                });
            root.child(show(move || !is_open(), pill))
                .child(show(is_open, composer))
        })
        .into_element()
    }
}
