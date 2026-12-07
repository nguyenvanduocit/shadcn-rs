//! Quick replies: choices the model offers inline. A single pick sends at once; multi select collects picks for one
//! Send; Other opens a field for anything the options missed. Once answered, the replies lock to a record of the
//! answer. The options are a toolbar with one Tab stop: the arrows, Home and End move, 1 to 9 pick.

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, TextField, div, icon, text_bound,
};
use primitives::{Availability, Keymap, Roving, RovingItem};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use super::parts::block;
use crate::agents::parts::{Latest, announcer};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One choice.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct QuickReplyOption {
    /// What is sent.
    pub value: String,
    /// What is shown.
    pub label: String,
    /// A line under the label, in the list layout.
    pub description: Option<String>,
    /// Not offered.
    pub disabled: bool,
}

impl QuickReplyOption {
    /// `value` shown as `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(description: Option<String>, disabled: bool);
}

/// What was answered: the picked values, and what was typed in Other.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct QuickReplyAnswer {
    /// The values picked, in the options' order.
    pub values: Vec<String>,
    /// The text typed in Other.
    pub other: Option<String>,
}

/// One pick, or several and Send.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum QuickRepliesMode {
    /// The first pick sends.
    #[default]
    Single,
    /// Picks toggle; Send sends them.
    Multi,
}

/// Chips in a row, or full-width rows with descriptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum QuickRepliesLayout {
    /// Chips.
    #[default]
    Chips,
    /// Rows.
    List,
}

/// Every other string the replies show or announce.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuickRepliesLabels {
    /// "answered".
    pub answered: String,
    /// "Pick any".
    pub pick_any: String,
    /// "Pick up to".
    pub pick_up_to: String,
    /// "Pick at least".
    pub pick_at_least: String,
    /// "Sent".
    pub sent: String,
    /// "Close".
    pub close: String,
}

impl Default for QuickRepliesLabels {
    fn default() -> Self {
        Self {
            answered: "answered".to_owned(),
            pick_any: "Pick any".to_owned(),
            pick_up_to: "Pick up to".to_owned(),
            pick_at_least: "Pick at least".to_owned(),
            sent: "Sent".to_owned(),
            close: "Close".to_owned(),
        }
    }
}

/// Quick replies.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct QuickRepliesProps {
    /// The choices.
    pub options: Vec<QuickReplyOption>,
    /// Single or multi.
    pub mode: QuickRepliesMode,
    /// Offer Other, a free text answer.
    pub allow_other: bool,
    /// "Other…".
    pub other_label: String,
    /// The Other field's placeholder.
    pub other_placeholder: String,
    /// "Send".
    pub send_label: String,
    /// The fewest picks Send takes (multi). Default 1.
    pub min: usize,
    /// The most picks (multi); options past it disable.
    pub max: Option<usize>,
    /// Called once with the answer.
    pub on_submit: Option<Callback<QuickReplyAnswer>>,
    /// The answer, controlled: given, the replies are locked to it (a thread from history).
    pub answer: Option<QuickReplyAnswer>,
    /// The answer the replies start locked to, uncontrolled.
    pub default_answer: Option<QuickReplyAnswer>,
    /// Nothing can be picked (the agent is still running).
    pub disabled: bool,
    /// Chips or rows.
    pub layout: QuickRepliesLayout,
    /// 1 to 9 shown in a key cap and active while focus is inside. Default on.
    pub shortcuts: bool,
    /// The question, which names the toolbar.
    pub label: String,
    /// Placeholder chips while options stream in.
    pub loading: bool,
    /// How many placeholders. Default 3.
    pub expected_count: usize,
    /// Every other string.
    pub labels: QuickRepliesLabels,
}

impl Default for QuickRepliesProps {
    fn default() -> Self {
        Self {
            options: Vec::new(),
            mode: QuickRepliesMode::Single,
            allow_other: false,
            other_label: "Other\u{2026}".to_owned(),
            other_placeholder: "Type your answer".to_owned(),
            send_label: "Send".to_owned(),
            min: 1,
            max: None,
            on_submit: None,
            answer: None,
            default_answer: None,
            disabled: false,
            layout: QuickRepliesLayout::Chips,
            shortcuts: true,
            label: String::new(),
            loading: false,
            expected_count: 3,
            labels: QuickRepliesLabels::default(),
        }
    }
}

