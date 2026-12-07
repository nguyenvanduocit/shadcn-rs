//! Prompt input: the composer. A text area that grows up to 40% of the window and then scrolls, slots above it for
//! context chips and attachments, a toolbar under it (tools that shrink, actions that never do), and the send button
//! that becomes Stop.
//!
//! Keys: Enter sends (never while an input method composes), Shift+Enter is a new line, Cmd/Ctrl+Enter sends in
//! every mode, Escape stops a reply from anywhere in the composer. Files come in through a [`FileDrop`] (paste,
//! drop, picker), are sorted by the composer's [`FileRules`], and refused ones come back with a reason; text pasted
//! past `paste_text_as_file_at` characters becomes `Pasted text.txt`.
//!
//! Uncontrolled, it clears itself after sending; given its text (`model`, `value`), the caller clears it.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, Key, KeyEvent, Live, Model, NamedKey, Role, TextField, Toggled, div, icon,
    text_input,
};

use super::drop_zone::{DropZoneLabels, DropZoneProps, overlay, wire};
use super::files::{ComposerFile, FileDrop, FileRejection, FileRules, FileSource, call};
use super::send_button::{SendButtonProps, SendStatus, send_button};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PromptInputVariant {
    /// A card: text, then the toolbar.
    #[default]
    Default,
    /// Translucent chrome over content (a blurred backdrop).
    Floating,
    /// One row: tools, text and actions inline.
    Minimal,
    /// Larger type and more room, for an empty state.
    Hero,
}

/// Which key sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SubmitOn {
    /// Enter sends; Shift+Enter is a new line.
    Enter,
    /// Only Cmd/Ctrl+Enter sends; Enter is a new line.
    ModEnter,
    /// Enter with a mouse and keyboard, Cmd/Ctrl+Enter on touch.
    #[default]
    Auto,
}

impl SubmitOn {
    const fn sends_on_enter(self) -> bool {
        // Touch is not told apart yet (filed): Auto sends on Enter.
        !matches!(self, Self::ModEnter)
    }
}

/// What is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromptSubmit {
    /// The text, as typed.
    pub text: String,
}

/// What the composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct PromptInputProps {
    /// Idle, sending or streaming (Stop, and Escape stops); a value or a closure.
    pub status: Value<SendStatus>,
    /// Read-only, rate limited or offline: say why in the placeholder.
    pub disabled: Value<bool>,
    /// Allow sending with no text (files are attached).
    pub has_content: Value<bool>,
    /// Whether the app takes a send now (a required choice is made, say). False keeps the text and turns the
    /// send off without making the text read-only; the composer clears only a send the app took.
    pub ready: Value<bool>,
    /// The placeholder.
    pub placeholder: Value<String>,
    /// The text area's name for a reader.
    pub label: String,
    /// The look.
    pub variant: PromptInputVariant,
    /// Which key sends.
    pub submit_on: SubmitOn,
    /// Uncontrolled only: clear after sending.
    pub clear_on_submit: bool,
    /// The file types, size and count it takes.
    pub rules: FileRules,
    /// Text pasted past this many characters becomes a file.
    pub paste_text_as_file_at: Option<usize>,
    /// The drop overlay's words.
    pub drop_labels: DropZoneLabels,
    /// Where files arrive from; the composer makes its own when none is given.
    pub drop: Option<FileDrop>,
    /// Called with the text on send; never while empty, disabled or busy.
    pub on_submit: Option<Callback<PromptSubmit>>,
    /// The Stop button and Escape.
    pub on_stop: Option<Callback<()>>,
    /// Hears accepted files and where they came from; enables drop, paste and the attach button.
    pub on_files: Option<Callback<(Vec<ComposerFile>, FileSource)>>,
    /// Hears refused files, each with its reason.
    pub on_files_rejected: Option<Callback<Vec<FileRejection>>>,
    /// The attach button asks the app to open its file picker (its answer goes to the composer's [`FileDrop`]).
    pub on_pick: Option<Callback<()>>,
}

