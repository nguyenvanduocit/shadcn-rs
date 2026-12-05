//! What the Observability elements share: the span of a trace ([`TraceSpan`], read by the waterfall, the span
//! detail and the trace graph) and its tree ([`span_rows`]), the step of a recorded run ([`RunStep`], read by the
//! scrubber, the replay and the diff) and its ticks ([`keyframes_from_steps`]), figures as the category prints them,
//! and the few pieces of chrome every panel uses (the panel, a segmented switch, a kind glyph, a tone).

use std::collections::{HashMap, HashSet};

use gui::prelude::*;
use gui::{Color, Div, FocusHandle, Icon, Key, NamedKey, Role, Toggled, div, icon, text, text_bound};

use crate::Json;
use crate::agents::format_count;
use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens};

// --- numbers -----------------------------------------------------------------------------------------------------

/// A count as a drawn length.
pub(crate) fn fl(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// A count as a figure.
pub(crate) fn fd(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A large count as a figure.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "chart geometry uses approximate counts"
)]
pub(crate) fn fd64(n: u64) -> f64 {
    n as f64
}

/// A figure as a drawn length.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a figure narrowed to a drawn length"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

/// A finite figure rounded down to a count (0 for what is not finite or below 0, saturating).
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "floored, finite and non-negative; the cast saturates"
)]
pub(crate) fn floor_count(x: f64) -> usize {
    if x.is_finite() && x > 0.0 {
        x.floor() as usize
    } else {
        0
    }
}

/// A finite figure rounded to a whole count (0 for what is not finite or below 0, saturating).
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded, finite and non-negative; the cast saturates"
)]
pub(crate) fn round_count(x: f64) -> u64 {
    if x.is_finite() && x > 0.0 { x.round() as u64 } else { 0 }
}

/// A time in milliseconds as a trace prints it, three figures at most: `92 ms`, `2.12 s`, `18.4 s`, `2 s`,
/// `4m 05s`.
#[must_use]
pub fn format_span_ms(ms: f64) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return "0 ms".to_owned();
    }
    if ms < 1_000.0 {
        return format!("{} ms", round_count(ms));
    }
    let s = ms / 1_000.0;
    if s < 60.0 {
        let text = if s < 10.0 { format!("{s:.2}") } else { format!("{s:.1}") };
        let text = if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text
        };
        return format!("{text} s");
    }
    let whole = round_count(s);
    format!("{}m {:02}s", whole / 60, whole % 60)
}

/// Dollars as a trace prints them: four decimals under a dollar, `<$0.0001` for less, two from a dollar up.
#[must_use]
pub fn format_usd(v: f64) -> String {
    if !v.is_finite() || v <= 0.0 {
        return "$0".to_owned();
    }
    if v < 0.0001 {
        "<$0.0001".to_owned()
    } else if v < 1.0 {
        format!("${v:.4}")
    } else {
        let cents = round_count(v * 100.0);
        format!("${}.{:02}", format_count(cents / 100), cents % 100)
    }
}

/// An ISO date (`2026-10-21`, a time after it ignored) as a short day: `Oct 21`. Anything else is kept as given.
#[must_use]
pub fn format_day(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let date = iso.get(..10).unwrap_or(iso);
    let mut parts = date.split('-');
    let (_, m, d) = (parts.next(), parts.next(), parts.next());
    let month = m
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| m.checked_sub(1))
        .and_then(|m| MONTHS.get(m));
    let day = d.and_then(|d| d.parse::<u32>().ok());
    match (month, day) {
        (Some(m), Some(d)) => format!("{m} {d}"),
        _ => iso.to_owned(),
    }
}

/// The days from 1970-01-01 to the ISO date `iso` (`2026-10-21`), or `None` when it is not one (Hinnant's civil
/// day count).
pub(crate) fn civil_days(iso: &str) -> Option<i64> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y.checked_sub(1)? } else { y };
    let era = y.checked_sub(if y >= 0 { 0 } else { 399 })?.checked_div(400)?;
    let yoe = y.checked_sub(era.checked_mul(400)?)?;
    let mp = if m > 2 { m.checked_sub(3)? } else { m.checked_add(9)? };
    let doy = mp
        .checked_mul(153)?
        .checked_add(2)?
        .checked_div(5)?
        .checked_add(d)?
        .checked_sub(1)?;
    let doe = yoe
        .checked_mul(365)?
        .checked_add(yoe.checked_div(4)?)?
        .checked_sub(yoe.checked_div(100)?)?
        .checked_add(doy)?;
    era.checked_mul(146_097)?.checked_add(doe)?.checked_sub(719_468)
}

