//! Selection toolbar: a floating toolbar over selected text with Ask, Rewrite, Explain and Copy. Ask turns it into a
//! question field.
//!
//! It wraps the content that holds the text and reads the selection of a target field (`target`, or `targets` for
//! several, such as a canvas's blocks). A selection of `min_length` characters or more shows it, centred above the
//! content (flipped below near the top of the window): gui gives no geometry for a text range, so it cannot sit over
//! the selection itself (filed). It is a `toolbar` with one Tab stop: Tab from the text moves into it, the arrows,
//! Home and End move between actions, Escape or Tab goes back to the text with the selection restored. Enter in the Ask
//! field asks, never during an input method's composition. Copy announces Copied. After a pointer selection it comes in
//! over 150 ms (opacity, and 4 px toward the text unless motion is reduced) and leaves over 110 ms; after a keyboard
//! selection it shows with no animation.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, TextField, div, icon, text,
    text_bound, text_input,
};

use crate::hooks::copy::use_copy;
use crate::motion;
use crate::research::parts::{Latest, announcer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The id of the action that turns the toolbar into a question field.
pub const ASK: &str = "ask";
/// The id of the action that copies the selection.
pub const COPY: &str = "copy";

/// An action on the toolbar.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SelectionToolbarAction {
    /// Its id, given back to `on_action` (`ask` and `copy` are built in).
    pub id: String,
    /// Its words.
    pub label: String,
    /// Its glyph.
    pub icon: Option<Icon>,
}

impl SelectionToolbarAction {
    setters!(id: String, label: String, icon: Option<Icon>);

    /// Action `id` labelled `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
        }
    }

    /// Ask, Rewrite, Explain and Copy.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new(ASK, "Ask").icon(Some(Icon::MessageCircleDashed)),
            Self::new("rewrite", "Rewrite").icon(Some(Icon::Pencil)),
            Self::new("explain", "Explain").icon(Some(Icon::CircleHelp)),
            Self::new(COPY, "Copy").icon(Some(Icon::Copy)),
        ]
    }
}

/// A selection as the toolbar hands it on: its text and where it is.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SelectionInfo {
    /// The selected text.
    pub text: String,
    /// The target it is in (its id), when several are watched.
    pub source: Option<String>,
    /// Where it starts in the target's text, a byte offset.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
}

/// What a selection toolbar does.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SelectionToolbarProps {
    /// The actions, Ask, Rewrite, Explain and Copy by default.
    pub actions: Vec<SelectionToolbarAction>,
    /// The Ask field's placeholder.
    pub ask_placeholder: String,
    /// Shorter selections, in characters, show nothing. 2 by default.
    pub min_length: usize,
    /// Show nothing.
    pub disabled: bool,
    /// Ask: the question and the selection. Without it, Ask is an action like the others.
    pub on_ask: Option<Callback<(String, SelectionInfo)>>,
    /// Every other action: its id and the selection.
    pub on_action: Option<Callback<(String, SelectionInfo)>>,
}

impl Default for SelectionToolbarProps {
    fn default() -> Self {
        Self {
            actions: SelectionToolbarAction::defaults(),
            ask_placeholder: "Ask about this\u{2026}".to_owned(),
            min_length: 2,
            disabled: false,
            on_ask: None,
            on_action: None,
        }
    }
}

impl SelectionToolbarProps {
    setters!(
        actions: Vec<SelectionToolbarAction>,
        ask_placeholder: String,
        min_length: usize,
        disabled: bool,
    );

    /// Set [`on_ask`](Self::on_ask): `f(question, selection)`.
    #[must_use]
    pub fn on_ask(mut self, f: impl Fn(String, SelectionInfo) + 'static) -> Self {
        self.on_ask = Some(Callback::new(move |(q, s)| f(q, s)));
        self
    }

    /// Set [`on_action`](Self::on_action): `f(action, selection)`.
    #[must_use]
    pub fn on_action(mut self, f: impl Fn(String, SelectionInfo) + 'static) -> Self {
        self.on_action = Some(Callback::new(move |(a, s)| f(a, s)));
        self
    }
}

/// The fields a toolbar watches: each with its id.
type Targets = Rc<dyn Fn() -> Vec<(Option<String>, TextField)>>;

