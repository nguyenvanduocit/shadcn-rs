//! Image: a picture inside a message. Its frame takes the final shape from the first paint (from `width` and
//! `height`, an aspect ratio or the decoded size), a placeholder fills it while it loads, the picture fades in
//! once it is there, a failure keeps the alt text and offers Retry, and a press opens it full screen
//! ([`image_lightbox`]).
//!
//! `gui` decodes images but does not fetch them: the caller passes the decoded [`gui::ImageSource`] (and the
//! status while it fetches), the element draws the rest.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{
    Bind, Callback, Div, Element, Icon, ImageSource, Model, NamedKey, Role, Signal, div, icon, image, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::glyphs;
use crate::motion;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where an image is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ImageStatus {
    /// Being fetched or decoded.
    #[default]
    Loading,
    /// Shown.
    Loaded,
    /// It could not be loaded.
    Error,
}

/// How the picture fills its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ImageFit {
    /// All of it shows, centred.
    #[default]
    Contain,
    /// It covers the frame, cropped.
    Cover,
}

/// One image of a set: a grid's tile, a lightbox page.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ImageItem {
    /// The decoded picture; `None` while it loads.
    pub source: Option<ImageSource>,
    /// What it shows, in words.
    pub alt: String,
    /// Its width in pixels, when known.
    pub width: Option<u32>,
    /// Its height in pixels, when known.
    pub height: Option<u32>,
    /// A tiny version shown while it loads.
    pub placeholder: Option<ImageSource>,
    /// Under it, and the lightbox's title.
    pub caption: Option<String>,
    /// The name a download takes.
    pub filename: Option<String>,
    /// It could not be loaded.
    pub failed: bool,
}

impl ImageItem {
    setters!(
        source: Option<ImageSource>,
        width: Option<u32>,
        height: Option<u32>,
        placeholder: Option<ImageSource>,
        caption: Option<String>,
        filename: Option<String>,
        failed: bool,
    );

    /// An image showing what `alt` says.
    #[must_use]
    pub fn new(alt: impl Into<String>) -> Self {
        Self {
            alt: alt.into(),
            ..Self::default()
        }
    }

    /// Its width over its height: from `width` and `height`, else the decoded size.
    #[must_use]
    pub fn aspect(&self) -> Option<f32> {
        let (w, h) = match (self.width, self.height) {
            (Some(w), Some(h)) => (w, h),
            _ => self.source.as_ref().map(ImageSource::size)?,
        };
        ratio(w, h)
    }

    /// Where it is.
    #[must_use]
    pub fn status(&self) -> ImageStatus {
        if self.failed {
            ImageStatus::Error
        } else if self.source.is_some() {
            ImageStatus::Loaded
        } else {
            ImageStatus::Loading
        }
    }
}

/// A picture as a key: the same decoded image is the same key.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pic(pub(crate) Option<ImageSource>);

impl Eq for Pic {}

/// `w / h`, without a lossy cast.
pub(crate) fn ratio(w: u32, h: u32) -> Option<f32> {
    let w = f32::from(u16::try_from(w.min(u32::from(u16::MAX))).ok()?);
    let h = f32::from(u16::try_from(h.min(u32::from(u16::MAX))).ok()?);
    (w > 0.0 && h > 0.0).then(|| w / h)
}

/// What an image shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ImageProps {
    /// The picture, its size, placeholder, caption and status.
    pub item: Value<ImageItem>,
    /// Width over height when the size is unknown (`16.0 / 9.0`).
    pub aspect_ratio: Value<Option<f32>>,
    /// Contain (the default) or cover.
    pub fit: Value<ImageFit>,
    /// A press opens it full screen; on by default.
    pub lightbox: Value<bool>,
    /// The lightbox offers Download; on by default.
    pub download: Value<bool>,
    /// Replaces the built-in lightbox (a shared gallery).
    pub on_open: Option<Callback<()>>,
    /// Download pressed in the lightbox.
    pub on_download: Option<Callback<ImageItem>>,
    /// Retry pressed after a failure.
    pub on_retry: Option<Callback<()>>,
    /// Hears every change of status.
    pub on_status_change: Option<Callback<ImageStatus>>,
}

