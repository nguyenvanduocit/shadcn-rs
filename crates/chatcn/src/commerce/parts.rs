//! What the Commerce elements share: receipt style money (major units in ink, sign and cents a shade back), a
//! digit roll, a reply that carries the app's value, the fade up, a windowed list of rows, a radio of a roving
//! group, a quantity stepper, stars, a thin meter, the loading and error states, and dates and times as the
//! elements read them. The chrome, the timer and the guards every category shares have one home each.

use std::rc::Rc;

use gui::component::{each, show};
use gui::list::{ListState, virtual_each};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::{
    Animation, Color, Computed, Div, FocusHandle, Icon, Interaction, NamedKey, Role, Signal, Toggled, div, icon,
    text_bound,
};
use primitives::roving::Nav;
use primitives::{Availability, Roving, RovingItem};
use shadcn::{ButtonSize, ButtonVariant, button};

pub(crate) use crate::agents::parts::use_now;
pub(crate) use crate::agents::parts::{Latest, Pic, announcer};
pub(crate) use crate::evals::scores_parts::{OnePress, sr_text};
pub(crate) use crate::generative_ui::parts::{
    ActionReply, Pending, block, compact_count, format_money_exact, grouped, narrow, whole,
};
use crate::motion;
pub(crate) use crate::observability::parts::{Mark, Sketch, civil_days, col, row, sketch};
use crate::theme::ChatcnHandle;

// ---------------------------------------------------------------------------------------------------------------
// Money.

/// Money as a receipt writes it, in three runs: what goes before the whole units (sign and symbol), the whole
/// units, and what goes after (the cents and a symbol written after): `("$", "1,138", ".00")`.
#[must_use]
pub(crate) fn money_runs(v: f64, currency: &str) -> (String, String, String) {
    let s = format_money_exact(v, currency);
    let first = s.find(|ch: char| ch.is_ascii_digit()).unwrap_or(s.len());
    let (lead, rest) = s.split_at(first);
    let end = rest
        .find(|ch: char| !(ch.is_ascii_digit() || ch == ','))
        .unwrap_or(rest.len());
    let (whole, tail) = rest.split_at(end);
    (lead.to_owned(), whole.to_owned(), tail.to_owned())
}

/// `v` in `currency` with its minor digits (`$138.00`), the one way every Commerce element writes money.
#[must_use]
pub fn format_price(v: f64, currency: &str) -> String {
    format_money_exact(v, currency)
}

/// An amount set as a receipt sets it: the whole units in full ink, the sign, symbol and cents a shade back, in
/// tabular figures, read as one amount. `read()` gives the amount and its currency.
pub(crate) fn money(
    c: ChatcnHandle,
    name: &'static str,
    size: f32,
    read: impl Fn() -> (f64, String) + Clone + 'static,
) -> Div {
    let (r1, r2, r3, r4) = (read.clone(), read.clone(), read.clone(), read);
    div()
        .named(name)
        .aria_label(move || {
            let (v, cur) = r1();
            Some(format_price(v, &cur))
        })
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .tabular_nums(true)
        .flex_shrink(0.0)
        .child(
            text_bound(move || {
                let (v, cur) = r2();
                money_runs(v, &cur).0
            })
            .aria_hidden(true)
            .text_color(move || c.get().fg_muted)
            .text_size(size),
        )
        .child(
            text_bound(move || {
                let (v, cur) = r3();
                money_runs(v, &cur).1
            })
            .aria_hidden(true)
            .text_size(size),
        )
        .child(
            text_bound(move || {
                let (v, cur) = r4();
                money_runs(v, &cur).2
            })
            .aria_hidden(true)
            .text_color(move || c.get().fg_muted)
            .text_size(size * 0.86),
        )
}