/// The ISO date `days` after 1970-01-01 (Hinnant's civil date).
pub(crate) fn civil_date(days: i64) -> Option<String> {
    let z = days.checked_add(719_468)?;
    let era = z.checked_sub(if z >= 0 { 0 } else { 146_096 })?.checked_div(146_097)?;
    let doe = z.checked_sub(era.checked_mul(146_097)?)?;
    let yoe = doe
        .checked_sub(doe.checked_div(1_460)?)?
        .checked_add(doe.checked_div(36_524)?)?
        .checked_sub(doe.checked_div(146_096)?)?
        .checked_div(365)?;
    let y = yoe.checked_add(era.checked_mul(400)?)?;
    let doy = doe.checked_sub(
        yoe.checked_mul(365)?
            .checked_add(yoe.checked_div(4)?)?
            .checked_sub(yoe.checked_div(100)?)?,
    )?;
    let mp = doy.checked_mul(5)?.checked_add(2)?.checked_div(153)?;
    let d = doy
        .checked_sub(mp.checked_mul(153)?.checked_add(2)?.checked_div(5)?)?
        .checked_add(1)?;
    let m = if mp < 10 {
        mp.checked_add(3)?
    } else {
        mp.checked_sub(9)?
    };
    let y = if m <= 2 { y.checked_add(1)? } else { y };
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// The ISO date `n` days after `iso`.
pub(crate) fn add_days(iso: &str, n: i64) -> Option<String> {
    civil_date(civil_days(iso)?.checked_add(n)?)
}

/// Whole money in `currency` (`USD`, `EUR`, `GBP`, `JPY` take their symbol; another code follows the figure):
/// `$1,940`.
#[must_use]
pub fn format_money_whole(v: f64, currency: &str) -> String {
    let n = format_count(round_count(v.abs()));
    let sign = if v < -0.5 { "-" } else { "" };
    match currency.to_ascii_uppercase().as_str() {
        "USD" | "" => format!("{sign}${n}"),
        "EUR" => format!("{sign}\u{20ac}{n}"),
        "GBP" => format!("{sign}\u{a3}{n}"),
        "JPY" => format!("{sign}\u{a5}{n}"),
        other => format!("{sign}{n}\u{a0}{other}"),
    }
}

/// A percentage with two decimals, the decimal mark of `locale` (a comma for most of Europe): `99.94%`.
#[must_use]
pub fn format_uptime(percent: f64, locale: &str) -> String {
    let text = format!("{:.2}%", percent.clamp(0.0, 100.0));
    if comma_locale(locale) {
        text.replace('.', ",")
    } else {
        text
    }
}

/// Whether `locale` writes its decimal mark as a comma.
pub(crate) fn comma_locale(locale: &str) -> bool {
    let lang = locale.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    matches!(
        lang.as_str(),
        "de" | "fr" | "es" | "it" | "nl" | "pt" | "ru" | "pl" | "sv" | "da" | "nb" | "fi" | "cs" | "tr"
    )
}

// --- spans -------------------------------------------------------------------------------------------------------

/// What a span did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SpanKind {
    /// An agent run: recedes.
    Agent,
    /// A chain of steps: recedes.
    Chain,
    /// A model call: leads.
    Llm,
    /// A tool call: between.
    #[default]
    Tool,
    /// A search over documents.
    Retrieval,
    /// An embedding.
    Embedding,
    /// A guardrail check.
    Guardrail,
}

impl SpanKind {
    /// The kind in words: "Model call".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Chain => "Chain",
            Self::Llm => "Model call",
            Self::Tool => "Tool",
            Self::Retrieval => "Retrieval",
            Self::Embedding => "Embedding",
            Self::Guardrail => "Guardrail",
        }
    }

    /// Its glyph.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Agent => Icon::Bot,
            Self::Chain => Icon::Link2,
            Self::Llm => Icon::Sparkles,
            Self::Tool => crate::icons::wrench(),
            Self::Retrieval => Icon::FileSearch,
            Self::Embedding => Icon::Braces,
            Self::Guardrail => Icon::ShieldAlert,
        }
    }

    /// How loud its bar is: agents and chains recede, model calls lead, the rest sit between.
    pub(crate) const fn weight(self) -> f32 {
        match self {
            Self::Agent | Self::Chain => 0.3,
            Self::Llm => 0.9,
            _ => 0.55,
        }
    }
}

/// How a span ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SpanStatus {
    /// Finished.
    #[default]
    Ok,
    /// Failed: red.
    Error,
    /// Still running: blue.
    Running,
}