impl QuickRepliesProps {
    /// `options` for the question `label`.
    #[must_use]
    pub fn new(label: impl Into<String>, options: Vec<QuickReplyOption>) -> Self {
        Self {
            label: label.into(),
            options,
            ..Self::default()
        }
    }

    setters!(
        options: Vec<QuickReplyOption>,
        mode: QuickRepliesMode,
        allow_other: bool,
        other_label: String,
        other_placeholder: String,
        send_label: String,
        min: usize,
        max: Option<usize>,
        answer: Option<QuickReplyAnswer>,
        default_answer: Option<QuickReplyAnswer>,
        disabled: bool,
        layout: QuickRepliesLayout,
        shortcuts: bool,
        label: String,
        loading: bool,
        expected_count: usize,
        labels: QuickRepliesLabels,
    );

    /// Answering calls `f`, once.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(QuickReplyAnswer) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// The hint beside Send: "Pick any", "Pick up to 2".
    #[must_use]
    pub fn hint(&self) -> String {
        let l = &self.labels;
        match self.max {
            Some(m) => format!("{} {m}", l.pick_up_to),
            None if self.min > 1 => format!("{} {}", l.pick_at_least, self.min),
            None => l.pick_any.clone(),
        }
    }

    /// The answer in words: the picked labels and Other's text.
    #[must_use]
    pub fn answer_words(&self, a: &QuickReplyAnswer) -> String {
        let mut out: Vec<String> = self
            .options
            .iter()
            .filter(|o| a.values.contains(&o.value))
            .map(|o| o.label.clone())
            .collect();
        // Values no option names any more are kept as they were sent.
        out.extend(
            a.values
                .iter()
                .filter(|v| !self.options.iter().any(|o| &&o.value == v))
                .cloned(),
        );
        out.extend(a.other.clone());
        out.join(", ")
    }
}

/// What the instance keeps.
#[derive(Clone, Copy)]
struct Replies {
    c: ChatcnHandle,
    data: Computed<QuickRepliesProps>,
    latest: Latest<QuickRepliesProps>,
    /// The answer given here, when the caller passes none.
    local: Signal<Option<QuickReplyAnswer>>,
    /// The multi picks, by value.
    picks: Signal<Vec<String>>,
    /// Other's field is open.
    other_open: Signal<bool>,
    /// The Other chip asked to take focus (Escape in the field); its row serves the ask.
    focus_other: Signal<bool>,
    roving: Roving<String>,
    said: Signal<String>,
}

/// The value Other's chip uses in the roving group: one no option can have.
const OTHER: &str = "\u{0}other";

impl Replies {
    fn answer(self) -> Option<QuickReplyAnswer> {
        self.data.with(|p| p.answer.clone()).or_else(|| self.local.get())
    }

    fn locked_now(self) -> bool {
        gui::untrack(|| self.answer().is_some() || self.data.with(|p| p.disabled || p.loading))
    }

    /// Send `a`, once: no answer is taken after the first, from any entry point.
    fn send(self, a: QuickReplyAnswer) {
        if self.locked_now() {
            return;
        }
        let words = self.latest.now(|p| p.answer_words(&a));
        self.local.set(Some(a.clone()));
        self.other_open.set(false);
        self.said
            .set(format!("{}: {words}", self.latest.now(|p| p.labels.sent.clone())));
        if let Some(cb) = self.latest.now(|p| p.on_submit.clone()) {
            let _ = cb.call(a);
        }
    }

    fn multi(self) -> bool {
        self.data.with(|p| p.mode == QuickRepliesMode::Multi)
    }

    /// Whether `value` may be picked now (not disabled, not past max, not locked).
    fn pickable(self, value: &str) -> bool {
        let picked = self.picks.with(|p| p.iter().any(|v| v == value));
        self.data.with(|p| {
            let opt = p.options.iter().find(|o| o.value == value);
            let full = p.mode == QuickRepliesMode::Multi && p.max.is_some_and(|m| self.picks.with(Vec::len) >= m);
            !p.disabled && opt.is_some_and(|o| !o.disabled) && (picked || !full)
        })
    }

