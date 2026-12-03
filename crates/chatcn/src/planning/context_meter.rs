//! Context meter: how full the context window is, as a ring or a bar, with a breakdown on click and a warning before
//! compaction. Under the warning line the fill is a muted gray; past it, amber; past 95 % red, with a red tag on the
//! label. Counts read "98.4k" on the trigger and "61 000" in the breakdown (tabular figures, thin-space grouping).
//!
//! The trigger's name starts with what it shows, then what it measures: "49%, context window used: 98.4k of 200k
//! tokens". The breakdown is a definition list; each source has its own hue beside its name, never shade alone. The
//! fill moves over 280 ms when usage changes (snapped under reduced motion).
//!
//! [`context_compaction_divider`] marks the place in a transcript where older messages were summarized.

use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Color, Div, Icon, Role, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::motion;
use crate::primitives::popover::{popover, popover_title};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The fill's time, seconds.
const FILL: f32 = 0.28;

/// Ring for corners, bar for status lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ContextMeterVariant {
    /// A small ring that fills like a pie.
    #[default]
    Ring,
    /// A thin bar split by source.
    Bar,
}

/// One source of tokens.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ContextSegment {
    /// Its name ("Messages").
    pub label: String,
    /// Its tokens.
    pub tokens: u64,
}

impl ContextSegment {
    /// `tokens` from `label`.
    #[must_use]
    pub fn new(label: impl Into<String>, tokens: u64) -> Self {
        Self {
            label: label.into(),
            tokens,
        }
    }

    /// The usual four: system, tools, messages and files.
    #[must_use]
    pub fn breakdown(system: u64, tools: u64, messages: u64, files: u64) -> Vec<Self> {
        vec![
            Self::new("System", system),
            Self::new("Tools", tools),
            Self::new("Messages", messages),
            Self::new("Files", files),
        ]
    }
}

/// A compaction that just happened.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Compacted {
    /// How many tokens it freed.
    pub freed_tokens: Option<u64>,
    /// A note on what was summarized.
    pub note: Option<String>,
}

impl Compacted {
    setters!(freed_tokens: Option<u64>, note: Option<String>);
}

/// What a context meter shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ContextMeterProps {
    /// The window's size in tokens.
    pub limit: u64,
    /// Tokens used; the breakdown's sum when `None`.
    pub used: Option<u64>,
    /// Up to four sources; the rest of the window is free space.
    pub breakdown: Vec<ContextSegment>,
    /// Ring or bar.
    pub variant: ContextMeterVariant,
    /// Where the warning starts, a fraction of the window (0.8).
    pub warn_at: f32,
    /// Shows "Compacted".
    pub compacted: Option<Compacted>,
    /// Adds Compact now to the warning.
    pub on_compact: Option<Callback<()>>,
    /// The model, in mono in the breakdown.
    pub model: Option<String>,
    /// The percentage beside the ring.
    pub show_label: bool,
}

impl Default for ContextMeterProps {
    fn default() -> Self {
        Self {
            limit: 200_000,
            used: None,
            breakdown: Vec::new(),
            variant: ContextMeterVariant::Ring,
            warn_at: 0.8,
            compacted: None,
            on_compact: None,
            model: None,
            show_label: true,
        }
    }
}

/// How full, as the meter colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Calm,
    Warn,
    Full,
}

impl ContextMeterProps {
    setters!(
        limit: u64,
        used: Option<u64>,
        breakdown: Vec<ContextSegment>,
        variant: ContextMeterVariant,
        warn_at: f32,
        compacted: Option<Compacted>,
        model: Option<String>,
        show_label: bool,
    );

    /// A window of `limit` tokens split as `breakdown`.
    #[must_use]
    pub fn new(limit: u64, breakdown: Vec<ContextSegment>) -> Self {
        Self {
            limit,
            breakdown,
            ..Self::default()
        }
    }

    /// Set [`on_compact`](Self::on_compact).
    #[must_use]
    pub fn on_compact(mut self, f: impl Fn() + 'static) -> Self {
        self.on_compact = Some(Callback::new(move |()| f()));
        self
    }

    /// Tokens used.
    #[must_use]
    pub fn used_tokens(&self) -> u64 {
        self.used
            .unwrap_or_else(|| self.breakdown.iter().map(|s| s.tokens).sum())
    }

