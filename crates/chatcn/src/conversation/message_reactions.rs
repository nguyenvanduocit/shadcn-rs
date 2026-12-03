//! Message reactions: icons with meanings (Agree, Done, Looking), not emoji, so the row stays as calm as the chrome
//! around it. Your own reactions wear an accent tint and edge; a tooltip names who reacted ("You, Bao Tran and 2
//! others"). Counts roll per digit, keyed from the ones, so 9 becoming 10 rolls the ones and adds a column while the
//! rest of the row stays still. The add button opens a grid of the options that shows which you already chose.
//!
//! Chips are toggle buttons named by meaning and count; the rolling digits are hidden from the reader. Chips that
//! arrive after mount grow in from 0.96 with a fade; the ones there at mount appear at once. Reduced motion changes
//! digits at once.

use std::rc::Rc;

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Calc, Callback, Computed, Div, Element, FocusHandle, Icon, KeyEvent, NamedKey, Role, Signal, Toggled, div, icon,
    text_bound,
};

use crate::conversation::conversation_divider::group_digits;
use crate::conversation::parts::call;
use crate::motion;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A reaction on a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    /// Its id, the option's.
    pub id: String,
    /// Its glyph.
    pub icon: Icon,
    /// What it means: "Agree".
    pub label: String,
    /// How many reacted.
    pub count: u64,
    /// Whether the reader did.
    pub reacted: bool,
    /// Who else reacted, by name, most relevant first.
    pub people: Vec<String>,
}

impl Reaction {
    /// `count` reactions of `id`, meaning `label`.
    pub fn new(id: impl Into<String>, icon: Icon, label: impl Into<String>, count: u64) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            count,
            reacted: false,
            people: Vec::new(),
        }
    }

    /// The reader reacted too.
    #[must_use]
    pub fn reacted(mut self, reacted: bool) -> Self {
        self.reacted = reacted;
        self
    }

    /// Who else reacted.
    #[must_use]
    pub fn people(mut self, people: Vec<String>) -> Self {
        self.people = people;
        self
    }
}

/// What the picker offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionOption {
    /// The id a pick toggles.
    pub id: String,
    /// Its glyph.
    pub icon: Icon,
    /// What it means.
    pub label: String,
}

impl ReactionOption {
    /// The option `id`, drawn as `icon`, meaning `label`.
    pub fn new(id: impl Into<String>, icon: Icon, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
        }
    }
}

/// The strings the row says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReactionLabels {
    /// "Add reaction".
    pub add_label: String,
    /// "You".
    pub you: String,
}

impl Default for ReactionLabels {
    fn default() -> Self {
        Self {
            add_label: "Add reaction".to_owned(),
            you: "You".to_owned(),
        }
    }
}

impl ReactionLabels {
    setters!(add_label: String, you: String);
}

/// Who reacted, for the tooltip: "You, Bao Tran and 2 others", at most two names.
#[must_use]
pub fn reaction_people(r: &Reaction, you: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    if r.reacted {
        names.push(you);
    }
    names.extend(r.people.iter().map(String::as_str));
    names.truncate(2);
    let named = u64::try_from(names.len()).unwrap_or(u64::MAX);
    let rest = r.count.saturating_sub(named);
    match (names.as_slice(), rest) {
        ([], 0) => String::new(),
        ([], n) => format!("{n} {}", if n == 1 { "person" } else { "people" }),
        ([a], 0) => (*a).to_owned(),
        ([a, b], 0) => format!("{a} and {b}"),
        (all, n) => format!("{} and {n} other{}", all.join(", "), if n == 1 { "" } else { "s" }),
    }
}

/// A row of reactions.
#[must_use = "message reactions do nothing until they are placed"]
pub struct MessageReactions {
    reactions: Value<Vec<Reaction>>,
    options: Vec<ReactionOption>,
    on_toggle: Option<Callback<String>>,
    disabled: Value<bool>,
    labels: ReactionLabels,
}

/// The reactions `reactions`.
pub fn message_reactions<M>(reactions: impl IntoValue<Vec<Reaction>, M>) -> MessageReactions {
    MessageReactions {
        reactions: reactions.into_value(),
        options: Vec::new(),
        on_toggle: None,
        disabled: Value::Fixed(false),
        labels: ReactionLabels::default(),
    }
}

impl MessageReactions {
    /// What the picker offers; no picker without options.
    pub fn options(mut self, options: Vec<ReactionOption>) -> Self {
        self.options = options;
        self
    }

    /// Add or remove the reader's reaction of an id.
    pub fn on_toggle(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_toggle = Some(Callback::new(f));
        self
    }