impl Default for PromptInputProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(SendStatus::Idle),
            disabled: Value::Fixed(false),
            has_content: Value::Fixed(false),
            ready: Value::Fixed(true),
            placeholder: Value::Fixed("Ask anything\u{2026}".to_owned()),
            label: "Message".to_owned(),
            variant: PromptInputVariant::default(),
            submit_on: SubmitOn::default(),
            clear_on_submit: true,
            rules: FileRules::default(),
            paste_text_as_file_at: None,
            drop_labels: DropZoneLabels::default(),
            drop: None,
            on_submit: None,
            on_stop: None,
            on_files: None,
            on_files_rejected: None,
            on_pick: None,
        }
    }
}

impl PromptInputProps {
    setters!(
        label: String,
        variant: PromptInputVariant,
        submit_on: SubmitOn,
        clear_on_submit: bool,
        rules: FileRules,
        paste_text_as_file_at: Option<usize>,
        drop_labels: DropZoneLabels,
    );

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<SendStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`has_content`](Self::has_content): a value or a closure.
    #[must_use]
    pub fn has_content<M>(mut self, has_content: impl IntoValue<bool, M>) -> Self {
        self.has_content = has_content.into_value();
        self
    }

    /// Set [`ready`](Self::ready): a value or a closure.
    #[must_use]
    pub fn ready<M>(mut self, ready: impl IntoValue<bool, M>) -> Self {
        self.ready = ready.into_value();
        self
    }

    /// Set [`placeholder`](Self::placeholder): a value or a closure.
    #[must_use]
    pub fn placeholder<M>(mut self, placeholder: impl IntoValue<String, M>) -> Self {
        self.placeholder = placeholder.into_value();
        self
    }

    /// Set [`drop`](Self::drop).
    #[must_use]
    pub fn drop(mut self, drop: FileDrop) -> Self {
        self.drop = Some(drop);
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(PromptSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_files`](Self::on_files).
    #[must_use]
    pub fn on_files(mut self, f: impl Fn(Vec<ComposerFile>, FileSource) + 'static) -> Self {
        self.on_files = Some(Callback::new(move |(files, source)| f(files, source)));
        self
    }

    /// Set [`on_files_rejected`](Self::on_files_rejected).
    #[must_use]
    pub fn on_files_rejected(mut self, f: impl Fn(Vec<FileRejection>) + 'static) -> Self {
        self.on_files_rejected = Some(Callback::new(f));
        self
    }

    /// Set [`on_pick`](Self::on_pick).
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn() + 'static) -> Self {
        self.on_pick = Some(Callback::new(move |()| f()));
        self
    }
}

/// A part built inside the composer (so it can read [`use_prompt_input`]).
type Part = Rc<dyn Fn() -> Element>;

/// A composer being built.
#[must_use]
pub struct PromptInput {
    props: PromptInputProps,
    value: Bind<String>,
    header: Option<(Value<bool>, Part)>,
    attachments: Option<(Value<bool>, Part)>,
    tools: Option<Part>,
    actions: Option<Part>,
    editor: PromptEditor,
}

/// The box the text area lays its text in, for a part drawn exactly behind or over that text
/// ([`PromptEditor::behind`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextBox {
    /// Left and right padding.
    pub pad_x: f32,
    /// Top padding.
    pub pad_top: f32,
    /// The text size.
    pub size: f32,
    /// The line height.
    pub line: f32,
}

/// A part laid over the text area's box.
type BoxPart = Rc<dyn Fn(TextBox) -> Element>;

/// Keys an editor takes before the composer's own.
type EditorKeys = Rc<dyn Fn(&PromptInputHandle, &KeyEvent) -> bool>;

/// What an editor sets on the text area.
type EditorArea = Rc<dyn Fn(&PromptInputHandle, gui::TextInput) -> gui::TextInput>;

/// What a richer editor built on the composer adds to its text area (rich prompt input, prompt autocomplete,
/// template composer): its own field, keys taken before the composer's (never while an input method composes),
/// attributes on the text area, and parts drawn behind or over the text in the same box.
#[derive(Clone, Default)]
#[must_use]
pub struct PromptEditor {
    field: Option<TextField>,
    keys: Option<EditorKeys>,
    area: Option<EditorArea>,
    behind: Option<BoxPart>,
    over: Option<BoxPart>,
}

impl PromptEditor {
    /// The text field the composer edits. Its text is the draft: the composer never rewrites it while it builds,
    /// so a field kept outside a `show` keeps what was typed across a close and reopen. The model follows the
    /// field's next edit, and a later change of the model is written to the field.
    pub fn field(mut self, field: TextField) -> Self {
        self.field = Some(field);
        self
    }

    /// Keys the editor takes before the composer's own; `true` takes one.
    pub fn keys(mut self, f: impl Fn(&PromptInputHandle, &KeyEvent) -> bool + 'static) -> Self {
        self.keys = Some(Rc::new(f));
        self
    }

    /// More on the text area (roles, relations, names).
    pub fn area(mut self, f: impl Fn(&PromptInputHandle, gui::TextInput) -> gui::TextInput + 'static) -> Self {
        self.area = Some(Rc::new(f));
        self
    }

    /// A part painted behind the text, in the text area's box (marks under words).
    pub fn behind<E: IntoElement>(mut self, part: impl Fn(TextBox) -> E + 'static) -> Self {
        self.behind = Some(Rc::new(move |b| part(b).into_element()));
        self
    }

    /// A part painted over the text, in the text area's box, taking no pointer (ghost text after the words).
    pub fn over<E: IntoElement>(mut self, part: impl Fn(TextBox) -> E + 'static) -> Self {
        self.over = Some(Rc::new(move |b| part(b).into_element()));
        self
    }
}

/// A composer.
pub fn prompt_input(props: PromptInputProps) -> PromptInput {
    PromptInput {
        props,
        value: Bind::default_value(String::new()),
        header: None,
        attachments: None,
        tools: None,
        actions: None,
        editor: PromptEditor::default(),
    }
}

impl PromptInput {
    /// The text is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The text is the caller's value (a closure or a value); edits only call `on_value_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// The text starts as `text`, kept by the composer.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.value = self.value.with_default(text.into());
        self
    }

    /// Hears every change of the text.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The slot above the text for context chips, shown while `shown` holds.
    pub fn header<M, E: IntoElement>(mut self, shown: impl IntoValue<bool, M>, part: impl Fn() -> E + 'static) -> Self {
        self.header = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }

    /// The slot above the text for an attachment list, shown while `shown` holds.
    pub fn attachments<M, E: IntoElement>(
        mut self,
        shown: impl IntoValue<bool, M>,
        part: impl Fn() -> E + 'static,
    ) -> Self {
        self.attachments = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }

    /// The leading toolbar group (it shrinks); the attach button by default.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// The trailing toolbar group (it never shrinks); the send button by default.
    pub fn actions<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || part().into_element()));
        self
    }

    /// What a richer editor adds to the text area ([`PromptEditor`]).
    pub fn editor(mut self, editor: PromptEditor) -> Self {
        self.editor = editor;
        self
    }
}

