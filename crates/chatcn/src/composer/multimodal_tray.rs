//! Multimodal tray: the composer with one tray for every way in (camera, screen, file, voice and a sketch pad),
//! opened from the + in its toolbar, and everything attached shown above the text in one row: photos, screens and
//! sketches as tiles, files as cards with their upload state, voice notes with their waveform and a play toggle,
//! links as chips.
//!
//! Capture is the app's: camera, screen and voice call `on_pick`; File calls it too and opens the composer's file
//! picker when the composer takes files; Sketch opens a pad inside the tray and attaches the drawing as an image in
//! the pad's own colours (`on_sketch` hears its SVG and pixels). Inputs that cannot work here stay, dimmed and
//! focusable, with their reason. Attached items count as content, so Send works without text.
//!
//! Keys: Enter or Space on + opens the tray with focus on its first input; Left, Right, Home and End move between
//! inputs (one tab stop); 1 to 5 pick directly; Cmd/Ctrl+Z undoes the last stroke on the pad; Escape closes the
//! tray and puts focus back in the message. Built on [`prompt_input`]: the + is its tools part, the row its
//! attachments slot.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::{
    Bind, Callback, Color, Div, Element, Figure, FocusHandle, Icon, ImageSource, Key, KeyEvent, Model, NamedKey, Path,
    Role, Signal, Toggled, div, figures, icon, text,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::attachment::{AttachmentProps, AttachmentStatus, AttachmentVariant, attachment, attachment_list};
use super::prompt_input::{PromptInputProps, prompt_input, prompt_input_submit, use_prompt_input};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrayKind {
    /// A photo from the camera.
    Camera,
    /// A capture of the screen.
    Screen,
    /// A file from the picker.
    File,
    /// A voice note.
    Voice,
    /// A drawing on the tray's pad.
    Sketch,
}

impl TrayKind {
    /// Every input, in the default order.
    pub const ALL: [Self; 5] = [Self::Camera, Self::Screen, Self::File, Self::Voice, Self::Sketch];

    fn glyph(self) -> Icon {
        match self {
            Self::Camera => super::glyphs::camera(),
            Self::Screen => super::glyphs::monitor(),
            Self::File => Icon::Paperclip,
            Self::Voice => super::glyphs::mic(),
            Self::Sketch => super::glyphs::pen_line(),
        }
    }
}

/// What an attached item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TrayItemKind {
    /// A photo: a tile.
    #[default]
    Photo,
    /// A screen capture: a tile.
    Screen,
    /// A file: a card with its upload state.
    File,
    /// A voice note: its waveform and a play toggle.
    Voice,
    /// A sketch from the pad: a tile.
    Sketch,
    /// A link: a chip.
    Link,
}

/// One attached item.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct TrayItem {
    /// Its id, stable for its life in the row.
    pub id: String,
    /// What it is.
    pub kind: TrayItemKind,
    /// Its name (a file name, a link's address).
    pub name: String,
    /// A thumbnail for photos, screens and sketches.
    pub preview: Option<ImageSource>,
    /// Its size in bytes.
    pub size: Option<u64>,
    /// Its MIME type.
    pub media_type: String,
    /// A voice note's length.
    pub duration: Option<Duration>,
    /// A voice note's waveform, 0 to 255 per bar.
    pub peaks: Vec<u8>,
    /// Its upload state.
    pub status: AttachmentStatus,
    /// 0 to 1 while uploading.
    pub progress: f32,
    /// How to fix a failure.
    pub error: Option<String>,
}

// Progress compares by its bits, an equivalence, so a row's value can be told apart.
impl PartialEq for TrayItem {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
            && self.kind == o.kind
            && self.name == o.name
            && self.preview == o.preview
            && self.size == o.size
            && self.media_type == o.media_type
            && self.duration == o.duration
            && self.peaks == o.peaks
            && self.status == o.status
            && self.progress.to_bits() == o.progress.to_bits()
            && self.error == o.error
    }
}

impl Eq for TrayItem {}

