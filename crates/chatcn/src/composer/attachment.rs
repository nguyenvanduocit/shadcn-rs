//! Attachment: a file attached to a message, as a one-line chip (32 px) or a two-line card (56 px; a square tile
//! when it has an image preview), with its upload state: a progress pie while uploading, a spinner while
//! processing, its size when ready, red words and Retry on error. `attachment_list` lays them in a row that scrolls
//! sideways.
//!
//! Remove plays the exit (opacity and scale to 0.96 over 140 ms) and then calls `on_remove`, so the caller updates
//! its list there. A removal from the keyboard hands focus to the list's next stop, or back to the composer.

use std::time::Duration;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Div, Element, FocusHandle, Icon, ImageSource, NodeRef, Role, Signal, ValueRange, div, icon, image, text,
    text_bound,
};

use super::files::file_icon;
use super::pie::pie;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How long a removed attachment takes to leave before `on_remove` is called.
const LEAVE_MS: u64 = 140;
/// The same, for the transition.
const LEAVE_MS_F: f32 = 140.0;

/// Where the file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AttachmentStatus {
    /// Uploading, with progress.
    Uploading,
    /// Uploaded, being read.
    Processing,
    /// Ready to send.
    #[default]
    Ready,
    /// Failed.
    Error,
}

/// The shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AttachmentVariant {
    /// 32 px, one line.
    Chip,
    /// 56 px, two lines; a square tile with a preview.
    #[default]
    Card,
}

/// One attachment.
#[derive(Clone)]
#[non_exhaustive]
pub struct AttachmentProps {
    /// The file's name; picks the icon and type label with `media_type`.
    pub name: String,
    /// Its size in bytes.
    pub size: Option<u64>,
    /// Its MIME type.
    pub media_type: String,
    /// An image thumbnail: a card with one is a square tile.
    pub preview: Option<ImageSource>,
    /// Where it is.
    pub status: Value<AttachmentStatus>,
    /// 0 to 1 while uploading.
    pub progress: Value<f32>,
    /// How to fix a failure; empty says Upload failed.
    pub error: Value<String>,
    /// Chip or card.
    pub variant: AttachmentVariant,
    /// Shows Remove; called after the exit.
    pub on_remove: Option<Callback<()>>,
    /// Shows Retry on error.
    pub on_retry: Option<Callback<()>>,
    /// Makes the name a button.
    pub on_open: Option<Callback<()>>,
}

impl Default for AttachmentProps {
    fn default() -> Self {
        Self {
            name: String::new(),
            size: None,
            media_type: String::new(),
            preview: None,
            status: Value::Fixed(AttachmentStatus::Ready),
            progress: Value::Fixed(0.0),
            error: Value::Fixed(String::new()),
            variant: AttachmentVariant::default(),
            on_remove: None,
            on_retry: None,
            on_open: None,
        }
    }
}

impl AttachmentProps {
    /// An attachment for the file `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// From a composer file: its name, size, type and preview.
    #[must_use]
    pub fn of(file: &super::files::ComposerFile) -> Self {
        Self {
            name: file.name.clone(),
            size: Some(file.size),
            media_type: file.media_type.clone(),
            preview: file.preview.clone(),
            ..Self::default()
        }
    }

