//! App builder pages. One `pub mod` and one `PAGES` line per element.
//!
//! The pages share one generated app: a ceramics studio's booking page, drawn here from one description
//! ([`booking`]) so the picker's tree, the layers, the markers and the drawing always agree.

use gui::prelude::*;
use gui::{Color, Div, div, text};

use super::Page;
use crate::app_builder::{PickNode, Rect};

/// Notes pinned on the booking page.
pub mod annotation_pins;
/// The schema behind the booking page.
pub mod db_schema_diagram;
/// The booking page at device sizes.
pub mod device_switcher;
/// Picking elements on the booking page.
pub mod element_picker;
/// The booking page's elements as layers.
pub mod layers_panel;
/// Visual edits waiting to be saved.
pub mod pending_edits;
/// The booking page's theme tokens.
pub mod theme_token_editor;
/// The booking page's versions.
pub mod version_timeline;
/// Styling the booking page's headline.
pub mod visual_style_panel;

pub(crate) use super::computer_use::labelled;

/// How a leaf of the mock page draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    /// The studio's mark and name.
    Logo,
    /// A nav link.
    Link(&'static str),
    /// A filled button.
    Solid(&'static str),
    /// An outlined button.
    Outline(&'static str),
    /// A dark button (the nav's).
    Dark(&'static str),
    /// A heading of `size`.
    Heading(&'static str, f32),
    /// Body text.
    Body(&'static str),
    /// The next-class card.
    NextClass,
    /// A class card: its time, title and price.
    Class(&'static str, &'static str, &'static str),
}

/// One element of the mock page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MockNode {
    pub(crate) tag: &'static str,
    pub(crate) name: &'static str,
    pub(crate) rect: Rect,
    pub(crate) padding: [f32; 4],
    pub(crate) look: Option<Look>,
    pub(crate) children: Vec<MockNode>,
}

fn node(tag: &'static str, name: &'static str, rect: Rect) -> MockNode {
    MockNode {
        tag,
        name,
        rect,
        padding: [0.0; 4],
        look: None,
        children: Vec::new(),
    }
}

impl MockNode {
    fn look(mut self, look: Look) -> Self {
        self.look = Some(look);
        self
    }

    fn pad(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    fn kids(mut self, children: Vec<MockNode>) -> Self {
        self.children = children;
        self
    }
}

/// The page's width and height.
pub(crate) const PAGE: (f32, f32) = (760.0, 560.0);

/// The booking page, element by element.
pub(crate) fn booking() -> MockNode {
    let r = Rect::new;
    node("div", "Home", r(0.0, 0.0, 760.0, 560.0)).kids(vec![
        node("header", "Nav", r(0.0, 0.0, 760.0, 64.0)).pad([14.0, 24.0, 14.0, 24.0]).kids(vec![
            node("a", "Logo", r(24.0, 20.0, 150.0, 24.0)).look(Look::Logo),
            node("nav", "Links", r(196.0, 20.0, 280.0, 24.0)).kids(vec![
                node("a", "Classes", r(196.0, 22.0, 62.0, 20.0)).look(Look::Link("Classes")),
                node("a", "Open studio", r(270.0, 22.0, 86.0, 20.0)).look(Look::Link("Open studio")),
                node("a", "Memberships", r(368.0, 22.0, 104.0, 20.0)).look(Look::Link("Memberships")),
            ]),
            node("button", "Book a class", r(616.0, 14.0, 120.0, 36.0)).pad([8.0, 16.0, 8.0, 16.0]).look(Look::Dark("Book a class")),
        ]),
        node("section", "Hero", r(0.0, 64.0, 760.0, 300.0)).pad([40.0, 24.0, 24.0, 24.0]).kids(vec![
            node("div", "Hero copy", r(24.0, 104.0, 420.0, 220.0)).kids(vec![
                node("h1", "Headline", r(24.0, 104.0, 420.0, 96.0)).look(Look::Heading("Make something with your hands this week", 38.0)),
                node("p", "Intro", r(24.0, 210.0, 420.0, 48.0)).look(Look::Body(
                    "Small wheel and handbuilding classes in a converted print shop. Eight students, two instructors.",
                )),
                node("div", "Actions", r(24.0, 276.0, 380.0, 44.0)).kids(vec![
                    node("button", "Primary button", r(24.0, 276.0, 220.0, 44.0))
                        .pad([12.0, 24.0, 12.0, 24.0])
                        .look(Look::Solid("See this week's classes")),
                    node("button", "Gift button", r(256.0, 276.0, 124.0, 44.0))
                        .pad([12.0, 20.0, 12.0, 20.0])
                        .look(Look::Outline("Gift a class")),
                ]),
            ]),
            node("aside", "Next class", r(472.0, 176.0, 264.0, 120.0)).pad([20.0; 4]).look(Look::NextClass),
        ]),
        node("section", "Classes", r(0.0, 364.0, 760.0, 196.0)).pad([16.0, 24.0, 16.0, 24.0]).kids(vec![
            node("h2", "Section title", r(24.0, 380.0, 200.0, 28.0)).look(Look::Heading("This week", 20.0)),
            node("div", "Class grid", r(24.0, 420.0, 712.0, 124.0)).kids(vec![
                node("article", "Wheel throwing 101", r(24.0, 420.0, 228.0, 124.0))
                    .pad([16.0; 4])
                    .look(Look::Class("Tue 18:30", "Wheel throwing 101", "$240")),
                node("article", "Handbuilding: tiles", r(266.0, 420.0, 228.0, 124.0))
                    .pad([16.0; 4])
                    .look(Look::Class("Sat 10:00", "Handbuilding: tiles", "$68")),
                node("article", "Glaze lab", r(508.0, 420.0, 228.0, 124.0))
                    .pad([16.0; 4])
                    .look(Look::Class("Thu 19:00", "Glaze lab", "$45")),
            ]),
        ]),
    ])
}

/// The page as the picker's tree.
pub(crate) fn pick_tree() -> Vec<PickNode> {
    fn conv(n: &MockNode) -> PickNode {
        PickNode::new(n.tag, n.rect)
            .named(n.name)
            .padding(n.padding)
            .children(n.children.iter().map(conv).collect())
    }
    vec![conv(&booking())]
}

/// The colours the mock page paints with: the generated app's own theme, not the kit's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub(crate) bg: Color,
    pub(crate) surface: Color,
    pub(crate) text: Color,
    pub(crate) muted: Color,
    pub(crate) primary: Color,
    pub(crate) on_primary: Color,
    pub(crate) tint: Color,
    pub(crate) border: Color,
    pub(crate) radius: f32,
}

/// The studio's warm light theme.
pub(crate) fn kiln() -> Palette {
    Palette {
        bg: Color::hex(0xfa_f7f2),
        surface: Color::hex(0xff_ffff),
        text: Color::hex(0x2b_211c),
        muted: Color::hex(0x6e_625a),
        primary: Color::hex(0xa8_471f),
        on_primary: Color::hex(0xff_ffff),
        tint: Color::hex(0xfb_e7da),
        border: Color::hex(0xe8_e1d9),
        radius: 10.0,
    }
}

/// The booking page drawn at its own size, its colours from `palette()`.
pub(crate) fn booking_page(palette: impl Fn() -> Palette + Copy + 'static) -> Div {
    let root = booking();
    let mut page = div()
        .named("mock-booking")
        .position(Position::Relative)
        .width(PAGE.0)
        .height(PAGE.1)
        .overflow(Overflow::Hidden)
        .background(move || Some(palette().bg))
        .text_color(move || palette().text)
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(63.0)
                .width(PAGE.0)
                .height(1.0)
                .background(move || Some(palette().border)),
        );
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if let Some(look) = n.look {
            page = page.child(leaf(n.rect, look, palette));
        }
        stack.extend(n.children);
    }
    page
}

fn leaf(r: Rect, look: Look, palette: impl Fn() -> Palette + Copy + 'static) -> Div {
    let at = div()
        .position(Position::Absolute)
        .left(r.x)
        .top(r.y)
        .width(r.width)
        .height(r.height)
        .display(Display::Flex)
        .align_items(Align::Center);
    let button = |at: Div, words: &'static str| {
        at.justify_content(Justify::Center)
            .radius(move || palette().radius)
            .text_size(14.0)
            .font_weight(500)
            .child(text(words))
    };
    match look {
        Look::Logo => at
            .gap(8.0)
            .child(
                div()
                    .size(22.0)
                    .radius(11.0)
                    .border(6.0)
                    .border_color(move || palette().primary)
                    .background(move || Some(palette().text)),
            )
            .child(text("Fern Street Clay").text_size(14.0).font_weight(600)),
        Look::Link(words) => at
            .text_size(13.0)
            .text_color(move || palette().muted)
            .child(text(words)),
        Look::Solid(words) => button(at, words)
            .background(move || Some(palette().primary))
            .text_color(move || palette().on_primary),
        Look::Outline(words) => button(at, words)
            .border(1.0)
            .border_color(move || palette().border)
            .background(move || Some(palette().surface)),
        Look::Dark(words) => button(at, words)
            .background(move || Some(palette().text))
            .text_color(move || palette().bg),
        Look::Heading(words, size) => at
            .align_items(Align::Start)
            .text_size(size)
            .font_weight(600)
            .line_height(1.15)
            .child(text(words)),
        Look::Body(words) => at
            .align_items(Align::Start)
            .text_size(14.0)
            .line_height(1.6)
            .text_color(move || palette().muted)
            .child(text(words)),
        Look::NextClass => at
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Start)
            .justify_content(Justify::Center)
            .gap(8.0)
            .padding(20.0)
            .radius(move || palette().radius * 1.6)
            .background(move || Some(palette().tint))
            .child(text("Next class").text_size(12.0).text_color(move || palette().muted))
            .child(text("Wheel throwing 101").text_size(17.0).font_weight(600))
            .child(text("Tue 18:30 to 20:30 · 6 of 8 left").text_size(12.0)),
        Look::Class(when, title, price) => at
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Start)
            .gap(8.0)
            .padding(16.0)
            .radius(move || palette().radius)
            .border(1.0)
            .border_color(move || palette().border)
            .background(move || Some(palette().surface))
            .child(text(when).text_size(11.0).text_color(move || palette().muted))
            .child(text(title).text_size(14.0).font_weight(600))
            .child(div().flex_grow(1.0))
            .child(text(price).text_size(13.0).font_weight(600)),
    }
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("element-picker", element_picker::render, element_picker::script),
    Page::new(
        "visual-style-panel",
        visual_style_panel::render,
        visual_style_panel::script,
    ),
    Page::new("annotation-pins", annotation_pins::render, annotation_pins::script),
    Page::new("pending-edits", pending_edits::render, pending_edits::script),
    Page::new("layers-panel", layers_panel::render, layers_panel::script),
    Page::new("version-timeline", version_timeline::render, version_timeline::script),
    Page::new(
        "theme-token-editor",
        theme_token_editor::render,
        theme_token_editor::script,
    ),
    Page::new(
        "db-schema-diagram",
        db_schema_diagram::render,
        db_schema_diagram::script,
    ),
    Page::new("device-switcher", device_switcher::render, device_switcher::script),
];
