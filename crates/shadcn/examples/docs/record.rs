//! `--record`: a scripted walk through the app, rendered headless on the
//! scenario's clock at 30 frames a second, each frame written to stdout as
//! raw RGBA8 for a video encoder:
//!
//! ```text
//! cargo run --release -p shadcn --example docs -- --record \
//!   | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1200 -r 30 -i - \
//!       -c:v libx264 -pix_fmt yuv420p -crf 18 docs.mp4
//! ```
//!
//! The pointer is drawn over each frame, since a headless frame has none.

use std::io::Write;
use std::time::Duration;

use gui::inspect::OUTSIDE;
use gui::{Modifiers, NamedKey, Pixels, Scenario, ScenarioError};

const SIZE: (u32, u32) = (1280, 800);

/// Physical pixels per logical pixel: 1280×800 records as 1920×1200.
pub const SCALE: f32 = 1.5;
const FPS: u32 = 30;

/// The walk's failure: the app's own, or the encoder's pipe closing.
#[derive(Debug)]
pub enum RecordError {
    Scenario(ScenarioError),
    Io(std::io::Error),
    Missing(String),
    Raster,
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Scenario(e) => write!(f, "{e}"),
            Self::Raster => write!(f, "invalid recorder raster dimensions"),
            Self::Io(e) => write!(f, "{e}"),
            Self::Missing(name) => write!(f, "no node named {name:?}"),
        }
    }
}

impl From<ScenarioError> for RecordError {
    fn from(e: ScenarioError) -> Self {
        Self::Scenario(e)
    }
}

impl From<std::io::Error> for RecordError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

type Result<T = ()> = std::result::Result<T, RecordError>;

struct Recorder {
    s: Scenario,
    out: std::io::StdoutLock<'static>,
    pointer: (f32, f32),
    arrow: Pixels,
    caption: Option<Pixels>,
    /// Frames left of the click ring, and where it is.
    ring: Option<(u32, (f32, f32))>,
}

/// ⌘ on macOS, Ctrl elsewhere.
fn primary() -> Modifiers {
    Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

/// The classic arrow, white with a dark outline, at `scale`.
#[expect(
    clippy::as_conversions,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "The private arrow dimensions are fixed by SCALE and each iteration writes one in-bounds RGBA pixel"
)]
fn arrow(scale: f32) -> Result<Pixels> {
    let points: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.0, 17.0),
        (4.0, 13.0),
        (7.0, 20.0),
        (10.0, 19.0),
        (7.0, 12.5),
        (12.5, 12.5),
    ];
    let w = (14.0 * scale).ceil();
    let h = (22.0 * scale).ceil();
    let (wi, hi) = (w as u32, h as u32);
    let mut rgba = vec![0_u8; (wi * hi * 4) as usize];
    let edge = 1.4 * scale;
    for y in 0..hi {
        for x in 0..wi {
            let p = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            if !inside(&points, p) {
                continue;
            }
            let d = points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(&a, &b)| segment_distance(a, b, p))
                .fold(f32::MAX, f32::min)
                * scale;
            let c = if d < edge { 20 } else { 255 };
            let i = ((y * wi + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[c, c, c, 255]);
        }
    }
    Pixels::from_straight(wi, hi, &rgba).ok_or(RecordError::Raster)
}

#[expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "The loop indexes the seven vertices of the closed pointer polygon"
)]
fn inside(poly: &[(f32, f32)], (x, y): (f32, f32)) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[(i + n - 1) % n];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            odd = !odd;
        }
    }
    odd
}

fn segment_distance(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

/// A ring of radius `r` and width `w` (physical pixels), `alpha` opaque.
#[expect(
    clippy::as_conversions,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "The 12-frame ring has a bounded radius and opacity and each iteration writes one in-bounds RGBA pixel"
)]
fn ring(r: f32, w: f32, alpha: f32) -> Result<Pixels> {
    let size = (2.0 * (r + w)).ceil() as u32 + 2;
    let c = size as f32 / 2.0;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt();
            let k = (1.0 - ((d - r).abs() - w / 2.0).clamp(0.0, 1.0)) * alpha;
            let i = ((y * size + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[59, 130, 246, (k * 255.0) as u8]);
        }
    }
    Pixels::from_straight(size, size, &rgba).ok_or(RecordError::Raster)
}