/// The composer's state, for custom tools inside it ([`use_prompt_input`]).
#[derive(Clone)]
pub struct PromptInputHandle(Rc<Inner>);

struct Inner {
    field: TextField,
    text: UseModel<String>,
    props: PromptInputProps,
    drop: FileDrop,
}

impl PromptInputHandle {
    /// The text (tracked).
    #[must_use]
    pub fn text(&self) -> String {
        self.0.field.text()
    }

    /// Replace the text.
    pub fn set_text(&self, text: impl Into<String>) {
        self.0.field.set_text(text);
    }

    /// The text field, to focus it or read its caret.
    #[must_use]
    pub fn field(&self) -> TextField {
        self.0.field
    }

    /// Where files arrive from: hand it what a picker or a drop gave.
    #[must_use]
    pub fn files(&self) -> FileDrop {
        self.0.drop
    }

    /// Idle, sending or streaming (tracked).
    #[must_use]
    pub fn status(&self) -> SendStatus {
        crate::read(&self.0.props.status)
    }

    /// Whether it is disabled (tracked).
    #[must_use]
    pub fn disabled(&self) -> bool {
        crate::read(&self.0.props.disabled)
    }

    /// Nothing to send: no text and no other content (tracked).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.field.with_value(|t| t.trim().is_empty()) && !crate::read(&self.0.props.has_content)
    }

    /// Whether a send now would go (tracked): something to send, enabled, the app [`ready`](PromptInputProps::ready),
    /// idle, and no input method composing (its preedit is not text yet). Every send path (keys, the button, this
    /// handle) asks here, so a send the app would refuse never clears the text.
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.is_empty()
            && !self.disabled()
            && crate::read(&self.0.props.ready)
            && self.status() == SendStatus::Idle
            && !self.0.field.edit.with(|e| e.preedit().is_some())
    }

    /// Send, if it can: calls `on_submit` and, uncontrolled, clears the text. Whether it sent.
    pub fn submit(&self) -> bool {
        if !gui::untrack(|| self.can_submit()) {
            return false;
        }
        let text = self.0.field.text();
        call(self.0.props.on_submit.as_ref(), PromptSubmit { text });
        if self.0.props.clear_on_submit && !self.0.text.is_controlled() {
            self.0.field.set_text("");
        }
        true
    }

    /// Stop the reply, if one is in flight. Whether it stopped.
    pub fn stop(&self) -> bool {
        if gui::untrack(|| self.status()) == SendStatus::Idle {
            return false;
        }
        call(self.0.props.on_stop.as_ref(), ());
        true
    }

    /// Ask the app to open its file picker.
    pub fn pick(&self) {
        call(self.0.props.on_pick.as_ref(), ());
    }

    /// Whether it takes files.
    #[must_use]
    pub fn takes_files(&self) -> bool {
        self.0.props.on_files.is_some()
    }

    /// Paste `text` as the clipboard would: past `paste_text_as_file_at` characters it becomes a file
    /// (`Pasted text.txt`) and `true` is returned; otherwise nothing happens here and the field types it.
    pub fn paste_text(&self, text: &str) -> bool {
        let Some(limit) = self.0.props.paste_text_as_file_at else {
            return false;
        };
        if !self.takes_files() || text.chars().count() < limit {
            return false;
        }
        self.0
            .drop
            .land(vec![ComposerFile::text("Pasted text.txt", text)], FileSource::Paste);
        true
    }
}

