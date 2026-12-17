//! A grid of cells (ADR-0057) through devtools: 200×50 cells, every one in
//! colours of its own, with box drawing, an emoji two cells wide, bold,
//! italic, each underline, a strike, inverse cells, a cursor and a
//! selection. The screenshot is written to look at; then keys redraw every
//! cell (`a`: new colours on every cell; `b`: new colours and new letters)
//! and move the cursor (`right`), and each frame's report is printed
//! (`--nocapture`), the measure of ADR-0057's 8.3 ms budget in a release
//! build. Then the grid's input is driven as an app's caller sees it:
//! focus through its handle, the wheel and a finger's pan as scrolls at a
//! cell, and an input method's composition drawn at the cursor (a second
//! screenshot, with the rounded box and the scroll thumb, to look at).
//!
//! `cargo test --release -p gui --test grid_cells -- --nocapture`

#![expect(clippy::arithmetic_side_effects, reason = "cell indices and hues of a 200×50 page")]

use gui::grid::{CellText, Cursor, CursorShape, GridCell, GridModel, GridPoint, MouseKind, Underline, grid};
use gui::prelude::*;
use gui::window::Input;
use gui::{Color, FocusHandle, NamedKey, PointerKind, Scenario, Signal, TouchEvent, TouchPhase, div};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const COLS: u16 = 200;
const ROWS: u16 = 50;

/// The frame's inner width, in cells, left and right of its middle line.
const LEFT: usize = 34;
const RIGHT: usize = 11;

/// Every cell of the page: colours by `hues`, letters by `letters`.
fn fill(m: &mut GridModel, hues: u16, letters: u16) {
    for y in 0..ROWS {
        let row: Vec<GridCell> = (0..COLS)
            .map(|x| {
                let hue = f32::from((x * 7 + y * 13 + hues * 11) % 360);
                let letter = char::from(b'!' + u8::try_from((x + y + letters) % 94).unwrap_or(0));
                GridCell {
                    text: CellText::new(letter),
                    fg: Color::oklch(0.92, 0.06, (hue + 180.0) % 360.0),
                    bg: Color::oklch(0.32 + f32::from((x + y) % 5) * 0.03, 0.1, hue),
                    ..GridCell::default()
                }
            })
            .collect();
        m.set_row(y, &row);
    }
    let frame: [(u16, Vec<GridCell>); 11] = [
        (1, line('┌', '─', '┬', '┐')),
        (2, framed(cells("box drawing joins", plain), cells("░▒▓█ ▀▄▌▐", plain))),
        (3, framed(emoji(), cells("🚀 ✓ ✗ ★", plain))),
        (4, line('├', '─', '┼', '┤')),
        (
            5,
            framed(
                cells("bold text", |c| GridCell { bold: true, ..c }),
                cells("é ñ ü ç", plain),
            ),
        ),
        (
            6,
            framed(
                cells("italic text", |c| GridCell { italic: true, ..c }),
                cells("╭─╮ ╰─╯", plain),
            ),
        ),
        (7, framed(underlines(), cells("═══ ║ ╬", plain))),
        (
            8,
            framed(
                cells("struck through", |c| GridCell { strike: true, ..c }),
                cells("━┃┏┓┗┛╋", plain),
            ),
        ),
        (
            9,
            framed(
                cells("inverse", |c| GridCell { inverse: true, ..c }),
                cells("→ ← ↑ ↓", plain),
            ),
        ),
        (10, line('└', '─', '┴', '┘')),
        (11, {
            let mut row = cells("$ ls --color   ", plain);
            row.extend(cells("README.md", |c| GridCell {
                fg: Color::hex(0x60_a5_fa),
                bold: true,
                ..c
            }));
            row.extend(cells("  src/  target/", plain));
            row
        }),
    ];
    for (y, row) in &frame {
        let mut full: Vec<GridCell> = m.row(*y).map(<[GridCell]>::to_vec).unwrap_or_default();
        for (x, c) in row.iter().enumerate() {
            if let Some(slot) = full.get_mut(x + 2) {
                *slot = c.clone();
            }
        }
        m.set_row(*y, &full);
    }
    let prompt = cells("$ ", plain);
    let mut full: Vec<GridCell> = m.row(12).map(<[GridCell]>::to_vec).unwrap_or_default();
    for (x, c) in prompt.iter().enumerate() {
        if let Some(slot) = full.get_mut(x + 2) {
            *slot = c.clone();
        }
    }
    m.set_row(12, &full);
    if m.cursor().point == GridPoint::default() {
        m.set_cursor(Cursor {
            point: GridPoint::new(4, 12),
            shape: CursorShape::Block,
            color: Color::hex(0xf5_f5_f5),
            ..Cursor::default()
        });
    }
    m.set_selection(Some((GridPoint::new(50, 14), GridPoint::new(30, 16))));
    // A rounded box, as Claude Code draws its prompt.
    for (y, row) in [
        (18, rounded('╭', '╮')),
        (19, {
            let mut row = cells("│ > rounded corners ", plain);
            row.extend(cells("│", plain));
            row
        }),
        (20, rounded('╰', '╯')),
    ] {
        let mut full: Vec<GridCell> = m.row(y).map(<[GridCell]>::to_vec).unwrap_or_default();
        for (x, c) in row.iter().enumerate() {
            if let Some(slot) = full.get_mut(x + 2) {
                *slot = c.clone();
            }
        }
        m.set_row(y, &full);
    }
    m.set_scrollback(300, 1000);
}