impl Recorder {
    /// One video frame: a frame interval passes, the app renders, the
    /// pointer goes over it and the frame goes to stdout.
    #[expect(
        clippy::as_conversions,
        clippy::arithmetic_side_effects,
        reason = "The fixed 1920 by 1200 output and 12-frame ring fit the compositor coordinates"
    )]
    fn frame(&mut self) -> Result {
        self.s.wait(Duration::from_nanos(1_000_000_000 / u64::from(FPS)));
        self.s.settle()?;
        let mut shot = self.s.shot(false)?;
        if let Some((left, at)) = self.ring {
            let t = 1.0 - left as f32 / 12.0;
            let r = ring((6.0 + 14.0 * t) * SCALE, 2.5 * SCALE, 1.0 - t)?;
            let half = (r.width() / 2) as i32;
            shot.draw(&r, (at.0 * SCALE) as i32 - half, (at.1 * SCALE) as i32 - half, 1.0);
            self.ring = left.checked_sub(1).filter(|&l| l > 0).map(|l| (l, at));
        }
        if let Some(caption) = &self.caption {
            shot.draw(caption, 12, shot.height() as i32 - caption.height() as i32 - 14, 1.0);
        }
        let (x, y) = self.pointer;
        shot.draw(&self.arrow, (x * SCALE) as i32, (y * SCALE) as i32, 1.0);
        self.out.write_all(shot.data())?;
        Ok(())
    }

    fn chapter(&mut self, title: &'static str, detail: &'static str, shortcut: bool) -> Result {
        use gui::prelude::*;
        let mut label = Scenario::measuring(
            move || {
                let panel = gui::div()
                    .size(pct(100.0))
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .justify_content(Justify::Center)
                    .gap(5.0)
                    .padding(12.0)
                    .background(gui::Color::hex(0x172839))
                    .text_color(gui::Color::WHITE)
                    .child(gui::text(title).text_size(18.0).font_weight(600))
                    .child(gui::text(detail).text_size(14.0));
                if shortcut {
                    panel.child(
                        shadcn::kbd()
                            .align_self(Align::Start)
                            .background(gui::Color::WHITE)
                            .text_color(gui::Color::hex(0x172839))
                            .child(if cfg!(target_os = "macos") { "⌘ K" } else { "Ctrl K" }),
                    )
                } else {
                    panel
                }
            },
            230,
            112,
            SCALE,
        )?;
        label.settle()?;
        self.caption = Some(label.shot(false)?);
        Ok(())
    }

    #[expect(
        clippy::as_conversions,
        reason = "All scripted hold durations are finite nonnegative seconds at 30 fps"
    )]
    fn hold(&mut self, seconds: f32) -> Result {
        for _ in 0..(seconds * FPS as f32).round() as u32 {
            self.frame()?;
        }
        Ok(())
    }

    /// Glide the pointer to `to` over `seconds`, hovering as it goes.
    #[expect(
        clippy::as_conversions,
        reason = "All scripted glide durations are under two seconds at 30 fps"
    )]
    fn glide(&mut self, to: (f32, f32), seconds: f32) -> Result {
        let from = self.pointer;
        let n = ((seconds * FPS as f32).round() as u32).max(1);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let e = t * t * (3.0 - 2.0 * t);
            self.pointer = (from.0 + (to.0 - from.0) * e, from.1 + (to.1 - from.1) * e);
            self.s.hover(self.pointer.0, self.pointer.1);
            self.frame()?;
        }
        Ok(())
    }

    fn click_at(&mut self, at: (f32, f32)) -> Result {
        self.glide(at, 0.6)?;
        self.hold(0.15)?;
        self.s.click(at.0, at.1);
        self.ring = Some((12, at));
        self.hold(0.5)
    }

    fn click_text(&mut self, text: &str) -> Result {
        let at = self.s.locate(text)?;
        self.click_at(at)
    }

    fn click_in(&mut self, region: &str, label: &str) -> Result {
        let frame = self.s.last();
        let regions: std::collections::HashSet<_> = frame
            .walk()
            .filter(|node| node.name == Some(region))
            .filter_map(|node| frame.index_of(node.id))
            .collect();
        let item = frame
            .walk()
            .find(|node| {
                matches!(&node.content, gui::layout::Content::Text { content, .. } if content.as_ref() == label)
                    && frame
                        .index_of(node.id)
                        .is_some_and(|i| frame.ancestors(i).any(|a| regions.contains(&a)))
            })
            .ok_or_else(|| RecordError::Missing(format!("{label} in {region}")))?;
        let b = item.bounds(OUTSIDE);
        self.click_at((b.x + b.width / 2.0, b.y + b.height / 2.0))
    }

    fn named(&self, name: &str) -> Result<(f32, f32)> {
        self.s
            .last()
            .walk()
            .find(|n| n.name == Some(name))
            .map(|n| {
                let b = n.bounds(OUTSIDE);
                (b.x + b.width / 2.0, b.y + b.height / 2.0)
            })
            .ok_or_else(|| RecordError::Missing(name.to_owned()))
    }

    /// Scroll the page until the node named `name` is in view, then click it.
    #[expect(
        clippy::as_conversions,
        reason = "The fixed logical height of 800 is exactly representable"
    )]
    fn click_named(&mut self, name: &str) -> Result {
        let height = SIZE.1 as f32;
        for _ in 0..12 {
            let (_, y) = self.named(name)?;
            if y > height - 60.0 {
                self.scroll((y - height + 160.0).min(400.0))?;
            } else if y < 80.0 {
                self.scroll((y - 160.0).max(-400.0))?;
            } else {
                break;
            }
        }
        let at = self.named(name)?;
        self.click_at(at)
    }

    /// A wheel of `dy` spread over a few frames, as a trackpad gives it.
    #[expect(
        clippy::as_conversions,
        reason = "The eight trackpad steps are exactly representable"
    )]
    fn scroll(&mut self, dy: f32) -> Result {
        let page = self.named("docs-main")?;
        if (self.pointer.0 - page.0).abs() > 300.0 {
            self.glide((page.0 + 120.0, page.1), 0.4)?;
        }
        let steps = 8;
        for _ in 0..steps {
            self.s.wheel(dy / steps as f32);
            self.frame()?;
        }
        Ok(())
    }

    /// Type `text` a key at a time, as a person does.
    fn type_slow(&mut self, text: &str) -> Result {
        for c in text.chars() {
            self.s.type_text(&c.to_string());
            self.frame()?;
            self.frame()?;
        }
        self.hold(0.3)
    }

    fn key(&mut self, key: NamedKey) -> Result {
        self.s.press(key, Modifiers::default());
        self.hold(0.6)
    }
}

