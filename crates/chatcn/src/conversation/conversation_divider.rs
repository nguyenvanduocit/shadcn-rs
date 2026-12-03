//! Conversation divider: a hairline with a short label inside a thread. A day boundary (Today, Yesterday,
//! Mon 12 Oct), where unread replies start (the info blue on the rule, the label and a 6 px dot), an event (a model
//! change, a compaction) and the point where the reader left off (a dashed rule). Centred or at the start.
//!
//! Date labels are level 3 headings, so a reader can jump between days. The rules are decoration; the words carry
//! the meaning. A sticky date shows its pinned look (a small card surface, the rules faded) while `pinned` says it
//! sits at the top of its scroll area; the surface and rules cross over in 150 ms.

use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Icon, Role, div, icon, text_bound};

use crate::conversation::system_notice::notice_action;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a divider marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DividerVariant {
    /// A day boundary: the label is the date, a heading.
    Date,
    /// Where unread messages start: "3 new messages" in the info blue.
    Unread,
    /// Something that happened in the thread.
    #[default]
    Event,
    /// Where the reader left off: a dashed rule.
    Resume,
}

/// Where the label sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DividerAlign {
    /// Between two rules.
    #[default]
    Center,
    /// At the start, one rule after it.
    Start,
}

/// A calendar day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DividerDate {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month, 1 to 31.
    pub day: u8,
}

impl DividerDate {
    /// The day `year`-`month`-`day`.
    #[must_use]
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01 (proleptic Gregorian).
    #[must_use]
    pub fn days(self) -> i64 {
        // Howard Hinnant's days_from_civil; every term is small, so saturating never changes a value.
        let y = i64::from(self.year).saturating_sub(i64::from(self.month <= 2));
        let era = y.div_euclid(400);
        let yoe = y.saturating_sub(era.saturating_mul(400));
        let m = i64::from(self.month);
        let mp = if m > 2 {
            m.saturating_sub(3)
        } else {
            m.saturating_add(9)
        };
        let doy = mp
            .saturating_mul(153)
            .saturating_add(2)
            .div_euclid(5)
            .saturating_add(i64::from(self.day))
            .saturating_sub(1);
        let doe = yoe
            .saturating_mul(365)
            .saturating_add(yoe.div_euclid(4))
            .saturating_sub(yoe.div_euclid(100))
            .saturating_add(doy);
        era.saturating_mul(146_097).saturating_add(doe).saturating_sub(719_468)
    }

    /// The weekday, 0 for Monday to 6 for Sunday.
    #[must_use]
    pub fn weekday(self) -> u8 {
        // 1970-01-01 was a Thursday (3).
        u8::try_from(self.days().saturating_add(3).rem_euclid(7)).unwrap_or(0)
    }
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A day's label as of `now`: Today, Yesterday, then the weekday, day and month, with the year only when it is not
/// `now`'s. With no `now` the date is spelled out in full.
#[must_use]
pub fn format_divider_date(date: DividerDate, now: Option<DividerDate>) -> String {
    let dow = WEEKDAYS.get(usize::from(date.weekday())).copied().unwrap_or_default();
    let month = MONTHS
        .get(usize::from(date.month.saturating_sub(1)))
        .copied()
        .unwrap_or_default();
    match now {
        Some(n) if n.days() == date.days() => "Today".to_owned(),
        Some(n) if n.days().saturating_sub(1) == date.days() => "Yesterday".to_owned(),
        Some(n) if n.year == date.year => format!("{dow} {} {month}", date.day),
        _ => format!("{dow} {} {month} {}", date.day, date.year),
    }
}

/// A count with thousands separators: 12,480.
#[must_use]
pub fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// What a divider shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ConversationDividerProps {
    /// What it marks.
    pub variant: DividerVariant,
    /// The label; when empty, derived from the variant (the date, the count, "You left off here").
    pub label: Value<String>,
    /// The day, for [`DividerVariant::Date`].
    pub date: Value<Option<DividerDate>>,
    /// The reference day for Today and Yesterday.
    pub now: Value<Option<DividerDate>>,
    /// New messages, for [`DividerVariant::Unread`].
    pub count: Value<u64>,
    /// A 14 px icon before the label.
    pub icon: Option<Icon>,
    /// Trailing detail such as a time, in tabular figures; none when empty.
    pub meta: Value<String>,
    /// The action's words; shown while not empty and [`Self::on_action`] is set.
    pub action: Value<String>,
    /// Called when the action is pressed.
    pub on_action: Option<Callback<()>>,
    /// Where the label sits.
    pub align: DividerAlign,
    /// The divider pins to the top of its scroll area (dates).
    pub sticky: bool,
    /// Whether it is pinned now: the scroll area tells (gui has no sticky position, so the caller places it).
    pub pinned: Value<bool>,
}