/// A figure whose changed characters roll in (300 ms, up from below) while the rest stay: each character is keyed
/// by its place from the end and what it is, so only a changed one mounts again. Under reduced motion a changed
/// character swaps in place with a fade. Read as one text by its parent's label.
pub(crate) fn rolling(name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    let chars = move || {
        let w = words();
        let n = w.chars().count();
        w.chars()
            .enumerate()
            .map(|(i, ch)| (n.saturating_sub(i), ch))
            .collect::<Vec<(usize, char)>>()
    };
    div()
        .named(name)
        .aria_hidden(true)
        .display(Display::Flex)
        .tabular_nums(true)
        .overflow(Overflow::Hidden)
        .child(each(
            chars,
            |item: &(usize, char)| *item,
            |row| {
                let (_, ch) = row.item_untracked();
                let from = Pose::default().opacity(Some(0.0));
                let from = if motion::reduced() {
                    from
                } else {
                    from.translate_y(Some(Calc::px(8.0)))
                };
                gui::text(ch.to_string()).animation(Animation::new(
                    vec![Keyframe::new(0.0, from)],
                    0.3,
                    motion::EASE_OUT,
                ))
            },
        ))
}

/// The fade up most outcomes and panels arrive with: 4 px over 180 ms (the fade alone under reduced motion).
#[must_use]
pub(crate) fn rise() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(Calc::px(4.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::POPOVER, motion::EASE_OUT)
}

// ---------------------------------------------------------------------------------------------------------------
// Replies.

/// The answer to an action sent to the app that answers with a value (a saved card, a driver, a promo, a new
/// item): [`Self::done`] with it or [`Self::failed`], once, now or later. An answer to an older attempt, or after
/// the element is gone, is dropped.
pub struct Answer<T: 'static> {
    reply: ActionReply,
    slot: Signal<Option<T>>,
}

impl<T: 'static> Clone for Answer<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Answer<T> {}

impl<T: 'static> std::fmt::Debug for Answer<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Answer").field("reply", &self.reply).finish()
    }
}

impl<T: Clone + PartialEq + 'static> Answer<T> {
    /// The attempt after the last on `state`; its value lands in `slot`.
    pub(crate) fn start(state: Signal<Pending>, attempts: Signal<u64>, slot: Signal<Option<T>>) -> Self {
        Self {
            reply: ActionReply::start(state, attempts),
            slot,
        }
    }

    /// It went through with `value` (none when the app has nothing to give back).
    pub fn done(self, value: Option<T>) {
        if self.reply.is_pending() && self.slot.is_alive() {
            self.slot.set(value);
        }
        self.reply.done(None);
    }

    /// It failed; `message` says what happened and what to do.
    pub fn failed(self, message: impl Into<String>) {
        self.reply.failed(message);
    }

    /// Whether this attempt still waits for its answer.
    #[must_use]
    pub fn is_pending(self) -> bool {
        self.reply.is_pending()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Rows.

/// The rows of `rows`, windowed (only those in view are built), keyed by `key`, sized by their rows up to `max`
/// pixels. A row reads its item through the `Computed` it is given, which follows the row's place in the data.
pub(crate) fn windowed<T: Clone + PartialEq + Default + 'static>(
    estimate: f32,
    max: f32,
    rows: Computed<Vec<T>>,
    key: impl Fn(&T) -> String + 'static,
    view: impl Fn(Computed<T>) -> Div + 'static,
) -> Div {
    let list = ListState::new(estimate);
    list.fit_rows(Some(max));
    virtual_each(
        &list,
        move || u64::try_from(rows.with(Vec::len)).unwrap_or(u64::MAX),
        move |i| {
            rows.with(|r| {
                let k = usize::try_from(i)
                    .ok()
                    .and_then(|i| r.get(i))
                    .map(&key)
                    .unwrap_or_default();
                gui::key_of(&k)
            })
        },
        move |row| {
            let item = Computed::new(move || {
                let at = usize::try_from(row.index()).unwrap_or(usize::MAX);
                rows.with(|r| r.get(at).cloned()).unwrap_or_default()
            });
            view(item)
        },
    )
}