impl SpanStatus {
    /// The status in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => "Done",
            Self::Error => "Failed",
            Self::Running => "Running",
        }
    }
}

/// Tokens a span read and wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct SpanTokens {
    /// Read.
    pub input: u64,
    /// Written.
    pub output: u64,
}

impl SpanTokens {
    /// `input` read and `output` written.
    #[must_use]
    pub const fn new(input: u64, output: u64) -> Self {
        Self { input, output }
    }

    /// Both together.
    #[must_use]
    pub const fn total(self) -> u64 {
        self.input.saturating_add(self.output)
    }
}

/// Something that happened inside a span.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanEvent {
    /// Milliseconds from the trace start.
    pub at_ms: f64,
    /// What happened.
    pub name: String,
    /// Its detail.
    pub detail: Option<String>,
}

impl SpanEvent {
    /// `name` at `at_ms`.
    #[must_use]
    pub fn new(at_ms: f64, name: impl Into<String>) -> Self {
        Self {
            at_ms,
            name: name.into(),
            detail: None,
        }
    }
}

/// A score a judge or a check gave a span, from 0 to 1.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanScore {
    /// What was scored.
    pub name: String,
    /// The score, 0 to 1.
    pub value: f64,
    /// The pass mark; with it the score passes or fails.
    pub threshold: Option<f64>,
    /// Why.
    pub comment: Option<String>,
}

impl SpanScore {
    /// `name` scored `value`.
    #[must_use]
    pub fn new(name: impl Into<String>, value: f64) -> Self {
        Self {
            name: name.into(),
            value,
            threshold: None,
            comment: None,
        }
    }

    /// Whether it passed its mark (`None` without one).
    #[must_use]
    pub fn passed(&self) -> Option<bool> {
        self.threshold.map(|t| self.value >= t)
    }
}

/// Why a span failed.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanError {
    /// The message.
    pub message: String,
    /// The stack, as text.
    pub stack: Option<String>,
}

/// The HTTP request a span made, for Copy as cURL.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanRequest {
    /// `POST`.
    pub method: String,
    /// The URL.
    pub url: String,
    /// Headers, in order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Option<String>,
}

/// One span of a trace.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TraceSpan {
    /// Its id.
    pub id: String,
    /// Its parent's id; a missing parent makes it a root.
    pub parent_id: Option<String>,
    /// Its name.
    pub name: String,
    /// What it did.
    pub kind: SpanKind,
    /// How it ended.
    pub status: SpanStatus,
    /// Milliseconds from the trace start.
    pub start_ms: f64,
    /// How long it took; `None` while it runs.
    pub duration_ms: Option<f64>,
    /// The model a model call used.
    pub model: Option<String>,
    /// Tokens read and written.
    pub tokens: Option<SpanTokens>,
    /// What it cost in dollars.
    pub cost_usd: Option<f64>,
    /// What it was given.
    pub input: Option<Json>,
    /// What it gave back.
    pub output: Option<Json>,
    /// Anything else.
    pub metadata: Option<Json>,
    /// What happened inside.
    pub events: Vec<SpanEvent>,
    /// Its scores.
    pub scores: Vec<SpanScore>,
    /// Why it failed.
    pub error: Option<SpanError>,
    /// The request it made.
    pub request: Option<SpanRequest>,
}

impl TraceSpan {
    setters!(
        parent_id: Option<String>,
        status: SpanStatus,
        duration_ms: Option<f64>,
        model: Option<String>,
        tokens: Option<SpanTokens>,
        cost_usd: Option<f64>,
        input: Option<Json>,
        output: Option<Json>,
        metadata: Option<Json>,
        events: Vec<SpanEvent>,
        scores: Vec<SpanScore>,
        error: Option<SpanError>,
        request: Option<SpanRequest>,
    );

    /// A span `id` named `name` of `kind`, starting `start_ms` into the trace and taking `duration_ms`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: SpanKind,
        start_ms: f64,
        duration_ms: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            start_ms,
            duration_ms: Some(duration_ms),
            ..Self::default()
        }
    }

    /// Under `parent`.
    #[must_use]
    pub fn under(mut self, parent: impl Into<String>) -> Self {
        self.parent_id = Some(parent.into());
        self
    }

    /// Where it ends, a running one at `now_ms` (or its start when no clock is given).
    #[must_use]
    pub fn end_ms(&self, now_ms: Option<f64>) -> f64 {
        match self.duration_ms {
            Some(d) => self.start_ms + d.max(0.0),
            None => now_ms.map_or(self.start_ms, |n| n.max(self.start_ms)),
        }
    }
}