/// A selection toolbar being built over `content`.
#[must_use]
pub struct SelectionToolbar {
    props: Value<SelectionToolbarProps>,
    content: Element,
    targets: Targets,
}

/// A selection toolbar over `content`, doing what `props` says (a value or a closure). Give it the field that holds
/// the text with [`SelectionToolbar::target`].
pub fn selection_toolbar<M>(
    props: impl IntoValue<SelectionToolbarProps, M>,
    content: impl IntoElement,
) -> SelectionToolbar {
    SelectionToolbar {
        props: props.into_value(),
        content: content.into_element(),
        targets: Rc::new(Vec::new),
    }
}

impl SelectionToolbar {
    /// Watch the selection of `field`.
    pub fn target(mut self, field: TextField) -> Self {
        self.targets = Rc::new(move || vec![(None, field)]);
        self
    }

    /// Watch the fields `fields()` gives (tracked), each with its id: the first with a selection shows the toolbar.
    pub fn targets(mut self, fields: impl Fn() -> Vec<(String, TextField)> + 'static) -> Self {
        self.targets = Rc::new(move || fields().into_iter().map(|(id, f)| (Some(id), f)).collect());
        self
    }
}

/// The selection of `field` with id `source`, when it is at least `min` characters long.
fn selection_of(source: Option<String>, field: TextField, min: usize) -> Option<SelectionInfo> {
    if !field.is_alive() {
        return None;
    }
    field.edit.with(|e| {
        let (a, b) = e.selection();
        let text = e.text().get(a..b)?;
        (text.chars().count() >= min.max(1) && !text.trim().is_empty()).then(|| SelectionInfo {
            text: text.to_owned(),
            source,
            start: a,
            end: b,
        })
    })
}

/// Where a frozen selection came from, to restore it.
#[derive(Clone)]
struct Held {
    info: SelectionInfo,
    field: TextField,
}

impl Held {
    /// Whether its field still holds its words at its range.
    fn holds(&self) -> bool {
        self.field.is_alive()
            && self
                .field
                .edit
                .with_untracked(|e| e.text().get(self.info.start..self.info.end) == Some(self.info.text.as_str()))
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.info == other.info
    }
}