/// One radio of a roving group: a focus stop only when it is the group's, arrows move and choose, Space and a
/// click choose. `pick(value)` is called for an enabled one; the caller lays it out.
pub(crate) fn radio<T: Clone + PartialEq + 'static>(
    c: ChatcnHandle,
    roving: Roving<T>,
    value: T,
    checked: impl Fn() -> bool + 'static,
    enabled: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + Clone + 'static,
    pick: impl Fn(T) + Clone + 'static,
) -> Div {
    let focus = FocusHandle::new();
    let i = Interaction::new();
    let (en1, en2, en3) = (enabled.clone(), enabled.clone(), enabled.clone());
    let (p1, p2, p3) = (pick.clone(), pick.clone(), pick);
    let (v1, v2, v3) = (value.clone(), value.clone(), value);
    let label2 = label.clone();
    let d = div()
        .role(Role::RadioButton)
        .aria_label(move || Some(label()))
        .aria_checked(move || Some(if checked() { Toggled::True } else { Toggled::False }))
        .interaction(i)
        .cursor(move || if en1() { Cursor::Pointer } else { Cursor::Default })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .on_click(move |_| {
            if gui::untrack(&en2) {
                p1(v1.clone());
            }
        })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Space) || ev.is(NamedKey::Enter) {
                if gui::untrack(&en3) {
                    p2(v2.clone());
                }
                return true;
            }
            match roving.key(focus, ev) {
                Nav::Moved(v) => {
                    p3(v);
                    true
                }
                n => n.consumed(),
            }
        });
    roving.member_bound(d, focus, move || {
        RovingItem::new(v3.clone(), focus)
            .availability(if enabled() {
                Availability::Enabled
            } else {
                Availability::Disabled
            })
            .label(label2())
    })
}