/// The composer around the calling part, if any.
#[must_use]
pub fn use_prompt_input() -> Option<PromptInputHandle> {
    gui::use_context::<PromptInputHandle>()
}

impl IntoElement for PromptInput {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            header,
            attachments,
            tools,
            actions,
            editor,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let text = once::use_model(value);
            let first = text.get_untracked().unwrap_or_default();
            // A field passed in outlives this composer (a layout keeps it across a close and reopen), so its
            // text is the draft: building never writes it, and the model follows the field's next edit.
            let field = editor.field.unwrap_or_else(|| TextField::new(first));
            bind_text(field, text);
            let drop = props.drop.unwrap_or_default();
            let zone = DropZoneProps {
                drop: Some(drop),
                rules: props.rules.clone(),
                labels: props.drop_labels.clone(),
                disabled: props.disabled.clone(),
                variant: super::DropZoneVariant::Contained,
                on_files: props.on_files.clone(),
                on_reject: props.on_files_rejected.clone(),
            };
            let takes_files = props.on_files.is_some();
            let drop_state = takes_files.then(|| wire(drop, &zone));
            let handle = PromptInputHandle(Rc::new(Inner {
                field,
                text,
                props: props.clone(),
                drop,
            }));
            gui::provide(handle.clone());
            let variant = props.variant;
            let minimal = variant == PromptInputVariant::Minimal;
            let i = Interaction::new();
            let area = text_area(c, &handle, &props, &editor);
            let tools_el = tools.map_or_else(|| prompt_input_attach_button().into_element(), |f| f());
            let actions_el = actions.map_or_else(|| prompt_input_submit().into_element(), |f| f());
            let escape = handle;
            let status_said = props.status.clone();
            let root = div()
                .named("prompt-input")
                .interaction(i)
                .role(Role::Form)
                .position(Position::Relative)
                .display(Display::Flex)
                .width(pct(100.0))
                .min_width(0.0)
                .cursor(Cursor::Text)
                .radius(move || match variant {
                    PromptInputVariant::Minimal | PromptInputVariant::Hero => c.get().radius.xxl,
                    PromptInputVariant::Default | PromptInputVariant::Floating => c.get().radius.xl,
                })
                .background(move || {
                    let t = c.get();
                    if variant == PromptInputVariant::Floating {
                        t.card.opacity(0.8)
                    } else {
                        t.card
                    }
                })
                .when(variant == PromptInputVariant::Floating, |d| {
                    d.backdrop(Some(gui::Backdrop::new(16.0)))
                })
                .border(1.0)
                .border_color(move || c.get().border)
                .shadow(move || {
                    if i.focus_within() {
                        // The halo: 4 px of a soft alpha around the ring.
                        let mut halo = gui::Shadows::new();
                        halo.push(gui::Shadow::new(c.get().fg.opacity(0.12)).spread(4.0));
                        return halo;
                    }
                    c.shadcn().shadow(if variant == PromptInputVariant::Floating {
                        shadcn::theme::ShadowStep::Lg
                    } else {
                        shadcn::theme::ShadowStep::Sm
                    })
                })
                // The input ring: 1 px ink plus a soft halo, never animated.
                .ring(move || i.focus_within().then(|| Ring::new(1.0, c.get().gray.get(900))))
                .on_click(move |_| field.focus.focus())
                .on_key_down(move |ev| ev.is(NamedKey::Escape) && !composing(field) && escape.stop())
                .child(
                    div()
                        .named("prompt-input-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || {
                            Some(if crate::read(&status_said) == SendStatus::Streaming {
                                "Generating, press Escape to stop".to_owned()
                            } else {
                                String::new()
                            })
                        })
                        .position(Position::Absolute)
                        .size(0.0),
                );
            let root = if minimal {
                root.flex_direction(FlexDirection::Row)
                    .align_items(Align::End)
                    .gap(4.0)
                    .padding(6.0)
                    // In one row the text takes the room: neither group grows or shrinks.
                    .child(group(tools_el, true).flex_grow(0.0).flex_shrink(0.0))
                    .child(area)
                    .child(group(actions_el, false))
            } else {
                let pad = if variant == PromptInputVariant::Hero { 12.0 } else { 8.0 };
                root.flex_direction(FlexDirection::Column)
                    .when_some(header, |d, (shown, part)| {
                        d.child(show(
                            move || crate::read(&shown),
                            move || {
                                div()
                                    .named("prompt-input-header")
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .min_width(0.0)
                                    .padding_x(8.0)
                                    .padding_top(8.0)
                                    .child(part())
                            },
                        ))
                    })
                    .when_some(attachments, |d, (shown, part)| {
                        d.child(show(
                            move || crate::read(&shown),
                            move || {
                                div()
                                    .named("prompt-input-attachments")
                                    .padding_x(8.0)
                                    .padding_top(8.0)
                                    .child(part())
                            },
                        ))
                    })
                    .child(area)
                    .child(
                        div()
                            .named("prompt-input-toolbar")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .min_width(0.0)
                            .padding(pad)
                            .padding_top(4.0)
                            .child(group(tools_el, true))
                            .child(group(actions_el, false)),
                    )
            };
            match drop_state {
                Some(state) => root.child(overlay(
                    c,
                    state,
                    props.rules.clone(),
                    props.drop_labels,
                    super::DropZoneVariant::Contained,
                )),
                None => root,
            }
        })
        .into_element()
    }
}

