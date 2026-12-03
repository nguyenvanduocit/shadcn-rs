//! Pinned message: the strip at the top of a thread that holds its pins. Pressing it jumps to the pin on show and
//! steps to the next, so pressing again walks every pin in turn; Up and Down change the pin shown without jumping.
//! The rail at the start has a segment per pin with the one on show in the accent, and past four it slides to
//! follow. With more than one pin a list button opens them all; with `on_unpin` an unpin button shows.
//!
//! gui cannot find a message by id in a scroller, so the jump is the caller's: `on_jump` gets the id (a
//! conversation scrolls to it, a virtual list to its row). [`PinnedMarks`] carries the jumps to the messages: wrap
//! each in [`pinned_mark`] and the one jumped to takes a short accent tint that fades out over 1.6 s.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, AriaCurrent, Bind, Callback, Computed, Element, Icon, Model, NamedKey, Role, Signal, SvgIcon, div, icon,
    text_bound,
};

use crate::conversation::parts::{call, glyph, icon_button};
use crate::motion;
use crate::primitives::popover::popover;
use crate::theme::use_chatcn;

static PIN: SvgIcon = SvgIcon::new(
    "lucide/pin",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"#,
);

static LIST: SvgIcon = SvgIcon::new(
    "lucide/list",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12h.01"/><path d="M3 18h.01"/><path d="M3 6h.01"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M8 6h13"/></svg>"#,
);

/// How many rail segments show at once.
const RAIL_SHOWN: usize = 4;
/// The rail's height.
const RAIL: f32 = 32.0;
/// The gap between rail segments.
const RAIL_GAP: f32 = 2.0;
/// How long the tint on a message jumped to takes to fade.
pub const PINNED_TINT: f32 = 1.6;

/// A pinned message.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PinnedItem {
    /// The message's id.
    pub id: String,
    /// Its text.
    pub text: String,
    /// Who wrote it.
    pub author: Option<String>,
}

impl PinnedItem {
    /// The message `id` saying `text`.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            author: None,
        }
    }

    /// Who wrote it.
    #[must_use]
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }
}

/// Every string the strip says. `{n}` and `{count}` stand for the position and the number of pins.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PinnedMessageLabels {
    /// "Pinned".
    pub pinned: String,
    /// "{n} of {count}".
    pub position: String,
    /// "All pinned messages".
    pub all: String,
    /// "Unpin message".
    pub unpin: String,
}

impl Default for PinnedMessageLabels {
    fn default() -> Self {
        Self {
            pinned: "Pinned".to_owned(),
            position: "{n} of {count}".to_owned(),
            all: "All pinned messages".to_owned(),
            unpin: "Unpin message".to_owned(),
        }
    }
}

impl PinnedMessageLabels {
    setters!(pinned: String, position: String, all: String, unpin: String);
}

/// The jumps a strip made, for the messages to mark: `Copy`, made with [`use_pinned_marks`].
#[derive(Clone, Copy, Debug)]
pub struct PinnedMarks {
    last: Signal<Option<(String, u64)>>,
}

/// A record of jumps. Make it in setup beside the thread and hand it to the strip and to each [`pinned_mark`].
#[must_use]
pub fn use_pinned_marks() -> PinnedMarks {
    PinnedMarks {
        last: Signal::new(None),
    }
}

impl PinnedMarks {
    /// Record a jump to `id` (the strip does; a caller's own jump may too).
    pub fn jumped(self, id: impl Into<String>) {
        if self.last.is_alive() {
            let n = self
                .last
                .with_untracked(|l| l.as_ref().map_or(0, |(_, n)| n.wrapping_add(1)));
            self.last.set(Some((id.into(), n)));
        }
    }

    /// The last jump: the id and its count (tracked).
    #[must_use]
    pub fn last(self) -> Option<(String, u64)> {
        if self.last.is_alive() { self.last.get() } else { None }
    }
}