    /// How full, `0.0..=1.0`.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.limit == 0 {
            return 0.0;
        }
        let basis = self
            .used_tokens()
            .min(self.limit)
            .saturating_mul(10_000)
            .checked_div(self.limit)
            .unwrap_or(0);
        f32::from(u16::try_from(basis).unwrap_or(10_000)) / 10_000.0
    }

    /// Whole percent.
    #[must_use]
    pub fn percent(&self) -> u64 {
        self.used_tokens()
            .min(self.limit)
            .saturating_mul(100)
            .checked_div(self.limit)
            .unwrap_or(0)
    }

    fn level(&self) -> Level {
        let f = self.fraction();
        if f > 0.95 {
            Level::Full
        } else if f >= self.warn_at {
            Level::Warn
        } else {
            Level::Calm
        }
    }

    /// The trigger's accessible name.
    #[must_use]
    pub fn spoken(&self) -> String {
        let mut s = format!(
            "{}%, context window used: {} of {} tokens",
            self.percent(),
            compact(self.used_tokens()),
            compact(self.limit)
        );
        if self.compacted.is_some() {
            s.push_str(". Context compacted");
        }
        s
    }
}

/// `98400` as "98.4k", `200000` as "200k", `1200000` as "1.2M".
#[must_use]
pub fn compact(n: u64) -> String {
    let one = |tenths: u64, unit: &str| {
        if tenths.is_multiple_of(10) {
            format!("{}{unit}", tenths / 10)
        } else {
            format!("{}.{}{unit}", tenths / 10, tenths % 10)
        }
    };
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        one(n / 100, "k")
    } else {
        one(n / 100_000, "M")
    }
}

/// `61000` as "61 000", grouped by thin spaces.
#[must_use]
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && len.saturating_sub(i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(ch);
    }
    out
}

/// The fill's colour at `level`.
fn fill(c: ChatcnHandle, level: Level) -> Color {
    let t = c.get();
    match level {
        Level::Calm => t.fg_subtle,
        Level::Warn => t.status.amber.fg,
        Level::Full => t.status.red.fg,
    }
}

/// The hue of the source at `at`.
fn hue(c: ChatcnHandle, at: usize) -> Color {
    // The status hues, not the chart roles: a neutral theme's chart roles are shades of gray, and a source must be
    // told by its hue.
    let s = c.get().status;
    match at % 4 {
        0 => s.purple.fg,
        1 => s.blue.fg,
        2 => s.green.fg,
        _ => s.amber.fg,
    }
}