/// The toolbar's leading group (`shrinks`) or trailing one.
fn group(content: Element, shrinks: bool) -> Div {
    div()
        .named(if shrinks {
            "prompt-input-tools"
        } else {
            "prompt-input-actions"
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .min_width(0.0)
        .when(shrinks, |d| d.flex_grow(1.0).flex_shrink(1.0))
        .when(!shrinks, |d| d.flex_shrink(0.0).margin_left(Length::Auto))
        .child(content)
}

/// Whether an input method is composing in `field`.
fn composing(field: TextField) -> bool {
    field.edit.with_untracked(|e| e.preedit().is_some())
}

/// The field and the text model, kept equal both ways.
fn bind_text(field: TextField, text: UseModel<String>) {
    gui::watch(move || field.text(), move |t, _| text.set(t.clone()));
    gui::watch(
        move || text.get(),
        move |t, _| {
            if let Some(t) = t
                && field.edit.with_untracked(|e| e.text() != *t)
            {
                field.set_text(t.clone());
            }
        },
    );
}

/// The text area: grows with its text up to 40% of the window, then scrolls; growth is instant.
fn text_area(c: ChatcnHandle, handle: &PromptInputHandle, props: &PromptInputProps, editor: &PromptEditor) -> Element {
    let field = handle.field();
    let variant = props.variant;
    let submit_on = props.submit_on;
    let keys = handle.clone();
    let disabled = props.disabled.clone();
    let faded = disabled.clone();
    let (size, line, min_h, pad_x, pad_top, pad_bottom) = match variant {
        PromptInputVariant::Hero => (18.0, 28.0, 96.0, 20.0, 20.0, 8.0),
        PromptInputVariant::Minimal => (15.0, 24.0, 36.0, 10.0, 6.0, 6.0),
        PromptInputVariant::Default | PromptInputVariant::Floating => (15.0, 24.0, 48.0, 16.0, 14.0, 6.0),
    };
    let own_keys = editor.keys.clone();
    let area = text_input(&field)
        .multiline()
        .named("prompt-input-textarea")
        .aria_label(props.label.clone())
        .placeholder({
            let p = props.placeholder.clone();
            move || crate::read(&p)
        })
        .placeholder_color(move || Some(c.get().fg_subtle))
        .selection_color(move || Some(c.get().accent.opacity(0.35)))
        .disabled(move || crate::read(&disabled))
        .width(pct(100.0))
        .when(variant == PromptInputVariant::Minimal, |t| {
            t.width(Length::Auto)
                .flex_basis(Length::Px(0.0))
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
        })
        .min_height(min_h)
        .max_height(|| gui::environment::window_size().map_or(320.0, |(_, h)| (h * 0.4).max(48.0)))
        .padding_x(pad_x)
        .padding_top(pad_top)
        .padding_bottom(pad_bottom)
        .text_size(size)
        .line_height(LineHeight::Px(line))
        .text_color(move || c.get().fg)
        .opacity(move || if crate::read(&faded) { 0.6 } else { 1.0 })
        .on_key_down(move |ev| {
            let taken = !composing(keys.field()) && own_keys.as_ref().is_some_and(|f| f(&keys, ev));
            taken || key(&keys, submit_on, ev)
        });
    let area = match &editor.area {
        Some(f) => f(handle, area),
        None => area,
    };
    if editor.behind.is_none() && editor.over.is_none() {
        return area.into_element();
    }
    // The editor's parts share the text's box: absolutely over the area, behind it or over it.
    let text_box = TextBox {
        pad_x,
        pad_top,
        size,
        line,
    };
    let layer = |part: &BoxPart, name: &'static str| {
        div()
            .named(name)
            .pass_through()
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .overflow(Overflow::Hidden)
            .child(part(text_box))
    };
    div()
        .named("prompt-input-editor")
        .position(Position::Relative)
        .width(pct(100.0))
        .min_width(0.0)
        .when(variant == PromptInputVariant::Minimal, |d| {
            d.flex_grow(1.0).flex_shrink(1.0)
        })
        .when_some(editor.behind.as_ref(), |d, p| d.child(layer(p, "prompt-input-behind")))
        .child(area)
        .when_some(editor.over.as_ref(), |d, p| d.child(layer(p, "prompt-input-over")))
        .into_element()
}

/// The text area's keys; whether one was taken.
fn key(h: &PromptInputHandle, submit_on: SubmitOn, ev: &KeyEvent) -> bool {
    let field = h.field();
    if composing(field) {
        // Enter picks the input method's candidate: it neither sends nor reaches the field as a new line.
        return ev.is(NamedKey::Enter);
    }
    let primary = ev.modifiers.primary();
    if ev.is(NamedKey::Enter) {
        if primary {
            h.submit();
            return true;
        }
        if ev.modifiers.shift || ev.modifiers.alt {
            return false;
        }
        if submit_on.sends_on_enter() {
            h.submit();
            return true;
        }
        return false;
    }
    if let Key::Character(ch) = &ev.key
        && primary
        && ch.eq_ignore_ascii_case("v")
        && h.0.props.paste_text_as_file_at.is_some()
        && h.takes_files()
    {
        // Read once here; a short paste goes on to the field, which types it.
        return gui::clipboard::paste().is_some_and(|t| h.paste_text(&t));
    }
    false
}

/// The attach button: opens the app's file picker. Nothing without `on_files`.
#[must_use]
pub fn prompt_input_attach_button() -> Element {
    let Some(h) = use_prompt_input() else {
        return div().into_element();
    };
    if !h.takes_files() {
        return div().into_element();
    }
    let (off, pick) = (h.clone(), h);
    prompt_input_button(Icon::Paperclip, "Attach files")
        .named("prompt-input-attach")
        .disabled(move || off.disabled())
        .on_click(move || pick.pick())
        .into_element()
}

/// The send button wired to the composer: Send, then Stop while a reply is in flight.
#[must_use]
pub fn prompt_input_submit() -> Element {
    let Some(h) = use_prompt_input() else {
        return div().into_element();
    };
    let shortcut = if h.0.props.submit_on.sends_on_enter() {
        "Enter"
    } else if cfg!(target_os = "macos") {
        "Meta+Enter"
    } else {
        "Control+Enter"
    };
    let (st, empty, send, stop) = (h.clone(), h.clone(), h.clone(), h);
    send_button(
        SendButtonProps::default()
            .shortcut(shortcut)
            .status(move || st.status())
            .empty(move || empty.is_empty() || empty.disabled())
            .on_send(move || {
                send.submit();
            })
            .on_stop(move || {
                stop.stop();
            }),
    )
    .into_element()
}

/// A ghost toolbar button: an icon, an optional label, a tooltip and a shortcut.
#[must_use]
pub struct PromptInputButton {
    icon: Icon,
    label: String,
    show_label: bool,
    tooltip: Option<String>,
    shortcut: Option<String>,
    name: &'static str,
    pressed: Value<bool>,
    disabled: Value<bool>,
    on_click: Option<Callback<()>>,
}

/// A ghost toolbar button showing `icon`, named `label` for a reader.
pub fn prompt_input_button(icon: Icon, label: impl Into<String>) -> PromptInputButton {
    PromptInputButton {
        icon,
        label: label.into(),
        show_label: false,
        tooltip: None,
        shortcut: None,
        name: "prompt-input-button",
        pressed: Value::Fixed(false),
        disabled: Value::Fixed(false),
        on_click: None,
    }
}

impl PromptInputButton {
    /// Show the label beside the icon.
    pub fn with_label(mut self) -> Self {
        self.show_label = true;
        self
    }

    /// The tooltip; the label by default.
    pub fn tooltip(mut self, tip: impl Into<String>) -> Self {
        self.tooltip = Some(tip.into());
        self
    }

    /// The shortcut shown in the tooltip (`⌘U`).
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// Its node's name.
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// A toggle that is on (`aria-pressed`): a value or a closure.
    pub fn pressed<M>(mut self, pressed: impl IntoValue<bool, M>) -> Self {
        self.pressed = pressed.into_value();
        self
    }

    /// Off: a value or a closure.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Called on a press.
    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_click = Some(Callback::new(move |()| f()));
        self
    }
}