/// `child`, the message `id`, tinted in the accent for a moment each time the strip jumps to it.
pub fn pinned_mark(marks: PinnedMarks, id: impl Into<String>, child: impl IntoElement + 'static) -> Element {
    let id = id.into();
    let child = child.into_element();
    once::component(move || {
        let c = use_chatcn();
        let id = id.clone();
        let mine = Computed::new(move || marks.last().filter(|(m, _)| *m == id).map(|(_, n)| n));
        // The jump whose tint has faded: its mark is taken away.
        let faded: Signal<Option<u64>> = Signal::new(None);
        let timer: Signal<Option<TimerId>> = Signal::new(None);
        let _fade = gui::watch(
            move || mine.get(),
            move |n, _| {
                if let Some(t) = timer.get_untracked() {
                    clock::cancel(t);
                }
                let n = *n;
                let t = n.map(|n| {
                    clock::after(Duration::from_secs_f32(PINNED_TINT), move || {
                        if faded.is_alive() {
                            faded.set(Some(n));
                        }
                    })
                });
                timer.set(t);
            },
        );
        let shown = move || mine.get().filter(|n| faded.get() != Some(*n));
        div()
            .position(Position::Relative)
            .child(dynamic_view(shown, move |n| match n {
                Some(_) => div()
                    .named("pinned-mark")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .inset(0.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().accent.opacity(0.14))
                    .pass_through()
                    // Held a moment, then faded out to nothing by the time it is taken away.
                    .animation(Animation::new(
                        vec![
                            Keyframe::new(0.25, Pose::default().opacity(Some(1.0))),
                            Keyframe::new(1.0, Pose::default().opacity(Some(0.0))),
                        ],
                        PINNED_TINT,
                        motion::EASE_OUT,
                    ))
                    .into_element(),
                None => div().into_element(),
            }))
            .child(child)
    })
    .into_element()
}

/// The first rail segment on show for pin `index` of `n`: the current one stays third from the top once the rail
/// scrolls, and the rail never runs past its end.
fn rail_start(index: usize, n: usize) -> usize {
    index.saturating_sub(2).min(n.saturating_sub(RAIL_SHOWN))
}

/// A strip being built.
#[must_use = "a pinned message strip does nothing until it is placed"]
pub struct PinnedMessage {
    pins: Value<Vec<PinnedItem>>,
    index: Bind<usize>,
    on_jump: Option<Callback<String>>,
    on_unpin: Option<Callback<String>>,
    marks: Option<PinnedMarks>,
    disabled: Value<bool>,
    labels: PinnedMessageLabels,
}

/// The strip for `pins`, newest first.
pub fn pinned_message<M>(pins: impl IntoValue<Vec<PinnedItem>, M>) -> PinnedMessage {
    PinnedMessage {
        pins: pins.into_value(),
        index: Bind::default_value(0),
        on_jump: None,
        on_unpin: None,
        marks: None,
        disabled: Value::Fixed(false),
        labels: PinnedMessageLabels::default(),
    }
}

impl PinnedMessage {
    /// The pin on show is the caller's, both ways.
    pub fn index(mut self, index: impl Into<Model<usize>>) -> Self {
        self.index = self.index.with_model(index);
        self
    }

    /// The pin on show first, kept by the strip.
    pub fn default_index(mut self, index: usize) -> Self {
        self.index = self.index.with_default(index);
        self
    }

    /// Hears the pin on show change.
    pub fn on_index_change(mut self, f: impl Into<Callback<usize>>) -> Self {
        self.index = self.index.on_change(f);
        self
    }

    /// Jump to the message `id`: scroll it to the middle of its thread.
    pub fn on_jump(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_jump = Some(Callback::new(f));
        self
    }

    /// Unpin the message `id`; shows the unpin button.
    pub fn on_unpin(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_unpin = Some(Callback::new(f));
        self
    }

    /// Record each jump in `marks`, so the message jumped to is tinted.
    pub fn marks(mut self, marks: PinnedMarks) -> Self {
        self.marks = Some(marks);
        self
    }