/// A rounded box's top or bottom line, 21 cells.
fn rounded(start: char, end: char) -> Vec<GridCell> {
    let mut row = cells(&start.to_string(), plain);
    row.extend((0..19).map(|_| cells("─", plain).remove(0)));
    row.extend(cells(&end.to_string(), plain));
    row
}

fn base() -> GridCell {
    GridCell {
        fg: Color::hex(0xe5_e7_eb),
        bg: Color::hex(0x11_18_27),
        ..GridCell::default()
    }
}

fn plain(c: GridCell) -> GridCell {
    c
}

/// `s` one character a cell, each styled by `f`.
fn cells(s: &str, f: impl Fn(GridCell) -> GridCell) -> Vec<GridCell> {
    s.chars()
        .map(|c| {
            f(GridCell {
                text: CellText::new(c),
                ..base()
            })
        })
        .collect()
}

/// `│ left │ right │`, each side filled to its width with spaces.
fn framed(mut left: Vec<GridCell>, mut right: Vec<GridCell>) -> Vec<GridCell> {
    let pad = |v: &mut Vec<GridCell>, n: usize| {
        v.insert(
            0,
            GridCell {
                text: ' '.into(),
                ..base()
            },
        );
        v.resize(
            n,
            GridCell {
                text: ' '.into(),
                ..base()
            },
        );
    };
    pad(&mut left, LEFT);
    pad(&mut right, RIGHT);
    let bar = || GridCell {
        text: '│'.into(),
        ..base()
    };
    let mut row = vec![bar()];
    row.extend(left);
    row.push(bar());
    row.extend(right);
    row.push(bar());
    row
}

/// A horizontal line of the frame.
fn line(start: char, fill: char, middle: char, end: char) -> Vec<GridCell> {
    let at = |c: char| GridCell {
        text: c.into(),
        ..base()
    };
    let mut row = vec![at(start)];
    row.extend((0..LEFT).map(|_| at(fill)));
    row.push(at(middle));
    row.extend((0..RIGHT).map(|_| at(fill)));
    row.push(at(end));
    row
}

/// "emoji 😀 = 2 cells, é" with the emoji taking two cells and the é an e
/// with a combining acute accent.
fn emoji() -> Vec<GridCell> {
    let mut row = cells("emoji ", plain);
    row.push(GridCell {
        text: '😀'.into(),
        wide: true,
        ..base()
    });
    row.push(GridCell {
        text: CellText::BLANK,
        ..base()
    });
    row.extend(cells(" = 2 cells, ", plain));
    row.push(GridCell {
        text: CellText::with_combining('e', "\u{301}"),
        ..base()
    });
    row
}

/// One word under each kind of line.
fn underlines() -> Vec<GridCell> {
    let mut row = Vec::new();
    for (word, kind) in [
        ("single", Underline::Single),
        ("double", Underline::Double),
        ("curly", Underline::Curly),
        ("dotted", Underline::Dotted),
    ] {
        row.extend(cells(word, |c| GridCell {
            underline: kind,
            fg: Color::hex(0xfb_bf_24),
            ..c
        }));
        row.push(GridCell {
            text: ' '.into(),
            ..base()
        });
    }
    row.extend(cells("dash", |c| GridCell {
        underline: Underline::Dashed,
        fg: Color::hex(0xfb_bf_24),
        ..c
    }));
    row
}

/// The report's time and paint lines.
fn times(label: &str, report: &str) {
    for line in report.lines().filter(|l| l.contains("time ") || l.contains("paint  ")) {
        println!("{label}: {}", line.trim());
    }
}

