//! Numbered notes pinned on a live preview: drop them, drag them into place, resolve them, and send every open note
//! to the agent as one message that says where each one is.
//!
//! A pin keeps its place as a fraction of the preview, so it survives a resize, and the element under it as words
//! (`h1 Headline`), which the app gives through [`TargetAt`].

use std::rc::Rc;

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, DragPhase, Element, Interaction, Key, NamedKey, Role, Signal, TextField, Toggled,
    div, text_bound,
};

use super::glyphs;
use super::parts::{Latest, announcer, glyph, row, text_button};
use crate::computer_use::Screen;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// A note pinned on the preview.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnnotationPin {
    /// Stable id.
    pub id: String,
    /// Where across the preview, 0 to 1.
    pub x: f32,
    /// Where down the preview, 0 to 1.
    pub y: f32,
    /// The note.
    pub comment: String,
    /// Dealt with.
    pub resolved: bool,
    /// The element under it, as words (`h1 Headline`).
    pub target: Option<String>,
}

impl AnnotationPin {
    /// A pin `id` at `(x, y)` with `comment`.
    #[must_use]
    pub fn new(id: impl Into<String>, x: f32, y: f32, comment: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
            comment: comment.into(),
            ..Self::default()
        }
    }

    /// Say what is under it.
    #[must_use]
    pub fn on(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// Mark it resolved.
    #[must_use]
    pub const fn resolved(mut self, resolved: bool) -> Self {
        self.resolved = resolved;
        self
    }

    fn open(&self) -> bool {
        !self.resolved && !self.comment.trim().is_empty()
    }
}

/// The open notes as one numbered message for the agent, each saying where it is. `pins` is the whole list, so the
/// numbers match the pins on the preview.
#[must_use]
pub fn format_annotation_message(pins: &[AnnotationPin]) -> String {
    let lines: Vec<String> = pins
        .iter()
        .enumerate()
        .filter(|(_, p)| p.open())
        .map(|(i, p)| {
            let place = format!("{}% across, {}% down", (p.x * 100.0).round(), (p.y * 100.0).round());
            let at = match &p.target {
                Some(t) => format!("On {t} ({place})"),
                None => format!("At {place}"),
            };
            format!("{}. {at}: {}", i.saturating_add(1), p.comment.trim())
        })
        .collect();
    match lines.len() {
        0 => String::new(),
        1 => format!("One note on the preview:\n{}", lines.join("\n")),
        n => format!("{n} notes on the preview:\n{}", lines.join("\n")),
    }
}

/// An id for a new pin that no pin has: `pin-1`, `pin-2`, ….
fn fresh_id(pins: &[AnnotationPin]) -> String {
    (1_usize..)
        .map(|n| format!("pin-{n}"))
        .find(|id| pins.iter().all(|p| p.id != *id))
        .unwrap_or_default()
}

/// What the app says is under a point of the preview, in the preview's pixels. Two are equal when they are the same
/// function.
#[derive(Clone)]
pub struct TargetAt(Rc<dyn Fn(f32, f32) -> Option<String>>);

impl TargetAt {
    /// Describe the element at a point with `f`.
    #[must_use]
    pub fn new(f: impl Fn(f32, f32) -> Option<String> + 'static) -> Self {
        Self(Rc::new(f))
    }

    fn at(&self, x: f32, y: f32) -> Option<String> {
        (self.0)(x, y)
    }
}

impl PartialEq for TargetAt {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for TargetAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TargetAt")
    }
}

/// The pins' props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnnotationPinsProps {
    /// The preview under the pins.
    pub screen: Option<Screen>,
    /// The preview's height.
    pub height: f32,
    /// Describes the element under a pin.
    pub target_at: Option<TargetAt>,
    /// The open notes are on their way.
    pub sending: bool,
    /// No notes can be added, moved or sent.
    pub disabled: bool,
    /// Why.
    pub disabled_reason: Option<String>,
    /// Hears Send with the open notes.
    pub on_send: Option<Callback<Vec<AnnotationPin>>>,
}