/// A quantity stepper for `product`: a group of One fewer, the count (a polite live region) and One more. With
/// `removable`, the minus at one is a bin named Remove, so removing is the same motion as reducing. `count()` and
/// `max()` are read live; `set(n)` asks for a new count.
#[expect(clippy::too_many_arguments, reason = "a stepper's parts, each read live")]
pub(crate) fn stepper(
    c: ChatcnHandle,
    name: &'static str,
    product: impl Fn() -> String + Clone + 'static,
    count: impl Fn() -> u32 + Clone + 'static,
    min: u32,
    max: impl Fn() -> Option<u32> + Clone + 'static,
    removable: bool,
    disabled: impl Fn() -> bool + Clone + 'static,
    set: impl Fn(u32) + Clone + 'static,
) -> Div {
    let (n1, n2, n3, n4, n5, n6) = (
        count.clone(),
        count.clone(),
        count.clone(),
        count.clone(),
        count.clone(),
        count,
    );
    let (d1, d2, d3, d4) = (disabled.clone(), disabled.clone(), disabled.clone(), disabled);
    let (s1, s2) = (set.clone(), set);
    let max2 = max.clone();
    let at_bin = move || removable && n1() <= 1;
    let at_bin2 = at_bin.clone();
    let product2 = product.clone();
    let mb = button(ButtonVariant::Ghost, ButtonSize::IconSm)
        .named("commerce-stepper-minus")
        .disabled(move || d1() || (!removable && n2() <= min))
        .aria_label(move || {
            Some(if at_bin() {
                format!("Remove {}", product2())
            } else {
                "One fewer".to_owned()
            })
        })
        .on_click(move |_| {
            let n = gui::untrack(&n3);
            if !gui::untrack(&d2) && (removable || n > min) {
                s1(n.saturating_sub(1));
            }
        })
        .child(gui::component::dynamic_view(at_bin2, |bin: &bool| {
            icon(if *bin { Icon::Trash2 } else { Icon::Minus })
                .size(14.0)
                .into_element()
        }));
    let mi = mb.interaction();
    let minus = motion::pressable(mb.into_div(), mi, motion::PRESS_SCALE);
    let pb = button(ButtonVariant::Ghost, ButtonSize::IconSm)
        .named("commerce-stepper-plus")
        .disabled(move || d3() || max().is_some_and(|m| n4() >= m))
        .aria_label(Some("One more".to_owned()))
        .on_click(move |_| {
            let n = gui::untrack(&n5);
            if !gui::untrack(&d4) && !gui::untrack(&max2).is_some_and(|m| n >= m) {
                s2(n.saturating_add(1));
            }
        })
        .child(icon(Icon::Plus).size(14.0));
    let pi = pb.interaction();
    let plus = motion::pressable(pb.into_div(), pi, motion::PRESS_SCALE);
    row(2.0)
        .named(name)
        .role(Role::Group)
        .aria_label(move || Some(product()))
        .flex_shrink(0.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(minus)
        .child(
            div()
                .named("commerce-stepper-count")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .min_width(20.0)
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .tabular_nums(true)
                .text_size(13.0)
                .child(text_bound(move || n6().to_string())),
        )
        .child(plus)
}

/// Five stars filled to the nearest half: a shape for the eye, hidden from the reader (the words go beside it).
pub(crate) fn stars(c: ChatcnHandle, rating: impl Fn() -> f64 + 'static) -> Div {
    let rating = Rc::new(rating);
    let star = move |i: u8| {
        let rating = rating.clone();
        let fill = move || {
            let r = (rating().clamp(0.0, 5.0) * 2.0).round() / 2.0;
            (r - f64::from(i)).clamp(0.0, 1.0)
        };
        div()
            .position(Position::Relative)
            .size(11.0)
            .child(
                icon(crate::generative_ui::glyphs::star_filled())
                    .size(11.0)
                    .text_color(move || c.get().fill_active),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .height(11.0)
                    .width(move || 11.0 * narrow(fill()))
                    .overflow(Overflow::Hidden)
                    .child(
                        icon(crate::generative_ui::glyphs::star_filled())
                            .size(11.0)
                            .text_color(move || c.get().fg),
                    ),
            )
    };
    div()
        .named("commerce-stars")
        .aria_hidden(true)
        .display(Display::Flex)
        .gap(2.0)
        .children((0..5).map(star))
}

/// A review count as written: grouped below ten thousand (1,284), compact from there (12K).
#[must_use]
pub(crate) fn review_count(n: u64) -> String {
    if n < 10_000 {
        grouped(f64::from(u32::try_from(n).unwrap_or(u32::MAX)), 0, true)
    } else {
        compact_count(n)
    }
}

/// A thin meter `share()` (0 to 1) full in `tone()`, hidden from the reader (words carry its meaning). The fill
/// eases over 300 ms (it jumps under reduced motion).
pub(crate) fn meter(
    c: ChatcnHandle,
    name: &'static str,
    share: impl Fn() -> f64 + 'static,
    tone: impl Fn() -> Color + 'static,
) -> Div {
    let fill = div()
        .named("commerce-meter-fill")
        .height(pct(100.0))
        .radius(999.0)
        .background(tone)
        .width(move || pct(100.0 * narrow(share().clamp(0.0, 1.0))));
    let fill = if motion::reduced() {
        fill
    } else {
        fill.transition(Properties::WIDTH)
            .duration_ms(300.0)
            .ease(motion::EASE_OUT)
    };
    div()
        .named(name)
        .aria_hidden(true)
        .width(pct(100.0))
        .height(4.0)
        .radius(999.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill_active)
        .child(fill)
}

/// Thin diagonals every 6 px in `tone()`, filling their parent (which clips them): a hatch that marks an overrun
/// beside the words that say it. Hidden from the reader and the pointer.
pub(crate) fn hatch(tone: impl Fn() -> Color + 'static) -> gui::Drawn {
    sketch(move || {
        let color = tone();
        Sketch {
            marks: (0..120_u16)
                .map(|i| {
                    let x = f32::from(i) * 6.0 - 24.0;
                    Mark::Line {
                        pts: vec![(x, 24.0), (x + 24.0, 0.0)],
                        color,
                        width: 2.0,
                        dash: None,
                    }
                })
                .collect(),
            relative: false,
        }
    })
}

/// The skeleton a card shows while it loads: `lines` blocks of the given widths (`None` fills the row), read as
/// Loading.
pub(crate) fn loading(c: ChatcnHandle, name: &'static str, lines: &[(Option<f32>, f32)]) -> Div {
    col(10.0)
        .named(name)
        .role(Role::Status)
        .aria_label("Loading")
        .padding(16.0)
        .children(lines.iter().map(|&(w, h)| block(c, w, h)))
}

/// The error state a card shows: an alert with a heading, what happened and Try again when `retry_on()`;
/// pressing it calls `retry()`.
pub(crate) fn failed(
    c: ChatcnHandle,
    name: &'static str,
    heading: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    try_again: impl Fn() -> String + 'static,
    retry_on: impl Fn() -> bool + 'static,
    retry: impl Fn() + 'static,
) -> Div {
    let retry = Rc::new(retry);
    let try_again = Rc::new(try_again);
    row(10.0)
        .named(name)
        .role(Role::Alert)
        .align_items(Align::Start)
        .padding(16.0)
        .child(
            icon(Icon::CircleAlert)
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().status.red.fg),
        )
        .child(
            col(6.0)
                .child(text_bound(heading).font_weight(500))
                .child(text_bound(message).text_color(move || c.get().fg_muted))
                .child(show(retry_on, move || {
                    let (retry, try_again) = (retry.clone(), try_again.clone());
                    div().display(Display::Flex).child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("commerce-retry")
                            .on_click(move |_| retry())
                            .child(icon(Icon::RotateCcw).size(13.0))
                            .child(text_bound(move || try_again()))
                            .into_div(),
                    )
                })),
        )
}