impl TrayItem {
    /// An item of `kind` named `name`, as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: TrayItemKind, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(
        preview: Option<ImageSource>,
        size: Option<u64>,
        media_type: String,
        duration: Option<Duration>,
        peaks: Vec<u8>,
        status: AttachmentStatus,
        progress: f32,
        error: Option<String>,
    );
}

/// A sketch the pad attached: its SVG (in the pad's colours), its pixels and its size.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraySketch {
    /// The drawing as SVG.
    pub svg: String,
    /// The drawing as pixels.
    pub image: Option<ImageSource>,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
}

/// What is sent.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraySubmit {
    /// The text.
    pub text: String,
    /// What is attached.
    pub items: Vec<TrayItem>,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MultimodalTrayLabels {
    /// The + while closed.
    pub open: String,
    /// The + while open.
    pub close: String,
    /// The inputs' toolbar.
    pub inputs: String,
    /// Camera.
    pub camera: String,
    /// Screen.
    pub screen: String,
    /// File.
    pub file: String,
    /// Voice.
    pub voice: String,
    /// Sketch.
    pub sketch: String,
    /// The pad's title.
    pub pad: String,
    /// Back from the pad.
    pub back: String,
    /// Undo the last stroke.
    pub undo: String,
    /// Clear the pad.
    pub clear: String,
    /// Attach the sketch.
    pub attach: String,
    /// Play a voice note.
    pub play: String,
    /// Pause a voice note.
    pub pause: String,
    /// Remove an item (its name follows).
    pub remove: String,
}

impl Default for MultimodalTrayLabels {
    fn default() -> Self {
        Self {
            open: "Add photo, screen, file, voice or sketch".to_owned(),
            close: "Close".to_owned(),
            inputs: "Add to message".to_owned(),
            camera: "Camera".to_owned(),
            screen: "Screen".to_owned(),
            file: "File".to_owned(),
            voice: "Voice".to_owned(),
            sketch: "Sketch".to_owned(),
            pad: "Sketch".to_owned(),
            back: "Back".to_owned(),
            undo: "Undo stroke".to_owned(),
            clear: "Clear".to_owned(),
            attach: "Attach sketch".to_owned(),
            play: "Play voice note".to_owned(),
            pause: "Pause voice note".to_owned(),
            remove: "Remove".to_owned(),
        }
    }
}

impl MultimodalTrayLabels {
    fn of(&self, kind: TrayKind) -> String {
        match kind {
            TrayKind::Camera => self.camera.clone(),
            TrayKind::Screen => self.screen.clone(),
            TrayKind::File => self.file.clone(),
            TrayKind::Voice => self.voice.clone(),
            TrayKind::Sketch => self.sketch.clone(),
        }
    }
}

/// What the tray shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct MultimodalTrayProps {
    /// The composer under it: placeholder, status, disabled, `on_stop`, `on_files`, rules and the rest.
    pub input: PromptInputProps,
    /// The inputs offered, in order.
    pub kinds: Vec<TrayKind>,
    /// Inputs that cannot be used here, with the reason.
    pub unavailable: Vec<(TrayKind, String)>,
    /// Strokes already on the pad, in pad pixels.
    pub default_sketch: Vec<Vec<(i32, i32)>>,
    /// Every string.
    pub labels: MultimodalTrayLabels,
    /// Camera, screen, voice and file: capture is the app's; add the result to the items.
    pub on_pick: Option<Callback<TrayKind>>,
    /// A sketch was attached; uncontrolled, it is added as an item too.
    pub on_sketch: Option<Callback<TraySketch>>,
    /// Text and items, on send.
    pub on_submit: Option<Callback<TraySubmit>>,
    /// A voice note's play toggle: its id and whether it plays.
    pub on_play: Option<Callback<(String, bool)>>,
}

impl Default for MultimodalTrayProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default().placeholder("Ask anything, or add a photo, screen or sketch\u{2026}"),
            kinds: TrayKind::ALL.to_vec(),
            unavailable: Vec::new(),
            default_sketch: Vec::new(),
            labels: MultimodalTrayLabels::default(),
            on_pick: None,
            on_sketch: None,
            on_submit: None,
            on_play: None,
        }
    }
}