/// A span placed in its tree: where it sits and what its subtree adds up to.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanRow {
    /// The span's index in the list given.
    pub index: usize,
    /// Its id.
    pub id: String,
    /// Its depth, roots at 0.
    pub depth: usize,
    /// Its parent's id as placed (`None` for a root, a missing parent included).
    pub parent: Option<String>,
    /// Whether it has children.
    pub has_children: bool,
    /// Its place among its siblings, from 1.
    pub position: usize,
    /// How many siblings it has, itself included.
    pub siblings: usize,
    /// Its tokens, or its subtree's when it has none of its own.
    pub tokens: Option<u64>,
    /// Its cost, or its subtree's when it has none of its own.
    pub cost: Option<f64>,
    /// Whether the tokens and cost are its subtree's (shown lighter).
    pub rolled_up: bool,
}

/// The spans as a tree in reading order: children after their parent, siblings by start. A span whose parent is
/// missing is a root; a parent chain that loops is cut where it would loop, so every span shows once.
#[must_use]
pub fn span_rows(spans: &[TraceSpan]) -> Vec<SpanRow> {
    let ids: HashSet<&str> = spans.iter().map(|s| s.id.as_str()).collect();
    let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    for (i, s) in spans.iter().enumerate() {
        let parent = s
            .parent_id
            .as_deref()
            .filter(|p| ids.contains(p) && *p != s.id.as_str());
        children.entry(parent).or_default().push(i);
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| {
            let (sa, sb) = (spans.get(*a), spans.get(*b));
            let start = |s: Option<&TraceSpan>| s.map_or(0.0, |s| s.start_ms);
            start(sa).total_cmp(&start(sb)).then(a.cmp(b))
        });
    }
    let mut out = Vec::with_capacity(spans.len());
    let mut seen = vec![false; spans.len()];
    let mut stack: Vec<(usize, usize, Option<String>, usize, usize)> = Vec::new();
    let push_children = |stack: &mut Vec<_>, key: Option<&str>, depth: usize, parent: Option<String>| {
        if let Some(list) = children.get(&key) {
            let n = list.len();
            for (k, i) in list.iter().enumerate().rev() {
                stack.push((*i, depth, parent.clone(), k.saturating_add(1), n));
            }
        }
    };
    push_children(&mut stack, None, 0, None);
    // Spans only reachable through a loop of parents: each becomes a root, in list order.
    let mut next_orphan = 0_usize;
    loop {
        let Some((i, depth, parent, position, siblings)) = stack.pop() else {
            match (next_orphan..spans.len()).find(|i| !seen.get(*i).copied().unwrap_or(true)) {
                Some(i) => {
                    next_orphan = i.saturating_add(1);
                    stack.push((i, 0, None, 1, 1));
                    continue;
                }
                None => break,
            }
        };
        if seen.get(i).copied().unwrap_or(true) {
            continue;
        }
        if let Some(flag) = seen.get_mut(i) {
            *flag = true;
        }
        let Some(span) = spans.get(i) else { continue };
        let has_children = children
            .get(&Some(span.id.as_str()))
            .is_some_and(|l| l.iter().any(|c| !seen.get(*c).copied().unwrap_or(true)));
        out.push(SpanRow {
            index: i,
            id: span.id.clone(),
            depth,
            parent: parent.clone(),
            has_children,
            position,
            siblings,
            tokens: span.tokens.map(SpanTokens::total),
            cost: span.cost_usd,
            rolled_up: false,
        });
        push_children(
            &mut stack,
            Some(span.id.as_str()),
            depth.saturating_add(1),
            Some(span.id.clone()),
        );
    }
    roll_up(&mut out);
    out
}

/// Give a parent without its own tokens or cost the sums of its subtree.
fn roll_up(rows: &mut [SpanRow]) {
    // Rows are in reading order, so a subtree is the run after its root with a greater depth: walk from the end and
    // keep the sums each depth has gathered.
    let mut sums: Vec<(u64, f64, bool, bool)> = Vec::new();
    for row in rows.iter_mut().rev() {
        let d = row.depth;
        let below = if sums.len() > d.saturating_add(1) {
            let mut acc = (0_u64, 0.0_f64, false, false);
            for s in sums.drain(d.saturating_add(1)..) {
                acc.0 = acc.0.saturating_add(s.0);
                acc.1 += s.1;
                acc.2 |= s.2;
                acc.3 |= s.3;
            }
            acc
        } else {
            (0, 0.0, false, false)
        };
        if row.has_children {
            if row.tokens.is_none() && below.2 {
                row.tokens = Some(below.0);
                row.rolled_up = true;
            }
            if row.cost.is_none() && below.3 {
                row.cost = Some(below.1);
                row.rolled_up = true;
            }
        }
        while sums.len() <= d {
            sums.push((0, 0.0, false, false));
        }
        if let Some(s) = sums.get_mut(d) {
            s.0 = s.0.saturating_add(row.tokens.unwrap_or(0));
            s.1 += row.cost.unwrap_or(0.0);
            s.2 |= row.tokens.is_some();
            s.3 |= row.cost.is_some();
        }
    }
}