impl Default for AnnotationPinsProps {
    fn default() -> Self {
        Self {
            screen: None,
            height: 360.0,
            target_at: None,
            sending: false,
            disabled: false,
            disabled_reason: None,
            on_send: None,
        }
    }
}

impl AnnotationPinsProps {
    setters!(height: f32, sending: bool, disabled: bool, disabled_reason: Option<String>);

    /// Draw the preview with `screen`.
    #[must_use]
    pub fn screen(mut self, screen: Screen) -> Self {
        self.screen = Some(screen);
        self
    }

    /// Describe the element under a pin with `f` (the preview's pixels).
    #[must_use]
    pub fn target_at(mut self, f: TargetAt) -> Self {
        self.target_at = Some(f);
        self
    }

    /// Hear Send.
    #[must_use]
    pub fn on_send(mut self, f: impl Fn(Vec<AnnotationPin>) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }
}

/// A builder for the pins.
#[must_use]
pub struct AnnotationPins {
    props: Value<AnnotationPinsProps>,
    pins: Bind<Vec<AnnotationPin>>,
    placing: Bind<bool>,
    open_id: Bind<Option<String>>,
    show_resolved: bool,
}

/// Annotation pins over a preview.
pub fn annotation_pins<M>(props: impl IntoValue<AnnotationPinsProps, M>) -> AnnotationPins {
    AnnotationPins {
        props: props.into_value(),
        pins: Bind::default().with_default(Vec::new()),
        placing: Bind::default().with_default(false),
        open_id: Bind::default().with_default(None),
        show_resolved: false,
    }
}

impl AnnotationPins {
    bind_setters!(pins: Vec<AnnotationPin>, pins_model, pins, default_pins, on_pins_change);
    bind_setters!(placing: bool, placing_model, placing, default_placing, on_placing_change);
    bind_setters!(open_id: Option<String>, open_id_model, open_id, default_open_id, on_open_id_change);

    /// Start with resolved pins shown as checks.
    pub const fn default_show_resolved(mut self, show: bool) -> Self {
        self.show_resolved = show;
        self
    }
}

/// What the pins read and write, `Copy` for their parts.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<AnnotationPinsProps>,
    latest: Latest<AnnotationPinsProps>,
    pins: gui::component::once::UseModel<Vec<AnnotationPin>>,
    placing: gui::component::once::UseModel<bool>,
    open_id: gui::component::once::UseModel<Option<String>>,
    show_resolved: Signal<bool>,
    said: Signal<Option<String>>,
    size: Signal<(f32, f32)>,
}

impl Cx {
    fn disabled(self) -> bool {
        self.data.with(|p| p.disabled)
    }

    fn number(self, id: &str) -> usize {
        self.pins
            .with(|v| v.iter().position(|p| p.id == id))
            .flatten()
            .map_or(0, |i| i.saturating_add(1))
    }

    fn update(self, id: &str, f: impl FnOnce(&mut AnnotationPin)) {
        let Some(mut next) = self.pins.get_untracked() else {
            return;
        };
        if let Some(p) = next.iter_mut().find(|p| p.id == id) {
            f(p);
            self.pins.set(next);
        }
    }

    fn remove(self, id: &str) {
        let Some(mut next) = self.pins.get_untracked() else {
            return;
        };
        let n = gui::untrack(|| self.number(id));
        next.retain(|p| p.id != id);
        self.pins.set(next);
        if self.open_id.get_untracked().flatten().as_deref() == Some(id) {
            self.open_id.set(None);
        }
        self.said.set(Some(format!("Note {n} deleted")));
    }

    /// Close the open note; a note left empty goes with it.
    fn close(self) {
        let Some(id) = self.open_id.get_untracked().flatten() else {
            return;
        };
        self.open_id.set(None);
        let empty = gui::untrack(|| {
            self.pins
                .with(|v| v.iter().any(|p| p.id == id && p.comment.trim().is_empty()))
                .unwrap_or(false)
        });
        if empty {
            let Some(mut next) = self.pins.get_untracked() else {
                return;
            };
            next.retain(|p| p.id != id);
            self.pins.set(next);
        }
    }