    /// Whether the strip is off.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: PinnedMessageLabels) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for PinnedMessage {
    fn into_element(self) -> Element {
        let Self {
            pins,
            index,
            on_jump,
            on_unpin,
            marks,
            disabled,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let index = once::use_model(index.clone());
            let p1 = pins.clone();
            let all = Computed::new(move || crate::read(&p1));
            let n = Computed::new(move || all.with(Vec::len));
            // The pin on show, kept inside the list as it shrinks.
            let at = Computed::new(move || index.get().unwrap_or(0).min(n.get().saturating_sub(1)));
            let current = Computed::new(move || all.with(|p| p.get(at.get()).cloned()));
            // Uncontrolled, the strip remembers its pin by id: when pins come or go around it, the index moves to
            // where that pin now is (heard through `on_index_change`), so the next jump goes to the same pin. Only a
            // pin that left lets the position stand, which then shows its neighbour. A controlled index is the
            // caller's, who changes the pins and the index together.
            let controlled = index.is_controlled();
            let ids = Computed::new(move || all.with(|p| p.iter().map(|x| x.id.clone()).collect::<Vec<_>>()));
            let _follow = gui::watch(
                move || ids.get(),
                move |now, old| {
                    if controlled {
                        return;
                    }
                    let was = index.get_untracked().unwrap_or(0).min(old.len().saturating_sub(1));
                    let Some(id) = old.get(was) else { return };
                    if let Some(p) = now.iter().position(|x| x == id)
                        && p != was
                    {
                        index.set(p);
                    }
                },
            );
            let d1 = disabled.clone();
            let off = Computed::new(move || crate::read(&d1));
            let jump_to = {
                let on_jump = on_jump.clone();
                move |i: usize| {
                    let Some(pin) = all.with_untracked(|p| p.get(i).cloned()) else {
                        return;
                    };
                    call(on_jump.as_ref(), pin.id.clone());
                    if let Some(m) = marks {
                        m.jumped(pin.id);
                    }
                }
            };
            let press = {
                let jump_to = jump_to.clone();
                move || {
                    if off.get_untracked() {
                        return;
                    }
                    let (i, count) = (at.get_untracked(), n.get_untracked());
                    if count == 0 {
                        return;
                    }
                    jump_to(i);
                    index.set(i.saturating_add(1).checked_rem(count).unwrap_or(0));
                }
            };
            let step = move |forward: bool| {
                let (i, count) = (at.get_untracked(), n.get_untracked());
                if off.get_untracked() || count < 2 {
                    return;
                }
                let next = if forward {
                    i.saturating_add(1).checked_rem(count).unwrap_or(0)
                } else {
                    i.checked_sub(1).unwrap_or(count.saturating_sub(1))
                };
                index.set(next);
            };
            // The rail: one segment per pin, sliding to follow past four.
            let shown = move || n.get().clamp(1, RAIL_SHOWN);
            let seg = move || {
                let v = f32::from(u8::try_from(shown()).unwrap_or(4));
                (RAIL - (v - 1.0) * RAIL_GAP) / v
            };
            let rail = div()
                .named("pinned-message-rail")
                .aria_hidden(true)
                .position(Position::Relative)
                .width(2.0)
                .height(RAIL)
                .flex_shrink(0.0)
                .radius(1.0)
                .overflow(Overflow::Hidden)
                .child(
                    div()
                        .named("pinned-message-rail-track")
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .right(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .row_gap(RAIL_GAP)
                        .translate_y(move || {
                            let start = f32::from(u16::try_from(rail_start(at.get(), n.get())).unwrap_or(0));
                            gui::Calc::px(-start * (seg() + RAIL_GAP))
                        })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::DISCLOSE * 1000.0)
                        .child(dynamic_view(
                            move || n.get(),
                            move |count| {
                                let mut col = div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .row_gap(RAIL_GAP);
                                for i in 0..*count {
                                    col = col.child(
                                        div()
                                            .named("pinned-message-segment")
                                            .width(2.0)
                                            .height(seg)
                                            .flex_shrink(0.0)
                                            .radius(1.0)
                                            .background(move || {
                                                if at.get() == i {
                                                    c.get().accent
                                                } else {
                                                    c.get().border_strong
                                                }
                                            }),
                                    );
                                }
                                col
                            },
                        )),
                );
            // The excerpt: "Pinned · 2 of 3" over the author and the text.
            let (pinned_l, pos_l) = (labels.pinned.clone(), labels.position.clone());
            let pos_2 = pos_l.clone();
            let head = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(4.0)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .font_weight(500)
                .icon_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(icon(Icon::Svg(&PIN)).aria_hidden(true))
                .child(gui::text(pinned_l.clone()))
                .child(show(
                    move || n.get() > 1,
                    move || {
                        let pos = pos_l.clone();
                        div()
                            .named("pinned-message-position")
                            .font_weight(400)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle)
                            .child(text_bound(move || {
                                format!(
                                    "· {}",
                                    pos.replace("{n}", &at.get().saturating_add(1).to_string())
                                        .replace("{count}", &n.get().to_string())
                                )
                            }))
                    },
                ));
            let excerpt = div()
                .named("pinned-message-excerpt")
                .min_width(0.0)
                .text_size(13.0)
                .line_height(LineHeight::Px(18.0))
                .text_color(move || c.get().fg)
                .child(dynamic_view(
                    move || current.get(),
                    |pin| {
                        let Some(pin) = pin.clone() else {
                            return div().into_element();
                        };
                        let line = gui::text("");
                        let line = match pin.author {
                            Some(a) => line.span(gui::span(format!("{a}: ")).font_weight(500)),
                            None => line,
                        };
                        line.span(pin.text)
                            .line_clamp(1)
                            .animation(motion::fade_in(motion::FAST))
                            .into_element()
                    },
                ));
            let ji = Interaction::new();
            let name = move || {
                let Some(pin) = current.get() else {
                    return pinned_l.clone();
                };
                let mut s = pinned_l.clone();
                if n.get() > 1 {
                    s.push_str(", ");
                    s.push_str(
                        &pos_2
                            .replace("{n}", &at.get().saturating_add(1).to_string())
                            .replace("{count}", &n.get().to_string()),
                    );
                }
                s.push_str(": ");
                if let Some(a) = pin.author {
                    s.push_str(&a);
                    s.push_str(": ");
                }
                s.push_str(&pin.text);
                s
            };
            let p_click = press;
            let jump = div()
                .named("pinned-message-jump")
                .interaction(ji)
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(name()))
                .disabled(move || off.get())
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(10.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .height(40.0)
                .padding_left(6.0)
                .padding_right(8.0)
                .radius(move || c.get().radius.md)
                .cursor(Cursor::Pointer)
                .opacity(move || if off.get() { 0.5 } else { 1.0 })
                .background(move || (ji.hovered() && !off.get()).then(|| c.get().fill_hover))
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || ji.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| p_click())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::ArrowDown) {
                        step(true);
                        true
                    } else if ev.is(NamedKey::ArrowUp) {
                        step(false);
                        true
                    } else {
                        false
                    }
                })
                .child(rail)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(head)
                        .child(excerpt),
                );
            let jump = motion::pressable(jump, ji, 0.99);
            // The list of every pin.
            let list = {
                let all_l = labels.all.clone();
                move || {
                    let open = Signal::new(false);
                    let name = all_l.clone();
                    let trigger = icon_button(
                        c,
                        "pinned-message-list",
                        28.0,
                        move || name.clone(),
                        glyph(Icon::Svg(&LIST)),
                    )
                    .aria_expanded(move || Some(open.get()))
                    .unavailable(move || off.get());
                    let jump_to = jump_to.clone();
                    popover(trigger, move |p| {
                        p.width(320.0).child(
                            div()
                                .named("pinned-message-all")
                                .role(Role::List)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .child(gui::component::each(
                                    move || all.get(),
                                    |p| p.id.clone(),
                                    move |row| {
                                        let jump_to = jump_to.clone();
                                        let ri = Interaction::new();
                                        let text_of = move || row.with_item(|p| p.text.clone());
                                        let author_of = move || row.with_item(|p| p.author.clone().unwrap_or_default());
                                        let i_of = move || row.index();
                                        div()
                                            .named("pinned-message-item")
                                            .interaction(ri)
                                            .role(Role::ListItem)
                                            .focusable()
                                            .aria_current(move || (at.get() == i_of()).then_some(AriaCurrent::True))
                                            .aria_label(move || {
                                                let a = author_of();
                                                Some(if a.is_empty() {
                                                    text_of()
                                                } else {
                                                    format!("{a}: {}", text_of())
                                                })
                                            })
                                            .display(Display::Flex)
                                            .flex_direction(FlexDirection::Column)
                                            .padding_x(8.0)
                                            .padding_y(6.0)
                                            .radius(move || c.get().radius.sm)
                                            .cursor(Cursor::Pointer)
                                            .background(move || {
                                                if ri.hovered() || ri.focus_visible() {
                                                    Some(c.get().fill_hover)
                                                } else if at.get() == i_of() {
                                                    Some(c.get().fill)
                                                } else {
                                                    None
                                                }
                                            })
                                            .on_click({
                                                let jump_to = jump_to.clone();
                                                move |_| {
                                                    let i = gui::untrack(|| row.index());
                                                    jump_to(i);
                                                    index.set(i);
                                                    open.set(false);
                                                }
                                            })
                                            .on_key_down({
                                                move |ev| {
                                                    let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                                                    if hit {
                                                        let i = gui::untrack(|| row.index());
                                                        jump_to(i);
                                                        index.set(i);
                                                        open.set(false);
                                                    }
                                                    hit
                                                }
                                            })
                                            .child(
                                                text_bound(author_of)
                                                    .text_size(12.0)
                                                    .font_weight(500)
                                                    .text_color(move || c.get().fg_muted),
                                            )
                                            .child(text_bound(text_of).text_size(13.0).text_color(move || c.get().fg))
                                    },
                                )),
                        )
                    })
                    .open(open)
                }
            };
            let unpin = {
                let un = on_unpin.clone();
                let name = labels.unpin.clone();
                move || {
                    let un = un.clone();
                    let name = name.clone();
                    icon_button(c, "pinned-message-unpin", 28.0, move || name.clone(), glyph(Icon::X))
                        .unavailable(move || off.get())
                        .on_click(move |_| {
                            if !off.get_untracked()
                                && let Some(pin) = current.get_untracked()
                            {
                                call(un.as_ref(), pin.id);
                            }
                        })
                }
            };
            let has_unpin = on_unpin.is_some();
            div()
                .named("pinned-message")
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(4.0)
                .height(48.0)
                .min_width(0.0)
                .padding_left(8.0)
                .padding_right(6.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg)
                .child(jump)
                .child(show(move || n.get() > 1, list))
                .when(has_unpin, |d| d.child(unpin()))
        })
        .into_element()
    }
}
