//! Follow-ups: related questions after an answer. Hairline rows (or wrapping chips) that send their question when
//! chosen, one Tab stop with arrow keys, Home and End, and a streaming state where questions append in place: the
//! newest one carries the caret and cannot be chosen until it is complete, and rows still to come hold their height
//! as static bars.
//!
//! A labelled list of buttons; the list says it is busy while streaming and the count is announced once when it
//! ends. Rows are 44 px tall. Hover changes the text colour over 150 ms, chips press to 0.97, keyboard focus moves
//! at once, and streamed rows append with no entrance.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, KeyEvent, NamedKey, Role, Signal, div, icon, text_bound,
};

use crate::conversation::parts::announcer;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A related question.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FollowUp {
    /// An id of the caller's, when it has one.
    pub id: Option<String>,
    /// The question.
    pub text: String,
}

impl FollowUp {
    /// The question `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: None,
            text: text.into(),
        }
    }

    /// With the caller's `id`.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl From<&str> for FollowUp {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

/// How the questions are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FollowUpsVariant {
    /// Hairline rows, full width.
    #[default]
    List,
    /// Pills that wrap.
    Chips,
}

/// The glyph at the end of each question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FollowUpsIcon {
    /// A plus.
    #[default]
    Plus,
    /// An arrow.
    Arrow,
    /// None.
    None,
}

/// What a follow-ups list shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct FollowUpsProps {
    /// The questions (a value or a closure). Empty and not streaming draws nothing.
    pub items: Value<Vec<FollowUp>>,
    /// Sends a question: its text and the item.
    pub on_select: Option<Callback<(String, FollowUp)>>,
    /// Rows or chips.
    pub variant: FollowUpsVariant,
    /// The glyph at the end of each question.
    pub icon: FollowUpsIcon,
    /// The heading and the list's name.
    pub label: String,
    /// Keep the name for screen readers only.
    pub hide_label: bool,
    /// Questions are still arriving (a value or a closure).
    pub streaming: Value<bool>,
    /// While streaming, rows to hold room for.
    pub expected: usize,
    /// Nothing can be chosen, for example while another reply generates (a value or a closure).
    pub disabled: Value<bool>,
}

impl Default for FollowUpsProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            on_select: None,
            variant: FollowUpsVariant::List,
            icon: FollowUpsIcon::Plus,
            label: "Related".to_owned(),
            hide_label: false,
            streaming: Value::Fixed(false),
            expected: 0,
            disabled: Value::Fixed(false),
        }
    }
}

impl FollowUpsProps {
    setters!(
        variant: FollowUpsVariant,
        icon: FollowUpsIcon,
        label: String,
        hide_label: bool,
        expected: usize,
    );

    /// A list of `items` (a value or a closure).
    #[must_use]
    pub fn new<M>(items: impl IntoValue<Vec<FollowUp>, M>) -> Self {
        Self::default().items(items)
    }

    /// Set [`items`](Self::items): a value or a closure.
    #[must_use]
    pub fn items<M>(mut self, items: impl IntoValue<Vec<FollowUp>, M>) -> Self {
        self.items = items.into_value();
        self
    }

    /// Set [`streaming`](Self::streaming): a value or a closure.
    #[must_use]
    pub fn streaming<M>(mut self, streaming: impl IntoValue<bool, M>) -> Self {
        self.streaming = streaming.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String, FollowUp) + 'static) -> Self {
        self.on_select = Some(Callback::new(move |(t, i)| f(t, i)));
        self
    }
}

/// The list's view of one moment: the rows, the partial one, the placeholders.
#[derive(Clone, Copy)]
struct State {
    items: Computed<Vec<FollowUp>>,
    streaming: Computed<bool>,
    disabled: Computed<bool>,
    /// The row on the Tab stop.
    stop: Signal<usize>,
    /// The row the keys asked to focus.
    want: Signal<Option<usize>>,
}

impl State {
    /// Whether row `i` can be chosen: not disabled, and not the newest while streaming.
    fn ready(self, i: usize) -> bool {
        !self.disabled.get() && !(self.streaming.get() && i.saturating_add(1) == self.items.with(Vec::len))
    }
}