    /// Pick (single: send) or toggle (multi) `value`.
    fn pick(self, value: String) {
        if self.locked_now() || !gui::untrack(|| self.pickable(&value)) {
            return;
        }
        if gui::untrack(|| self.multi()) {
            self.picks.update(|p| {
                if let Some(i) = p.iter().position(|v| *v == value) {
                    p.remove(i);
                } else {
                    p.push(value);
                }
            });
        } else {
            self.send(QuickReplyAnswer {
                values: vec![value],
                other: None,
            });
        }
    }

    /// Send the multi picks (and Other's text), if there are enough.
    fn send_picks(self, other: Option<String>) {
        let other = other.map(|o| o.trim().to_owned()).filter(|o| !o.is_empty());
        let picks = self.picks.get_untracked();
        let (values, min) = self.latest.now(|p| (live_picks(p, &picks), p.min));
        if values.len().saturating_add(usize::from(other.is_some())) < min.max(1) {
            return;
        }
        self.send(QuickReplyAnswer { values, other });
    }

    fn can_send(self) -> bool {
        self.picks.with(|picks| {
            self.data
                .with(|p| live_picks(p, picks).len() >= p.min.max(1) && !p.disabled)
        })
    }
}

/// The picks that can be sent now, in the options' order: those still among the options and not disabled.
fn live_picks(p: &QuickRepliesProps, picks: &[String]) -> Vec<String> {
    p.options
        .iter()
        .filter(|o| !o.disabled && picks.contains(&o.value))
        .map(|o| o.value.clone())
        .collect()
}

/// Quick replies showing `props` (a value, or a closure).
pub fn quick_replies<M>(props: impl IntoValue<QuickRepliesProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Replies {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_answer.clone()))),
            picks: Signal::new(Vec::new()),
            other_open: Signal::new(false),
            focus_other: Signal::new(false),
            roving: Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None)),
            said: Signal::new(String::new()),
        };
        // A pick whose option went away or was disabled is dropped, so it is neither shown as picked nor sent.
        gui::watch(
            move || {
                data.with(|p| {
                    p.options
                        .iter()
                        .filter(|o| !o.disabled)
                        .map(|o| o.value.clone())
                        .collect::<Vec<_>>()
                })
            },
            move |live: &Vec<String>, _| {
                if k.picks.with_untracked(|p| p.iter().any(|v| !live.contains(v))) {
                    k.picks.update(|p| p.retain(|v| live.contains(v)));
                }
            },
        );
        // Options rise in once, the first time any appear; never again.
        let risen = Signal::new(gui::untrack(|| data.with(|p| !p.options.is_empty())));
        div()
            .named("quick-replies")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .text_color(move || c.get().fg)
            .child(announcer("quick-replies-status", move || {
                let s = k.said.get();
                (!s.is_empty()).then_some(s)
            }))
            .child(dynamic_view(
                move || (k.answer().is_some(), data.with(|p| p.loading)),
                move |state: &(bool, bool)| match *state {
                    (true, _) => answered(k).into_element(),
                    (false, true) => placeholders(k).into_element(),
                    (false, false) => {
                        let first = !risen.get_untracked();
                        risen.set(true);
                        open(k, first).into_element()
                    }
                },
            ))
    })
    .into_element()
}

fn placeholders(k: Replies) -> Div {
    let Replies { c, data, .. } = k;
    div()
        .named("quick-replies-loading")
        .aria_label("Loading replies")
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(8.0)
        .child(each(
            move || (0..data.with(|p| p.expected_count.clamp(1, 9))).collect::<Vec<_>>(),
            |i: &usize| *i,
            move |row| {
                let w = [96.0, 128.0, 84.0, 112.0];
                block(c, Some(w.get(row.key() % 4).copied().unwrap_or(96.0)), 32.0)
                    .named("quick-replies-placeholder")
                    .radius(999.0)
            },
        ))
}