impl MultimodalTrayProps {
    setters!(
        input: PromptInputProps,
        kinds: Vec<TrayKind>,
        unavailable: Vec<(TrayKind, String)>,
        default_sketch: Vec<Vec<(i32, i32)>>,
        labels: MultimodalTrayLabels,
    );

    /// Set [`on_pick`](Self::on_pick).
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(TrayKind) + 'static) -> Self {
        self.on_pick = Some(Callback::new(f));
        self
    }

    /// Set [`on_sketch`](Self::on_sketch).
    #[must_use]
    pub fn on_sketch(mut self, f: impl Fn(TraySketch) + 'static) -> Self {
        self.on_sketch = Some(Callback::new(f));
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(TraySubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_play`](Self::on_play).
    #[must_use]
    pub fn on_play(mut self, f: impl Fn(String, bool) + 'static) -> Self {
        self.on_play = Some(Callback::new(move |(id, on)| f(id, on)));
        self
    }
}

/// A tray being built: its items and whether it is open are the caller's or its own.
#[must_use]
pub struct MultimodalTray {
    props: MultimodalTrayProps,
    items: Bind<Vec<TrayItem>>,
    open: Bind<bool>,
    text: Option<Model<String>>,
    default_text: Option<String>,
}

/// The composer with a tray for every way in.
pub fn multimodal_tray(props: MultimodalTrayProps) -> MultimodalTray {
    MultimodalTray {
        props,
        items: Bind::default_value(Vec::new()),
        open: Bind::default_value(false),
        text: None,
        default_text: None,
    }
}

impl MultimodalTray {
    /// The items are the caller's, both ways.
    pub fn items(mut self, items: impl Into<Model<Vec<TrayItem>>>) -> Self {
        self.items = self.items.with_model(items);
        self
    }

    /// The items start as `items`, kept by the tray.
    pub fn default_items(mut self, items: Vec<TrayItem>) -> Self {
        self.items = self.items.with_default(items);
        self
    }

    /// Hears every change of the items.
    pub fn on_items_change(mut self, f: impl Into<Callback<Vec<TrayItem>>>) -> Self {
        self.items = self.items.on_change(f);
        self
    }

    /// Whether the tray is open is the caller's, both ways.
    pub fn tray_open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// Hears the tray open and close.
    pub fn on_tray_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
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
        self.default_text = Some(text.into());
        self
    }
}

/// The pad's size in its own pixels.
const PAD: (i32, i32) = (360, 200);

/// What the tray's parts share.
#[derive(Clone)]
struct Tray {
    c: ChatcnHandle,
    props: Rc<MultimodalTrayProps>,
    items: once::UseModel<Vec<TrayItem>>,
    open: once::UseModel<bool>,
    page: Signal<bool>,
    active: Signal<usize>,
    handles: Rc<Vec<FocusHandle>>,
    plus: FocusHandle,
    /// The composer around the parts, read where they are built (in its context).
    composer: Option<super::prompt_input::PromptInputHandle>,
}

impl Tray {
    fn is_open(&self) -> bool {
        self.open.get().unwrap_or(false)
    }

    fn reason(&self, kind: TrayKind) -> Option<String> {
        self.props
            .unavailable
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, r)| r.clone())
    }

    fn open_tray(&self) {
        self.page.set(false);
        self.active.set(0);
        self.open.set(true);
        if let Some(h) = self.handles.first() {
            h.focus();
        }
    }

    /// Close; focus goes back to the message.
    fn close(&self) {
        self.open.set(false);
        self.page.set(false);
        if let Some(h) = &self.composer {
            h.field().focus.focus();
        }
    }

    fn pick(&self, kind: TrayKind) {
        if self.reason(kind).is_some() {
            return;
        }
        if kind == TrayKind::Sketch {
            self.page.set(true);
            return;
        }
        if let Some(f) = &self.props.on_pick {
            let _ = f.call(kind);
        }
        if kind == TrayKind::File
            && let Some(h) = &self.composer
            && h.takes_files()
        {
            h.pick();
        }
        self.close();
    }

    fn remove(&self, id: &str) {
        self.items.update(|v| v.retain(|i| i.id != id));
    }
}

impl IntoElement for MultimodalTray {
    fn into_element(self) -> Element {
        let Self {
            props,
            items,
            open,
            text,
            default_text,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let items = once::use_model(items.clone());
            let open = once::use_model(open.clone());
            let handles: Vec<FocusHandle> = props.kinds.iter().map(|_| FocusHandle::new()).collect();
            let t = Tray {
                c,
                props: Rc::new(props.clone()),
                items,
                open,
                page: Signal::new(false),
                active: Signal::new(0),
                handles: Rc::new(handles),
                plus: FocusHandle::new(),
                composer: None,
            };
            let on_submit = props.on_submit.clone();
            let input = props
                .input
                .clone()
                .has_content(move || items.with(|v| !v.is_empty()).unwrap_or(false))
                .on_submit(move |p| {
                    let sent = items.get_untracked().unwrap_or_default();
                    if let Some(f) = &on_submit {
                        let _ = f.call(TraySubmit {
                            text: p.text,
                            items: sent,
                        });
                    }
                    if !items.is_controlled() {
                        items.set(Vec::new());
                    }
                });
            let (tools_t, row_t, act_t) = (t.clone(), t.clone(), t);
            let p = prompt_input(input)
                .tools(move || tools(tools_t.clone()))
                .attachments(
                    move || items.with(|v| !v.is_empty()).unwrap_or(false),
                    move || row(row_t.clone()),
                )
                .actions(move || {
                    let _ = &act_t;
                    prompt_input_submit()
                });
            let p = match (&text, &default_text) {
                (Some(m), _) => p.model(m.clone()),
                (None, Some(d)) => p.default_value(d.clone()),
                (None, None) => p,
            };
            div().named("multimodal-tray").width(pct(100.0)).child(p)
        })
        .into_element()
    }
}

/// The + and, while open, the tray above the composer.
fn tools(t: Tray) -> Div {
    let t = Tray {
        composer: use_prompt_input(),
        ..t
    };
    let c = t.c;
    let i = Interaction::new();
    let (on, label_t, press_t, lit) = (t.clone(), t.clone(), t.clone(), t.clone());
    let disabled = t.composer.clone().map(|h| move || h.disabled());
    let off = disabled.clone();
    let plus = div()
        .named("multimodal-tray-plus")
        .interaction(i)
        .track_focus(t.plus)
        .focusable()
        .role(Role::Button)
        .aria_label(move || {
            Some(if label_t.is_open() {
                label_t.props.labels.close.clone()
            } else {
                label_t.props.labels.open.clone()
            })
        })
        .aria_expanded(move || Some(on.is_open()))
        .disabled(move || disabled.as_ref().is_some_and(|d| d()))
        .opacity(move || if off.as_ref().is_some_and(|d| d()) { 0.5 } else { 1.0 })
        .size(32.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.md)
        .icon_size(16.0)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            if i.hovered() || lit.is_open() {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if press_t.is_open() {
                press_t.close();
            } else {
                press_t.open_tray();
            }
        })
        .child({
            let turn = t.clone();
            let g = div().display(Display::Flex).child(icon(Icon::Plus));
            if motion::reduced() {
                g
            } else {
                g.rotate(move || if turn.is_open() { 45.0 } else { 0.0 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(motion::POPOVER * 1000.0)
                    .ease(motion::EASE_OUT)
            }
        });
    let shown = t.clone();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .child(plus)
        .child(show(move || shown.is_open(), move || panel(t.clone())))
}

/// The tray: the inputs, or the pad.
fn panel(t: Tray) -> Div {
    let c = t.c;
    let esc = t.clone();
    let page = t.page;
    let (inputs_t, pad_t) = (t.clone(), t);
    motion::popup(
        div()
            .named("multimodal-tray-panel")
            .position(Position::Absolute)
            .left(0.0)
            .bottom(pct(100.0))
            .margin_bottom(8.0)
            .padding(4.0)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().card)
            .border(1.0)
            .border_color(move || c.get().border)
            .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape) {
                    esc.close();
                    return true;
                }
                false
            })
            .child(dynamic_view(
                move || page.get(),
                move |sketch| {
                    if *sketch {
                        pad(pad_t.clone()).into_element()
                    } else {
                        inputs(inputs_t.clone()).into_element()
                    }
                },
            )),
    )
}

/// The inputs: a toolbar with one tab stop.
fn inputs(t: Tray) -> Div {
    let c = t.c;
    let keys = t.clone();
    let n = t.props.kinds.len();
    let tiles = t.props.kinds.iter().enumerate().map(|(at, &kind)| {
        let i = Interaction::new();
        let handle = t.handles.get(at).copied().unwrap_or_default();
        let reason = t.reason(kind);
        let off = reason.is_some();
        let label = t.props.labels.of(kind);
        let digit = at.saturating_add(1);
        let description = match &reason {
            Some(r) => format!("{r}. Shortcut {digit}"),
            None => format!("Shortcut {digit}"),
        };
        let (active, pick) = (t.active, t.clone());
        motion::pressable(
            div()
                .named("multimodal-tray-input")
                .interaction(i)
                .track_focus(handle)
                .focusable()
                .tab_stop(move || active.get_untracked() == at)
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_description(description)
                .unavailable(off)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .gap(6.0)
                .width(72.0)
                .height(64.0)
                .radius(move || c.get().radius.lg)
                .icon_size(18.0)
                .text_size(12.0)
                .font_weight(500)
                .cursor(if off { Cursor::Default } else { Cursor::Pointer })
                .opacity(if off { 0.45 } else { 1.0 })
                .text_color(move || {
                    if i.hovered() && !off {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .background(move || (i.hovered() || i.focus_visible()).then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    active.set(at);
                    pick.pick(kind);
                })
                .child(icon(kind.glyph()))
                .child(text(label)),
            i,
            motion::PRESS_SCALE,
        )
    });
    div()
        .named("multimodal-tray-inputs")
        .role(Role::Toolbar)
        .aria_label(t.props.labels.inputs.clone())
        .display(Display::Flex)
        .gap(2.0)
        .on_key_down(move |ev| toolbar_key(&keys, n, ev))
        .children(tiles.collect::<Vec<_>>())
}

/// The toolbar's keys: arrows, Home, End and the digits.
fn toolbar_key(t: &Tray, n: usize, ev: &KeyEvent) -> bool {
    if n == 0 {
        return false;
    }
    let at = t.active.get_untracked();
    let to = if ev.is(NamedKey::ArrowRight) {
        Some(if at.saturating_add(1) >= n {
            0
        } else {
            at.saturating_add(1)
        })
    } else if ev.is(NamedKey::ArrowLeft) {
        Some(if at == 0 {
            n.saturating_sub(1)
        } else {
            at.saturating_sub(1)
        })
    } else if ev.is(NamedKey::Home) {
        Some(0)
    } else if ev.is(NamedKey::End) {
        Some(n.saturating_sub(1))
    } else {
        None
    };
    if let Some(to) = to {
        t.active.set(to);
        if let Some(h) = t.handles.get(to) {
            h.focus();
        }
        return true;
    }
    if let Key::Character(ch) = &ev.key
        && !ev.modifiers.primary()
        && !ev.modifiers.alt
        && let Some(d) = ch.chars().next().and_then(|c| c.to_digit(10))
        && let Some(kind) = usize::try_from(d)
            .ok()
            .and_then(|d| d.checked_sub(1))
            .and_then(|i| t.props.kinds.get(i).copied())
    {
        t.pick(kind);
        return true;
    }
    false
}

type Strokes = Vec<Vec<(i32, i32)>>;

/// The pad: draw with the pointer, undo, clear, attach.
fn pad(t: Tray) -> Div {
    let c = t.c;
    let strokes: Signal<Strokes> = Signal::new(t.props.default_sketch.clone());
    let pad_focus = FocusHandle::new();
    let labels = t.props.labels.clone();
    let undo = move || {
        strokes.update(|s| {
            s.pop();
        });
    };
    let (attach_t, back_t) = (t.clone(), t);
    let attach = move || {
        let drawn = strokes.get_untracked();
        if drawn.is_empty() {
            return;
        }
        let tk = c.get();
        let sketch = render_sketch(&drawn, tk.bg, tk.fg);
        if let Some(f) = &attach_t.props.on_sketch {
            let _ = f.call(sketch.clone());
        }
        if !attach_t.items.is_controlled() {
            let n = attach_t.items.with(|v| v.len()).unwrap_or(0);
            let id = format!("\u{0}sketch-{n}-{}", gui::clock::current_time().as_millis());
            attach_t.items.update(|v| {
                v.push(
                    TrayItem::new(id, TrayItemKind::Sketch, "Sketch.png")
                        .preview(sketch.image.clone())
                        .media_type("image/png".to_owned()),
                );
            });
        }
        attach_t.close();
    };
    let pad_keys = undo;
    let drawn = div()
        .named("multimodal-tray-pad")
        .track_focus(pad_focus)
        .focusable()
        .role(Role::Image)
        .aria_label(move || {
            let n = strokes.with(Vec::len);
            Some(format!("Sketch pad, {n} {}", if n == 1 { "stroke" } else { "strokes" }))
        })
        .position(Position::Relative)
        .width(f32_of(PAD.0))
        .height(f32_of(PAD.1))
        .radius(move || c.get().radius.lg)
        .overflow(Overflow::Hidden)
        .background(move || c.get().bg)
        .border(1.0)
        .border_color(move || c.get().border)
        .cursor(Cursor::Pointer)
        .on_drag(move |ev| {
            let p = (round(ev.x - ev.bounds.x), round(ev.y - ev.bounds.y));
            match ev.phase {
                gui::DragPhase::Start => strokes.update(|s| s.push(vec![p])),
                gui::DragPhase::Move => strokes.update(|s| {
                    if let Some(last) = s.last_mut()
                        && last.last() != Some(&p)
                    {
                        last.push(p);
                    }
                }),
                gui::DragPhase::End | gui::DragPhase::Cancel => {}
            }
        })
        .on_key_down(move |ev| {
            if let Key::Character(ch) = &ev.key
                && ev.modifiers.primary()
                && ch.eq_ignore_ascii_case("z")
            {
                pad_keys();
                return true;
            }
            false
        })
        .child(dynamic_view(
            move || strokes.get(),
            move |s| {
                let ink = c.get().fg;
                figures(strokes_figures(s, ink))
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .width(f32_of(PAD.0))
                    .height(f32_of(PAD.1))
            },
        ));
    // Focus moves to the pad once it is mounted (an effect: a render never writes focus).
    let _focus = gui::Effect::new(move || pad_focus.focus());
    let back = back_t;
    div()
        .named("multimodal-tray-sketch")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconSm)
                        .named("multimodal-tray-back")
                        .aria_label(labels.back.clone())
                        .child(icon(Icon::ArrowLeft))
                        .on_click(move |_| back.page.set(false)),
                )
                .child(text(labels.pad.clone()).text_size(13.0).font_weight(500)),
        )
        .child(drawn)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconSm)
                        .named("multimodal-tray-undo")
                        .aria_label(labels.undo.clone())
                        .child(icon(super::glyphs::undo_2()))
                        .on_click(move |_| undo()),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("multimodal-tray-clear")
                        .aria_label(labels.clear.clone())
                        .child(labels.clear.clone())
                        .on_click(move |_| strokes.set(Vec::new())),
                )
                .child(div().flex_grow(1.0))
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .named("multimodal-tray-attach")
                        .aria_label(labels.attach.clone())
                        .child(labels.attach)
                        .on_click(move |_| attach()),
                ),
        )
}

#[expect(clippy::cast_possible_truncation, clippy::as_conversions, reason = "a pad pixel")]
fn round(v: f32) -> i32 {
    if v.is_finite() {
        v.round().clamp(-10_000.0, 10_000.0) as i32
    } else {
        0
    }
}

#[expect(clippy::cast_precision_loss, clippy::as_conversions, reason = "a pad pixel")]
fn f32_of(v: i32) -> f32 {
    v as f32
}

/// The strokes as round lines in `ink`.
fn strokes_figures(strokes: &Strokes, ink: Color) -> Vec<Figure> {
    strokes
        .iter()
        .filter_map(|s| {
            let mut points = s.iter();
            let first = points.next()?;
            let mut path = Path::builder().move_to(f32_of(first.0), f32_of(first.1));
            if s.len() == 1 {
                path = path.line_to(f32_of(first.0) + 0.01, f32_of(first.1));
            }
            for p in points {
                path = path.line_to(f32_of(p.0), f32_of(p.1));
            }
            Some(path.stroke(ink, 2.5))
        })
        .collect()
}

/// `#rrggbb` of `color`.
fn hex(color: Color) -> String {
    let [r, g, b, _] = color.to_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The drawing as SVG and as pixels, in the pad's colours.
fn render_sketch(strokes: &Strokes, paper: Color, ink: Color) -> TraySketch {
    let (w, h) = PAD;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{}"/>"#,
        hex(paper)
    );
    for s in strokes {
        let d: Vec<String> = s
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x} {y}", if i == 0 { "M" } else { "L" }))
            .collect();
        svg.push_str(&format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
            d.join(" "),
            hex(ink)
        ));
    }
    svg.push_str("</svg>");
    let (uw, uh) = (u32::try_from(w).unwrap_or(1), u32::try_from(h).unwrap_or(1));
    let paper8 = paper.to_rgba8();
    let ink8 = ink.to_rgba8();
    let size = usize::try_from(uw.saturating_mul(uh)).unwrap_or(0);
    let mut rgba: Vec<u8> = paper8.iter().copied().cycle().take(size.saturating_mul(4)).collect();
    let mut dot = |x: f32, y: f32| {
        for dy in -1_i32..=1 {
            for dx in -1_i32..=1 {
                let (px, py) = (round(x).saturating_add(dx), round(y).saturating_add(dy));
                if px < 0 || py < 0 || px >= w || py >= h {
                    continue;
                }
                let at = usize::try_from(py.saturating_mul(w).saturating_add(px))
                    .unwrap_or(0)
                    .saturating_mul(4);
                if let Some(px) = rgba.get_mut(at..at.saturating_add(4)) {
                    px.copy_from_slice(&ink8);
                }
            }
        }
    };
    for s in strokes {
        let mut prev: Option<(i32, i32)> = None;
        for &p in s {
            let a = prev.unwrap_or(p);
            let (dx, dy) = (f32_of(p.0.saturating_sub(a.0)), f32_of(p.1.saturating_sub(a.1)));
            let steps = round(dx.hypot(dy) * 2.0).max(1);
            for k in 0..=steps {
                let f = f32_of(k) / f32_of(steps);
                dot(f32_of(a.0) + dx * f, f32_of(a.1) + dy * f);
            }
            prev = Some(p);
        }
    }
    TraySketch {
        svg,
        image: ImageSource::from_rgba(uw, uh, &rgba),
        width: uw,
        height: uh,
    }
}