#[test]
fn a_grid_of_200_by_50_cells_draws_every_cell_in_its_column() {
    let page = || {
        let model = Signal::new(GridModel::new(COLS, ROWS));
        let (hues, letters) = (Signal::new(0_u16), Signal::new(0_u16));
        model.update(|m| fill(m, 0, 0));
        TABS.store(0, Ordering::Relaxed);
        let focus = FocusHandle::new();
        *FOCUS.lock().expect("the handle") = Some(focus);
        div().size(pct(100.0)).background(Color::hex(0x0a_0a_0a)).child(
            grid(model)
                .font_size(13.0)
                .focus(focus)
                .on_scroll(|e| {
                    let touch = e.pointer == PointerKind::Touch;
                    SCROLLS.lock().expect("scrolls").push((e.lines, e.point, touch));
                })
                .on_mouse(|e| {
                    let touch = e.pointer == PointerKind::Touch;
                    MICE.lock().expect("mice").push((e.kind, e.point, touch));
                })
                .on_size(|cols, rows| println!("grid: {cols}×{rows} cells fit"))
                .on_key(move |k| {
                    match k.text.as_deref() {
                        Some("a") => hues.set(hues.get_untracked() + 1),
                        Some("b") => {
                            hues.set(hues.get_untracked() + 1);
                            letters.set(letters.get_untracked() + 1);
                        }
                        _ => {}
                    }
                    if k.key == gui::Key::Named(NamedKey::Tab) {
                        TABS.fetch_add(1, Ordering::Relaxed);
                        return true;
                    }
                    if k.key == gui::Key::Named(NamedKey::ArrowRight) {
                        model.update(|m| {
                            let mut c = m.cursor();
                            c.point.col += 1;
                            m.set_cursor(c);
                        });
                    } else {
                        model.update(|m| fill(m, hues.get_untracked(), letters.get_untracked()));
                    }
                    true
                }),
        )
    };
    let scenario = Scenario::measuring(page, 1570, 870, 2.0).expect("a scenario");
    let mut s = gui::devtools::Session::new(scenario).expect("a session");
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("grid-cells.png");
    println!(
        "{}",
        s.run(&format!("screenshot {}", shot.display())).expect("a screenshot")
    );
    s.run("click #grid").expect("focus");
    for _ in 0..20 {
        times("colours", &s.run("press a").expect("a key"));
    }
    for _ in 0..10 {
        times("letters", &s.run("press b").expect("a key"));
    }
    times("cursor ", &s.run("press right").expect("a key"));
    s.run("press tab").expect("a key");
    assert_eq!(
        TABS.load(Ordering::Relaxed),
        1,
        "Tab reaches on_key, not focus navigation"
    );
    let focus = FOCUS.lock().expect("the handle").expect("the grid's handle");
    let sc = s.scenario();
    sc.act("blur", move || focus.blur());
    assert!(!sc.read(move || focus.is_focused()), "blurred through its handle");
    let blurred = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("grid-cells-unfocused.png");
    s.run(&format!("screenshot {}", blurred.display()))
        .expect("a screenshot");
    let sc = s.scenario();
    sc.act("focus", move || focus.focus());
    assert!(sc.read(move || focus.is_focused()), "focused through its handle");

    // The wheel at a cell: the same cell the pointer is over.
    sc.hover(400.0, 300.0);
    let over = MICE
        .lock()
        .expect("mice")
        .last()
        .copied()
        .expect("a move over the grid");
    assert_eq!(over.0, MouseKind::Move);
    sc.wheel(60.0);
    let wheel = SCROLLS
        .lock()
        .expect("scrolls")
        .last()
        .copied()
        .expect("the wheel scrolled");
    assert!(wheel.0 > 0 && !wheel.2, "the wheel scrolls rows down: {wheel:?}");
    assert_eq!(wheel.1, over.1, "the wheel is told the cell under the pointer");

    // A finger's pan scrolls the rows, and is no mouse drag.
    SCROLLS.lock().expect("scrolls").clear();
    MICE.lock().expect("mice").clear();
    let touch = |phase, y| Input::Touch(TouchEvent::for_test(7, PointerKind::Touch, phase, 600.0, y));
    sc.send(touch(TouchPhase::Started, 700.0));
    for y in [680.0, 640.0, 560.0, 500.0] {
        sc.send(touch(TouchPhase::Moved, y));
    }
    sc.send(touch(TouchPhase::Ended, 500.0));
    let pans = SCROLLS.lock().expect("scrolls").clone();
    let lines: i32 = pans.iter().map(|p| p.0).sum();
    assert!(
        pans.iter().all(|p| p.2) && lines >= 10,
        "a 200 px pan up scrolls ~12 rows: {pans:?}"
    );
    let mice = MICE.lock().expect("mice").clone();
    assert!(
        !mice.iter().any(|m| m.0 == MouseKind::Drag),
        "no drag from a finger: {mice:?}"
    );

    // A composition: drawn at the cursor, its candidates placed there.
    sc.compose("tiếng việt 中文");
    let area = sc.ime_target().expect("the grid takes compositions").area;
    assert!(
        area.width < 300.0 && area.y > 150.0 && area.x < 100.0,
        "the candidates go by the cursor cell (4, 12), not the whole grid: {area:?}"
    );
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("grid-cells-input.png");
    println!(
        "{}",
        s.run(&format!("screenshot {}", shot.display())).expect("a screenshot")
    );
}

/// The grid's focus handle, made by the page.
static FOCUS: Mutex<Option<FocusHandle>> = Mutex::new(None);
/// Each scroll: rows, at which cell, from a finger.
static SCROLLS: Mutex<Vec<(i32, GridPoint, bool)>> = Mutex::new(Vec::new());
/// Each mouse event: what, at which cell, from a finger.
static MICE: Mutex<Vec<(MouseKind, GridPoint, bool)>> = Mutex::new(Vec::new());

/// How many Tab presses reached the grid's `on_key`.
static TABS: AtomicU32 = AtomicU32::new(0);
