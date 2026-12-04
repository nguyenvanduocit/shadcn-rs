//! Sandbox meters: CPU, memory, disk and network of the agent's sandbox as live lines against their limits. Each
//! meter reads as one sentence (`Memory: 7.7 GB of 8 GB, 96%, at the limit`); its line is decorative. From 80% a
//! meter turns amber, from 95% red, with a glyph and the level in words; memory or disk at 90% raises an alert
//! that says what breaks at the limit and offers to raise it.
//!
//! Samples come oldest first, one a second; the line grows in from the end edge until it holds `capacity`, and
//! only the newest point carries a dot. Lines redraw once per sample with no tweening, so reduced motion needs no
//! change. CPU is counted in millicores, memory and disk in bytes, network in bytes per second.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Figure, Icon, Role, div, figures, icon, text, text_bound};

use crate::code::glyphs;
use crate::code::parts::{bar, card, format_bytes, once_per, outline, share};
use crate::code::sandbox::format_uptime;
use crate::hooks::use_elapsed;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a meter measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum MeterKind {
    /// CPU, in millicores.
    #[default]
    Cpu,
    /// Memory, in bytes.
    Memory,
    /// Disk, in bytes.
    Disk,
    /// Network, in bytes per second received (`sent` for the upload line).
    Network,
}

impl MeterKind {
    /// Its name.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Disk => "Disk",
            Self::Network => "Network",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Cpu => glyphs::cpu(),
            Self::Memory => glyphs::memory_stick(),
            Self::Disk => glyphs::hard_drive(),
            Self::Network => glyphs::arrow_down_up(),
        }
    }
}

/// How close a meter is to its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeterLevel {
    /// Under 80%.
    Fine,
    /// From 80%.
    Near,
    /// From 95%.
    At,
}

impl MeterLevel {
    /// Its words, after the reading.
    #[must_use]
    pub const fn words(self) -> Option<&'static str> {
        match self {
            Self::Fine => None,
            Self::Near => Some("near the limit"),
            Self::At => Some("at the limit"),
        }
    }
}

/// One meter's recent samples and its limit.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SandboxMeterData {
    /// What it measures.
    pub kind: MeterKind,
    /// Recent samples, oldest first.
    pub samples: Vec<u64>,
    /// The limit: millicores, bytes, or bytes per second for the line's scale.
    pub max: u64,
    /// Network only: bytes per second sent, oldest first.
    pub sent: Vec<u64>,
}

impl SandboxMeterData {
    setters!(kind: MeterKind, samples: Vec<u64>, max: u64, sent: Vec<u64>);

    /// A `kind` meter with `samples` against `max`.
    #[must_use]
    pub fn new(kind: MeterKind, samples: Vec<u64>, max: u64) -> Self {
        Self {
            kind,
            samples,
            max,
            sent: Vec::new(),
        }
    }

