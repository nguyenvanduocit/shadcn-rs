//! Image grid: one to four images in a shape fixed by how many there are, a "+N" tile for the rest, and one
//! lightbox that pages through all of them. One image keeps its own shape; two sit side by side; three lead with
//! a tall tile; four make a square. The grid holds its shape while the images load.
//!
//! Each tile is a button named after its image; the "+N" tile says how many more it opens.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Div, Element, NamedKey, Role, Signal, Track, div, image, text_bound};

use crate::content::image::{ImageItem, ImageStatus, Pic, image_lightbox};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What an image grid shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ImageGridProps {
    /// The images.
    pub images: Value<Vec<ImageItem>>,
    /// Tiles before the last shows "+N"; 4 by default and at most.
    pub max: Value<usize>,
    /// The lightbox offers Download; on by default.
    pub download: Value<bool>,
    /// Download pressed in the lightbox.
    pub on_download: Option<Callback<ImageItem>>,
}

impl Default for ImageGridProps {
    fn default() -> Self {
        Self {
            images: Value::Fixed(Vec::new()),
            max: Value::Fixed(4),
            download: Value::Fixed(true),
            on_download: None,
        }
    }
}

impl ImageGridProps {
    value_setters!(
        /// Set [`images`](Self::images): a value or a closure.
        images: Vec<ImageItem>,
        /// Set [`max`](Self::max): a value or a closure.
        max: usize,
        /// Set [`download`](Self::download): a value or a closure.
        download: bool,
    );

    /// Set [`on_download`](Self::on_download).
    #[must_use]
    pub fn on_download(mut self, f: impl Fn(ImageItem) + 'static) -> Self {
        self.on_download = Some(Callback::new(f));
        self
    }
}

/// The grid's shape: how many tiles, and whether the last one counts the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    tiles: usize,
    more: usize,
}

/// An image grid.
#[must_use]
pub fn image_grid(props: ImageGridProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let images = gui::Computed::new({
            let i = props.images.clone();
            move || crate::read(&i)
        });
        let max = props.max.clone();
        let shape = move || {
            let n = images.with(Vec::len);
            let max = crate::read(&max).clamp(1, 4);
            let tiles = n.min(max);
            Shape {
                tiles,
                more: n.saturating_sub(tiles),
            }
        };
        let open = Signal::new(false);
        let index = Signal::new(0_usize);
        let download = props.download.clone();
        let on_download = props.on_download;
        let mut lightbox = image_lightbox(move || images.get())
            .index(index)
            .open(open)
            .download(move || crate::read(&download));
        if let Some(f) = on_download {
            lightbox = lightbox.on_download(move |i| {
                let _ = f.call(i);
            });
        }
        div()
            .named("image-grid")
            .child(dynamic_view(shape, move |s| layout(c, images, *s, index, open)))
            .child(lightbox)
    })
    .into_element()
}

fn layout(
    c: ChatcnHandle,
    images: gui::Computed<Vec<ImageItem>>,
    s: Shape,
    index: Signal<usize>,
    open: Signal<bool>,
) -> Div {
    let tile = move |i: usize| tile(c, images, i, s, index, open);
    let grid = div()
        .named("image-grid-tiles")
        .display(Display::Grid)
        .gap(4.0)
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .radius(move || c.get().radius.lg);
    match s.tiles {
        0 => div(),
        1 => {
            let aspect = move || {
                images
                    .with(|a| a.first().and_then(ImageItem::aspect))
                    .unwrap_or(4.0 / 3.0)
            };
            grid.aspect_ratio(aspect).child(tile(0))
        }
        2 => grid
            .grid_columns(vec![Track::Fr(1.0), Track::Fr(1.0)])
            .aspect_ratio(2.0)
            .children((0..2).map(tile)),
        3 => grid
            .grid_columns(vec![Track::Fr(1.0), Track::Fr(1.0)])
            .grid_rows(vec![Track::Fr(1.0), Track::Fr(1.0)])
            .aspect_ratio(4.0 / 3.0)
            .child(tile(0).grid_row_span(2))
            .child(tile(1))
            .child(tile(2)),
        _ => grid
            .grid_columns(vec![Track::Fr(1.0), Track::Fr(1.0)])
            .grid_rows(vec![Track::Fr(1.0), Track::Fr(1.0)])
            .aspect_ratio(1.0)
            .children((0..4).map(tile)),
    }
}

/// Tile `i`: the image covering it, fading in as it decodes; the last one counts the rest.
fn tile(
    c: ChatcnHandle,
    images: gui::Computed<Vec<ImageItem>>,
    i: usize,
    s: Shape,
    index: Signal<usize>,
    open: Signal<bool>,
) -> Div {
    let item = move || images.with(|a| a.get(i).cloned().unwrap_or_default());
    let label_item = item;
    let counts = s.more > 0 && i.saturating_add(1) == s.tiles;
    let more = s.more;
    let interaction = Interaction::new();
    let press = move || {
        index.set(i);
        open.set(true);
    };
    let key_press = press;
    let status_item = item;
    let source_item = item;
    div()
        .named("image-grid-tile")
        .interaction(interaction)
        .role(Role::Button)
        .focusable()
        .aria_label(move || {
            Some(if counts {
                format!("{more} more {}", if more == 1 { "image" } else { "images" })
            } else {
                label_item().alt
            })
        })
        .position(Position::Relative)
        .min_height(0.0)
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .cursor(Cursor::Pointer)
        .ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| press())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                key_press();
                true
            } else {
                false
            }
        })
        .child(show(
            move || status_item().status() == ImageStatus::Loaded,
            move || {
                dynamic_view(
                    move || Pic(source_item().source),
                    |p| match &p.0 {
                        Some(src) => image(src.clone())
                            .named("image-grid-picture")
                            .position(Position::Absolute)
                            .inset(0.0)
                            .animation(motion::fade_in(motion::DISCLOSE))
                            .into_element(),
                        None => div().into_element(),
                    },
                )
            },
        ))
        .when(counts, |d| {
            d.child(
                div()
                    .named("image-grid-more")
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .background(move || Some(c.get().scrim.opacity(if interaction.hovered() { 0.35 } else { 0.55 })))
                    .transition(Properties::COLORS)
                    .duration_ms(motion::FAST * 1000.0)
                    .text_color(gui::Color::WHITE)
                    .text_size(20.0)
                    .font_weight(600)
                    .child(text_bound(move || format!("+{more}"))),
            )
        })
}
