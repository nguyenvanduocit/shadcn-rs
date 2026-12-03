//! Suggestions: starter prompts and follow-ups as chips, rows or cards. Chips can sit on one scrolling line whose
//! edges fade only where more is hidden.
//!
//! The suggestions are buttons in a `group` named by its label ("Suggestions" without one); chips grow to a 44 px
//! hit area. On mount the first six rise 4 px and fade in, 40 ms apart, once: suggestions added later and
//! re-renders never replay it. Hover changes colour and fill; a press scales to 0.97.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Element, Icon, Role, Signal, div, icon, text};

use crate::conversation::parts::{call, rise};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How suggestions look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SuggestionsVariant {
    /// Rounded chips.
    #[default]
    Chips,
    /// Full-width rows with an optional second line.
    Rows,
    /// Cards, two to a line where there is room.
    Cards,
}

/// One suggestion.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Suggestion {
    /// What it says.
    pub label: String,
    /// What picking it passes on; the label when `None`.
    pub value: Option<String>,
    /// A second line, for rows and cards.
    pub description: Option<String>,
    /// A 14 to 16 px icon.
    pub icon: Option<Icon>,
}

impl Suggestion {
    setters!(value: Option<String>, description: Option<String>, icon: Option<Icon>);

    /// A suggestion saying `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: None,
            description: None,
            icon: None,
        }
    }

    /// What picking it passes on.
    #[must_use]
    pub fn picked(&self) -> String {
        self.value.clone().unwrap_or_else(|| self.label.clone())
    }
}

/// Suggestions being built.
#[must_use]
pub struct Suggestions {
    items: Value<Vec<Suggestion>>,
    variant: SuggestionsVariant,
    scroll: bool,
    label: Option<String>,
    animate: bool,
    on_select: Option<Callback<String>>,
}

/// Suggestions of `items` (a value or a closure).
pub fn suggestions<M>(items: impl IntoValue<Vec<Suggestion>, M>) -> Suggestions {
    Suggestions {
        items: items.into_value(),
        variant: SuggestionsVariant::Chips,
        scroll: false,
        label: None,
        animate: true,
        on_select: None,
    }
}

impl Suggestions {
    /// Chips, rows or cards.
    pub fn variant(mut self, variant: SuggestionsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Chips on one scrolling line with faded edges.
    pub fn scroll(mut self, scroll: bool) -> Self {
        self.scroll = scroll;
        self
    }

    /// A heading that also names the group.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Stagger in once on mount (on by default).
    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    /// Hears the picked suggestion's value.
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }
}

/// The stagger: how many animate, and how far apart.
const STAGGER_MAX: usize = 6;
const STAGGER: f32 = 0.04;

impl IntoElement for Suggestions {
    fn into_element(self) -> Element {
        let Self {
            items,
            variant,
            scroll,
            label,
            animate,
            on_select,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            // Rows built before the first frame animate; anything after does not.
            let fresh = Signal::new(animate);
            let _settle = gui::clock::after(Duration::ZERO, move || fresh.set(false));
            let on_select: Rc<Option<Callback<String>>> = Rc::new(on_select);
            let group_name = label.clone().unwrap_or_else(|| "Suggestions".to_owned());
            let list = div()
                .named("suggestions-group")
                .role(Role::Group)
                .aria_label(group_name)
                .display(Display::Flex)
                .gap(8.0)
                .min_width(0.0);
            let list = match variant {
                SuggestionsVariant::Chips if scroll => list
                    .overflow_x(Overflow::Scroll)
                    .padding(4.0)
                    .margin_x(-4.0)
                    .mask(ScrollFade::new(Axis::Horizontal).size(Some(40.0))),
                SuggestionsVariant::Chips => list.flex_wrap(true),
                SuggestionsVariant::Rows => list.flex_direction(FlexDirection::Column).gap(0.0),
                SuggestionsVariant::Cards => list.flex_wrap(true),
            };
            let list = list.child(each(
                move || crate::read(&items),
                Suggestion::clone,
                move |row| {
                    let s = row.key();
                    // Where it stands now, read untracked for the one-off stagger; its top rule follows the index.
                    let at = gui::untrack(|| row.index());
                    let on_select = on_select.clone();
                    let value = s.picked();
                    let el = item(c, variant, &s, move || row.index() == 0)
                        .on_click(move |_| call(on_select.as_ref().as_ref(), value.clone()));
                    let staggered = gui::untrack(|| fresh.get()) && at < STAGGER_MAX;
                    #[expect(clippy::as_conversions, reason = "an index under six as seconds of delay")]
                    let delay = at as f32 * STAGGER;
                    el.when(staggered, |d| d.animation(rise(4.0, motion::DISCLOSE).delay(delay)))
                },
            ));
            div()
                .named("suggestions")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .child(show(
                    {
                        let has = label.is_some();
                        move || has
                    },
                    move || {
                        text(label.clone().unwrap_or_default())
                            .named("suggestions-label")
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(list)
        })
        .into_element()
    }
}

/// One suggestion's button in `variant`.
fn item(c: ChatcnHandle, variant: SuggestionsVariant, s: &Suggestion, first: impl Fn() -> bool + 'static) -> Div {
    let i = Interaction::new();
    let base = div()
        .named("suggestion")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .cursor(Cursor::Pointer)
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    let glyph = s.icon.map(|g| {
        icon(g)
            .size(14.0)
            .flex_shrink(0.0)
            .text_color(move || c.get().fg_subtle)
    });
    let el = match variant {
        SuggestionsVariant::Chips => base
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(32.0)
            .hit_slop(6.0)
            .flex_shrink(0.0)
            .padding_x(12.0)
            .radius(16.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .text_size(13.0)
            .font_weight(500)
            .nowrap(true)
            .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
            .background(move || if i.hovered() { c.get().fill } else { c.get().card })
            .when_some(glyph, |d, g| d.child(g))
            .child(text(s.label.clone())),
        SuggestionsVariant::Rows => base
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .justify_content(Justify::Center)
            .gap(2.0)
            .min_height(44.0)
            .padding_y(10.0)
            .border_top(move || if first() { 0.0 } else { 1.0 })
            .border_color(move || c.get().border)
            .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
            .child(
                title_line(c, glyph, &s.label)
                    .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                    .font_weight(400),
            )
            .when_some(s.description.clone(), |d, t| {
                d.child(second_line(c, t, s.icon.is_some()))
            }),
        SuggestionsVariant::Cards => base
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(4.0)
            .min_height(64.0)
            .flex_grow(1.0)
            .flex_basis(240.0)
            .padding(12.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || {
                if i.hovered() {
                    c.get().border_hover
                } else {
                    c.get().border
                }
            })
            .background(move || if i.hovered() { c.get().bg_subtle } else { c.get().card })
            .child(title_line(c, glyph, &s.label))
            .when_some(s.description.clone(), |d, t| {
                d.child(second_line(c, t, s.icon.is_some()))
            }),
    };
    motion::pressable(el, i, motion::PRESS_SCALE)
}

fn title_line(c: ChatcnHandle, glyph: Option<gui::IconElement>, label: &str) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .text_size(14.0)
        .font_weight(500)
        .text_color(move || c.get().fg)
        .when_some(glyph, |d, g| d.child(g))
        .child(text(label.to_owned()))
}

fn second_line(c: ChatcnHandle, t: String, indented: bool) -> gui::Text {
    text(t)
        .named("suggestion-description")
        .text_size(13.0)
        .padding_left(if indented { 22.0 } else { 0.0 })
        .text_color(move || c.get().fg_subtle)
}