    /// The newest sample.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.samples.last().copied().unwrap_or(0)
    }

    /// The newest sample's share of the limit, in whole percent.
    #[must_use]
    pub fn percent(&self) -> u64 {
        self.now().saturating_mul(100).checked_div(self.max).unwrap_or(0)
    }

    /// How close it is to its limit (network has none).
    #[must_use]
    pub fn level(&self) -> MeterLevel {
        match (self.kind, self.percent()) {
            (MeterKind::Network, _) => MeterLevel::Fine,
            (_, p) if p >= 95 => MeterLevel::At,
            (_, p) if p >= 80 => MeterLevel::Near,
            _ => MeterLevel::Fine,
        }
    }

    /// The reading and the limit as shown: `3.8` and `of 4 cores`, `7.7 GB` and `of 8 GB`, `3.6 MB/s` and the
    /// sent rate.
    #[must_use]
    pub fn reading(&self) -> (String, String) {
        match self.kind {
            MeterKind::Cpu => (cores(self.now()), format!("of {} cores", cores_whole(self.max))),
            MeterKind::Memory | MeterKind::Disk => (format_bytes(self.now()), format!("of {}", format_bytes(self.max))),
            MeterKind::Network => (
                format!("{}/s", format_bytes(self.now())),
                format!("{}/s", format_bytes(self.sent.last().copied().unwrap_or(0))),
            ),
        }
    }

    /// The meter as one sentence: `Memory: 7.7 GB of 8 GB, 96%, at the limit`.
    #[must_use]
    pub fn sentence(&self) -> String {
        let (now, of) = self.reading();
        if self.kind == MeterKind::Network {
            return format!("Network: {now} down, {of} up");
        }
        let mut s = format!("{}: {now} {of}, {}%", self.kind.word(), self.percent());
        if let Some(w) = self.level().words() {
            s.push_str(", ");
            s.push_str(w);
        }
        s
    }

    /// What breaks at the limit and how to avoid it, for memory or disk from 90%.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        if self.percent() < 90 {
            return None;
        }
        match self.kind {
            MeterKind::Memory => Some(format!(
                "Memory at {} of {}. At the limit the sandbox stops the largest process, usually the test runner. \
                 Raise memory or run fewer workers.",
                format_bytes(self.now()),
                format_bytes(self.max)
            )),
            MeterKind::Disk => Some(format!(
                "{} of disk left. Installs and builds fail when it fills. Raise the disk or clear caches.",
                format_bytes(self.max.saturating_sub(self.now()))
            )),
            _ => None,
        }
    }
}

/// Millicores as cores with one decimal: `3.8`.
fn cores(milli: u64) -> String {
    let tenths = milli.saturating_add(50) / 100;
    format!("{}.{}", tenths / 10, tenths % 10)
}

fn cores_whole(milli: u64) -> String {
    if milli.is_multiple_of(1_000) {
        (milli / 1_000).to_string()
    } else {
        cores(milli)
    }
}

/// Where the sandbox is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MetersState {
    /// Booting: a skeleton in the meters' shape.
    Starting,
    /// Up.
    #[default]
    Running,
    /// Stopped: the last readings, dimmed, and Restart sandbox.
    Stopped,
}

impl MetersState {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Starting => "Starting",
            Self::Running => "Running",
            Self::Stopped => "Stopped",
        }
    }
}

/// Cards in a grid, or one row for a status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MetersVariant {
    /// A card per meter, two to a row.
    #[default]
    Cards,
    /// One row: glyph, a small line and the percent per meter.
    Compact,
}

/// What the meters show.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SandboxMetersProps {
    /// The meters.
    pub meters: Vec<SandboxMeterData>,
    /// The sandbox's name, in mono.
    pub name: String,
    /// Its machine (`4 vCPU, 8 GB, us-east`).
    pub spec: Option<String>,
    /// Starting, running or stopped.
    pub state: MetersState,
    /// How long it had been up when these props were made, in seconds: the header counts on from it.
    pub uptime_s: Option<u64>,
    /// Samples a line holds.
    pub capacity: usize,
    /// Cards or one row.
    pub variant: MetersVariant,
    /// Why there are no metrics and how to fix it.
    pub error: Option<String>,
}

impl Default for SandboxMetersProps {
    fn default() -> Self {
        Self {
            meters: Vec::new(),
            name: String::new(),
            spec: None,
            state: MetersState::Running,
            uptime_s: None,
            capacity: 40,
            variant: MetersVariant::Cards,
            error: None,
        }
    }
}

impl SandboxMetersProps {
    setters!(
        meters: Vec<SandboxMeterData>,
        name: String,
        spec: Option<String>,
        state: MetersState,
        uptime_s: Option<u64>,
        capacity: usize,
        variant: MetersVariant,
        error: Option<String>,
    );

    /// `name`'s `meters`.
    #[must_use]
    pub fn new(name: impl Into<String>, meters: Vec<SandboxMeterData>) -> Self {
        Self {
            name: name.into(),
            meters,
            ..Self::default()
        }
    }

    /// The meter whose warning shows: the fullest of memory and disk past 90%.
    #[must_use]
    pub fn warned(&self) -> Option<SandboxMeterData> {
        if self.state != MetersState::Running {
            return None;
        }
        self.meters
            .iter()
            .filter(|m| m.warning().is_some())
            .max_by_key(|m| m.percent())
            .cloned()
    }
}