impl IntoElement for SelectionToolbar {
    fn into_element(self) -> Element {
        let Self {
            props,
            content,
            targets,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let live = {
                let targets = Rc::clone(&targets);
                Computed::new(move || {
                    let (min, off) = data.with(|p| (p.min_length, p.disabled));
                    if off {
                        return None;
                    }
                    targets()
                        .into_iter()
                        .find_map(|(id, f)| selection_of(id, f, min).map(|info| Held { info, field: f }))
                })
            };
            // The selection the toolbar works on while focus is in it.
            let frozen: Signal<Option<Held>> = Signal::new(None);
            let asking = Signal::new(false);
            let by_key = Signal::new(false);
            let below = Signal::new(false);
            let copier = use_copy();
            let current = move || frozen.get().or_else(|| live.get());
            // A plain read, not a deduped Computed: freezing the selection recomputes it to the same value, and a
            // branch under such a condition misses its own updates (issue 310, GUI-SHOW-DEDUP).
            let shown = move || current().is_some();
            let roving = Signal::new(0_usize);
            let ask_field = TextField::new("");
            let freeze = move || {
                if frozen.get_untracked().is_none() {
                    frozen.set(live.get_untracked());
                }
            };
            // A held selection follows its field's text: a change before or after it moves it, one that touches its
            // words ends it, and Ask closes rather than send words that are no longer there.
            let _follow = gui::watch(
                move || frozen.get().filter(|h| h.field.is_alive()).map(|h| h.field.text()),
                move |now: &Option<String>, was: &Option<String>| {
                    let (Some(now), Some(was)) = (now, was) else {
                        return;
                    };
                    let Some(h) = frozen.get_untracked() else {
                        return;
                    };
                    match crate::composer::rebase(was, now, (h.info.start, h.info.end)) {
                        Some((start, end)) => {
                            frozen.set(Some(Held {
                                info: SelectionInfo { start, end, ..h.info },
                                field: h.field,
                            }));
                        }
                        None => {
                            gui::batch(|| {
                                frozen.set(None);
                                asking.set(false);
                            });
                            ask_field.set_text("");
                        }
                    }
                },
            );
            // Back to the text with the selection as it was.
            let back = move || {
                let held = frozen.get_untracked().or_else(|| live.get_untracked());
                gui::batch(|| {
                    frozen.set(None);
                    asking.set(false);
                });
                ask_field.set_text("");
                if let Some(h) = held
                    && h.field.is_alive()
                {
                    h.field.focus.focus();
                    h.field.edit.update(|e| {
                        e.place(h.info.start, false);
                        e.place(h.info.end, true);
                    });
                }
            };
            let fire = move |id: String| {
                let Some(held) = frozen
                    .get_untracked()
                    .or_else(|| live.get_untracked())
                    .filter(Held::holds)
                else {
                    return;
                };
                if id == COPY {
                    copier.copy(held.info.text);
                    return;
                }
                if id == ASK && latest.now(|p| p.on_ask.is_some()) {
                    freeze();
                    asking.set(true);
                    return;
                }
                if let Some(f) = latest.now(|p| p.on_action.clone()) {
                    let _ = f.call((id, held.info));
                }
                back();
            };
            let ask = move || {
                let composing = ask_field.edit.with_untracked(|e| e.preedit().is_some());
                let question = ask_field.edit.with_untracked(|e| e.text().trim().to_owned());
                // Only a selection whose words are still where it says.
                let held = frozen.get_untracked().filter(Held::holds);
                if composing || question.is_empty() {
                    return;
                }
                if let (Some(h), Some(f)) = (held, latest.now(|p| p.on_ask.clone())) {
                    let _ = f.call((question, h.info));
                }
                back();
            };
            let toolbar = move || {
                let animate = !gui::untrack(|| by_key.get());
                let bar = div()
                    .named("selection-toolbar")
                    .role(Role::Toolbar)
                    .aria_label(Some("Selection actions".to_owned()))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(2.0)
                    .height(36.0)
                    .padding_x(4.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().card)
                    .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                    .text_size(12.0)
                    .icon_size(13.0)
                    .exit_animation(motion::exit(0.11))
                    .on_key_down(move |ev| {
                        let tab_out = ev.is(NamedKey::Tab) && !gui::untrack(|| asking.get());
                        if ev.is(NamedKey::Escape) || tab_out {
                            back();
                            return true;
                        }
                        false
                    })
                    .child(dynamic_view(
                        move || (asking.get(), data.with(|p| p.actions.clone())),
                        move |(is_asking, actions): &(bool, Vec<SelectionToolbarAction>)| {
                            if *is_asking {
                                ask_view(c, data, ask_field, ask, back).into_element()
                            } else {
                                let row = Row { c, roving, copier };
                                actions_view(row, actions.clone(), freeze, fire).into_element()
                            }
                        },
                    ));
                if animate { bar.animation(slide_in()) } else { bar }
            };
            div()
                .named("selection-toolbar-target")
                .position(Position::Relative)
                .on_measured(move |b| {
                    let flip = b.y < 52.0;
                    if gui::untrack(|| below.get()) != flip {
                        below.set(flip);
                    }
                })
                .on_mouse_down(move |_| by_key.set(false))
                .on_key_down(move |_| {
                    by_key.set(true);
                    false
                })
                .child(content)
                .child(
                    div()
                        .named("selection-toolbar-layer")
                        .pass_through()
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .top(move || if below.get() { Length::Auto } else { Length::Px(-44.0) })
                        .bottom(move || if below.get() { Length::Px(-44.0) } else { Length::Auto })
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .child(show(shown, toolbar)),
                )
                .child(announcer("selection-toolbar-announce", move || {
                    if copier.copied() {
                        Some("Copied".to_owned())
                    } else if shown() && by_key.get() && !asking.get() {
                        Some("Actions available, press Tab".to_owned())
                    } else {
                        None
                    }
                }))
        })
        .into_element()
    }
}

/// In over 150 ms: opacity, and 4 px toward the text unless motion is reduced.
pub(crate) fn slide_in() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::Calc::px(4.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::FAST, motion::EASE_OUT)
}

/// What the action row shares with the toolbar.
#[derive(Clone, Copy)]
struct Row {
    c: ChatcnHandle,
    roving: Signal<usize>,
    copier: crate::hooks::copy::Copier,
}