impl Default for ConversationDividerProps {
    fn default() -> Self {
        Self {
            variant: DividerVariant::Event,
            label: Value::Fixed(String::new()),
            date: Value::Fixed(None),
            now: Value::Fixed(None),
            count: Value::Fixed(0),
            icon: None,
            meta: Value::Fixed(String::new()),
            action: Value::Fixed(String::new()),
            on_action: None,
            align: DividerAlign::Center,
            sticky: false,
            pinned: Value::Fixed(false),
        }
    }
}

impl ConversationDividerProps {
    setters!(variant: DividerVariant, icon: Option<Icon>, align: DividerAlign, sticky: bool);

    /// An event divider saying `label`.
    #[must_use]
    pub fn event<M>(label: impl IntoValue<String, M>) -> Self {
        Self::default().label(label)
    }

    /// A day boundary for `date`, as of `now`.
    #[must_use]
    pub fn date_of(date: DividerDate, now: Option<DividerDate>) -> Self {
        Self::default().variant(DividerVariant::Date).date(Some(date)).now(now)
    }

    /// Where `count` unread messages start.
    #[must_use]
    pub fn unread<M>(count: impl IntoValue<u64, M>) -> Self {
        Self::default().variant(DividerVariant::Unread).count(count)
    }

    /// Where the reader left off.
    #[must_use]
    pub fn resume() -> Self {
        Self::default().variant(DividerVariant::Resume)
    }

    /// Set [`label`](Self::label): a value or a closure.
    #[must_use]
    pub fn label<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.label = label.into_value();
        self
    }

    /// Set [`date`](Self::date): a value or a closure.
    #[must_use]
    pub fn date<M>(mut self, date: impl IntoValue<Option<DividerDate>, M>) -> Self {
        self.date = date.into_value();
        self
    }

    /// Set [`now`](Self::now): a value or a closure.
    #[must_use]
    pub fn now<M>(mut self, now: impl IntoValue<Option<DividerDate>, M>) -> Self {
        self.now = now.into_value();
        self
    }

    /// Set [`count`](Self::count): a value or a closure.
    #[must_use]
    pub fn count<M>(mut self, count: impl IntoValue<u64, M>) -> Self {
        self.count = count.into_value();
        self
    }

    /// Set [`meta`](Self::meta): a value or a closure.
    #[must_use]
    pub fn meta<M>(mut self, meta: impl IntoValue<String, M>) -> Self {
        self.meta = meta.into_value();
        self
    }

    /// Set [`pinned`](Self::pinned): a value or a closure.
    #[must_use]
    pub fn pinned<M>(mut self, pinned: impl IntoValue<bool, M>) -> Self {
        self.pinned = pinned.into_value();
        self
    }

    /// The action: its words and what pressing it does.
    #[must_use]
    pub fn action<M>(mut self, label: impl IntoValue<String, M>, f: impl Fn() + 'static) -> Self {
        self.action = label.into_value();
        self.on_action = Some(Callback::new(move |()| f()));
        self
    }

    /// The words the divider shows.
    #[must_use]
    pub fn text(&self) -> String {
        let label = crate::read(&self.label);
        if !label.is_empty() {
            return label;
        }
        match self.variant {
            DividerVariant::Date => crate::read(&self.date)
                .map(|d| format_divider_date(d, crate::read(&self.now)))
                .unwrap_or_default(),
            DividerVariant::Unread => match crate::read(&self.count) {
                0 => "New messages".to_owned(),
                1 => "1 new message".to_owned(),
                n => format!("{} new messages", group_digits(n)),
            },
            DividerVariant::Resume => "You left off here".to_owned(),
            DividerVariant::Event => String::new(),
        }
    }
}