impl Default for ImageProps {
    fn default() -> Self {
        Self {
            item: Value::Fixed(ImageItem::default()),
            aspect_ratio: Value::Fixed(None),
            fit: Value::Fixed(ImageFit::Contain),
            lightbox: Value::Fixed(true),
            download: Value::Fixed(true),
            on_open: None,
            on_download: None,
            on_retry: None,
            on_status_change: None,
        }
    }
}

impl ImageProps {
    value_setters!(
        /// Set [`item`](Self::item): a value or a closure.
        item: ImageItem,
        /// Set [`aspect_ratio`](Self::aspect_ratio): a value or a closure.
        aspect_ratio: Option<f32>,
        /// Set [`fit`](Self::fit): a value or a closure.
        fit: ImageFit,
        /// Set [`lightbox`](Self::lightbox): a value or a closure.
        lightbox: bool,
        /// Set [`download`](Self::download): a value or a closure.
        download: bool,
    );

    /// Set [`on_open`](Self::on_open).
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_download`](Self::on_download).
    #[must_use]
    pub fn on_download(mut self, f: impl Fn(ImageItem) + 'static) -> Self {
        self.on_download = Some(Callback::new(f));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_status_change`](Self::on_status_change).
    #[must_use]
    pub fn on_status_change(mut self, f: impl Fn(ImageStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(f));
        self
    }
}

/// An image in a message.
#[must_use]
pub fn message_image(props: ImageProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let item = gui::Computed::new({
            let item = props.item.clone();
            move || crate::read(&item)
        });
        let status = gui::Computed::new(move || item.with(ImageItem::status));
        if let Some(f) = props.on_status_change.clone() {
            let _watch = gui::watch(
                move || status.get(),
                move |s, _| {
                    let _ = f.call(*s);
                },
            );
        }
        let open = Signal::new(false);
        let aspect_prop = props.aspect_ratio.clone();
        let aspect = move || {
            item.with(ImageItem::aspect)
                .or_else(|| crate::read(&aspect_prop))
                .unwrap_or(4.0 / 3.0)
        };
        let max_width = move || item.with(|i| i.width).map_or(Length::Auto, |w| Length::Px(px(w)));
        let lightbox_on = props.lightbox.clone();
        let on_open = props.on_open.clone();
        let fit = props.fit.clone();
        let i = Interaction::new();
        let alt = move || item.with(|i| i.alt.clone());
        let label = move || {
            Some(match status.get() {
                ImageStatus::Error => format!("{}. The image could not load.", alt()),
                _ => alt(),
            })
        };
        let pressable = move || crate::read(&lightbox_on) && status.get() == ImageStatus::Loaded;
        let press_open = {
            let pressable = pressable.clone();
            move || {
                if !pressable() {
                    return;
                }
                match &on_open {
                    Some(f) => {
                        let _ = f.call(());
                    }
                    None => open.set(true),
                }
            }
        };
        let key_open = press_open.clone();
        let frame = div()
            .named("image-frame")
            .interaction(i)
            .role(Role::Image)
            .aria_label(label)
            .focusable()
            .position(Position::Relative)
            .width(pct(100.0))
            .max_width(max_width)
            .aspect_ratio(aspect)
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().inset)
            .border(1.0)
            .border_color(move || c.get().border)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .cursor(move || pressable().then_some(Cursor::Pointer))
            .on_click(move |_| press_open())
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                    key_open();
                    true
                } else {
                    false
                }
            })
            .child(show(
                move || status.get() == ImageStatus::Loading && item.with(|i| i.placeholder.is_some()),
                move || {
                    dynamic_view(
                        move || Pic(item.with(|i| i.placeholder.clone())),
                        |p| match &p.0 {
                            Some(p) => fill(image(p.clone()).named("image-placeholder").opacity(0.8)).into_element(),
                            None => div().into_element(),
                        },
                    )
                },
            ))
            .child(picture(c, item, status, move || crate::read(&fit)))
            .child(show(move || status.get() == ImageStatus::Error, {
                let retry = props.on_retry.clone();
                move || failure(c, retry.clone())
            }));
        let caption = show(
            move || item.with(|i| i.caption.is_some()),
            move || {
                text_bound(move || item.with(|i| i.caption.clone().unwrap_or_default()))
                    .named("image-caption")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        );
        let index = Signal::new(0_usize);
        let download = props.download.clone();
        let on_download = props.on_download;
        div()
            .named("image")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(frame)
            .child(caption)
            .child(
                image_lightbox(move || vec![item.get()])
                    .index(index)
                    .open(open)
                    .download(move || crate::read(&download))
                    .on_download_item(on_download),
            )
    })
    .into_element()
}