    /// Whether the row only shows.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// The strings, for translation.
    pub fn labels(mut self, labels: ReactionLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The height of a rolling digit.
const DIGIT: f32 = 16.0;

/// The count's characters keyed from the ones: (place, char).
fn places(count: u64) -> Vec<(usize, char)> {
    group_digits(count)
        .chars()
        .rev()
        .enumerate()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// A count that rolls per digit; hidden from the reader, who hears the chip's name.
fn rolling(count: impl Fn() -> u64 + 'static) -> Div {
    div()
        .named("message-reaction-count")
        .aria_hidden(true)
        .display(Display::Flex)
        .tabular_nums(true)
        .child(each(
            move || places(count()),
            |(place, _)| *place,
            move |row| {
                // Every fourth place from the ones holds the thousands comma.
                if row.key() % 4 == 3 {
                    return gui::text(",").into_element();
                }
                let digit = Computed::new(move || {
                    row.with_item(|(_, ch)| ch.to_digit(10).and_then(|d| u8::try_from(d).ok()).unwrap_or(0))
                });
                let roll = div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .translate_y(move || Calc::px(-DIGIT * f32::from(digit.get())))
                    .children((0..10).map(|d| {
                        div()
                            .height(DIGIT)
                            .line_height(LineHeight::Px(DIGIT))
                            .child(gui::text(d.to_string()))
                    }));
                let roll = if motion::reduced() {
                    roll
                } else {
                    roll.transition(Properties::TRANSFORM)
                        .duration_ms(200.0)
                        .ease(motion::EASE_OUT)
                };
                div()
                    .named("message-reaction-digit")
                    .height(DIGIT)
                    .overflow(Overflow::Hidden)
                    .child(roll)
                    .into_element()
            },
        ))
}

/// One chip: the glyph and the rolling count, pressed when the reader reacted.
fn chip(
    c: ChatcnHandle,
    item: Computed<Reaction>,
    off: Computed<bool>,
    fresh: bool,
    you: String,
    toggle: impl Fn(String) + Clone + 'static,
) -> Element {
    let i = Interaction::new();
    let mine = move || item.with(|r| r.reacted);
    let pick = toggle.clone();
    let el = div()
        .named("message-reaction")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .unavailable(move || off.get())
        .aria_label(move || Some(item.with(|r| format!("{}, {}", r.label, r.count))))
        .aria_pressed(move || Some(if mine() { Toggled::True } else { Toggled::False }))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(24.0)
        .padding_x(8.0)
        .hit_slop(10.0)
        .radius(9999.0)
        .border(1.0)
        .icon_size(14.0)
        .text_size(12.0)
        .font_weight(500)
        .cursor(move || (!off.get()).then_some(Cursor::Pointer))
        .opacity(move || if off.get() { 0.5 } else { 1.0 })
        .border_color(move || {
            if mine() {
                c.get().fg_subtle
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .background(move || {
            if mine() {
                c.get().fill_active
            } else if i.hovered() && !off.get() {
                c.get().fill_hover
            } else {
                c.get().fill
            }
        })
        .text_color(move || if mine() { c.get().fg } else { c.get().fg_muted })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if !off.get_untracked() {
                pick(item.with_untracked(|r| r.id.clone()));
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
            if hit && !off.get_untracked() {
                toggle(item.with_untracked(|r| r.id.clone()));
            }
            hit
        })
        .child(div().display(Display::Flex).child(gui::component::dynamic_view(
            move || item.with(|r| r.icon),
            |g| icon(*g).into_element(),
        )))
        .child(rolling(move || item.with(|r| r.count)));
    let el = motion::pressable(el, i, motion::PRESS_SCALE);
    let el = if fresh {
        el.animation(motion::enter(motion::FAST))
    } else {
        el
    };
    shadcn::tooltip(el, text_bound(move || item.with(|r| reaction_people(r, &you)))).into_element()
}

/// The picker: a grid of the options, four to a row, roving with the arrows.
fn picker(
    c: ChatcnHandle,
    options: Rc<Vec<ReactionOption>>,
    chosen: Computed<Vec<String>>,
    pick: impl Fn(String) + Clone + 'static,
) -> Div {
    const COLUMNS: usize = 4;
    let n = options.len();
    let focus: Rc<Vec<FocusHandle>> = Rc::new((0..n).map(|_| FocusHandle::new()).collect());
    let stop = Signal::new(0_usize);
    let mut grid = div()
        .named("message-reaction-picker")
        .role(Role::Group)
        .aria_label("Reactions".to_owned())
        .display(Display::Flex)
        .flex_wrap(true)
        .width(4.0 * 32.0 + 3.0 * 2.0)
        .gap(2.0);
    for (at, option) in options.iter().enumerate() {
        let i = Interaction::new();
        let id = option.id.clone();
        let (id1, id2) = (id.clone(), id.clone());
        let pick = pick.clone();
        let pick_key = pick.clone();
        let handles = Rc::clone(&focus);
        let on = move || chosen.with(|c| c.contains(&id1));
        let on2 = on.clone();
        grid = grid.child(
            div()
                .named("message-reaction-option")
                .interaction(i)
                .role(Role::Button)
                .track_focus(focus.get(at).cloned().unwrap_or_default())
                .tab_stop(move || stop.get() == at)
                .aria_label(option.label.clone())
                .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .size(32.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .icon_size(16.0)
                .cursor(Cursor::Pointer)
                .background(move || {
                    if on2() {
                        Some(c.get().fill_active)
                    } else {
                        i.hovered().then(|| c.get().fill_hover)
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| pick(id2.clone()))
                .on_key_down(move |ev: &KeyEvent| {
                    let last = n.saturating_sub(1);
                    let next = if ev.is(NamedKey::ArrowRight) {
                        at.saturating_add(1).min(last)
                    } else if ev.is(NamedKey::ArrowLeft) {
                        at.saturating_sub(1)
                    } else if ev.is(NamedKey::ArrowDown) {
                        at.saturating_add(COLUMNS).min(last)
                    } else if ev.is(NamedKey::ArrowUp) {
                        at.saturating_sub(COLUMNS)
                    } else if ev.is(NamedKey::Home) {
                        0
                    } else if ev.is(NamedKey::End) {
                        last
                    } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        pick_key(id.clone());
                        return true;
                    } else {
                        return false;
                    };
                    stop.set(next);
                    if let Some(h) = handles.get(next) {
                        h.focus();
                    }
                    true
                })
                .child(icon(option.icon)),
        );
    }
    grid
}

impl IntoElement for MessageReactions {
    fn into_element(self) -> Element {
        let Self {
            reactions,
            options,
            on_toggle,
            disabled,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let rs = reactions.clone();
            let all = Computed::new(move || crate::read(&rs));
            let d = disabled.clone();
            let off = Computed::new(move || crate::read(&d));
            // The chips there at mount appear at once; later ones grow in.
            let first: Rc<Vec<String>> =
                Rc::new(gui::untrack(|| all.with(|r| r.iter().map(|r| r.id.clone()).collect())));
            let on_toggle = on_toggle.clone();
            let toggle = move |id: String| call(on_toggle.as_ref(), id);
            let you = labels.you.clone();
            let t = toggle.clone();
            let chips = each(
                move || all.get(),
                |r: &Reaction| r.id.clone(),
                move |row| {
                    let fresh = !first.contains(&row.key());
                    let item = Computed::new(move || row.with_item(Clone::clone));
                    chip(c, item, off, fresh, you.clone(), t.clone())
                },
            );
            let options = Rc::new(options.clone());
            let open = Signal::new(false);
            let add = (!options.is_empty()).then(|| {
                let chosen = Computed::new(move || {
                    all.with(|r| r.iter().filter(|r| r.reacted).map(|r| r.id.clone()).collect::<Vec<_>>())
                });
                let i = Interaction::new();
                let name = labels.add_label.clone();
                let trigger = div()
                    .named("message-reaction-add")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .unavailable(move || off.get())
                    .aria_label(name)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(1.0)
                    .height(24.0)
                    .padding_x(6.0)
                    .hit_slop(10.0)
                    .radius(9999.0)
                    .cursor(move || (!off.get()).then_some(Cursor::Pointer))
                    .opacity(move || if off.get() { 0.5 } else { 1.0 })
                    .text_color(move || {
                        if i.hovered() {
                            c.get().fg_muted
                        } else {
                            c.get().fg_subtle
                        }
                    })
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .child(icon(Icon::Smile).size(14.0))
                    .child(icon(Icon::Plus).size(10.0));
                let pick = toggle.clone();
                let options = Rc::clone(&options);
                popover(trigger, move |p| {
                    p.padding(4.0).child(picker(c, options, chosen, move |id| {
                        open.set(false);
                        pick(id);
                    }))
                })
                .open(open)
            });
            div()
                .named("message-reactions")
                .role(Role::Group)
                .aria_label("Reactions".to_owned())
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(6.0)
                .child(chips)
                .when_some(add, gui::Div::child)
        })
        .into_element()
    }
}