/// A rule: a hairline, dashed for resume, blue for unread; it fades out while pinned.
fn rule(c: ChatcnHandle, variant: DividerVariant, pinned: impl Fn() -> bool + 'static, grow: bool) -> Div {
    let tone = move || match variant {
        DividerVariant::Unread => c.get().status.blue.fg.opacity(0.5),
        _ => c.get().border,
    };
    let base = div()
        .named("conversation-divider-rule")
        .aria_hidden(true)
        .height(1.0)
        .min_width(24.0)
        .flex_basis(0.0)
        .flex_grow(if grow { 1.0 } else { 0.0 })
        .opacity(move || if pinned() { 0.0 } else { 1.0 })
        .transition(Properties::OPACITY)
        .duration_ms(motion::FAST * 1000.0);
    if variant == DividerVariant::Resume {
        // Dashes 4 px long and 4 px apart, as many as the widest thread needs; the rule clips the rest.
        base.overflow(Overflow::Hidden)
            .display(Display::Flex)
            .gap(4.0)
            .children((0..160).map(move |_| div().width(4.0).height(1.0).flex_shrink(0.0).background(tone)))
    } else {
        base.background(tone)
    }
}

/// A conversation divider.
#[must_use]
pub fn conversation_divider(props: ConversationDividerProps) -> Div {
    let c = use_chatcn();
    let variant = props.variant;
    let unread = variant == DividerVariant::Unread;
    let start = props.align == DividerAlign::Start;
    let sticky = props.sticky;
    let pinned_v = props.pinned.clone();
    let pinned = move || sticky && crate::read(&pinned_v);
    let (p1, p2) = (pinned.clone(), pinned.clone());
    let words = props.clone();
    let has_meta = props.meta.clone();
    let meta = props.meta.clone();
    let has_action = props.action.clone();
    let action = props.action.clone();
    let on_action = props.on_action.clone();
    let has_handler = on_action.is_some();
    let label = div()
        .named("conversation-divider-label")
        .display(Display::Flex)
        .align_items(Align::Center)
        .column_gap(6.0)
        .min_width(0.0)
        .flex_shrink(1.0)
        // The surface's room is kept whether pinned or not, so pinning moves nothing.
        .padding_x(if sticky { 8.0 } else { 0.0 })
        .padding_y(2.0)
        .radius(move || c.get().radius.md)
        .background(move || p1().then(|| c.get().card))
        .border(if sticky { 1.0 } else { 0.0 })
        .border_color(move || p2().then(|| c.get().border))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .icon_size(14.0)
        .when(unread, |d| {
            d.child(
                div()
                    .named("conversation-divider-dot")
                    .aria_hidden(true)
                    .size(6.0)
                    .radius(3.0)
                    .flex_shrink(0.0)
                    .background(move || c.get().status.blue.fg),
            )
        })
        .when_some(props.icon, |d, g| d.child(icon(g).flex_shrink(0.0)))
        .child({
            let t = text_bound(move || words.text())
                .named("conversation-divider-text")
                .truncate(true)
                .font_weight(if matches!(variant, DividerVariant::Date | DividerVariant::Unread) {
                    500
                } else {
                    400
                });
            if variant == DividerVariant::Date {
                div().role(Role::Heading).aria_level(3).min_width(0.0).child(t)
            } else {
                div().min_width(0.0).child(t)
            }
        })
        .child(show(
            move || !crate::read(&has_meta).is_empty(),
            move || {
                let meta = meta.clone();
                div()
                    .display(Display::Flex)
                    .column_gap(6.0)
                    .flex_shrink(0.0)
                    .child(gui::text("·").aria_hidden(true))
                    .child(
                        text_bound(move || crate::read(&meta))
                            .named("conversation-divider-meta")
                            .tabular_nums(true),
                    )
            },
        ))
        .child(show(
            move || has_handler && !crate::read(&has_action).is_empty(),
            move || {
                let (label, on_action) = (action.clone(), on_action.clone());
                notice_action(c, "conversation-divider-action", move || crate::read(&label))
                    .flex_shrink(0.0)
                    .margin_left(4.0)
                    .on_click(move |_| {
                        if let Some(f) = &on_action {
                            let _ = f.call(());
                        }
                    })
            },
        ));
    let p5 = pinned.clone();
    div()
        .named("conversation-divider")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .width(pct(100.0))
        .min_width(0.0)
        .padding_y(6.0)
        .text_size(12.0)
        .line_height(LineHeight::Px(16.0))
        .text_color(move || {
            if unread {
                c.get().status.blue.fg
            } else if variant == DividerVariant::Date {
                c.get().fg_muted
            } else {
                c.get().fg_subtle
            }
        })
        .when(!start, |d| d.child(rule(c, variant, pinned, true)))
        .child(label)
        .child(rule(c, variant, p5, true))
}