/// Pixels as an `f32` length.
pub(crate) fn px(v: u32) -> f32 {
    f32::from(u16::try_from(v.min(u32::from(u16::MAX))).unwrap_or(u16::MAX))
}

/// `el` stretched over its parent.
fn fill<S: Styled>(el: S) -> S {
    el.position(Position::Absolute).inset(0.0)
}

/// The picture once loaded: covering the frame, or contained at its own shape. It fades in over 200 ms unless it
/// was there from the first frame.
fn picture(
    c: ChatcnHandle,
    item: gui::Computed<ImageItem>,
    status: gui::Computed<ImageStatus>,
    fit: impl Fn() -> ImageFit + 'static,
) -> gui::component::Show {
    let at_mount = gui::untrack(|| status.get()) == ImageStatus::Loaded;
    let fit = std::rc::Rc::new(fit);
    show(
        move || status.get() == ImageStatus::Loaded,
        move || {
            let fit = std::rc::Rc::clone(&fit);
            dynamic_view(
                move || (Pic(item.with(|i| i.source.clone())), fit()),
                move |(source, fit)| {
                    let Some(source) = source.0.clone() else {
                        return div();
                    };
                    let (w, h) = source.size();
                    let shape = ratio(w, h).unwrap_or(1.0);
                    let pic = image(source).named("image-picture");
                    let layer = match fit {
                        ImageFit::Cover => fill(div()).child(fill(pic)),
                        ImageFit::Contain => fill(div())
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .child(
                                pic.aspect_ratio(shape)
                                    .max_width(pct(100.0))
                                    .max_height(pct(100.0))
                                    .height(pct(100.0)),
                            ),
                    };
                    let _ = c;
                    layer.when(!at_mount, |d| d.animation(motion::fade_in(motion::DISCLOSE)))
                },
            )
        },
    )
}

/// The failure: the struck-out picture, the words, and Retry when the caller gave one.
fn failure(c: ChatcnHandle, retry: Option<Callback<()>>) -> Div {
    fill(div())
        .named("image-error")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(8.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(icon(glyphs::image_off()).size(20.0))
        .child(text("Couldn't load the image"))
        .when_some(retry, |d, retry| {
            d.child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("image-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry")
                    .on_click(move |_| {
                        let _ = retry.call(());
                    }),
            )
        })
}

/// A set of images full screen, one at a time: which one is the caller's or its own, Left and Right page through
/// them, Escape closes and focus returns to what opened it. Its title is the caption or the alt text; the counter
/// reads "3 of 7".
#[must_use]
pub struct ImageLightbox {
    images: Value<Vec<ImageItem>>,
    index: Bind<usize>,
    open: Option<Model<bool>>,
    on_open_change: Option<Callback<bool>>,
    download: Value<bool>,
    on_download: Option<Callback<ImageItem>>,
}

/// A lightbox over `images` (a value or a closure).
pub fn image_lightbox<M>(images: impl gui::value::IntoValue<Vec<ImageItem>, M>) -> ImageLightbox {
    ImageLightbox {
        images: images.into_value(),
        index: Bind::default_value(0),
        open: None,
        on_open_change: None,
        download: Value::Fixed(true),
        on_download: None,
    }
}

impl ImageLightbox {
    /// Which image shows is the caller's, both ways.
    pub fn index(mut self, index: impl Into<Model<usize>>) -> Self {
        self.index = self.index.with_model(index);
        self
    }

    /// Hears every change of image.
    pub fn on_index_change(mut self, f: impl Into<Callback<usize>>) -> Self {
        self.index = self.index.on_change(f);
        self
    }