/// A context meter showing `props` (a value, or a closure). A leaf: the popover is shadcn's.
#[must_use]
pub fn context_meter<M>(props: impl IntoValue<ContextMeterProps, M>) -> gui::Element {
    let c = use_chatcn();
    let props: Value<ContextMeterProps> = props.into_value();
    let p = std::rc::Rc::new(props);
    let read = move || crate::read(&p);
    let r = read.clone();
    let i = Interaction::new();
    let level = {
        let r = read.clone();
        move || r().level()
    };
    let (rl, rlabel, rcomp, rbar, rspoken) = (read.clone(), read.clone(), read.clone(), read.clone(), read.clone());
    let label_level = level.clone();
    let trigger = div()
        .named("context-meter")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(rspoken().spoken()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(24.0)
        .padding_x(4.0)
        .radius(move || c.get().radius.sm)
        .cursor(Cursor::Pointer)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_size(12.0)
        .tabular_nums(true)
        .child(
            show(move || rbar().variant == ContextMeterVariant::Ring, {
                let r = r.clone();
                move || ring(c, r.clone(), level.clone())
            })
            .or_else(move || bar(c, r.clone())),
        )
        .child(show(
            move || rl().show_label,
            move || {
                let (rlabel, label_level) = (rlabel.clone(), label_level.clone());
                let tag = label_level.clone();
                let tag2 = label_level.clone();
                text_bound(move || {
                    let p = rlabel();
                    match p.variant {
                        ContextMeterVariant::Ring => format!("{}%", p.percent()),
                        ContextMeterVariant::Bar => format!("{} / {}", compact(p.used_tokens()), compact(p.limit)),
                    }
                })
                .named("context-meter-label")
                .text_color(move || {
                    let t = c.get();
                    match label_level() {
                        Level::Calm => t.fg_muted,
                        Level::Warn => t.fg,
                        Level::Full => t.status.red.fg,
                    }
                })
                .padding_x(move || if tag() == Level::Full { 4.0 } else { 0.0 })
                .radius(move || c.get().radius.xs)
                .background(move || (tag2() == Level::Full).then(|| c.get().status.red.bg))
            },
        ))
        .child(show(
            move || rcomp().compacted.is_some(),
            move || {
                text("Compacted")
                    .named("context-meter-compacted")
                    .text_color(move || c.get().fg_muted)
            },
        ));
    popover(trigger, move |panel| {
        panel.padding(12.0).width(260.0).child(breakdown(c, read))
    })
    .into_element()
}

/// The ring: a hairline circle and a pie inside it, drawn as two half discs turned in two clipped halves, so the
/// fill is a rotation and moves over 280 ms.
fn ring(
    c: ChatcnHandle,
    read: impl Fn() -> ContextMeterProps + Clone + 'static,
    level: impl Fn() -> Level + Clone + 'static,
) -> Div {
    const SIDE: f32 = 16.0;
    const PIE: f32 = 10.0;
    let half = PIE / 2.0;
    let (r1, r2) = (read.clone(), read);
    let (l1, l2, l3) = (level.clone(), level.clone(), level);
    let turn = |d: Div| {
        if motion::reduced() {
            d
        } else {
            d.transition(Properties::TRANSFORM)
                .duration_ms(FILL * 1000.0)
                .ease(motion::EASE_OUT)
        }
    };
    let right = div()
        .position(Position::Absolute)
        .left(half)
        .top(0.0)
        .width(half)
        .height(PIE)
        .overflow(Overflow::Hidden)
        .child(turn(
            div()
                .named("context-meter-turn-a")
                .position(Position::Absolute)
                .left(-half)
                .top(0.0)
                .size(PIE)
                .rotate(move || r1().fraction().min(0.5) * 360.0)
                .child(
                    div()
                        .width(half)
                        .height(PIE)
                        .radius_left(half)
                        .background(move || fill(c, l1())),
                ),
        ));
    let left = div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .width(half)
        .height(PIE)
        .overflow(Overflow::Hidden)
        .child(turn(
            div()
                .named("context-meter-turn-b")
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .size(PIE)
                .rotate(move || (r2().fraction() - 0.5).max(0.0) * 360.0)
                .child(
                    div()
                        .margin_left(half)
                        .width(half)
                        .height(PIE)
                        .radius_right(half)
                        .background(move || fill(c, l2())),
                ),
        ));
    div()
        .named("context-meter-ring")
        .aria_hidden(true)
        .size(SIDE)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .radius(SIDE / 2.0)
        .border(1.5)
        .border_color(move || match l3() {
            Level::Calm => c.get().border_strong,
            other => fill(c, other),
        })
        .child(
            div()
                .position(Position::Absolute)
                .left((SIDE - 3.0 - PIE) / 2.0)
                .top((SIDE - 3.0 - PIE) / 2.0)
                .size(PIE)
                .child(right)
                .child(left),
        )
}

/// The bar: a track and the used part as wide as the fraction, moving over 280 ms.
fn bar(c: ChatcnHandle, read: impl Fn() -> ContextMeterProps + Clone + 'static) -> Div {
    let w = read.clone();
    let used = div()
        .named("context-meter-fill")
        .height(4.0)
        .radius(2.0)
        .width(move || Length::Fraction(w().fraction()))
        .background(move || fill(c, read().level()));
    let used = if motion::reduced() {
        used
    } else {
        used.transition(Properties::WIDTH)
            .duration_ms(FILL * 1000.0)
            .ease(motion::EASE_OUT)
    };
    div()
        .named("context-meter-bar")
        .aria_hidden(true)
        .width(64.0)
        .height(4.0)
        .radius(2.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill_active)
        .child(used)
}

/// The breakdown: the model, used of limit, a definition list of sources and free space, then the warning or the
/// compaction note.
fn breakdown(c: ChatcnHandle, read: impl Fn() -> ContextMeterProps + Clone + 'static) -> Div {
    let (model, has_model, total, rows, free, warn, comp, has_comp) = (
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read,
    );
    let warn_text = warn.clone();
    let can_compact = warn.clone();
    let compact_now = warn.clone();
    div()
        .named("context-meter-breakdown")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .text_size(13.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(8.0)
                .child(popover_title("Context window").nowrap(true).flex_shrink(0.0))
                .child(show(
                    move || has_model().model.is_some(),
                    move || {
                        let model = model.clone();
                        text_bound(move || model().model.unwrap_or_default())
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .truncate(true)
                            .min_width(0.0)
                    },
                )),
        )
        .child(
            text_bound(move || {
                let p = total();
                format!("{} of {} tokens", grouped(p.used_tokens()), grouped(p.limit))
            })
            .named("context-meter-total")
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .named("context-meter-sources")
                .role(Role::DescriptionList)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(each(
                    move || rows().breakdown.into_iter().enumerate().collect::<Vec<_>>(),
                    |(at, _)| *at,
                    move |row| {
                        let at = row.key();
                        source_row(
                            c,
                            Some(hue(c, at)),
                            move || row.with_item(|(_, s)| s.label.clone()),
                            move || row.with_item(|(_, s)| s.tokens),
                        )
                    },
                ))
                .child(source_row(
                    c,
                    None,
                    || "Free".to_owned(),
                    move || {
                        let p = free();
                        p.limit.saturating_sub(p.used_tokens())
                    },
                )),
        )
        .child(show(
            move || warn().level() != Level::Calm,
            move || {
                let (warn_text, can_compact, compact_now) =
                    (warn_text.clone(), can_compact.clone(), compact_now.clone());
                div()
                    .named("context-meter-warning")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding(8.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().status.amber.bg)
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(6.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().fg)
                            .child(icon(Icon::TriangleAlert).text_color(move || c.get().status.amber.fg))
                            .child(text_bound(move || {
                                if warn_text().level() == Level::Full {
                                    "Nearly full. Older messages are summarized at the limit.".to_owned()
                                } else {
                                    "Near the compaction line. Older messages will be summarized soon.".to_owned()
                                }
                            })),
                    )
                    .child(show(
                        move || can_compact().on_compact.is_some(),
                        move || {
                            let compact_now = compact_now.clone();
                            div().child(
                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                    .named("context-meter-compact")
                                    .child("Compact now")
                                    .on_click(move |_| {
                                        if let Some(f) = gui::untrack(|| compact_now().on_compact) {
                                            let _ = f.call(());
                                        }
                                    }),
                            )
                        },
                    ))
            },
        ))
        .child(show(
            move || has_comp().compacted.is_some(),
            move || {
                let comp = comp.clone();
                text_bound(move || {
                    let k = comp().compacted.unwrap_or_default();
                    let mut s = "Context compacted".to_owned();
                    if let Some(f) = k.freed_tokens {
                        s.push_str(&format!(", {} tokens freed", grouped(f)));
                    }
                    if let Some(n) = k.note {
                        s.push_str(". ");
                        s.push_str(&n);
                    }
                    s
                })
                .named("context-meter-compacted-note")
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
            },
        ))
}