    fn nudge(self, id: &str, dx: f32, dy: f32) {
        let mut at = (0.0, 0.0);
        self.update(id, |p| {
            p.x = (p.x + dx).clamp(0.0, 1.0);
            p.y = (p.y + dy).clamp(0.0, 1.0);
            at = (p.x, p.y);
        });
        let n = gui::untrack(|| self.number(id));
        self.said.set(Some(format!(
            "Note {n} moved to {}% across, {}% down",
            (at.0 * 100.0).round(),
            (at.1 * 100.0).round()
        )));
    }

    /// Drop a pin at `(fx, fy)` (fractions) and open its note.
    fn drop_at(self, fx: f32, fy: f32) {
        if gui::untrack(|| self.disabled()) {
            return;
        }
        let Some(mut next) = self.pins.get_untracked() else {
            return;
        };
        let (w, h) = self.size.get_untracked();
        let target = self
            .latest
            .now(|p| p.target_at.clone())
            .and_then(|t| t.at(fx * w, fy * h));
        let id = fresh_id(&next);
        let mut pin = AnnotationPin::new(id.clone(), fx, fy, "");
        pin.target = target;
        next.push(pin);
        let n = next.len();
        self.pins.set(next);
        self.placing.set(false);
        self.open_id.set(Some(id));
        self.said.set(Some(format!("Note {n} placed")));
    }
}