fn answered(k: Replies) -> Div {
    let Replies { c, data, .. } = k;
    div()
        .named("quick-replies-answered")
        .role(Role::Group)
        .aria_label(move || {
            let a = k.answer().unwrap_or_default();
            data.with(|p| Some(format!("{}, {}: {}", p.label, p.labels.answered, p.answer_words(&a))))
        })
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(8.0)
        .child(each(
            move || {
                let a = k.answer().unwrap_or_default();
                let mut out: Vec<(bool, String)> = data.with(|p| {
                    a.values
                        .iter()
                        .map(|v| {
                            let label = p
                                .options
                                .iter()
                                .find(|o| &o.value == v)
                                .map_or_else(|| v.clone(), |o| o.label.clone());
                            (false, label)
                        })
                        .collect()
                });
                out.extend(a.other.map(|o| (true, o)));
                out.into_iter().enumerate().collect::<Vec<_>>()
            },
            |(i, _): &(usize, (bool, String))| *i,
            move |row| {
                div()
                    .named("quick-replies-chosen")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .height(32.0)
                    .padding_x(12.0)
                    .radius(999.0)
                    .background(move || c.get().fill_active)
                    .text_size(13.0)
                    .font_weight(500)
                    .child(dynamic_view(
                        move || row.with_item(|(_, (other, _))| *other),
                        |other: &bool| {
                            icon(if *other { Icon::Pencil } else { Icon::Check })
                                .size(12.0)
                                .into_element()
                        },
                    ))
                    .child(text_bound(move || row.with_item(|(_, (_, l))| l.clone())))
            },
        ))
}

