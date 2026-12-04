//! Map placeholder: a place with a quiet street pattern drawn from its coordinates (the same place always looks
//! the same, and nothing waits on a map provider), a pin, directions and copy. A static map or a live map drops
//! into the frame when the app has one.
//!
//! gui draws no map tiles (issue 489): the element takes a map as a typed input (`src`, a picture, or `map_slot`,
//! an element of the app's) and draws everything else.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bounds, Callback, Color, Computed, Div, Element, Icon, ImageSource, Role, div, drawing, icon, image, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{block, narrow, quiet_text, title_text};
use crate::agents::parts::{Latest, Pic};
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where Directions goes.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum MapDirections {
    /// OpenStreetMap at the coordinates (no button without them).
    #[default]
    OpenStreetMap,
    /// This link.
    Href(String),
    /// No Directions button.
    Off,
}

/// A live map of the app's, drawn in the frame.
#[derive(Clone)]
pub struct MapSlot(Rc<dyn Fn() -> Element>);

impl MapSlot {
    /// The map `f` draws.
    #[must_use]
    pub fn new(f: impl Fn() -> Element + 'static) -> Self {
        Self(Rc::new(f))
    }
}

impl PartialEq for MapSlot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for MapSlot {}

impl std::fmt::Debug for MapSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MapSlot")
    }
}

/// A place.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MapPlaceholderProps {
    /// What the place is called.
    pub name: String,
    /// Its address.
    pub address: Option<String>,
    /// Latitude, degrees north.
    pub lat: Option<f64>,
    /// Longitude, degrees east.
    pub lng: Option<f64>,
    /// Short facts ("Conference venue", "12 min walk").
    pub meta: Vec<String>,
    /// A static map picture, laid over the pattern once it is there.
    pub src: Option<ImageSource>,
    /// A live map in the frame, in place of the pattern.
    pub map_slot: Option<MapSlot>,
    /// Where Directions goes.
    pub directions: MapDirections,
    /// The frame's height. Default 168.
    pub height: f32,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// Opening Directions calls this with its link (the app opens it in a new tab).
    pub on_open_url: Option<Callback<String>>,
}

impl Default for MapPlaceholderProps {
    fn default() -> Self {
        Self {
            name: String::new(),
            address: None,
            lat: None,
            lng: None,
            meta: Vec::new(),
            src: None,
            map_slot: None,
            directions: MapDirections::OpenStreetMap,
            height: 168.0,
            loading: false,
            on_open_url: None,
        }
    }
}

impl MapPlaceholderProps {
    /// The place `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(
        name: String,
        address: Option<String>,
        lat: Option<f64>,
        lng: Option<f64>,
        meta: Vec<String>,
        src: Option<ImageSource>,
        map_slot: Option<MapSlot>,
        directions: MapDirections,
        height: f32,
        loading: bool,
    );

    /// Directions calls `f` with its link.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }

    /// Both coordinates, when finite and in range.
    #[must_use]
    pub fn coords(&self) -> Option<(f64, f64)> {
        match (self.lat, self.lng) {
            (Some(a), Some(o)) if a.is_finite() && o.is_finite() && a.abs() <= 90.0 && o.abs() <= 180.0 => Some((a, o)),
            _ => None,
        }
    }

    /// The coordinates as the frame writes them: `37.7842°N, 122.4016°W`.
    #[must_use]
    pub fn coords_text(&self) -> Option<String> {
        self.coords().map(|(a, o)| {
            format!(
                "{:.4}\u{b0}{}, {:.4}\u{b0}{}",
                a.abs(),
                if a < 0.0 { 'S' } else { 'N' },
                o.abs(),
                if o < 0.0 { 'W' } else { 'E' }
            )
        })
    }

    /// Where Directions goes, if anywhere.
    #[must_use]
    pub fn directions_href(&self) -> Option<String> {
        match &self.directions {
            MapDirections::Off => None,
            MapDirections::Href(h) => Some(h.clone()),
            MapDirections::OpenStreetMap => self
                .coords()
                .map(|(a, o)| format!("https://www.openstreetmap.org/?mlat={a:.5}&mlon={o:.5}#map=17/{a:.5}/{o:.5}")),
        }
    }

    /// What the frame is called: the place and where it is.
    #[must_use]
    pub fn frame_label(&self) -> String {
        match (self.coords_text(), &self.address) {
            (Some(at), _) => format!("Map of {}, {at}", self.name),
            (None, Some(a)) => format!("Map of {}, {a}", self.name),
            (None, None) => format!("Map of {}", self.name),
        }
    }

    /// The pattern's seed: the coordinates to about 10 m, or the address when there are none.
    #[must_use]
    pub fn seed(&self) -> u64 {
        let key = match self.coords() {
            Some((a, o)) => format!("{a:.4},{o:.4}"),
            None => self.address.clone().unwrap_or_else(|| self.name.clone()),
        };
        key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }
}