impl IntoElement for AnnotationPins {
    fn into_element(self) -> Element {
        let Self {
            props,
            pins,
            placing,
            open_id,
            show_resolved,
        } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let cx = Cx {
                c,
                data,
                latest,
                pins: use_model(pins),
                placing: use_model(placing),
                open_id: use_model(open_id),
                show_resolved: Signal::new(show_resolved),
                said: Signal::new(None),
                size: Signal::new((0.0, 0.0)),
            };
            // Send is reported once until the app answers (its `sending` turns) or the notes change.
            let in_flight = Signal::new(false);
            let _answered = gui::watch(
                move || (data.with(|p| p.sending), cx.pins.with(Clone::clone)),
                move |_: &(bool, Option<Vec<AnnotationPin>>), _| in_flight.set(false),
            );
            let open_count =
                Computed::new(move || cx.pins.with(|v| v.iter().filter(|p| p.open()).count()).unwrap_or(0));
            let resolved_count =
                Computed::new(move || cx.pins.with(|v| v.iter().filter(|p| p.resolved).count()).unwrap_or(0));
            let can_send = move || open_count.get() > 0 && !data.with(|p| p.sending || p.disabled) && !in_flight.get();
            let send = move || {
                if !gui::untrack(can_send) {
                    return;
                }
                let open: Vec<AnnotationPin> = cx
                    .pins
                    .get_untracked()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(AnnotationPin::open)
                    .collect();
                in_flight.set(true);
                let n = open.len();
                cx.said.set(Some(if n == 1 {
                    "Sending 1 note".to_owned()
                } else {
                    format!("Sending {n} notes")
                }));
                if let Some(cb) = latest.now(|p| p.on_send.clone()) {
                    cb.call(open);
                }
            };
            let toggle_placing = move || {
                if gui::untrack(|| cx.disabled()) {
                    return;
                }
                let next = !cx.placing.get_untracked().unwrap_or(false);
                cx.placing.set(next);
                cx.said.set(Some(
                    if next {
                        "Click the preview to drop a note"
                    } else {
                        "Stopped placing notes"
                    }
                    .to_owned(),
                ));
            };
            let placing_now = move || cx.placing.get().unwrap_or(false) && !cx.disabled();
            let i = Interaction::new();
            let preview = div()
                .named("annotation-pins-preview")
                .interaction(i)
                .role(Role::Group)
                .focusable()
                .aria_label(move || {
                    Some(format!(
                        "Preview with {} open notes. C starts or stops placing notes.",
                        open_count.get()
                    ))
                })
                .position(Position::Relative)
                .height(move || data.with(|p| p.height))
                .overflow(Overflow::Hidden)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let (w, h) = cx.size.get_untracked();
                    if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                        cx.size.set((b.width, b.height));
                    }
                })
                .on_key_down(move |ev| match &ev.key {
                    Key::Character(ch) if ch.eq_ignore_ascii_case("c") && !ev.modifiers.primary() => {
                        toggle_placing();
                        true
                    }
                    Key::Named(NamedKey::Escape) if cx.placing.get_untracked().unwrap_or(false) => {
                        cx.placing.set(false);
                        true
                    }
                    _ => false,
                })
                .child(
                    div()
                        .named("annotation-pins-screen")
                        .size(pct(100.0))
                        .inert(placing_now)
                        .child(dynamic_view(
                            move || data.with(|p| p.screen.clone()),
                            |s: &Option<Screen>| match s {
                                Some(s) => s.render(),
                                None => div().into_element(),
                            },
                        )),
                )
                .child(show(placing_now, move || {
                    div()
                        .named("annotation-pins-catcher")
                        .position(Position::Absolute)
                        .inset(0.0)
                        .background(move || Some(c.get().accent.opacity(0.04)))
                        .on_click(move |e| {
                            if e.bounds.width > 0.0 && e.bounds.height > 0.0 {
                                cx.drop_at(
                                    ((e.x - e.bounds.x) / e.bounds.width).clamp(0.0, 1.0),
                                    ((e.y - e.bounds.y) / e.bounds.height).clamp(0.0, 1.0),
                                );
                            }
                        })
                }))
                .child(each(
                    move || {
                        let all = cx.show_resolved.get();
                        cx.pins
                            .with(|v| {
                                v.iter()
                                    .filter(|p| all || !p.resolved)
                                    .map(|p| p.id.clone())
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default()
                    },
                    Clone::clone,
                    move |item| pin(cx, item.key()),
                ));
            let footer = row(10.0)
                .named("annotation-pins-bar")
                .height(44.0)
                .padding_x(10.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg_subtle)
                .text_size(12.0)
                .child(dynamic_view(
                    move || data.with(|p| p.disabled),
                    move |off: &bool| {
                        if *off {
                            row(6.0)
                                .named("annotation-pins-disabled")
                                .text_color(move || c.get().fg_muted)
                                .child(glyph(glyphs::lock(), 12.0))
                                .child(text_bound(move || {
                                    data.with(|p| p.disabled_reason.clone())
                                        .unwrap_or_else(|| "Notes are off while the page changes.".to_owned())
                                }))
                        } else {
                            text_button(
                                c,
                                "annotation-pins-add",
                                || "Add note".to_owned(),
                                Some(glyphs::message_square()),
                                false,
                                toggle_placing,
                            )
                            .aria_label("Add note, C")
                            .aria_pressed(move || {
                                Some(if cx.placing.get().unwrap_or(false) {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                            })
                            .background(move || cx.placing.get().unwrap_or(false).then(|| c.get().fill_active))
                        }
                    },
                ))
                .child(show(
                    move || resolved_count.get() > 0,
                    move || {
                        text_button(
                            c,
                            "annotation-pins-resolved",
                            move || format!("{} resolved", resolved_count.get()),
                            Some(gui::Icon::Check),
                            false,
                            move || cx.show_resolved.update(|s| *s = !*s),
                        )
                        .aria_label(move || Some(format!("Show {} resolved", resolved_count.get())))
                        .aria_pressed(move || {
                            Some(if cx.show_resolved.get() {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                    },
                ))
                .child(div().flex_grow(1.0))
                .child(
                    text_bound(move || match open_count.get() {
                        1 => "1 open note".to_owned(),
                        n => format!("{n} open notes"),
                    })
                    .text_color(move || c.get().fg_subtle),
                )
                .child(
                    text_button(
                        c,
                        "annotation-pins-send",
                        move || {
                            if data.with(|p| p.sending) {
                                "Sending…".to_owned()
                            } else {
                                match open_count.get() {
                                    1 => "Send 1 note".to_owned(),
                                    n => format!("Send {n} notes"),
                                }
                            }
                        },
                        Some(gui::Icon::Send),
                        true,
                        send,
                    )
                    .aria_description("Command or Ctrl Enter")
                    .unavailable(move || !can_send()),
                );
            div()
                .named("annotation-pins")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .position(Position::Relative)
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) && ev.modifiers.primary() {
                        send();
                        true
                    } else {
                        false
                    }
                })
                .child(preview)
                .child(dynamic_view(
                    move || cx.open_id.get().flatten(),
                    move |id: &Option<String>| match id {
                        Some(id) => note(cx, id.clone()),
                        None => div(),
                    },
                ))
                .child(footer)
                .child(announcer("annotation-pins-live", move || cx.said.get()))
        })
        .into_element()
    }
}

/// A pin drag: where the press started, the pin's place then, and whether it has passed the slop.
type PinDrag = ((f32, f32), (f32, f32), bool);

/// A pin: a numbered button at its place, dragged or moved by the arrow keys.
fn pin(cx: Cx, id: String) -> Div {
    let c = cx.c;
    let id = Rc::new(id);
    let me = {
        let id = id.clone();
        Computed::new(move || {
            cx.pins
                .with(|v| v.iter().find(|p| p.id == *id).cloned())
                .flatten()
                .unwrap_or_default()
        })
    };
    let n = {
        let id = id.clone();
        Computed::new(move || cx.number(&id))
    };
    let i = Interaction::new();
    let drag: Signal<Option<PinDrag>> = Signal::new(None);
    let open = {
        let id = id.clone();
        Computed::new(move || cx.open_id.get().flatten().as_deref() == Some(id.as_str()))
    };
    let open = move || open.get();
    let (id_click, id_key, id_drag) = (id.clone(), id.clone(), id);
    div()
        .named("annotation-pins-pin")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || {
            let p = me.get();
            let at = p.target.map(|t| format!(", on {t}")).unwrap_or_default();
            let note = if p.comment.trim().is_empty() {
                String::new()
            } else {
                format!(": {}", p.comment.trim())
            };
            let done = if p.resolved { ", resolved" } else { "" };
            Some(format!("Note {}{at}{note}{done}", n.get()))
        })
        .aria_expanded(move || Some(open()))
        .unavailable(move || cx.disabled())
        .position(Position::Absolute)
        .left(move || pct(me.with(|p| p.x) * 100.0))
        .top(move || pct(me.with(|p| p.y) * 100.0))
        .margin_left(-12.0)
        .margin_top(-24.0)
        .size(24.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(12.0)
        .border(1.5)
        .border_color(move || c.get().bg)
        .background(move || {
            Some(if me.with(|p| p.resolved) {
                c.get().fill
            } else {
                c.get().fg
            })
        })
        .text_color(move || {
            if me.with(|p| p.resolved) {
                c.get().fg_muted
            } else {
                c.get().bg
            }
        })
        .text_size(11.0)
        .font_weight(600)
        .icon_size(12.0)
        .tabular_nums(true)
        .cursor(Cursor::Grab)
        .hit_slop(Edges::all(10.0))
        .ring(move || (i.focus_visible() || open()).then(|| Ring::new(2.0, c.get().accent)))
        .animation(motion::enter(motion::POPOVER))
        .on_click(move |_| {
            if gui::untrack(|| cx.disabled()) {
                return;
            }
            if cx.open_id.get_untracked().flatten().as_deref() == Some(id_click.as_str()) {
                cx.close();
            } else {
                cx.close();
                cx.open_id.set(Some((*id_click).clone()));
            }
        })
        .on_key_down(move |ev| {
            if gui::untrack(|| cx.disabled()) {
                return false;
            }
            let step = if ev.modifiers.shift { 0.05 } else { 0.01 };
            match &ev.key {
                Key::Named(NamedKey::ArrowLeft) => cx.nudge(&id_key, -step, 0.0),
                Key::Named(NamedKey::ArrowRight) => cx.nudge(&id_key, step, 0.0),
                Key::Named(NamedKey::ArrowUp) => cx.nudge(&id_key, 0.0, -step),
                Key::Named(NamedKey::ArrowDown) => cx.nudge(&id_key, 0.0, step),
                Key::Named(NamedKey::Delete | NamedKey::Backspace) => cx.remove(&id_key),
                _ => return false,
            }
            true
        })
        .on_drag(move |e| {
            if gui::untrack(|| cx.disabled()) {
                return;
            }
            let (w, h) = cx.size.get_untracked();
            match e.phase {
                DragPhase::Start => {
                    let p = gui::untrack(|| me.get());
                    drag.set(Some(((e.x, e.y), (p.x, p.y), false)));
                }
                DragPhase::Move => {
                    let Some(((x0, y0), (px, py), moved)) = drag.get_untracked() else {
                        return;
                    };
                    let (dx, dy) = (e.x - x0, e.y - y0);
                    if !moved && dx.hypot(dy) <= ::primitives::carousel::CLICK_SLOP {
                        return;
                    }
                    // A drag, not a click: its release must not open the note.
                    gui::interact::claim_press();
                    drag.set(Some(((x0, y0), (px, py), true)));
                    if w > 0.0 && h > 0.0 {
                        cx.update(&id_drag, |p| {
                            p.x = (px + dx / w).clamp(0.0, 1.0);
                            p.y = (py + dy / h).clamp(0.0, 1.0);
                        });
                    }
                }
                DragPhase::End => {
                    if drag.get_untracked().is_some_and(|d| d.2) {
                        cx.nudge(&id_drag, 0.0, 0.0);
                    }
                    drag.set(None);
                }
                DragPhase::Cancel => drag.set(None),
            }
        })
        .child(dynamic_view(
            move || me.with(|p| p.resolved),
            move |done: &bool| {
                if *done {
                    glyph(gui::Icon::Check, 12.0).into_element()
                } else {
                    text_bound(move || n.get().to_string()).into_element()
                }
            },
        ))
}

/// The open note: a dialog by its pin with the note's field, Resolve, Delete and Save. Its draft lives in this
/// branch, so closing the note frees it.
fn note(cx: Cx, id: String) -> Div {
    let c = cx.c;
    let id = Rc::new(id);
    let me = {
        let id = id.clone();
        Computed::new(move || cx.pins.with(|v| v.iter().find(|p| p.id == *id).cloned()).flatten())
    };
    let n = {
        let id = id.clone();
        Computed::new(move || cx.number(&id))
    };
    let field = TextField::new(gui::untrack(|| {
        me.with(|p| p.as_ref().map(|p| p.comment.clone())).unwrap_or_default()
    }));
    // The note opens ready to type in, once it is laid out.
    let focus = gui::FocusHandle::new();
    gui::on_mounted(move || focus.focus());
    let save = {
        let id = id.clone();
        move || {
            let typed = field.text();
            if typed.trim().is_empty() {
                cx.remove(&id);
                return;
            }
            let num = gui::untrack(|| n.get());
            cx.update(&id, |p| p.comment = typed.trim().to_owned());
            cx.open_id.set(None);
            cx.said.set(Some(format!("Note {num} saved")));
        }
    };
    let resolve = {
        let id = id.clone();
        move || {
            let num = gui::untrack(|| n.get());
            let mut now = false;
            cx.update(&id, |p| {
                p.resolved = !p.resolved;
                now = p.resolved;
            });
            cx.open_id.set(None);
            cx.said.set(Some(format!(
                "Note {num} {}",
                if now { "resolved" } else { "reopened" }
            )));
        }
    };
    let delete = move || cx.remove(&id);
    let left = move || {
        let (w, _) = cx.size.get();
        let x = me.with(|p| p.as_ref().map_or(0.0, |p| p.x)) * w;
        (x - 20.0).clamp(8.0, (w - 280.0).max(8.0))
    };
    let top = move || {
        let (_, h) = cx.size.get();
        let y = me.with(|p| p.as_ref().map_or(0.0, |p| p.y)) * h;
        if y > h * 0.6 { (y - 170.0).max(8.0) } else { y + 10.0 }
    };
    let save_key = save.clone();
    col_note(c)
        .named("annotation-pins-note")
        .role(Role::Dialog)
        .aria_label(move || Some(format!("Note {}", n.get())))
        .left(left)
        .top(top)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) {
                cx.close();
                true
            } else {
                false
            }
        })
        .child(
            row(6.0)
                .child(
                    div()
                        .size(18.0)
                        .radius(9.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .background(move || Some(c.get().fg))
                        .text_color(move || c.get().bg)
                        .text_size(10.0)
                        .font_weight(600)
                        .child(text_bound(move || n.get().to_string())),
                )
                .child(
                    text_bound(move || {
                        me.with(|p| p.as_ref().and_then(|p| p.target.clone()))
                            .unwrap_or_default()
                    })
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .truncate(true)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            shadcn::textarea()
                .field(field)
                .named("annotation-pins-field")
                .placeholder("Say what to change")
                .map(move |t| {
                    let save_key = save_key.clone();
                    t.aria_label("Note")
                        .track_focus(focus)
                        .min_height(64.0)
                        .on_key_down(move |ev| {
                            let composing = field.edit.with_untracked(|e| e.preedit().is_some());
                            if ev.is(NamedKey::Enter) && !ev.modifiers.shift && !ev.modifiers.primary() && !composing {
                                save_key();
                                true
                            } else {
                                false
                            }
                        })
                }),
        )
        .child(
            row(6.0)
                .child(text_button(
                    c,
                    "annotation-pins-resolve",
                    move || {
                        if me.with(|p| p.as_ref().is_some_and(|p| p.resolved)) {
                            "Reopen"
                        } else {
                            "Resolve"
                        }
                        .to_owned()
                    },
                    Some(gui::Icon::Check),
                    false,
                    resolve,
                ))
                .child(text_button(
                    c,
                    "annotation-pins-delete",
                    || "Delete".to_owned(),
                    Some(gui::Icon::Trash2),
                    false,
                    delete,
                ))
                .child(div().flex_grow(1.0))
                .child(text_button(
                    c,
                    "annotation-pins-save",
                    || "Save".to_owned(),
                    None,
                    true,
                    save,
                )),
        )
}

fn col_note(c: ChatcnHandle) -> Div {
    div()
        .position(Position::Absolute)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .width(272.0)
        .padding(10.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
        .text_size(12.0)
        .animation(motion::enter(motion::FAST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_numbers_open_notes_by_their_pin_and_says_where() {
        let pins = vec![
            AnnotationPin::new("a", 0.42, 0.18, "Shorter headline").on("h1 Headline"),
            AnnotationPin::new("b", 0.5, 0.5, "Done already").resolved(true),
            AnnotationPin::new("c", 0.1, 0.9, "  More contrast "),
            AnnotationPin::new("d", 0.2, 0.2, "  "),
        ];
        assert_eq!(
            format_annotation_message(&pins),
            "2 notes on the preview:\n1. On h1 Headline (42% across, 18% down): Shorter headline\n3. At 10% across, 90% down: More contrast"
        );
        assert_eq!(format_annotation_message(&[]), "");
    }

    #[test]
    fn a_new_id_never_takes_one_in_use() {
        let pins = vec![
            AnnotationPin::new("pin-1", 0.0, 0.0, "x"),
            AnnotationPin::new("pin-3", 0.0, 0.0, "y"),
        ];
        assert_eq!(fresh_id(&pins), "pin-2");
    }
}