/// One source: its hue and name (a term), its count (the definition).
fn source_row(
    c: ChatcnHandle,
    hue: Option<Color>,
    label: impl Fn() -> String + 'static,
    tokens: impl Fn() -> u64 + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(
            div()
                .role(Role::Term)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .flex_grow(1.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .size(8.0)
                        .radius(2.0)
                        .when_some(hue, |d, h| d.background(h))
                        .when(hue.is_none(), |d| {
                            d.border(1.0).border_color(move || c.get().border_strong)
                        }),
                )
                .child(text_bound(label).text_color(move || c.get().fg_muted)),
        )
        .child(
            text_bound(move || grouped(tokens()))
                .role(Role::Definition)
                .tabular_nums(true)
                .text_color(move || c.get().fg),
        )
}

/// What a compaction divider says.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ContextCompactionDividerProps {
    /// How many tokens it freed.
    pub freed_tokens: Option<u64>,
    /// What was summarized ("12 messages").
    pub note: Option<String>,
}

impl ContextCompactionDividerProps {
    setters!(freed_tokens: Option<u64>, note: Option<String>);
}

/// The marker where older messages were summarized: a hairline, the words, a hairline. A `separator` that reads
/// as one sentence.
#[must_use]
pub fn context_compaction_divider(props: ContextCompactionDividerProps) -> Div {
    let c = use_chatcn();
    let mut words = "Context compacted".to_owned();
    if let Some(n) = &props.note {
        words.push_str(": ");
        words.push_str(n);
    }
    if let Some(f) = props.freed_tokens {
        words.push_str(&format!(" · {} tokens freed", compact(f)));
    }
    let rule = move || {
        div()
            .aria_hidden(true)
            .flex_grow(1.0)
            .height(1.0)
            .background(move || c.get().border)
    };
    div()
        .named("context-compaction-divider")
        .role(Role::Splitter)
        .aria_label(words.clone())
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_y(8.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(rule())
        .child(text(words).nowrap(true))
        .child(rule())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_short_on_the_trigger_and_grouped_in_the_breakdown() {
        assert_eq!(compact(98_400), "98.4k");
        assert_eq!(compact(200_000), "200k");
        assert_eq!(compact(1_200_000), "1.2M");
        assert_eq!(compact(950), "950");
        assert_eq!(grouped(61_000), "61\u{2009}000");
        assert_eq!(grouped(200), "200");
    }

    #[test]
    fn the_trigger_says_what_it_shows_first() {
        let p = ContextMeterProps::new(200_000, ContextSegment::breakdown(3_100, 12_400, 61_000, 21_900));
        assert_eq!(p.spoken(), "49%, context window used: 98.4k of 200k tokens");
        assert_eq!(p.level(), Level::Calm);
        assert_eq!(p.clone().used(Some(170_000)).level(), Level::Warn);
        assert_eq!(p.used(Some(195_000)).level(), Level::Full);
    }
}
