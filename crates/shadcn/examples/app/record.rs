//! `--record`: a scripted walk through the app, rendered headless on the
//! scenario's clock at 30 frames a second, each frame written to stdout as
//! raw RGBA8 for a video encoder:
//!
//! ```text
//! cargo run --release -p shadcn --example app -- --record \
//!   | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1200 -r 30 -i - \
//!       -c:v libx264 -pix_fmt yuv420p -crf 18 app.mp4
//! ```
//!
//! The pointer is drawn over each frame, since a headless frame has none.

use std::io::Write;
use std::time::Duration;

use gui::inspect::OUTSIDE;
use gui::{Modifiers, NamedKey, Pixels, Scenario, ScenarioError};

use crate::SIZE;
use crate::shell;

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
                    panel.child(shadcn::kbd().child(if cfg!(target_os = "macos") { "⌘ K" } else { "Ctrl K" }))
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

    fn named(&self, name: &str) -> Result<(f32, f32)> {
        self.s
            .last()
            .nodes
            .iter()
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
        let page = self.named("page")?;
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
    let mut s = Scenario::measuring(shell::app, SIZE.0, SIZE.1, SCALE)?;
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
    r.chapter("Dashboard", "June revenue and recent account activity", false)?;
    r.hold(3.0)?;

    // Dashboard: the chart, the tabs, the context menu.
    let chart = r.s.locate("Revenue")?;
    r.glide((chart.0 + 200.0, chart.1 + 140.0), 0.8)?;
    r.glide((chart.0 + 420.0, chart.1 + 150.0), 1.0)?;
    r.click_text("Activity")?;
    let area = r.named("activity-area")?;
    r.glide(area, 0.6)?;
    r.s.secondary_click(area.0, area.1);
    r.ring = Some((12, area));
    r.hold(1.0)?;
    r.click_text("Export CSV")?;
    r.hold(1.0)?;
    r.click_text("Overview")?;

    // The account menu and the sidebar.
    r.click_named("account")?;
    r.hold(0.6)?;
    r.click_text("Billing")?;
    r.hold(0.8)?;
    r.click_named("sidebar-trigger")?;
    r.hold(0.8)?;
    r.click_named("sidebar-trigger")?;
    r.hold(0.6)?;

    // ⌘K: the palette filters, Enter runs.
    r.chapter("Quick navigation", "Search workspace pages and actions", true)?;
    r.s.shortcut('k', primary());
    r.hold(0.8)?;
    r.type_slow("form")?;
    r.key(NamedKey::Enter)?;
    r.hold(0.6)?;

    r.chapter("Member profile", "Validation follows each edit", false)?;
    r.hold(2.5)?;
    // The form: errors first, then every control.
    r.click_named("submit")?;
    r.hold(1.2)?;
    r.click_named("name")?;
    r.type_slow("Ada Lovelace")?;
    r.click_named("email")?;
    r.type_slow("ada@example.com")?;
    r.click_named("bio")?;
    r.type_slow("Mathematician and writer.")?;
    r.click_text("Select a role")?;
    r.click_text("Editor")?;
    r.click_named("combobox-trigger")?;
    r.type_slow("svel")?;
    r.click_text("SvelteKit")?;
    r.click_text("Pro")?;
    r.click_text("Pick a date")?;
    r.hold(0.4)?;
    r.click_text("12")?;
    let seats = r.named("seats")?;
    r.click_named("seats")?;
    r.click_at((seats.0 + 60.0, seats.1))?;
    r.click_text("Accept the terms and conditions")?;
    r.click_named("submit")?;
    r.hold(1.6)?;

    // 100,000 rows: sort, scroll, filter, a row's dialog.
    r.click_named("nav-data")?;
    r.chapter("Customer ledger", "100,000 rows, only visible rows mounted", false)?;
    r.hold(0.8)?;
    r.click_text("Name")?;
    r.hold(0.4)?;
    r.click_text("Spent")?;
    r.hold(0.4)?;
    let page = r.named("page")?;
    r.glide((page.0, page.1 + 80.0), 0.5)?;
    for _ in 0..4 {
        r.scroll(1500.0)?;
    }
    r.hold(0.4)?;
    r.click_named("filter")?;
    r.type_slow("olivia")?;
    r.hold(0.6)?;
    let first =
        r.s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("data-row"))
            .map(|n| {
                let b = n.bounds(OUTSIDE);
                (b.x + b.width / 2.0, b.y + b.height / 2.0)
            })
            .ok_or_else(|| RecordError::Missing("data-row".to_owned()))?;
    r.click_at(first)?;
    r.hold(1.6)?;
    r.key(NamedKey::Escape)?;

    r.click_named("nav-inbox")?;
    r.chapter("Operations inbox", "Read, triage and reply in split panes", false)?;
    r.hold(3.5)?;
    r.click_text("Priority")?;
    r.hold(2.0)?;
    r.click_text("Release window")?;
    r.hold(3.0)?;
    r.click_named("input-group-control")?;
    r.type_slow("Tuesday is confirmed. Please notify the team.")?;
    r.click_text("Send reply")?;
    r.hold(3.0)?;
    r.click_text("Notifications")?;
    r.hold(3.0)?;
    r.key(NamedKey::Escape)?;

    r.click_named("nav-assistant")?;
    r.chapter("Finance assistant", "A reply streams on the replay clock", false)?;
    r.hold(4.0)?;
    r.click_text("Generate summary")?;
    r.hold(6.0)?;
    r.glide((850.0, 500.0), 1.2)?;
    r.hold(3.0)?;

    r.click_named("nav-analytics")?;
    r.chapter("Production telemetry", "Peak latency over one million requests", false)?;
    r.hold(4.0)?;
    r.click_text("Zoom in")?;
    r.hold(2.5)?;
    r.click_text("Next interval")?;
    r.hold(2.5)?;
    r.click_text("Chart view")?;
    r.hold(0.7)?;
    r.click_text("Line chart")?;
    r.hold(2.5)?;
    r.click_text("Full series")?;
    r.hold(3.0)?;

    r.click_named("nav-settings")?;
    r.chapter("Workspace settings", "Appearance and two-factor pairing", false)?;
    r.hold(3.0)?;
    r.click_named("dark-switch")?;
    r.hold(3.5)?;
    r.click_text("Neutral")?;
    r.key(NamedKey::ArrowDown)?;
    r.hold(2.5)?;
    r.s.locate("Ocean blue")?;
    r.click_named("input-otp-slot")?;
    r.type_slow("832451")?;
    r.hold(3.5)?;
    r.s.locate("Device paired")?;
    r.click_text("Revoke pairing")?;
    r.hold(2.5)?;
    r.click_text("Cancel")?;
    r.hold(2.0)?;

    r.click_named("nav-onboarding")?;
    r.chapter("Workspace launch", "Track the steps to the first finance report", false)?;
    r.hold(4.0)?;
    r.click_named("carousel-next")?;
    r.hold(3.0)?;
    r.click_named("carousel-next")?;
    r.hold(3.5)?;
    // Back home.
    r.click_named("nav-dashboard")?;
    r.chapter("Dashboard", "Acme workspace · June close", false)?;
    r.hold(2.0)?;
    r.out.flush()?;
    Ok(())
}
