//! An app registers its own font files (`gui::text::register_font`, D560).
//!
//! One test, alone in its file: fonts are registered once for the process,
//! and only before its first text system.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a test: it edits the bytes of a font of ours, and one it cannot read is a failed test"
)]

use std::time::{Duration, Instant};

use gui::prelude::*;
use gui::style::ResolvedText;
use gui::text::{FontError, TextSystem, register_font};
use gui::{Color, Element, FontFamily, GenericFamily, Pixels, RunOptions, Scenario, div, text};

const NAME: &str = "Gui Test Family";
const FAMILY: FontFamily = FontFamily::new(&[NAME], GenericFamily::SansSerif);
const TEXT: &str = "nnnnnnnnnn";
const SIZE: f32 = 20.0;
const ROW: u32 = 30;

/// Weight, italic, and the units per em of the file made for them. Geist
/// Mono's glyphs are 600 units wide, so each file has a width of its own,
/// which a synthesized style of another file would not have.
const FACES: [(u16, bool, u16); 3] = [(400, false, 1000), (700, false, 750), (400, true, 1500)];

/// How wide [`TEXT`] is in a file of `upem` units per em.
fn width(upem: u16) -> f32 {
    600.0 / f32::from(upem) * SIZE * 10.0
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> usize {
    usize::try_from(u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])).unwrap()
}

/// A `name` table that says only the family's name.
fn name_table() -> Vec<u8> {
    let name: Vec<u8> = NAME.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let len = u16::try_from(name.len()).unwrap();
    // Version, one record, the strings' offset; then Windows, Unicode,
    // English, the family name, its length and its offset.
    let mut table: Vec<u8> = [0, 1, 18, 3, 1, 0x409, 1, len, 0]
        .into_iter()
        .flat_map(u16::to_be_bytes)
        .collect();
    table.extend(name);
    table
}

/// The bundled Geist Mono as a static font file of [`NAME`]: its variation
/// tables left out, its weight, slant and units per em set.
fn font_file((weight, italic, upem): (u16, bool, u16)) -> Vec<u8> {
    let source: &[u8] = include_bytes!("../assets/GeistMono.ttf");
    let mut tables = Vec::new();
    for record in source[12..].chunks(16).take(usize::from(u16_at(source, 4))) {
        let (tag, offset, len) = (&record[..4], u32_at(record, 8), u32_at(record, 12));
        let mut table = source[offset..offset + len].to_vec();
        match tag {
            b"fvar" | b"gvar" | b"avar" | b"HVAR" | b"MVAR" | b"STAT" => continue,
            b"name" => table = name_table(),
            b"head" => table[18..20].copy_from_slice(&upem.to_be_bytes()),
            b"OS/2" => {
                table[4..6].copy_from_slice(&weight.to_be_bytes());
                table[62..64].copy_from_slice(&u16::from(italic).to_be_bytes());
            }
            _ => {}
        }
        tables.push((tag, table));
    }
    let mut file = source[..4].to_vec();
    file.extend(u16::try_from(tables.len()).unwrap().to_be_bytes());
    file.extend([0; 6]);
    let mut body = Vec::new();
    for (tag, table) in &tables {
        let offset = 12 + 16 * tables.len() + body.len();
        file.extend(*tag);
        file.extend([0; 4]);
        file.extend(u32::try_from(offset).unwrap().to_be_bytes());
        file.extend(u32::try_from(table.len()).unwrap().to_be_bytes());
        body.extend(table);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    file.extend(body);
    file
}

/// The width of [`TEXT`] in each of [`FACES`], as a text system measures it.
fn measured() -> [f32; 3] {
    let mut system = TextSystem::new();
    FACES.map(|(weight, italic, _)| {
        let style = ResolvedText::root(Color::BLACK)
            .family(FAMILY)
            .size(SIZE)
            .weight(weight)
            .italic(italic);
        system.measure(TEXT, &style, None).0
    })
}

/// A row for each of [`FACES`], its blue box as wide as its text.
fn page() -> Element {
    let row = |(weight, italic, _): (u16, bool, u16)| {
        div().background(Color::hex(0x00_00_ff)).child(
            text(TEXT)
                .font_family(FAMILY)
                .text_size(SIZE)
                .line_height(30.0)
                .font_weight(weight)
                .italic(italic),
        )
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .child(row(FACES[0]))
        .child(row(FACES[1]))
        .child(row(FACES[2]))
        .into_element()
}

/// How wide each row's box was drawn, along a line above the letters, which
/// must be there too: ten of them, two stems each.
fn drawn(pixels: &Pixels) -> [usize; 3] {
    [0, 1, 2].map(|row| {
        let ink = (0..pixels.width())
            .flat_map(|x| (row * ROW..(row + 1) * ROW).map(move |y| (x, y)))
            .filter(|(x, y)| {
                pixels
                    .pixel(*x, *y)
                    .is_some_and(|[r, g, b, _]| r < 64 && g < 64 && b < 128)
            })
            .count();
        assert!(ink > 100, "row {row} has {ink} pixels of ink");
        (0..pixels.width())
            .filter(|x| pixels.pixel(*x, row * ROW + 1) == Some([0, 0, 255, 255]))
            .count()
    })
}

#[test]
fn text_is_drawn_with_the_fonts_an_app_registers_before_it_starts() {
    assert_eq!(register_font(Vec::new()), Err(FontError::NoFace));
    assert_eq!(register_font(b"not a font".to_vec()), Err(FontError::NoFace));
    let cut = font_file(FACES[0])[..100].to_vec();
    assert_eq!(register_font(cut), Err(FontError::NoFace));

    // Italic first: the order of the files does not choose the face.
    let names = Ok(vec![NAME.to_owned()]);
    for face in [FACES[2], FACES[1], FACES[0], FACES[0]] {
        assert_eq!(register_font(font_file(face)), names);
    }

    let want = FACES.map(|(_, _, upem)| width(upem));
    let near = |got: [f32; 3]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.5);
    let here = measured();
    assert!(near(here), "measured {here:?}, want {want:?}");
    let there = std::thread::spawn(measured).join().unwrap();
    assert!(near(there), "on another thread {there:?}, want {want:?}");

    let mut scenario = Scenario::measuring(page, 200, 3 * ROW, 1.0).unwrap();
    scenario.settle().unwrap();
    let scenario = drawn(&scenario.shot(false).unwrap());
    assert_eq!(scenario, [120, 160, 80], "a scenario");

    let window = gui::offscreen(
        || page,
        RunOptions::default(),
        (200, 3 * ROW),
        1.0,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while window.presented().frame == 0 {
        assert!(Instant::now() < until, "a first frame");
        std::thread::sleep(Duration::from_millis(10));
    }
    let pixels = window.capture().unwrap();
    assert_eq!(drawn(&pixels), scenario, "the live app");

    // Too late for a new font; one registered before is still answered.
    assert_eq!(register_font(font_file((900, false, 500))), Err(FontError::TextStarted));
    assert_eq!(register_font(font_file(FACES[1])), names);
}