    /// Whether it is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = Some(open.into());
        self
    }

    /// Hears every change of open.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.on_open_change = Some(f.into());
        self
    }

    /// Whether Download shows (a value or a closure).
    pub fn download<M>(mut self, download: impl gui::value::IntoValue<bool, M>) -> Self {
        self.download = download.into_value();
        self
    }

    /// Download pressed: the image shown.
    pub fn on_download(mut self, f: impl Fn(ImageItem) + 'static) -> Self {
        self.on_download = Some(Callback::new(f));
        self
    }

    fn on_download_item(mut self, f: Option<Callback<ImageItem>>) -> Self {
        self.on_download = f;
        self
    }
}

impl IntoElement for ImageLightbox {
    fn into_element(self) -> Element {
        let Self {
            images,
            index,
            open,
            on_open_change,
            download,
            on_download,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let index = once::use_model(index);
            let direction = ::primitives::use_direction(None);
            let all = gui::Computed::new(move || crate::read(&images));
            let count = move || all.with(Vec::len);
            let at = move || index.get().unwrap_or(0).min(count().saturating_sub(1));
            let current = gui::Computed::new(move || all.with(|a| a.get(at()).cloned().unwrap_or_default()));
            let title = move || current.with(|i| i.caption.clone().unwrap_or_else(|| i.alt.clone()));
            let go = move |by: isize| {
                let n = count();
                if n == 0 {
                    return;
                }
                let now = gui::untrack(at);
                let next = now
                    .checked_add_signed(by)
                    .map_or(n.saturating_sub(1), |v| v.checked_rem(n).unwrap_or(0));
                index.set(next);
            };
            let mut root = dialog(DialogSize::Full, text_bound(title), move |p| {
                let on_download = on_download.clone();
                let download = download.clone();
                p.named("image-lightbox").child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .on_key_down(move |ev| {
                            // Right is next; a right-to-left page mirrors it.
                            let next = if direction.get() == gui::Direction::Rtl { -1 } else { 1 };
                            if ev.is(NamedKey::ArrowRight) {
                                go(next);
                                true
                            } else if ev.is(NamedKey::ArrowLeft) {
                                go(next.saturating_neg());
                                true
                            } else {
                                false
                            }
                        })
                        .child(
                            div()
                                .named("image-lightbox-stage")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .height(480.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || c.get().inset)
                                .overflow(Overflow::Hidden)
                                .child(dynamic_view(
                                    move || Pic(current.with(|i| i.source.clone())),
                                    |s| match &s.0 {
                                        Some(s) => {
                                            let (w, h) = s.size();
                                            image(s.clone())
                                                .named("image-lightbox-picture")
                                                .aspect_ratio(ratio(w, h).unwrap_or(1.0))
                                                .height(pct(100.0))
                                                .max_width(pct(100.0))
                                                .into_element()
                                        }
                                        None => div().into_element(),
                                    },
                                )),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(show(
                                    move || count() > 1,
                                    move || {
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(4.0)
                                            .child(
                                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                                    .named("image-lightbox-previous")
                                                    .into_div()
                                                    .aria_label("Previous image".to_owned())
                                                    .child(icon(Icon::ChevronLeft))
                                                    .on_click(move |_| go(-1)),
                                            )
                                            .child(
                                                text_bound(move || {
                                                    format!("{} of {}", at().saturating_add(1), count())
                                                })
                                                .named("image-lightbox-counter")
                                                .tabular_nums(true)
                                                .text_size(13.0)
                                                .text_color(move || c.get().fg_muted),
                                            )
                                            .child(
                                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                                    .named("image-lightbox-next")
                                                    .into_div()
                                                    .aria_label("Next image".to_owned())
                                                    .child(icon(Icon::ChevronRight))
                                                    .on_click(move |_| go(1)),
                                            )
                                    },
                                ))
                                .child(div().flex_grow(1.0))
                                .child(show(
                                    move || crate::read(&download),
                                    move || {
                                        let on_download = on_download.clone();
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("image-lightbox-download")
                                            .icon_start(icon(Icon::Download))
                                            .child("Download")
                                            .on_click(move |_| {
                                                if let Some(f) = &on_download {
                                                    let _ = f.call(current.get_untracked());
                                                }
                                            })
                                    },
                                )),
                        ),
                )
            });
            if let Some(open) = open {
                root = root.open(open);
            }
            if let Some(f) = on_open_change {
                root = root.on_open_change(f);
            }
            root
        })
        .into_element()
    }
}