/// The attached row: tiles, cards, voice notes and links, in one row that scrolls sideways.
fn row(t: Tray) -> Element {
    let t = Tray {
        composer: use_prompt_input(),
        ..t
    };
    let items = t.items;
    let field = t.composer.as_ref().map(|h| h.field().focus);
    let list = each(
        move || items.get().unwrap_or_default(),
        |i: &TrayItem| i.id.clone(),
        move |r: gui::component::Row<TrayItem, String>| {
            let t = t.clone();
            // The fixed parts (kind, name, preview, …) choose the view; delivery is bound below.
            dynamic_view(move || r.with_item(face), move |it: &TrayItem| item_view(&t, r, it))
        },
    );
    attachment_list(field, list)
}

/// An item without its delivery (status, progress, error): what its view is built from.
fn face(it: &TrayItem) -> TrayItem {
    TrayItem {
        status: AttachmentStatus::default(),
        progress: 0.0,
        error: None,
        ..it.clone()
    }
}

/// One attached item's view.
fn item_view(t: &Tray, r: gui::component::Row<TrayItem, String>, it: &TrayItem) -> Element {
    let t = t.clone();
    let id = it.id.clone();
    match it.kind {
        TrayItemKind::Voice => voice_note(&t, it).into_element(),
        TrayItemKind::Photo | TrayItemKind::Screen | TrayItemKind::Sketch | TrayItemKind::File => {
            let props = AttachmentProps::new(it.name.clone())
                .size(it.size)
                .media_type(it.media_type.clone())
                .preview(it.preview.clone())
                .variant(AttachmentVariant::Card)
                .status(move || r.with_item(|i| i.status))
                .progress(move || r.with_item(|i| i.progress))
                .error(move || r.with_item(|i| i.error.clone().unwrap_or_default()))
                .on_remove(move || t.remove(&id));
            attachment(props)
        }
        TrayItemKind::Link => {
            let props = AttachmentProps::new(it.name.clone())
                .variant(AttachmentVariant::Chip)
                .on_remove(move || t.remove(&id));
            attachment(props)
        }
    }
}