/// The live replies: the toolbar of options, Other's field, and Send in multi mode.
fn open(k: Replies, first: bool) -> Div {
    let Replies { c, data, .. } = k;
    let field = TextField::new(String::new());
    // Opening Other moves focus into its field.
    gui::watch(
        move || k.other_open.get(),
        move |on: &bool, _| {
            if *on {
                field.focus.focus();
            }
        },
    );
    let on_keys = move |ev: &gui::KeyEvent| {
        if k.locked_now() {
            return false;
        }
        // 1 to 9 pick while focus is inside (never from Other's field, where digits are text).
        if gui::untrack(|| data.with(|p| p.shortcuts))
            && gui::focus::focused() != Some(field.focus.id())
            && let Some(d) = ev.text.as_deref().and_then(|t| t.parse::<usize>().ok())
            && (1..=9).contains(&d)
            && !ev.modifiers.command
            && !ev.modifiers.control
            && !ev.modifiers.alt
        {
            let target = k.latest.now(|p| {
                let n = p.options.len();
                if d <= n {
                    p.options.get(d.saturating_sub(1)).map(|o| o.value.clone())
                } else if d == n.saturating_add(1) && p.allow_other {
                    Some(OTHER.to_owned())
                } else {
                    None
                }
            });
            match target {
                Some(v) if v == OTHER => k.other_open.set(!k.other_open.get_untracked()),
                Some(v) => k.pick(v),
                None => return false,
            }
            return true;
        }
        if ev.is(NamedKey::Enter) && (ev.modifiers.command || ev.modifiers.control) && gui::untrack(|| k.multi()) {
            k.send_picks(gui::untrack(|| k.other_open.get().then(|| field.text())));
            return true;
        }
        false
    };
    let toolbar = div()
        .named("quick-replies-options")
        .role(Role::Toolbar)
        .aria_label(move || Some(data.with(|p| p.label.clone())))
        .display(Display::Flex)
        .flex_wrap(move || data.with(|p| p.layout == QuickRepliesLayout::Chips))
        .flex_direction(move || {
            if data.with(|p| p.layout == QuickRepliesLayout::List) {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            }
        })
        .gap(move || {
            if data.with(|p| p.layout == QuickRepliesLayout::List) {
                6.0
            } else {
                8.0
            }
        })
        .child(each(
            move || data.with(|p| p.options.clone()),
            |o: &QuickReplyOption| o.value.clone(),
            move |row| option(k, row, first),
        ))
        .child(show(move || data.with(|p| p.allow_other), move || other_chip(k)));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .on_key_down(on_keys)
        .child(toolbar)
        .child(show(move || k.other_open.get(), move || other_field(k, field)))
        .child(show(
            move || k.multi(),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(12.0)
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("quick-replies-send")
                            .aria_label(move || Some(data.with(|p| p.send_label.clone())))
                            // Cmd or Ctrl+Enter sends the picks from anywhere in the group.
                            .aria_keyshortcuts("Meta+Enter Control+Enter")
                            .disabled(move || !k.can_send())
                            .on_click(move |_| k.send_picks(gui::untrack(|| k.other_open.get().then(|| field.text()))))
                            .child(text_bound(move || data.with(|p| p.send_label.clone())))
                            .into_div(),
                    )
                    .child(
                        text_bound(move || data.with(QuickRepliesProps::hint))
                            .named("quick-replies-hint")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
}

/// The key cap before a label: "1".
fn key_cap(c: ChatcnHandle, n: impl Fn() -> String + 'static) -> Div {
    div()
        .aria_hidden(true)
        .size(18.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.xs)
        .background(move || c.get().fill)
        .text_size(11.0)
        .tabular_nums(true)
        .text_color(move || c.get().fg_subtle)
        .child(text_bound(n))
}

/// What a chip and a list row share: focus in the roving group, press motion, the pressed look.
fn chip_base(k: Replies, name: &'static str, i: gui::Interaction, pressed: impl Fn() -> bool + Copy + 'static) -> Div {
    let Replies { c, data, .. } = k;
    let list = move || data.with(|p| p.layout == QuickRepliesLayout::List);
    let d = div()
        .named(name)
        .focusable()
        .interaction(i)
        .cursor(Cursor::Pointer)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(move || if list() { 52.0 } else { 32.0 })
        .padding_x(move || if list() { 12.0 } else { 8.0 })
        .padding_y(move || if list() { 8.0 } else { 0.0 })
        .radius(move || if list() { c.get().radius.lg } else { 999.0 })
        .border(1.0)
        .border_color(move || {
            if pressed() {
                c.get().border_strong
            } else {
                c.get().border
            }
        })
        .background(move || {
            let t = c.get();
            if pressed() {
                t.fill_active
            } else if i.hovered() {
                t.fill_hover
            } else {
                t.card
            }
        })
        .text_size(13.0)
        .font_weight(500)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    motion::pressable(d, i, motion::PRESS_SCALE)
}

fn option(k: Replies, row: Row<QuickReplyOption, String>, first: bool) -> Div {
    let Replies { c, data, roving, .. } = k;
    let focus = FocusHandle::new();
    let i = gui::Interaction::new();
    let value = move || row.with_item(|o| o.value.clone());
    let pressed = move || k.multi() && k.picks.with(|p| row.with_item(|o| p.contains(&o.value)));
    let available = move || {
        let v = value();
        if k.pickable(&v) {
            Availability::Enabled
        } else if data.with(|p| p.disabled) || row.with_item(|o| o.disabled) {
            Availability::Disabled
        } else {
            // Past max: still focusable and read, not acted on.
            Availability::Unavailable
        }
    };
    let shortcut = move || data.with(|p| p.shortcuts) && row.index() < 9;
    let d = chip_base(k, "quick-replies-option", i, pressed)
        .role(Role::Button)
        .aria_label(move || Some(row.with_item(|o| o.label.clone())))
        .aria_description(move || row.with_item(|o| o.description.clone().unwrap_or_default()))
        // Its digit, shown as a key cap, picks it while focus is in the group.
        .aria_keyshortcuts(move || shortcut().then(|| row.index().saturating_add(1).to_string()))
        .aria_pressed(move || k.multi().then(|| gui::Toggled::from(pressed())))
        .disabled(move || available() == Availability::Disabled)
        .unavailable(move || available() == Availability::Unavailable)
        .opacity(move || if available() == Availability::Enabled { 1.0 } else { 0.5 })
        .on_click(move |_| k.pick(row.item_untracked().value))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                if !(ev.modifiers.command || ev.modifiers.control) {
                    k.pick(row.item_untracked().value);
                    return true;
                }
                return false;
            }
            roving.key(focus, ev).consumed()
        })
        .child(show(shortcut, move || {
            key_cap(c, move || format!("{}", row.index().saturating_add(1)))
        }))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .min_width(0.0)
                .child(text_bound(move || row.with_item(|o| o.label.clone())))
                .child(show(
                    move || {
                        data.with(|p| p.layout == QuickRepliesLayout::List)
                            && row.with_item(|o| o.description.is_some())
                    },
                    move || {
                        text_bound(move || row.with_item(|o| o.description.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .font_weight(400)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        );
    let d = roving.member_bound(d, focus, move || {
        RovingItem::new(value(), focus)
            .availability(available())
            .label(row.with_item(|o| o.label.clone()))
    });
    // The first options rise 4 px and fade in, 35 ms apart, at most six; never again, and not under reduced motion.
    let at = gui::untrack(|| row.index());
    if first && at < 6 && !motion::reduced() {
        let mut a = crate::research::selection_toolbar::slide_in();
        a.delay = 0.035 * super::parts::fcount(at);
        d.animation(a)
    } else {
        d
    }
}

fn other_chip(k: Replies) -> Div {
    let Replies { c, data, roving, .. } = k;
    let focus = FocusHandle::new();
    let i = gui::Interaction::new();
    // Escape in Other's field asks this chip to take focus back; the ask is spent here.
    gui::watch(
        move || k.focus_other.get(),
        move |ask: &bool, _| {
            if *ask {
                focus.focus();
                k.focus_other.set(false);
            }
        },
    );
    let index = move || data.with(|p| p.options.len());
    let d = chip_base(k, "quick-replies-other", i, move || k.other_open.get())
        .role(Role::Button)
        .aria_label(move || Some(data.with(|p| p.other_label.clone())))
        .aria_keyshortcuts(move || {
            (data.with(|p| p.shortcuts) && index() < 9).then(|| index().saturating_add(1).to_string())
        })
        .aria_expanded(move || Some(k.other_open.get()))
        .disabled(move || data.with(|p| p.disabled))
        .on_click(move |_| {
            if !k.locked_now() {
                k.other_open.set(!k.other_open.get_untracked());
            }
        })
        .on_key_down(move |ev| {
            if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) && !(ev.modifiers.command || ev.modifiers.control) {
                if !k.locked_now() {
                    k.other_open.set(!k.other_open.get_untracked());
                }
                return true;
            }
            roving.key(focus, ev).consumed()
        })
        .child(show(
            move || data.with(|p| p.shortcuts) && index() < 9,
            move || key_cap(c, move || format!("{}", index().saturating_add(1))),
        ))
        .child(text_bound(move || data.with(|p| p.other_label.clone())));
    roving.member_bound(d, focus, move || {
        RovingItem::new(OTHER.to_owned(), focus)
            .availability(Availability::from_disabled(data.with(|p| p.disabled)))
            .label(data.with(|p| p.other_label.clone()))
    })
}

fn other_field(k: Replies, field: TextField) -> Div {
    let Replies { data, .. } = k;
    let submit = move || {
        let text = field.text();
        if text.trim().is_empty() {
            return;
        }
        if k.multi() {
            k.send_picks(Some(text));
        } else {
            k.send(QuickReplyAnswer {
                values: Vec::new(),
                other: Some(text.trim().to_owned()),
            });
        }
    };
    div()
        .named("quick-replies-other-field")
        .display(Display::Flex)
        .gap(8.0)
        .max_width(420.0)
        .on_key_down(move |ev| {
            let composing = field.edit.with_untracked(|e| e.preedit().is_some());
            if composing {
                return false;
            }
            if ev.is(NamedKey::Escape) {
                k.other_open.set(false);
                k.focus_other.set(true);
                return true;
            }
            if ev.is(NamedKey::Enter) && !(ev.modifiers.command || ev.modifiers.control) {
                gui::untrack(submit);
                return true;
            }
            false
        })
        .child(
            div().flex_grow(1.0).child(
                input()
                    .named("quick-replies-other-input")
                    .field(field)
                    .placeholder(move || data.with(|p| p.other_placeholder.clone())),
            ),
        )
        .child(show(
            move || !k.multi(),
            move || {
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .named("quick-replies-other-send")
                    .disabled(move || field.text().trim().is_empty())
                    .on_click(move |_| gui::untrack(submit))
                    .child(text_bound(move || data.with(|p| p.send_label.clone())))
                    .into_div()
            },
        ))
}