// --- run steps ---------------------------------------------------------------------------------------------------

/// What a recorded step was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunStepKind {
    /// The user's message.
    Input,
    /// The model thinking.
    Reasoning,
    /// A tool call.
    #[default]
    Tool,
    /// Waiting for someone to approve.
    Approval,
    /// The answer.
    Answer,
    /// A failure.
    Error,
}

impl RunStepKind {
    /// The kind in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Reasoning => "Reasoning",
            Self::Tool => "Tool call",
            Self::Approval => "Approval",
            Self::Answer => "Answer",
            Self::Error => "Error",
        }
    }

    /// Its glyph.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Input => Icon::User,
            Self::Reasoning => Icon::Brain,
            Self::Tool => crate::icons::wrench(),
            Self::Approval => crate::icons::hand(),
            Self::Answer => Icon::Sparkles,
            Self::Error => Icon::CircleX,
        }
    }
}

/// How a recorded step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunStepStatus {
    /// Finished.
    #[default]
    Ok,
    /// Failed.
    Error,
}

/// One step of a recorded run.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RunStep {
    /// Its id.
    pub id: String,
    /// What it was.
    pub kind: RunStepKind,
    /// When it started, ms into the run.
    pub at_ms: f64,
    /// How long it took.
    pub duration_ms: f64,
    /// Its title (`search_logs`).
    pub title: String,
    /// A detail (`service=checkout`), or who approved an approval.
    pub detail: Option<String>,
    /// What it was given.
    pub input: Option<String>,
    /// What it gave back.
    pub output: Option<String>,
    /// Tokens it used.
    pub tokens: Option<u64>,
    /// What it cost in dollars.
    pub cost_usd: Option<f64>,
    /// How it ended.
    pub status: RunStepStatus,
}

impl RunStep {
    setters!(
        detail: Option<String>,
        input: Option<String>,
        output: Option<String>,
        tokens: Option<u64>,
        cost_usd: Option<f64>,
        status: RunStepStatus,
    );

    /// A step `id` of `kind` titled `title`, from `at_ms` for `duration_ms`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        kind: RunStepKind,
        title: impl Into<String>,
        at_ms: f64,
        duration_ms: f64,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            at_ms,
            duration_ms,
            title: title.into(),
            ..Self::default()
        }
    }

    /// Where it ends.
    #[must_use]
    pub fn end_ms(&self) -> f64 {
        self.at_ms + self.duration_ms.max(0.0)
    }

    /// Whether it failed (an error step, or a step that ended in error).
    #[must_use]
    pub fn failed(&self) -> bool {
        self.kind == RunStepKind::Error || self.status == RunStepStatus::Error
    }
}

/// What a tick marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum KeyframeKind {
    /// A tool call: a line.
    #[default]
    Tool,
    /// An approval: an amber diamond.
    Approval,
    /// An error: a red dot.
    Error,
}

impl KeyframeKind {
    /// The kind in words, plural for the legend: "tool calls".
    #[must_use]
    pub const fn plural(self) -> &'static str {
        match self {
            Self::Tool => "tool calls",
            Self::Approval => "approvals",
            Self::Error => "errors",
        }
    }

    /// One of them: "tool call".
    #[must_use]
    pub const fn singular(self) -> &'static str {
        match self {
            Self::Tool => "tool call",
            Self::Approval => "approval",
            Self::Error => "error",
        }
    }
}

/// A tick on a run's timeline.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RunKeyframe {
    /// Its id.
    pub id: String,
    /// Where, ms into the run.
    pub at_ms: f64,
    /// What it marks.
    pub kind: KeyframeKind,
    /// What it says.
    pub label: String,
}

impl RunKeyframe {
    /// A tick `id` of `kind` at `at_ms`.
    #[must_use]
    pub fn new(id: impl Into<String>, at_ms: f64, kind: KeyframeKind, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            at_ms,
            kind,
            label: label.into(),
        }
    }
}