/// The walk: dashboard, menus, the palette, the form, then 100,000 rows.
pub fn record() -> Result {
    let docs = crate::docs::app();
    let docs = std::rc::Rc::<dyn Fn() -> gui::Element>::from(docs);
    let mut s = Scenario::measuring(move || docs(), SIZE.0, SIZE.1, SCALE)?;
    s.play_motion();
    s.settle()?;
    let mut r = Recorder {
        s,
        out: std::io::stdout().lock(),
        pointer: (640.0, 420.0),
        arrow: arrow(SCALE)?,
        ring: None,
        caption: None,
    };
    r.chapter(
        "Component documentation",
        "Browse the gallery and search by keyboard",
        true,
    )?;
    r.hold(8.0)?;
    for (page, example, title, detail) in [
        ("Form", "Member profile", "Forms", "Validate a new member profile"),
        (
            "Table",
            "Customer directory",
            "Customer directory",
            "Filter and inspect 100,000 records",
        ),
        ("Dialog", "Demo", "Dialogs", "Open an editor in a modal layer"),
        ("Dropdown Menu", "Demo", "Menus", "Explore actions and nested menus"),
        ("Command", "Demo", "Commands", "Filter the available commands"),
        (
            "Chart",
            "Telemetry explorer",
            "Telemetry",
            "Inspect a window of a million samples",
        ),
        (
            "Input OTP",
            "Device pairing",
            "Appearance and pairing",
            "Choose an accent and switch to dark mode",
        ),
    ] {
        r.chapter(title, detail, true)?;
        r.s.shortcut('k', primary());
        r.hold(0.7)?;
        r.type_slow(page)?;
        r.click_in("docs-palette", page)?;
        r.click_in("docs-toc", example)?;
        r.hold(5.0)?;
        match page {
            "Form" => {
                r.click_named("name")?;
                r.type_slow("Ada Lovelace")?;
                r.click_named("submit")?;
                r.s.locate("Enter a valid email address.")?;
            }
            "Table" => {
                r.click_named("filter")?;
                r.type_slow("Olivia Smith")?;
                r.click_named("data-row")?;
                r.s.locate("Close")?;
                r.hold(3.0)?;
                r.key(NamedKey::Escape)?;
            }
            "Dialog" => {
                r.click_text("Open Dialog")?;
                r.s.locate("Save changes")?;
                r.hold(4.0)?;
            }
            "Dropdown Menu" => {
                r.click_text("Open")?;
                r.s.locate("Billing")?;
                r.hold(4.0)?;
            }
            "Command" => {
                r.click_text("Type a command or search...")?;
                r.type_slow("calendar")?;
                r.hold(3.0)?;
                r.key(NamedKey::Enter)?;
            }
            "Chart" => {
                r.click_text("Zoom in")?;
                r.click_text("Next interval")?;
            }
            _ => {
                r.click_text("Neutral")?;
                r.key(NamedKey::ArrowDown)?;
                r.click_named("dark-switch")?;
            }
        }
        r.hold(17.0)?;
        if matches!(page, "Dialog" | "Dropdown Menu") {
            r.key(NamedKey::Escape)?;
        }
    }
    Ok(())
}