/// A line that says what went wrong, as an alert in red (with its glyph, so colour is not the only signal).
pub(crate) fn error_line(c: ChatcnHandle, name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    row(6.0)
        .named(name)
        .role(Role::Alert)
        .align_items(Align::Start)
        .text_size(12.0)
        .text_color(move || c.get().status.red.fg)
        .animation(rise())
        .child(icon(Icon::CircleAlert).size(13.0).aria_hidden(true))
        .child(text_bound(words))
}

/// A line that says an outcome, as a status message in green with a tick.
pub(crate) fn done_line(c: ChatcnHandle, name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    row(6.0)
        .named(name)
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .align_items(Align::Start)
        .text_size(12.0)
        .text_color(move || c.get().status.green.fg)
        .animation(rise())
        .child(icon(Icon::Check).size(13.0).aria_hidden(true))
        .child(text_bound(words))
}

/// A fold toggle: its words, a chevron that turns in 150 ms, `aria-expanded`.
pub(crate) fn fold_toggle(
    c: ChatcnHandle,
    name: &'static str,
    words: impl Fn() -> String + 'static,
    open: impl Fn() -> bool + Clone + 'static,
    toggle: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let (o1, o2) = (open.clone(), open);
    // The reader hears the words as the button's name; the visible copy is hidden from it so it is not said twice.
    let words = Rc::new(words);
    let said = words.clone();
    row(4.0)
        .named(name)
        .role(Role::Button)
        .aria_label(move || Some(said()))
        .aria_expanded(move || Some(o1()))
        .focusable()
        .interaction(i)
        .cursor(Cursor::Pointer)
        .radius(move || c.get().radius.xs)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_size(12.0)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .on_click(move |_| toggle())
        .child(text_bound(move || words()).aria_hidden(true))
        .child(
            div()
                .aria_hidden(true)
                .rotate(move || if o2() { 180.0 } else { 0.0 })
                .transition(Properties::TRANSFORM)
                .duration_ms(motion::FAST * 1000.0)
                .child(icon(Icon::ChevronDown).size(13.0)),
        )
}