/// Sandbox meters being built.
#[must_use]
pub struct SandboxMeters {
    props: Value<SandboxMetersProps>,
    on_raise_limit: Option<Callback<MeterKind>>,
    on_restart: Option<Callback<()>>,
}

/// Sandbox meters showing `props` (a value, or a closure that reads the samples).
pub fn sandbox_meters<M>(props: impl IntoValue<SandboxMetersProps, M>) -> SandboxMeters {
    SandboxMeters {
        props: props.into_value(),
        on_raise_limit: None,
        on_restart: None,
    }
}

impl SandboxMeters {
    /// Shows Raise on the warning; hears which limit.
    pub fn on_raise_limit(mut self, f: impl Fn(MeterKind) + 'static) -> Self {
        self.on_raise_limit = Some(Callback::new(f));
        self
    }

    /// Shows Restart sandbox while stopped.
    pub fn on_restart(mut self, f: impl Fn() + 'static) -> Self {
        self.on_restart = Some(Callback::new(move |()| f()));
        self
    }
}

fn level_ink(c: ChatcnHandle, l: MeterLevel) -> gui::Color {
    let t = c.get();
    match l {
        MeterLevel::At => t.status.red.fg,
        MeterLevel::Near => t.status.amber.fg,
        MeterLevel::Fine => t.fg,
    }
}

fn fx(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The points of `samples` (the last `capacity`) scaled to `max` in a `w`×`h` box, ending at the right edge.
fn points(samples: &[u64], max: u64, capacity: usize, w: f32, h: f32) -> Vec<(f32, f32)> {
    let cap = capacity.max(2);
    let shown = samples.get(samples.len().saturating_sub(cap)..).unwrap_or(&[]);
    let step = w / fx(cap.saturating_sub(1));
    let first = cap.saturating_sub(shown.len());
    shown
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = fx(first.saturating_add(i)) * step;
            let y = h - 2.0 - share(*v, max).clamp(0.0, 1.0) * (h - 4.0);
            (x, y)
        })
        .collect()
}

/// The line (and a fainter sent line), a dotted limit along the top and a dot on the newest point.
fn line_figures(
    m: &SandboxMeterData,
    capacity: usize,
    w: f32,
    h: f32,
    ink: gui::Color,
    faint: gui::Color,
) -> Vec<Figure> {
    let mut out = Vec::new();
    if m.kind != MeterKind::Network {
        let mut dashes = gui::Path::builder();
        let mut x = 0.0_f32;
        while x < w {
            dashes = dashes.move_to(x, 2.0).line_to(x + 1.0, 2.0);
            x += 4.0;
        }
        out.push(dashes.stroke(faint, 1.0));
    }
    let max = if m.kind == MeterKind::Network {
        m.samples.iter().chain(m.sent.iter()).copied().max().unwrap_or(1).max(1)
    } else {
        m.max
    };
    let path = |pts: &[(f32, f32)]| {
        pts.iter().enumerate().fold(gui::Path::builder(), |p, (i, (x, y))| {
            if i == 0 { p.move_to(*x, *y) } else { p.line_to(*x, *y) }
        })
    };
    if !m.sent.is_empty() {
        let sent = points(&m.sent, max, capacity, w, h);
        if sent.len() > 1 {
            out.push(path(&sent).stroke(faint, 1.25));
        }
    }
    let pts = points(&m.samples, max, capacity, w, h);
    if pts.len() > 1 {
        out.push(path(&pts).stroke(ink, 1.5));
    }
    if let Some((x, y)) = pts.last() {
        out.push(gui::Path::circle(*x, *y, 2.5).fill(ink));
    }
    out
}

/// The line's ink and the faint ink of the limit and the sent line.
fn inks(c: ChatcnHandle, m: &SandboxMeterData, dim: bool) -> (gui::Color, gui::Color) {
    let t = c.get();
    let ink = if dim {
        t.fg_subtle
    } else {
        match m.level() {
            MeterLevel::Fine => t.fg_muted,
            l => level_ink(c, l),
        }
    };
    (ink, t.fg_faint)
}