/// The ticks of a run: one per tool call, approval and failure, at the step's start, in time order.
#[must_use]
pub fn keyframes_from_steps(steps: &[RunStep]) -> Vec<RunKeyframe> {
    let mut out: Vec<RunKeyframe> = steps
        .iter()
        .filter_map(|s| {
            let kind = if s.failed() {
                KeyframeKind::Error
            } else {
                match s.kind {
                    RunStepKind::Tool => KeyframeKind::Tool,
                    RunStepKind::Approval => KeyframeKind::Approval,
                    _ => return None,
                }
            };
            Some(RunKeyframe::new(s.id.clone(), s.at_ms, kind, s.title.clone()))
        })
        .collect();
    out.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
    out
}

/// The step under `at_ms`: the last one started by then.
#[must_use]
pub fn step_at(steps: &[RunStep], at_ms: f64) -> Option<usize> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, s)| s.at_ms <= at_ms)
        .max_by(|a, b| a.1.at_ms.total_cmp(&b.1.at_ms).then(a.0.cmp(&b.0)))
        .map(|(i, _)| i)
}

// --- drawn lines -------------------------------------------------------------------------------------------------

/// One mark of a [`Sketch`]. Points are fractions of the drawn box (0 to 1 across and down) when the sketch is
/// relative, pixels from its corner when it is not.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    /// A polyline, solid or dashed (`dash` on and off lengths in pixels).
    Line {
        pts: Vec<(f32, f32)>,
        color: Color,
        width: f32,
        dash: Option<(f32, f32)>,
    },
    /// A filled polygon.
    Fill { pts: Vec<(f32, f32)>, color: Color },
    /// A cubic curve from `from` to `to` through the two controls.
    Curve {
        from: (f32, f32),
        c1: (f32, f32),
        c2: (f32, f32),
        to: (f32, f32),
        color: Color,
        width: f32,
        dash: Option<(f32, f32)>,
    },
    /// A filled circle.
    Dot { at: (f32, f32), r: f32, color: Color },
}

/// Lines, curves and fills drawn into a node's box: edges of a graph, bands of an area chart, a dashed target.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Sketch {
    pub(crate) marks: Vec<Mark>,
    /// Points are fractions of the box.
    pub(crate) relative: bool,
}

impl Sketch {
    fn at(&self, area: gui::Bounds, p: (f32, f32)) -> (f32, f32) {
        if self.relative {
            (p.0 * area.width, p.1 * area.height)
        } else {
            p
        }
    }

    fn stroke(
        path: gui::PathBuilder,
        color: Color,
        width: f32,
        dash: Option<(f32, f32)>,
    ) -> (gui::Path, gui::PathStyle) {
        let built = path.build();
        let path = match dash {
            Some((on, off)) => built.dashed(&gui::Dash::default().array(vec![on, off])),
            None => built,
        };
        (
            path,
            gui::PathStyle::stroke(gui::scene::Gradient::Solid(color), gui::Stroke::round(width)),
        )
    }
}

impl gui::chunk::Picture for Sketch {
    fn draw(&self, area: gui::Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        let origin = (area.x, area.y);
        for m in &self.marks {
            let (path, style) = match m {
                Mark::Line {
                    pts,
                    color,
                    width,
                    dash,
                } => {
                    let mut it = pts.iter().map(|p| self.at(area, *p));
                    let Some(first) = it.next() else { continue };
                    let b = it.fold(gui::Path::builder().move_to(first.0, first.1), |b, p| {
                        b.line_to(p.0, p.1)
                    });
                    Self::stroke(b, *color, *width, *dash)
                }
                Mark::Fill { pts, color } => {
                    let mut it = pts.iter().map(|p| self.at(area, *p));
                    let Some(first) = it.next() else { continue };
                    let b = it.fold(gui::Path::builder().move_to(first.0, first.1), |b, p| {
                        b.line_to(p.0, p.1)
                    });
                    (
                        b.close().build(),
                        gui::PathStyle::fill(gui::scene::Gradient::Solid(*color)),
                    )
                }
                Mark::Curve {
                    from,
                    c1,
                    c2,
                    to,
                    color,
                    width,
                    dash,
                } => {
                    let (f, a, b, t) = (
                        self.at(area, *from),
                        self.at(area, *c1),
                        self.at(area, *c2),
                        self.at(area, *to),
                    );
                    let p = gui::Path::builder()
                        .move_to(f.0, f.1)
                        .cubic_to(a.0, a.1, b.0, b.1, t.0, t.1);
                    Self::stroke(p, *color, *width, *dash)
                }
                Mark::Dot { at, r, color } => {
                    let p = self.at(area, *at);
                    (
                        gui::Path::circle(p.0, p.1, *r).build(),
                        gui::PathStyle::fill(gui::scene::Gradient::Solid(*color)),
                    )
                }
            };
            out.push(gui::scene::Item::Path { origin, path, style });
        }
    }
}