impl IntoElement for PromptInputButton {
    fn into_element(self) -> Element {
        let c = use_chatcn();
        let i = Interaction::new();
        let Self {
            icon: glyph,
            label,
            show_label,
            tooltip,
            shortcut,
            name,
            pressed,
            disabled,
            on_click,
        } = self;
        let (on, lit) = (pressed.clone(), pressed);
        let off = disabled.clone();
        let b = div()
            .named(name)
            .interaction(i)
            .focusable()
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_pressed(move || {
                Some(if crate::read(&on) {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .disabled(move || crate::read(&disabled))
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .gap(6.0)
            .flex_shrink(0.0)
            .height(32.0)
            .min_width(32.0)
            .when(show_label, |d| d.padding_x(10.0))
            .radius(move || c.get().radius.md)
            .icon_size(16.0)
            .text_size(14.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .text_color(move || {
                let t = c.get();
                if crate::read(&lit) || i.hovered() {
                    t.fg
                } else {
                    t.fg_muted
                }
            })
            .background(move || {
                let t = c.get();
                if i.hovered() { Some(t.fill_hover) } else { None }
            })
            .opacity(move || if crate::read(&off) { 0.5 } else { 1.0 })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| {
                if let Some(f) = &on_click {
                    let _ = f.call(());
                }
            })
            .child(icon(glyph))
            .when(show_label, |d| d.child(gui::text(label.clone())));
        let b = motion::pressable(b, i, motion::PRESS_SCALE);
        let tip = match (tooltip, shortcut) {
            (Some(t), Some(k)) => Some(format!("{t}  {k}")),
            (Some(t), None) => Some(t),
            (None, Some(k)) => Some(format!("{label}  {k}")),
            (None, None) if !show_label => Some(label),
            (None, None) => None,
        };
        match tip {
            Some(t) => shadcn::tooltip(b, gui::text(t)).into_element(),
            None => b.into_element(),
        }
    }
}