// ---------------------------------------------------------------------------------------------------------------
// Dates and times.

/// Minutes since 1970-01-01 of an ISO date or date and time (`2026-11-19`, `2026-11-15T23:59`).
#[must_use]
pub fn iso_minutes(iso: &str) -> Option<i64> {
    let days = civil_days(iso)?;
    let time = iso.get(11..16).and_then(clock_minutes).unwrap_or(0);
    days.checked_mul(1440)?.checked_add(time)
}

/// Minutes into the day of `HH:MM`.
#[must_use]
pub fn clock_minutes(hm: &str) -> Option<i64> {
    let (h, m) = hm.trim().split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.get(..2).unwrap_or(m).parse().ok()?);
    let total = h.checked_mul(60)?.checked_add(m)?;
    ((0..48).contains(&h) && (0..60).contains(&m)).then_some(total)
}

/// Minutes into a day as `HH:MM` (wrapping past midnight).
#[must_use]
pub fn hm(minutes: i64) -> String {
    let m = minutes.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

/// An ISO date as a short day: `Thu 19 Nov` (the text as given when it is not a date).
#[must_use]
pub fn short_day(iso: &str) -> String {
    let Some(days) = civil_days(iso) else {
        return iso.to_owned();
    };
    let wd = usize::try_from(days.rem_euclid(7)).ok().and_then(|i| WEEKDAYS.get(i));
    let month = iso
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| m.checked_sub(1))
        .and_then(|m| MONTHS.get(m));
    let day = iso.get(8..10).and_then(|d| d.parse::<u32>().ok());
    match (wd, day, month) {
        (Some(wd), Some(d), Some(m)) => format!("{wd} {d} {m}"),
        _ => iso.to_owned(),
    }
}

/// A count or an index as a number to draw or divide with (exact up to 2^32, saturating past it).
pub(crate) fn fnum(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A radio's dot: a ring, filled with a dot that scales in (150 ms) when `on()`.
pub(crate) fn radio_dot(c: ChatcnHandle, on: impl Fn() -> bool + Clone + 'static) -> Div {
    let (on1, on2) = (on.clone(), on);
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .size(16.0)
        .radius(999.0)
        .border(1.0)
        .border_color(move || if on1() { c.get().fg } else { c.get().border_strong })
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(
            div()
                .size(8.0)
                .radius(999.0)
                .background(move || c.get().fg)
                .scale(move || if on2() { 1.0 } else { 0.0 })
                .transition(Properties::TRANSFORM)
                .duration_ms(motion::FAST * 1000.0),
        )
}

/// Minutes since 1970-01-01 on the wall clock (`gui::clock`).
#[must_use]
pub(crate) fn wall_minutes() -> i64 {
    gui::clock::wall_time()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs() / 60).unwrap_or(i64::MAX))
}

/// `n` of something, with the plural when `n` is not one (`1 night`, `3 nights`).
#[must_use]
pub(crate) fn count_of(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_splits_into_lead_whole_and_tail() {
        assert_eq!(
            money_runs(1138.0, "USD"),
            ("$".to_owned(), "1,138".to_owned(), ".00".to_owned())
        );
        assert_eq!(
            money_runs(-12.5, "EUR"),
            ("-\u{20ac}".to_owned(), "12".to_owned(), ".50".to_owned())
        );
        assert_eq!(
            money_runs(1200.0, "JPY"),
            ("\u{a5}".to_owned(), "1,200".to_owned(), String::new())
        );
    }

    #[test]
    fn dates_and_times_read_as_written() {
        assert_eq!(clock_minutes("19:30"), Some(1170));
        assert_eq!(hm(1170 + 1440), "19:30");
        assert_eq!(short_day("2026-11-19"), "Thu 19 Nov");
        assert_eq!(iso_minutes("2026-11-15T23:59").map(|m| m % 1440), Some(23 * 60 + 59));
        assert_eq!(short_day("soon"), "soon");
    }
}