    setters!(
        name: String,
        size: Option<u64>,
        media_type: String,
        preview: Option<ImageSource>,
        variant: AttachmentVariant,
    );

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<AttachmentStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`progress`](Self::progress): a value or a closure.
    #[must_use]
    pub fn progress<M>(mut self, progress: impl IntoValue<f32, M>) -> Self {
        self.progress = progress.into_value();
        self
    }

    /// Set [`error`](Self::error): a value or a closure.
    #[must_use]
    pub fn error<M>(mut self, error: impl IntoValue<String, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// Set [`on_remove`](Self::on_remove).
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_open`](Self::on_open).
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(Callback::new(move |()| f()));
        self
    }
}

/// What an attachment list gives its items: its node, for handing focus on after a removal, and where focus goes
/// when the list empties.
#[derive(Clone, Copy)]
struct ListScope {
    node: NodeRef,
    fallback: Option<FocusHandle>,
}

/// A row of attachments that scrolls sideways (`role=list`, `Attachments`); `return_focus` gets focus when a
/// keyboard removal empties it (the composer's text).
#[must_use]
pub fn attachment_list(return_focus: Option<FocusHandle>, items: impl IntoElement + 'static) -> Element {
    let items = items.into_element();
    once::component(move || {
        let node = NodeRef::new();
        gui::provide(ListScope {
            node,
            fallback: return_focus,
        });
        div()
            .named("attachment-list")
            .node_ref(Some(node))
            .role(Role::List)
            .aria_label("Attachments".to_owned())
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .padding(1.0)
            .overflow_x(Overflow::Scroll)
            .scrollbar_hidden(true)
            .child(items)
    })
    .into_element()
}

/// One attachment.
#[must_use]
pub fn attachment(props: AttachmentProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let scope = gui::use_context::<ListScope>();
        let leaving = Signal::new(false);
        let i = Interaction::new();
        let card = props.variant == AttachmentVariant::Card;
        let tile = card && props.preview.is_some();
        let AttachmentProps {
            name,
            size,
            media_type,
            preview,
            status,
            progress,
            error,
            on_remove,
            on_retry,
            on_open,
            ..
        } = props;
        let failed = {
            let status = status.clone();
            move || crate::read(&status) == AttachmentStatus::Error
        };
        let thumb = thumb(
            c,
            tile,
            card,
            preview,
            &name,
            &media_type,
            status.clone(),
            progress.clone(),
        );
        let remove_focus = FocusHandle::new();
        let remove = on_remove.map(|f| {
            remove_button(c, i, tile, card, &name, remove_focus, move || {
                if leaving.get_untracked() {
                    return;
                }
                leaving.set(true);
                let f = f.clone();
                let had_focus = remove_focus.is_focused();
                gui::clock::after(Duration::from_millis(LEAVE_MS), move || {
                    if had_focus && let Some(s) = scope {
                        gui::focus::hand_on(remove_focus.id(), s.node, s.fallback);
                    }
                    let _ = f.call(());
                });
            })
        });
        let el = div()
            .named("attachment")
            .role(Role::ListItem)
            .interaction(i)
            .aria_invalid(failed)
            .position(Position::Relative)
            .flex_shrink(0.0)
            .opacity(move || if leaving.get() { 0.0 } else { 1.0 })
            .scale(move || if leaving.get() { 0.96 } else { 1.0 })
            .transition(Properties::OPACITY | Properties::TRANSFORM)
            .duration_ms(LEAVE_MS_F)
            .ease(motion::EASE_OUT)
            .animation(motion::enter(motion::FAST));
        if tile {
            return el
                .radius(move || c.get().radius.lg)
                .child(thumb)
                .when_some(remove, Div::child);
        }
        let line = name_line(c, &name, on_open);
        let meta = meta_line(c, card, size, &media_type, &name, status, progress, error, on_retry);
        let body = if card {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(line)
                .child(meta)
        } else {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .child(line)
                .child(meta)
        };
        el.display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || if card { c.get().radius.lg } else { c.get().radius.md })
            .background(move || c.get().card)
            .border(1.0)
            .border_color(move || c.get().border)
            .height(if card { 56.0 } else { 32.0 })
            .when(card, |d| d.width(240.0).gap(10.0).padding(6.0).padding_right(32.0))
            .when(!card, |d| d.max_width(256.0).gap(6.0).padding_x(4.0))
            .child(thumb)
            .child(body)
            .when_some(remove, Div::child)
    })
    .into_element()
}

/// The name, a button when it opens.
fn name_line(c: ChatcnHandle, name: &str, on_open: Option<Callback<()>>) -> Div {
    let shown = crate::content::truncate_middle(name, 26);
    let line = div()
        .named("attachment-name")
        .display(Display::Flex)
        .min_width(0.0)
        .text_size(13.0)
        .font_weight(500)
        .text_color(move || c.get().fg)
        .child(text(shown).nowrap(true).truncate(true));
    match on_open {
        Some(f) => {
            let i = Interaction::new();
            line.interaction(i)
                .focusable()
                .role(Role::Button)
                .aria_label(format!("Open {name}"))
                .cursor(Cursor::Pointer)
                .underline(move || i.hovered())
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    let _ = f.call(());
                })
        }
        None => line,
    }
}

/// The second line (card) or the tail (chip): size, percent, Processing, or the error with Retry.
#[expect(
    clippy::too_many_arguments,
    reason = "the parts of one attachment, read where they show"
)]
fn meta_line(
    c: ChatcnHandle,
    card: bool,
    size: Option<u64>,
    media_type: &str,
    name: &str,
    status: Value<AttachmentStatus>,
    progress: Value<f32>,
    error: Value<String>,
    on_retry: Option<Callback<()>>,
) -> Div {
    let kind = crate::content::type_label(name, Some(media_type));
    let size_words = size.map(crate::content::format_size);
    let (st_text, st_color, st_retry) = (status.clone(), status.clone(), status);
    let words = move || match crate::read(&st_text) {
        AttachmentStatus::Uploading => {
            let p = (crate::read(&progress).clamp(0.0, 1.0) * 100.0).round();
            format!("{p}%")
        }
        AttachmentStatus::Processing => "Processing".to_owned(),
        AttachmentStatus::Error => {
            let e = crate::read(&error);
            if e.is_empty() { "Upload failed".to_owned() } else { e }
        }
        AttachmentStatus::Ready => match (&size_words, card) {
            (Some(s), true) => format!("{kind} \u{b7} {s}"),
            (Some(s), false) => s.clone(),
            (None, true) => kind.clone(),
            (None, false) => String::new(),
        },
    };
    let retry_name = name.to_owned();
    div()
        .named("attachment-meta")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .min_width(0.0)
        .flex_shrink(0.0)
        .text_size(12.0)
        .tabular_nums(true)
        .text_color(move || {
            let t = c.get();
            if crate::read(&st_color) == AttachmentStatus::Error {
                t.status.red.fg
            } else {
                t.fg_subtle
            }
        })
        .child(text_bound(words).nowrap(true).truncate(true))
        .when_some(on_retry, move |d, f| {
            d.child(show(
                move || crate::read(&st_retry) == AttachmentStatus::Error,
                move || {
                    let f = f.clone();
                    let i = Interaction::new();
                    div()
                        .named("attachment-retry")
                        .interaction(i)
                        .focusable()
                        .role(Role::Button)
                        .aria_label(format!("Retry {retry_name}"))
                        .padding_x(4.0)
                        .radius(move || c.get().radius.xs)
                        .font_weight(500)
                        .text_color(move || c.get().fg)
                        .background(move || i.hovered().then(|| c.get().fill_hover))
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .child(text("Retry"))
                        .on_click(move |_| {
                            let _ = f.call(());
                        })
                },
            ))
        })
}

/// The preview: the image (a whole tile, or a small square), else the type's glyph; over it the pie while
/// uploading and a spinner while processing.
#[expect(clippy::too_many_arguments, reason = "the parts of one attachment's preview")]
fn thumb(
    c: ChatcnHandle,
    tile: bool,
    card: bool,
    preview: Option<ImageSource>,
    name: &str,
    media_type: &str,
    status: Value<AttachmentStatus>,
    progress: Value<f32>,
) -> Div {
    let side = if tile {
        56.0
    } else if card {
        44.0
    } else {
        24.0
    };
    let glyph = file_icon(name, media_type);
    let has_image = preview.is_some();
    let (s1, s2, s3) = (status.clone(), status.clone(), status);
    let base = div()
        .named("attachment-preview")
        .position(Position::Relative)
        .size(side)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .overflow(Overflow::Hidden)
        .radius(move || {
            let r = c.get().radius;
            if tile {
                r.lg
            } else if card {
                r.sm
            } else {
                r.xs
            }
        })
        .background(move || (!has_image && card).then(|| c.get().fill))
        .icon_size(if card { 20.0 } else { 16.0 })
        .text_color(move || {
            let t = c.get();
            if crate::read(&s1) == AttachmentStatus::Error {
                t.status.red.fg
            } else {
                t.fg_muted
            }
        });
    let base = match preview {
        Some(src) => base.child(image(src).size(side)),
        None => base.child(gui::component::dynamic_view(
            move || crate::read(&s2) == AttachmentStatus::Error,
            move |failed| if *failed { icon(Icon::CircleAlert) } else { icon(glyph) },
        )),
    };
    let progress_of = progress.clone();
    base.child(gui::component::dynamic_view(
        move || crate::read(&s3),
        move |s| {
            let p = progress_of.clone();
            let veil = div()
                .position(Position::Absolute)
                .inset(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center);
            let veil = if has_image || !card {
                veil.background(move || c.get().card.opacity(if has_image { 0.4 } else { 1.0 }))
            } else {
                veil.background(move || c.get().fill)
            };
            match s {
                AttachmentStatus::Uploading => veil.named("attachment-uploading").child(
                    div()
                        .role(Role::ProgressIndicator)
                        .aria_label("Uploading".to_owned())
                        .aria_value_range(move || {
                            let v = crate::read(&p).clamp(0.0, 1.0) * 100.0;
                            ValueRange::default()
                                .min(0.0)
                                .max(100.0)
                                .now(Some(f64::from(v.round())))
                                .text(Some(format!("{}%", v.round())))
                        })
                        .child(pie(
                            c,
                            if card { 20.0 } else { 16.0 },
                            {
                                let p = progress.clone();
                                move || crate::read(&p)
                            },
                            move || c.get().fg,
                        )),
                ),
                AttachmentStatus::Processing => veil
                    .named("attachment-processing")
                    .child(shadcn::spinner().size(if card { 18.0 } else { 14.0 })),
                AttachmentStatus::Ready | AttachmentStatus::Error => div().size(0.0).position(Position::Absolute),
            }
        },
    ))
}

/// Remove: a round dark badge on a tile's corner, a small ghost button on a card's (both shown on hover and focus)
/// or at a chip's end (always).
fn remove_button(
    c: ChatcnHandle,
    item: Interaction,
    tile: bool,
    card: bool,
    name: &str,
    focus: FocusHandle,
    on_press: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let hidden_until = card;
    let b = div()
        .named("attachment-remove")
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .role(Role::Button)
        .aria_label(format!("Remove {name}"))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .hit_slop(8.0)
        .opacity(move || {
            if !hidden_until || item.hovered() || item.focus_within() {
                1.0
            } else {
                0.0
            }
        })
        .transition(Properties::OPACITY | Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| on_press())
        .child(icon(Icon::X));
    if tile {
        b.position(Position::Absolute)
            .top(4.0)
            .right(4.0)
            .size(20.0)
            .radius(10.0)
            .icon_size(12.0)
            .background(move || c.get().fg)
            .text_color(move || c.get().bg)
    } else {
        let b = b
            .size(24.0)
            .radius(move || c.get().radius.xs)
            .icon_size(14.0)
            .background(move || i.hovered().then(|| c.get().fill_hover))
            .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle });
        if card {
            b.position(Position::Absolute).top(6.0).right(6.0)
        } else {
            b
        }
    }
}