/// The actions: one Tab stop (they follow the content, so Tab from the text reaches it), the arrows move. Focus
/// coming in holds the selection the toolbar acts on.
fn actions_view(
    row: Row,
    actions: Vec<SelectionToolbarAction>,
    freeze: impl Fn() + Copy + 'static,
    fire: impl Fn(String) + Copy + 'static,
) -> Div {
    let Row { c, roving, copier } = row;
    let n = actions.len();
    let made: Vec<FocusHandle> = (0..n).map(|_| FocusHandle::new()).collect();
    let mine = Rc::new(made.clone());
    let len = move || n.max(1);
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .children(actions.into_iter().zip(made).enumerate().map(move |(at, (a, focus))| {
            let i = Interaction::new();
            let id = a.id.clone();
            let is_copy = a.id == COPY;
            let label = a.label.clone();
            let mine = Rc::clone(&mine);
            div()
                .named("selection-toolbar-action")
                .role(Role::Button)
                .track_focus(focus)
                .tab_stop(move || roving.get() == at)
                .interaction(i)
                .aria_label(Some(label.clone()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(28.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .text_color(move || {
                    if i.hovered() || i.focused() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .when(is_copy && at > 0, |d| {
                    d.margin_left(5.0).border_left(1.0).border_color(move || c.get().border)
                })
                .on_click({
                    let id = id.clone();
                    move |_| fire(id.clone())
                })
                .on_key_down(move |ev| {
                    freeze();
                    let next = if ev.is(NamedKey::ArrowRight) {
                        at.saturating_add(1).checked_rem(len()).unwrap_or(0)
                    } else if ev.is(NamedKey::ArrowLeft) {
                        at.checked_sub(1).unwrap_or_else(|| len().saturating_sub(1))
                    } else if ev.is(NamedKey::Home) {
                        0
                    } else if ev.is(NamedKey::End) {
                        len().saturating_sub(1)
                    } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        fire(id.clone());
                        return true;
                    } else {
                        return false;
                    };
                    roving.set(next);
                    if let Some(h) = mine.get(next) {
                        h.focus();
                    }
                    true
                })
                .when_some(a.icon, |d, g| d.child(div().aria_hidden(true).child(icon(g))))
                .child(if is_copy {
                    text_bound(move || {
                        if copier.copied() {
                            "Copied".to_owned()
                        } else {
                            label.clone()
                        }
                    })
                    .aria_hidden(true)
                    .into_element()
                } else {
                    text(a.label).aria_hidden(true).into_element()
                })
        }))
}

/// The question field: Enter asks (never while composing), Escape goes back to the text.
fn ask_view(
    c: ChatcnHandle,
    data: Computed<SelectionToolbarProps>,
    field: TextField,
    ask: impl Fn() + Copy + 'static,
    back: impl Fn() + Copy + 'static,
) -> Div {
    let focus = field.focus;
    let _ = gui::clock::after(std::time::Duration::ZERO, move || focus.focus());
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(6.0)
        .child(
            div()
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::MessageCircleDashed)),
        )
        .child(
            text_input(&field)
                .named("selection-toolbar-ask")
                .aria_label(Some("Ask about the selection".to_owned()))
                .placeholder(move || data.with(|p| p.ask_placeholder.clone()))
                .placeholder_color(move || Some(c.get().fg_subtle))
                .width(240.0)
                .text_size(13.0)
                .text_color(move || c.get().fg)
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) {
                        // Enter picks an input method's candidate; it asks only once nothing is composed.
                        if field.edit.with_untracked(|e| e.preedit().is_none()) {
                            ask();
                        }
                        return true;
                    }
                    if ev.is(NamedKey::Escape) {
                        back();
                        return true;
                    }
                    false
                }),
        )
        .child(
            div()
                .named("selection-toolbar-send")
                .role(Role::Button)
                .aria_label(Some("Ask".to_owned()))
                .focusable()
                .cursor(Cursor::Pointer)
                .size(24.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().primary)
                .text_color(move || c.get().primary_fg)
                .icon_size(12.0)
                .on_click(move |_| ask())
                .child(icon(Icon::ArrowUp)),
        )
}