/// A node drawing what `make` sketches, filling its parent, hidden from readers and from the pointer.
pub(crate) fn sketch(make: impl Fn() -> Sketch + 'static) -> gui::Drawn {
    gui::drawing(move || gui::chunk::Drawing::new(make()))
        .position(Position::Absolute)
        .inset(0.0)
        .aria_hidden(true)
        .pass_through()
}

// --- chrome ------------------------------------------------------------------------------------------------------

/// A tone a status takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(crate) enum Tone {
    /// No judgement.
    #[default]
    Neutral,
    /// Good: green.
    Good,
    /// Watch: amber.
    Warn,
    /// Bad: red.
    Bad,
    /// Active or new: blue.
    Info,
}

/// The colour of `tone`.
pub(crate) fn tone_color(t: &ChatcnTokens, tone: Tone) -> Color {
    match tone {
        Tone::Neutral => t.fg_muted,
        Tone::Good => t.status.green.fg,
        Tone::Warn => t.status.amber.fg,
        Tone::Bad => t.status.red.fg,
        Tone::Info => t.status.blue.fg,
    }
}

/// The panel every element sits in: a card with a hairline and the large radius.
pub(crate) fn panel(c: ChatcnHandle, name: &'static str) -> Div {
    div()
        .named(name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .text_size(13.0)
        .overflow(Overflow::Hidden)
}

/// A row of children with `gap`.
pub(crate) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(gap)
        .min_width(0.0)
}

/// A column of children with `gap`.
pub(crate) fn col(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
        .min_width(0.0)
}

/// Quiet small text.
pub(crate) fn quiet(c: ChatcnHandle, words: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(words).text_size(12.0).text_color(move || c.get().fg_muted)
}

/// A glyph `size` px square, hidden from the reader.
pub(crate) fn glyph(g: Icon, size: f32) -> Div {
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(size)
        .icon_size(size)
        .child(icon(g))
}

/// A segmented switch named `name` (a radio group labelled `label`): one option per `(label, value)`, the one
/// `current()` gives raised; picking calls `pick`. Arrow keys move the choice, as a radio group does.
pub(crate) fn segmented<T: Copy + PartialEq + 'static>(
    c: ChatcnHandle,
    name: &'static str,
    label: &'static str,
    options: Vec<(&'static str, T)>,
    current: impl Fn() -> T + Copy + 'static,
    pick: impl Fn(T) + Copy + 'static,
) -> Div {
    segmented_with_input(c, name, label, options, current, move |value, _| pick(value))
}