/// A map placeholder showing `props` (a value, or a closure).
pub fn map_placeholder<M>(props: impl IntoValue<MapPlaceholderProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        div()
            .named("map-placeholder")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(420.0)
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .child(dynamic_view(
                move || data.with(|p| p.loading),
                move |loading: &bool| {
                    if *loading {
                        skeleton(c, data).into_element()
                    } else {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(frame(c, data))
                            .child(details(c, data, latest))
                            .into_element()
                    }
                },
            ))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle, data: Computed<MapPlaceholderProps>) -> Div {
    div()
        .named("map-placeholder-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .height(move || data.with(MapPlaceholderProps::frame_height))
                .background(move || c.get().fill),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .padding(16.0)
                .child(block(c, Some(160.0), 14.0))
                .child(block(c, Some(224.0), 10.0))
                .child(block(c, Some(120.0), 22.0)),
        )
}

impl MapPlaceholderProps {
    fn frame_height(&self) -> f32 {
        if self.height.is_finite() && self.height > 0.0 {
            self.height
        } else {
            168.0
        }
    }
}

fn frame(c: ChatcnHandle, data: Computed<MapPlaceholderProps>) -> Div {
    let picture = move || {
        let t = c.get();
        let seed = data.with(MapPlaceholderProps::seed);
        gui::chunk::Drawing::new(Streets {
            seed,
            ground: t.inset,
            street: t.border,
            main: t.border_strong,
            water: t.fill_active,
            park: t.fill_hover,
        })
    };
    div()
        .named("map-placeholder-frame")
        .role(Role::Image)
        .aria_label(move || Some(data.with(MapPlaceholderProps::frame_label)))
        .position(Position::Relative)
        .width(pct(100.0))
        .height(move || data.with(MapPlaceholderProps::frame_height))
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .child(dynamic_view(
            move || data.with(|p| p.map_slot.clone()),
            move |slot: &Option<MapSlot>| match slot {
                Some(m) => div()
                    .named("map-placeholder-slot")
                    .position(Position::Absolute)
                    .inset(0.0)
                    .child((m.0)())
                    .into_element(),
                None => div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .aria_hidden(true)
                    .child(drawing(picture).position(Position::Absolute).inset(0.0))
                    .child(dynamic_view(
                        move || Pic(data.with(|p| p.src.clone())),
                        |pic: &Pic| match &pic.0 {
                            Some(src) => image(src.clone())
                                .named("map-placeholder-image")
                                .position(Position::Absolute)
                                .inset(0.0)
                                .animation(motion::fade_in(0.2))
                                .into_element(),
                            None => Element::Empty,
                        },
                    ))
                    .child(pin(c))
                    .into_element(),
            },
        ))
        .child(show(
            move || data.with(|p| p.coords().is_some() && p.map_slot.is_none()),
            move || {
                text_bound(move || data.with(|p| p.coords_text().unwrap_or_default()))
                    .named("map-placeholder-coords")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .right(8.0)
                    .bottom(8.0)
                    .padding_x(6.0)
                    .padding_y(2.0)
                    .radius(move || c.get().radius.xs)
                    .background(move || c.get().inset.opacity(0.85))
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// The pin: a still halo and a disc with the marker, in the middle of the frame.
fn pin(c: ChatcnHandle) -> Div {
    div()
        .named("map-placeholder-pin")
        .position(Position::Absolute)
        .left(pct(50.0))
        .top(pct(50.0))
        .margin_left(-34.0)
        .margin_top(-34.0)
        .size(68.0)
        .radius(999.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().fg.opacity(0.1))
        .child(
            div()
                .size(28.0)
                .radius(999.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .border(1.0)
                .border_color(move || c.get().border_strong)
                .background(move || c.get().fg)
                .text_color(move || c.get().bg)
                .child(icon(glyphs::map_pin()).size(14.0)),
        )
}

fn details(c: ChatcnHandle, data: Computed<MapPlaceholderProps>, latest: Latest<MapPlaceholderProps>) -> Div {
    let copier = use_copy();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding(16.0)
        .child(title_text(c, "map-placeholder-name", move || {
            data.with(|p| p.name.clone())
        }))
        .child(show(
            move || data.with(|p| p.address.is_some()),
            move || {
                quiet_text(c, "map-placeholder-address", move || {
                    data.with(|p| p.address.clone().unwrap_or_default())
                })
            },
        ))
        .child(show(
            move || data.with(|p| !p.meta.is_empty()),
            move || {
                text_bound(move || data.with(|p| p.meta.join(" \u{b7} ")))
                    .named("map-placeholder-meta")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(8.0)
                .margin_top(8.0)
                .child(show(
                    move || data.with(|p| p.directions_href().is_some()),
                    move || {
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("map-placeholder-directions")
                            .aria_label(Some("Directions, opens in a new tab".to_owned()))
                            .on_click(move |_| {
                                let href = latest.now(MapPlaceholderProps::directions_href);
                                if let (Some(h), Some(cb)) = (href, latest.now(|p| p.on_open_url.clone())) {
                                    let _ = cb.call(h);
                                }
                            })
                            .child(icon(glyphs::navigation()).size(13.0))
                            .child(gui::text("Directions"))
                            .into_div()
                    },
                ))
                .child(show(
                    move || data.with(|p| p.address.is_some()),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("map-placeholder-copy")
                            .aria_label(move || {
                                Some(if copier.copied() { "Copied" } else { "Copy address" }.to_owned())
                            })
                            .on_click(move |_| {
                                if let Some(a) = latest.now(|p| p.address.clone()) {
                                    copier.copy(a);
                                }
                            })
                            .child(dynamic_view(
                                move || copier.copied(),
                                |done: &bool| {
                                    let glyph = if *done { Icon::Check } else { Icon::Copy };
                                    icon(glyph).size(13.0).animation(motion::swap_in(0.9)).into_element()
                                },
                            ))
                            .child(text_bound(move || {
                                if copier.copied() { "Copied" } else { "Copy address" }.to_owned()
                            }))
                            .into_div()
                    },
                )),
        )
}

/// The street pattern: a grid of streets at a slight angle, two main roads, a band of water along one edge and a
/// dotted park, all placed by the seed.
#[derive(Clone, Debug, PartialEq)]
struct Streets {
    seed: u64,
    ground: Color,
    street: Color,
    main: Color,
    water: Color,
    park: Color,
}

/// SplitMix64 over the seed: the pattern's own numbers (a hash of the place, not randomness).
struct Mix(u64);

impl Mix {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        narrow(f64::from(u32::try_from(z >> 40).unwrap_or(0)) / 16_777_216.0)
    }

    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

impl gui::chunk::Picture for Streets {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        let o = (area.x, area.y);
        let (w, h) = (area.width, area.height);
        let mut r = Mix(self.seed);
        let solid = |c: Color| gui::PathStyle::fill(gui::scene::Gradient::Solid(c));
        let stroke =
            |c: Color, width: f32| gui::PathStyle::stroke(gui::scene::Gradient::Solid(c), gui::Stroke::round(width));
        let item = |path: gui::PathBuilder, style: gui::PathStyle| gui::scene::Item::Path {
            origin: o,
            path: path.build(),
            style,
        };
        out.push(item(super::parts::rbox(0.0, 0.0, w, h, 0.0), solid(self.ground)));
        // Water along the top or the bottom, with a soft wave.
        let top = r.unit() < 0.5;
        let depth = r.between(10.0, 26.0);
        let (edge, inner) = if top { (0.0, depth) } else { (h, h - depth) };
        let bend = r.between(-8.0, 8.0);
        let water = gui::Path::builder()
            .move_to(0.0, edge)
            .line_to(0.0, inner)
            .cubic_to(w * 0.3, inner + bend, w * 0.6, inner - bend, w, inner + bend * 0.5)
            .line_to(w, edge)
            .close();
        // A tilt of a few degrees, as a shear on the grid.
        let tilt = r.between(-0.08, 0.08);
        let gap_x = r.between(30.0, 44.0);
        let gap_y = r.between(26.0, 38.0);
        let x0 = r.between(0.0, gap_x);
        let y0 = r.between(0.0, gap_y);
        // A park: one block, dotted.
        let px = r.between(0.1, 0.7) * w;
        let py = r.between(0.25, 0.65) * h;
        let (pw, ph) = (gap_x * 2.0 - 6.0, gap_y * 1.5);
        out.push(item(super::parts::rbox(px, py, pw, ph, 2.0), solid(self.park)));
        let mut dots = gui::Path::builder();
        let mut dy = py + 3.0;
        while dy < py + ph - 2.0 {
            let mut dx = px + 3.0;
            while dx < px + pw - 2.0 {
                dots = dots.move_to(dx, dy).line_to(dx + 0.1, dy);
                dx += 4.0;
            }
            dy += 4.0;
        }
        out.push(item(dots, stroke(self.street, 1.0)));
        let mut grid = gui::Path::builder();
        let mut x = x0 - gap_x * 2.0;
        while x < w + gap_x * 2.0 {
            grid = grid.move_to(x, 0.0).line_to(x + tilt * h, h);
            x += gap_x;
        }
        let mut y = y0 - gap_y;
        while y < h + gap_y {
            grid = grid.move_to(0.0, y).line_to(w, y - tilt * w);
            y += gap_y;
        }
        out.push(item(grid, stroke(self.street, 2.0)));
        // Two main roads: one across, one down, near the middle where the pin sits.
        let ry = h * r.between(0.4, 0.6);
        let rx = w * r.between(0.55, 0.75);
        let roads = gui::Path::builder()
            .move_to(0.0, ry + r.between(-6.0, 6.0))
            .line_to(w, ry - tilt * w)
            .move_to(rx, 0.0)
            .line_to(rx + tilt * h + r.between(-10.0, 10.0), h);
        out.push(item(roads, stroke(self.main, 4.0)));
        out.push(item(water, solid(self.water)));
    }
}