/// The line of meter `m()`, `w`×`h`, redrawn once per sample.
fn sparkline(
    c: ChatcnHandle,
    m: impl Fn() -> SandboxMeterData + 'static,
    capacity: impl Fn() -> usize + 'static,
    dim: impl Fn() -> bool + 'static,
    w: f32,
    h: f32,
) -> Element {
    div()
        .named("sandbox-meters-line")
        .aria_hidden(true)
        .width(w)
        .height(h)
        .flex_shrink(0.0)
        .child(dynamic_view(
            move || {
                let m = m();
                let dim = dim();
                let (ink, faint) = inks(c, &m, dim);
                (m, capacity(), dim, ink.to_rgba8(), faint.to_rgba8())
            },
            move |(m, cap, dim, _, _): &(SandboxMeterData, usize, bool, [u8; 4], [u8; 4])| {
                let (ink, faint) = gui::untrack(|| inks(c, m, *dim));
                figures(line_figures(m, *cap, w, h, ink, faint)).width(w).height(h)
            },
        ))
        .into_element()
}

impl IntoElement for SandboxMeters {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_raise_limit,
            on_restart,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let state = move || data.with(|p| p.state);
            let up = use_elapsed(move || data.with(|p| p.state == MetersState::Running && p.uptime_s.is_some()));
            let compact = move || data.with(|p| p.variant == MetersVariant::Compact);
            let has_restart = on_restart.is_some();
            let has_raise = on_raise_limit.is_some();
            let restart = on_restart.clone();
            let raise = on_raise_limit;
            let header = move || {
                let restart = restart.clone();
                div()
                    .named("sandbox-meters-header")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .padding_x(16.0)
                    .padding_y(10.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .child(div().aria_hidden(true).size(6.0).radius(999.0).background(move || {
                                        let t = c.get();
                                        match state() {
                                            MetersState::Running => t.status.green.fg,
                                            MetersState::Starting => t.status.blue.fg,
                                            MetersState::Stopped => t.fg_subtle,
                                        }
                                    }))
                                    .child(
                                        text_bound(move || data.with(|p| p.name.clone()))
                                            .named("sandbox-meters-name")
                                            .font_family(move || c.mono())
                                            .text_size(13.0)
                                            .font_weight(500)
                                            .truncate(true)
                                            .nowrap(true),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    let mut s = state().word().to_owned();
                                    if let Some(spec) = data.with(|p| p.spec.clone()) {
                                        s.push_str("  ");
                                        s.push_str(&spec);
                                    }
                                    if let Some(u) =
                                        data.with(|p| p.uptime_s).filter(|_| state() == MetersState::Running)
                                    {
                                        s.push_str(&format!(", up {}", format_uptime(u.saturating_add(up.seconds()))));
                                    }
                                    s
                                })
                                .named("sandbox-meters-meta")
                                .text_size(11.0)
                                .padding_left(14.0)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(show(
                        move || state() == MetersState::Stopped && has_restart,
                        move || {
                            let f = restart.clone();
                            // One restart per stop: the host answers by changing the state.
                            let sent = once_per(state);
                            outline("sandbox-meters-restart")
                                .aria_label("Restart sandbox")
                                .child(icon(Icon::RotateCcw).size(12.0))
                                .child(text("Restart sandbox"))
                                .unavailable(move || sent.sent())
                                .on_click(move |_| {
                                    if let Some(f) = &f
                                        && sent.take()
                                    {
                                        let _ = f.call(());
                                    }
                                })
                        },
                    ))
            };
            let warning = move || {
                let raise = raise.clone();
                show(
                    move || data.with(|p| p.warned().is_some()),
                    move || {
                        let raise = raise.clone();
                        let warned = move || data.with(|p| p.warned().unwrap_or_default());
                        div()
                            .named("sandbox-meters-warning")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(10.0)
                            .margin(12.0)
                            .padding_x(12.0)
                            .padding_y(8.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .text_size(12.0)
                            .child(
                                icon(Icon::TriangleAlert)
                                    .size(14.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || warned().warning().unwrap_or_default())
                                    .flex_grow(1.0)
                                    .min_width(0.0),
                            )
                            .child(show(
                                move || has_raise,
                                move || {
                                    let raise = raise.clone();
                                    // One raise per limit: the host answers with a new limit.
                                    let sent = once_per(move || {
                                        let w = warned();
                                        (w.kind, w.max)
                                    });
                                    outline("sandbox-meters-raise")
                                        .unavailable(move || sent.sent())
                                        .aria_label(move || {
                                            Some(format!("Raise {}", warned().kind.word().to_lowercase()))
                                        })
                                        .child(text_bound(move || {
                                            format!("Raise {}", warned().kind.word().to_lowercase())
                                        }))
                                        .on_click(move |_| {
                                            if let Some(f) = &raise
                                                && sent.take()
                                            {
                                                let _ = f.call(gui::untrack(warned).kind);
                                            }
                                        })
                                },
                            ))
                    },
                )
            };
            let grid = move || {
                div()
                    .named("sandbox-meters-grid")
                    .role(Role::List)
                    .aria_label("Sandbox meters")
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .child(each(
                        move || data.with(|p| p.meters.clone()),
                        |m: &SandboxMeterData| m.kind,
                        move |row| {
                            let m = move || row.with_item(Clone::clone);
                            let level = move || row.with_item(SandboxMeterData::level);
                            let stopped = move || state() == MetersState::Stopped;
                            div()
                                .named("sandbox-meter")
                                .role(Role::ListItem)
                                .aria_label(move || Some(row.with_item(SandboxMeterData::sentence)))
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(8.0)
                                .width(pct(50.0))
                                .padding(16.0)
                                .border_bottom(1.0)
                                .border_right(1.0)
                                .border_color(move || c.get().border)
                                .opacity(move || if stopped() { 0.6 } else { 1.0 })
                                .child(
                                    div()
                                        .aria_hidden(true)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(6.0)
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted)
                                        .child(dynamic_view(
                                            move || row.with_item(|m| m.kind),
                                            |k: &MeterKind| icon(k.glyph()).size(13.0),
                                        ))
                                        .child(text_bound(move || row.with_item(|m| m.kind.word().to_owned())))
                                        .child(div().flex_grow(1.0))
                                        .child(show(
                                            move || level() != MeterLevel::Fine && !stopped(),
                                            move || {
                                                icon(Icon::TriangleAlert)
                                                    .named("sandbox-meter-level")
                                                    .size(13.0)
                                                    .text_color(move || level_ink(c, level()))
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .aria_hidden(true)
                                        .display(Display::Flex)
                                        .align_items(Align::Baseline)
                                        .gap(6.0)
                                        .child(
                                            text_bound(move || row.with_item(|m| m.reading().0))
                                                .named("sandbox-meter-reading")
                                                .text_size(16.0)
                                                .font_weight(600)
                                                .tabular_nums(true)
                                                .text_color(move || {
                                                    if stopped() {
                                                        c.get().fg_muted
                                                    } else {
                                                        level_ink(c, level())
                                                    }
                                                }),
                                        )
                                        .child(
                                            text_bound(move || row.with_item(|m| m.reading().1))
                                                .text_size(12.0)
                                                .tabular_nums(true)
                                                .text_color(move || c.get().fg_muted),
                                        )
                                        .child(div().flex_grow(1.0))
                                        .child(show(
                                            move || row.with_item(|m| m.kind != MeterKind::Network),
                                            move || {
                                                text_bound(move || {
                                                    format!("{}%", row.with_item(SandboxMeterData::percent))
                                                })
                                                .text_size(11.0)
                                                .tabular_nums(true)
                                                .text_color(move || c.get().fg_muted)
                                            },
                                        )),
                                )
                                .child(sparkline(c, m, move || data.with(|p| p.capacity), stopped, 264.0, 36.0))
                        },
                    ))
            };
            let compact_row = move || {
                div()
                    .named("sandbox-meters-compact")
                    .role(Role::List)
                    .aria_label(move || Some(format!("{} meters", data.with(|p| p.name.clone()))))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(16.0)
                    .height(32.0)
                    .padding_x(12.0)
                    .text_size(11.0)
                    .child(each(
                        move || data.with(|p| p.meters.clone()),
                        |m: &SandboxMeterData| m.kind,
                        move |row| {
                            let level = move || row.with_item(SandboxMeterData::level);
                            div()
                                .named("sandbox-meter")
                                .role(Role::ListItem)
                                .aria_label(move || Some(row.with_item(SandboxMeterData::sentence)))
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .text_color(move || match level() {
                                    MeterLevel::Fine => c.get().fg_muted,
                                    l => level_ink(c, l),
                                })
                                .child(dynamic_view(
                                    move || row.with_item(|m| m.kind),
                                    |k: &MeterKind| icon(k.glyph()).size(12.0).aria_hidden(true),
                                ))
                                .child(sparkline(
                                    c,
                                    move || row.with_item(Clone::clone),
                                    move || data.with(|p| p.capacity),
                                    move || false,
                                    80.0,
                                    14.0,
                                ))
                                .child(
                                    text_bound(move || {
                                        row.with_item(|m| {
                                            if m.kind == MeterKind::Network {
                                                m.reading().0
                                            } else {
                                                format!("{}%", m.percent())
                                            }
                                        })
                                    })
                                    .aria_hidden(true)
                                    .tabular_nums(true),
                                )
                        },
                    ))
            };
            let body = move || {
                show(
                    move || data.with(|p| p.error.is_some()),
                    move || {
                        div()
                            .named("sandbox-meters-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding(16.0)
                            .text_size(12.0)
                            .child(
                                icon(Icon::CircleAlert)
                                    .size(14.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                    },
                )
                .or_else(move || {
                    show(
                        move || state() == MetersState::Starting,
                        move || {
                            div()
                                .named("sandbox-meters-skeleton")
                                .aria_label("Starting")
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .children((0..4).map(move |_| {
                                    div()
                                        .width(pct(50.0))
                                        .padding(16.0)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(10.0)
                                        .child(bar(c, 64.0))
                                        .child(bar(c, 96.0))
                                        .child(
                                            shadcn::skeleton()
                                                .height(36.0)
                                                .radius(move || c.get().radius.sm)
                                                .background(move || c.get().fill),
                                        )
                                }))
                        },
                    )
                    .or_else(grid)
                })
            };
            let warning2 = warning;
            show(compact, move || {
                card(c, "sandbox-meters")
                    .radius(move || c.get().radius.lg)
                    .child(compact_row())
            })
            .or_else(move || {
                card(c, "sandbox-meters")
                    .role(Role::Group)
                    .aria_label(move || Some(format!("Sandbox {}", data.with(|p| p.name.clone()))))
                    .child(header())
                    .child(warning2())
                    .child(body())
            })
            .into_element()
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meter_reads_as_one_sentence_with_its_level_in_words() {
        let mem = SandboxMeterData::new(MeterKind::Memory, vec![7_000_000_000, 7_700_000_000], 8_000_000_000);
        assert_eq!(mem.sentence(), "Memory: 7.7 GB of 8.0 GB, 96%, at the limit");
        assert!(mem.warning().is_some());
        let cpu = SandboxMeterData::new(MeterKind::Cpu, vec![3_760], 4_000);
        assert_eq!(cpu.sentence(), "CPU: 3.8 of 4 cores, 94%, near the limit");
        assert!(cpu.warning().is_none(), "CPU slows down at its limit; nothing breaks");
        let pts = points(&[0, 50], 100, 4, 30.0, 20.0);
        assert_eq!(pts.len(), 2);
        assert!(
            (pts.last().map_or(0.0, |p| p.0) - 30.0).abs() < 0.01,
            "the line ends at the end edge"
        );
    }
}