/// Also report whether the choice came from a pointer.
pub(crate) fn segmented_with_input<T: Copy + PartialEq + 'static>(
    c: ChatcnHandle,
    name: &'static str,
    label: &'static str,
    options: Vec<(&'static str, T)>,
    current: impl Fn() -> T + Copy + 'static,
    pick: impl Fn(T, bool) + Copy + 'static,
) -> Div {
    let values: Vec<T> = options.iter().map(|(_, v)| *v).collect();
    let handles: std::rc::Rc<Vec<FocusHandle>> = std::rc::Rc::new(options.iter().map(|_| FocusHandle::new()).collect());
    let n = options.len();
    let mut group = div()
        .named(name)
        .role(Role::RadioGroup)
        .aria_label(label)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .flex_shrink(0.0);
    for (k, (words, value)) in options.into_iter().enumerate() {
        let values = values.clone();
        let handles = handles.clone();
        let handle = handles.get(k).copied().unwrap_or_default();
        let i = Interaction::new();
        let on = move || current() == value;
        group = group.child(
            div()
                .named("segmented-option")
                .interaction(i)
                .role(Role::RadioButton)
                .aria_label(words)
                .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .aria_pos_in_set(k.saturating_add(1), n)
                .track_focus(handle)
                .tab_stop(on)
                .height(24.0)
                .padding_x(9.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(move || c.get().radius.sm)
                .text_size(12.0)
                .font_weight(500)
                .cursor(Cursor::Pointer)
                .text_color(move || {
                    if on() || i.hovered() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .background(move || on().then(|| c.get().card))
                .border(1.0)
                .border_color(move || if on() { c.get().border } else { Color::TRANSPARENT })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| pick(value, true))
                .on_key_down(move |ev| {
                    let step: isize = match ev.key {
                        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => 1,
                        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => -1,
                        Key::Named(NamedKey::Enter | NamedKey::Space) => {
                            pick(value, false);
                            return true;
                        }
                        _ => return false,
                    };
                    let len = isize::try_from(values.len()).unwrap_or(1).max(1);
                    let at = isize::try_from(k).unwrap_or(0).saturating_add(step).rem_euclid(len);
                    let at = usize::try_from(at).unwrap_or(0);
                    if let Some(v) = values.get(at) {
                        pick(*v, false);
                    }
                    if let Some(h) = handles.get(at) {
                        h.focus();
                    }
                    true
                })
                .child(text(words)),
        );
    }
    group
}

/// A small tinted pill holding `words` in `tone`.
pub(crate) fn pill(
    c: ChatcnHandle,
    tone: impl Fn() -> Tone + Copy + 'static,
    words: impl Fn() -> String + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .height(20.0)
        .padding_x(7.0)
        .radius(999.0)
        .text_size(11.0)
        .font_weight(500)
        .tabular_nums(true)
        .flex_shrink(0.0)
        .text_color(move || tone_color(&c.get(), tone()))
        .background(move || tone_color(&c.get(), tone()).opacity(0.12))
        .child(text_bound(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_money_read_as_a_trace_prints_them() {
        assert_eq!(format_span_ms(92.0), "92 ms");
        assert_eq!(format_span_ms(2_120.0), "2.12 s");
        assert_eq!(format_span_ms(2_000.0), "2 s");
        assert_eq!(format_span_ms(18_400.0), "18.4 s");
        assert_eq!(format_span_ms(245_000.0), "4m 05s");
        assert_eq!(format_usd(0.0767), "$0.0767");
        assert_eq!(format_usd(0.000_02), "<$0.0001");
        assert_eq!(format_usd(1_204.5), "$1,204.50");
    }

    #[test]
    fn spans_nest_by_parent_and_a_missing_parent_makes_a_root() {
        let spans = vec![
            TraceSpan::new("a", "run", SpanKind::Agent, 0.0, 100.0),
            TraceSpan::new("c", "late", SpanKind::Tool, 50.0, 10.0)
                .under("a")
                .tokens(Some(SpanTokens::new(5, 5))),
            TraceSpan::new("b", "early", SpanKind::Llm, 10.0, 10.0)
                .under("a")
                .tokens(Some(SpanTokens::new(10, 2)))
                .cost_usd(Some(0.5)),
            TraceSpan::new("o", "orphan", SpanKind::Tool, 5.0, 1.0).under("gone"),
            TraceSpan::new("x", "loop1", SpanKind::Tool, 1.0, 1.0).under("y"),
            TraceSpan::new("y", "loop2", SpanKind::Tool, 1.0, 1.0).under("x"),
        ];
        let rows = span_rows(&spans);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids.len(), 6, "every span shows once: {ids:?}");
        assert_eq!(&ids[..4], &["a", "b", "c", "o"]);
        assert_eq!(rows[1].depth, 1);
        assert_eq!((rows[1].position, rows[1].siblings), (1, 2));
        assert_eq!(rows[0].tokens, Some(22));
        assert_eq!(rows[0].cost, Some(0.5));
        assert!(rows[0].rolled_up && !rows[1].rolled_up);
        assert_eq!(rows[3].depth, 0, "a missing parent is a root");
    }

    #[test]
    fn ticks_come_from_tool_calls_approvals_and_failures() {
        let steps = vec![
            RunStep::new("1", RunStepKind::Input, "ask", 0.0, 10.0),
            RunStep::new("2", RunStepKind::Tool, "search", 100.0, 10.0),
            RunStep::new("3", RunStepKind::Tool, "fetch", 50.0, 10.0).status(RunStepStatus::Error),
            RunStep::new("4", RunStepKind::Approval, "ok?", 200.0, 10.0),
        ];
        let k = keyframes_from_steps(&steps);
        let kinds: Vec<KeyframeKind> = k.iter().map(|k| k.kind).collect();
        assert_eq!(kinds, [KeyframeKind::Error, KeyframeKind::Tool, KeyframeKind::Approval]);
        assert_eq!(step_at(&steps, 120.0), Some(1));
        assert_eq!(step_at(&steps, 60.0), Some(2));
    }
}