/// The follow-ups list.
#[must_use]
pub fn follow_ups(props: FollowUpsProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let FollowUpsProps {
            items,
            on_select,
            variant,
            icon: glyph,
            label,
            hide_label,
            streaming,
            expected,
            disabled,
        } = props;
        let st = State {
            items: Computed::new(move || crate::read(&items)),
            streaming: Computed::new(move || crate::read(&streaming)),
            disabled: Computed::new(move || crate::read(&disabled)),
            stop: Signal::new(0),
            want: Signal::new(None),
        };
        let chips = variant == FollowUpsVariant::Chips;
        // The count is said once, when streaming ends (not for a list that was complete at mount).
        let said = Signal::new(String::new());
        let _ended = gui::watch(
            move || st.streaming.get(),
            move |now, _| {
                if !*now {
                    let n = st.items.with(Vec::len);
                    said.set(format!("{n} related question{}", if n == 1 { "" } else { "s" }));
                }
            },
        );
        let on_key = move |ev: &KeyEvent| {
            let n = st.items.with(Vec::len);
            if n == 0 {
                return false;
            }
            let last = n.saturating_sub(1);
            let now = st.stop.get_untracked().min(last);
            let next = if ev.is(NamedKey::ArrowDown) || (chips && ev.is(NamedKey::ArrowRight)) {
                now.saturating_add(1).min(last)
            } else if ev.is(NamedKey::ArrowUp) || (chips && ev.is(NamedKey::ArrowLeft)) {
                now.saturating_sub(1)
            } else if ev.is(NamedKey::Home) {
                0
            } else if ev.is(NamedKey::End) {
                last
            } else {
                return false;
            };
            st.stop.set(next);
            st.want.set(Some(next));
            true
        };
        let name = label.clone();
        let visible = move || st.streaming.get() || st.items.with(|i| !i.is_empty());
        div()
            .named("follow-ups-root")
            .child(show(visible, move || {
                let on_select = on_select.clone();
                let heading = label.clone();
                let list_name = name.clone();
                let rows = div()
                    .named("follow-ups")
                    .role(Role::List)
                    .aria_label(list_name)
                    .on_key_down(on_key)
                    .display(Display::Flex)
                    .flex_direction(if chips {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    })
                    .flex_wrap(chips)
                    .gap(if chips { 8.0 } else { 0.0 })
                    .child(each(
                        move || st.items.get().into_iter().enumerate().collect::<Vec<_>>(),
                        |(i, _)| *i,
                        move |row| {
                            let at = row.key();
                            let item = Computed::new(move || row.with_item(|(_, f)| f.clone()));
                            let pick = on_select.clone();
                            question(c, st, at, item, chips, glyph, move || {
                                if st.ready(at)
                                    && let Some(f) = &pick
                                {
                                    let it = item.get_untracked();
                                    let _ = f.call((it.text.clone(), it));
                                }
                            })
                        },
                    ))
                    .child(each(
                        move || {
                            let have = st.items.with(Vec::len);
                            if st.streaming.get() {
                                (have..expected.max(have)).collect()
                            } else {
                                Vec::new()
                            }
                        },
                        |i| *i,
                        move |_| placeholder(c, chips),
                    ));
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(if chips { 10.0 } else { 4.0 })
                    .when(!hide_label, |d| {
                        d.child(
                            gui::text(heading)
                                .named("follow-ups-label")
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg_muted),
                        )
                    })
                    .child(rows)
            }))
            .child(announcer("follow-ups-said", move || said.get()))
    })
    .into_element()
}

/// One question: a row or a chip on the roving stop.
fn question(
    c: ChatcnHandle,
    st: State,
    at: usize,
    item: Computed<FollowUp>,
    chips: bool,
    glyph: FollowUpsIcon,
    pick: impl Fn() + Clone + 'static,
) -> Div {
    let i = Interaction::new();
    let focus = FocusHandle::new();
    let _want = gui::watch(
        move || st.want.get() == Some(at),
        move |hit, _| {
            if *hit {
                focus.focus();
                st.want.set(None);
            }
        },
    );
    let partial = move || st.streaming.get() && at.saturating_add(1) == st.items.with(Vec::len);
    let off = move || !st.ready(at);
    let pick_key = pick.clone();
    let trailing = move || match glyph {
        FollowUpsIcon::Plus => Some(Icon::Plus),
        FollowUpsIcon::Arrow => Some(Icon::ArrowRight),
        FollowUpsIcon::None => None,
    };
    let el = div()
        .named("follow-up")
        .interaction(i)
        .role(Role::Button)
        .track_focus(focus)
        .tab_stop(move || st.stop.get() == at)
        .unavailable(off)
        .aria_label(move || Some(item.with(|f| f.text.clone())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .cursor(move || (!off()).then_some(Cursor::Pointer))
        .text_size(14.0)
        .text_color(move || {
            if partial() || st.disabled.get() {
                c.get().fg_subtle
            } else if i.hovered() || i.focus_visible() {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            st.stop.set(at);
            pick();
        })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                pick_key();
                true
            } else {
                false
            }
        })
        .child(
            text_bound(move || item.with(|f| f.text.clone()))
                .named("follow-up-text")
                .flex_grow(1.0)
                .min_width(0.0),
        )
        .child(show(partial, move || {
            div()
                .named("follow-up-caret")
                .aria_hidden(true)
                .width(2.0)
                .height(16.0)
                .background(move || c.get().fg_muted)
                .animation(motion::blink())
        }))
        // While focused, the row shows that Enter sends it: always there, faded in, so focus changes no structure.
        .when(!chips, |d| {
            d.child(
                icon(Icon::CornerDownLeft)
                    .named("follow-up-enter")
                    .aria_hidden(true)
                    .flex_shrink(0.0)
                    .opacity(move || if i.focus_visible() { 1.0 } else { 0.0 })
                    .text_color(move || c.get().fg_subtle),
            )
        })
        .child(gui::component::dynamic_view(trailing, move |g| match g {
            Some(g) => div().aria_hidden(true).flex_shrink(0.0).child(icon(*g)),
            None => div(),
        }));
    if chips {
        motion::pressable(
            el.min_height(32.0)
                .hit_slop(6.0)
                .padding_x(12.0)
                .radius(16.0)
                .border(1.0)
                .border_color(move || {
                    if i.hovered() {
                        c.get().border_hover
                    } else {
                        c.get().border
                    }
                })
                .icon_size(14.0),
            i,
            motion::PRESS_SCALE,
        )
    } else {
        el.min_height(44.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .icon_size(16.0)
    }
}

/// A row still to come: a static bar at a row's height.
fn placeholder(c: ChatcnHandle, chips: bool) -> Div {
    let bar = div()
        .named("follow-up-placeholder")
        .aria_hidden(true)
        .height(10.0)
        .radius(5.0)
        .background(move || c.get().fill);
    if chips {
        div()
            .height(32.0)
            .width(160.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .child(bar.width(pct(100.0)))
    } else {
        div()
            .height(44.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .display(Display::Flex)
            .align_items(Align::Center)
            .child(bar.width(pct(55.0)))
    }
}