/// A voice note: play toggle, waveform and length, and Remove.
fn voice_note(t: &Tray, it: &TrayItem) -> Div {
    let c = t.c;
    let playing = Signal::new(false);
    let labels = t.props.labels.clone();
    let (on_play, id) = (t.props.on_play.clone(), it.id.clone());
    let i = Interaction::new();
    let (play_l, pause_l) = (labels.play.clone(), labels.pause.clone());
    let toggle = div()
        .named("multimodal-tray-play")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || Some(if playing.get() { pause_l.clone() } else { play_l.clone() }))
        .aria_pressed(move || Some(if playing.get() { Toggled::True } else { Toggled::False }))
        .size(32.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.md)
        .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
        .icon_size(14.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            let on = !playing.get_untracked();
            playing.set(on);
            if let Some(f) = &on_play {
                let _ = f.call((id.clone(), on));
            }
        })
        .child(dynamic_view(
            move || playing.get(),
            |on| {
                icon(if *on {
                    super::glyphs::pause()
                } else {
                    super::glyphs::play()
                })
            },
        ));
    let bars = it.peaks.iter().take(48).map(|p| {
        let h = 4.0 + f32::from(*p) / 255.0 * 20.0;
        div()
            .width(2.0)
            .height(h)
            .radius(1.0)
            .background(move || c.get().fg_muted)
    });
    let secs = it.duration.map_or(0, |d| d.as_secs());
    let length = format!("{}:{:02}", secs / 60, secs % 60);
    let (rm_t, rm_id) = (t.clone(), it.id.clone());
    let rm = Interaction::new();
    div()
        .named("multimodal-tray-voice")
        .role(Role::ListItem)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .height(56.0)
        .padding(6.0)
        .padding_right(10.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .animation(motion::enter(motion::FAST))
        .child(toggle)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(1.0)
                        .height(24.0)
                        .children(bars.collect::<Vec<_>>()),
                )
                .child(
                    text(length)
                        .text_size(11.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .named("multimodal-tray-voice-remove")
                .interaction(rm)
                .focusable()
                .role(Role::Button)
                .aria_label(format!("{} {}", labels.remove, it.name))
                .size(24.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.xs)
                .icon_size(14.0)
                .hit_slop(8.0)
                .text_color(move || if rm.hovered() { c.get().fg } else { c.get().fg_subtle })
                .ring(move || rm.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| rm_t.remove(&rm_id))
                .child(icon(Icon::X)),
        )
}
