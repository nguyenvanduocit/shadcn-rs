//! Copilot drawer: an in-app copilot beside the page. Under its input, chips show what it reads; pointing at a
//! chip rings the matching part of the page (a [`copilot_target`]), and the ring glides from part to part. Clicking
//! a chip leaves that part out, and a send carries only what is left in. A part that joins the context flashes its
//! ring once. The drawer docks beside the page and pushes it, or floats over it; on a host narrower than
//! [`COPILOT_SHEET_BELOW`] it floats as a full sheet. Its edge is a separator that resizes it by drag or by keys,
//! and the width and mode are remembered per storage key in a provided [`CopilotMemory`]. Mod I toggles it.
//!
//! The drawer is a labelled complementary region. Opening moves focus to the input and closing returns it to what
//! had it. Each chip says what clicking does, and how many parts it reads is in words under the input, so the ring
//! is never the only signal.

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::clock::TimerId;
use gui::component::once::{self, UseModel};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Bounds, Callback, DragPhase, Element, Icon, Key, KeyEvent, Model, NamedKey, Role, Scope, Signal, TextField,
    ValueRange, div, icon, text, text_bound,
};

use super::core::{
    Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, icon_button_bound, quiet_button, starters,
    suggestion_setter, thread,
};
use super::glyphs;
use crate::composer::PromptInputVariant;
use crate::motion;
use crate::theme::use_chatcn;

/// Below this host width, in px, the open drawer floats as a full sheet.
pub const COPILOT_SHEET_BELOW: f32 = 640.0;

/// The drawer's width, in px, until it is resized.
pub const COPILOT_WIDTH: f32 = 384.0;

/// How long a part that joins the context keeps its ring.
pub const COPILOT_FLASH: std::time::Duration = std::time::Duration::from_millis(900);

/// One part of the page the copilot reads.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CopilotContextItem {
    /// Stable id: what `excluded` holds.
    pub id: String,
    /// The chip's words.
    pub label: String,
    /// More about it, in the chip's name.
    pub detail: Option<String>,
    /// What sort of part it is (`page`, `selection`): `page` shows a file glyph.
    pub kind: Option<String>,
    /// The [`copilot_target`] it rings.
    pub target: Option<String>,
}

impl CopilotContextItem {
    /// A part called `label`, with id `id`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// More about it.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// What sort of part it is.
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// The target it rings.
    pub fn target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }
}

/// Docked beside the page, or floating over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CopilotMode {
    /// Docked: the page makes room.
    #[default]
    Push,
    /// Floating over the page.
    Overlay,
}

/// Every string a copilot drawer says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CopilotDrawerLabels {
    /// The region's name and its title.
    pub title: String,
    /// The trigger while closed.
    pub open: String,
    /// The trigger while open, and the close button.
    pub close: String,
    /// A chip that is in: `{label}` is replaced.
    pub leave_out: String,
    /// A chip that is out: `{label}` is replaced.
    pub include: String,
    /// Under the input, nothing in.
    pub reads_none: String,
    /// Under the input, everything in: `{n}` is replaced.
    pub reads_all: String,
    /// Under the input, some left out: `{n}` and `{total}` are replaced.
    pub reads_some: String,
    /// The edge.
    pub resize: String,
    /// Switch to docked.
    pub dock: String,
    /// Switch to floating.
    pub float: String,
    /// The input's placeholder.
    pub placeholder: String,
    /// The starters' heading.
    pub suggestions: String,
    /// Try again.
    pub try_again: String,
}

impl Default for CopilotDrawerLabels {
    fn default() -> Self {
        Self {
            title: "Copilot".to_owned(),
            open: "Open copilot".to_owned(),
            close: "Close copilot".to_owned(),
            leave_out: "Leave out {label}".to_owned(),
            include: "Include {label}".to_owned(),
            reads_none: "Reads nothing on this page".to_owned(),
            reads_all: "Reads {n} parts of this page".to_owned(),
            reads_some: "Reads {n} of {total} parts of this page".to_owned(),
            resize: "Resize copilot".to_owned(),
            dock: "Dock beside the page".to_owned(),
            float: "Float over the page".to_owned(),
            placeholder: "Ask about this page\u{2026}".to_owned(),
            suggestions: "Try asking".to_owned(),
            try_again: "Try again".to_owned(),
        }
    }
}

/// How many parts it reads, in words.
#[must_use]
pub fn reads_label(labels: &CopilotDrawerLabels, included: usize, total: usize) -> String {
    if included == 0 {
        labels.reads_none.clone()
    } else if included == total {
        labels.reads_all.replace("{n}", &included.to_string())
    } else {
        labels
            .reads_some
            .replace("{n}", &included.to_string())
            .replace("{total}", &total.to_string())
    }
}

/// Width and mode per storage key, shared by every drawer below where it is provided (an app provides one;
/// without it a drawer remembers nothing across mounts).
#[derive(Clone, Copy)]
pub struct CopilotMemory(Signal<BTreeMap<String, (f32, CopilotMode)>>);

impl CopilotMemory {
    /// Provide a memory to this component and below (or the whole app, outside one).
    pub fn provide() -> Self {
        let me = Self(Signal::new(BTreeMap::new()));
        gui::component::provide(me);
        me
    }

    /// What is remembered under `key` (untracked).
    #[must_use]
    pub fn get(self, key: &str) -> Option<(f32, CopilotMode)> {
        self.0.with_untracked(|m| m.get(key).copied())
    }

    /// Remember `width` and `mode` under `key`.
    pub fn set(self, key: &str, width: f32, mode: CopilotMode) {
        if self.get(key) != Some((width, mode)) {
            self.0.update(|m| {
                m.insert(key.to_owned(), (width, mode));
            });
        }
    }
}

/// What the page below a drawer reaches: its open state and its targets' boxes.
#[derive(Clone)]
struct Reach {
    open: UseModel<bool>,
    targets: Signal<BTreeMap<String, Bounds>>,
    labels: Rc<CopilotDrawerLabels>,
}

/// A part of the page the copilot can ring: `child`, under the target name `name`. Inside a [`copilot_drawer`]'s
/// page only; elsewhere it is just `child`.
pub fn copilot_target(name: impl Into<String>, child: impl IntoElement + 'static) -> Element {
    let name = name.into();
    let child = child.into_element();
    once::component(move || {
        let el = div().named("copilot-target").child(child);
        let Some(scope) = gui::component::use_context::<Reach>() else {
            return el;
        };
        let targets = scope.targets;
        let gone = name.clone();
        gui::component::on_unmounted(move || {
            targets.update(|t| {
                t.remove(&gone);
            })
        });
        el.on_measured(move |gui::Placed { bounds: b, .. }| {
            if targets.with_untracked(|t| t.get(&name) != Some(b)) {
                targets.update(|t| {
                    t.insert(name.clone(), *b);
                });
            }
        })
    })
    .into_element()
}

/// The button that opens and closes the drawer around it, for the page's header. Inside a [`copilot_drawer`]'s
/// page only; elsewhere it is nothing.
pub fn copilot_drawer_trigger() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let Some(scope) = gui::component::use_context::<Reach>() else {
            return div();
        };
        let open = scope.open;
        let is_open = move || open.get().unwrap_or(false);
        let labels = scope.labels;
        icon_button_bound(
            c,
            "copilot-drawer-trigger",
            move || {
                if is_open() {
                    labels.close.clone()
                } else {
                    labels.open.clone()
                }
            },
            Icon::Sparkles,
        )
        .aria_expanded(move || Some(is_open()))
        .on_click(move |_| open.set(!is_open()))
    })
    .into_element()
}

type Page = Rc<dyn Fn() -> Element>;

/// A copilot drawer being built.
#[must_use]
pub struct CopilotDrawer {
    chat: Chat,
    page: Page,
    on_send: Option<Callback<(String, Vec<CopilotContextItem>)>>,
    context: Value<Vec<CopilotContextItem>>,
    excluded: Bind<Vec<String>>,
    open: Bind<bool>,
    mode: Bind<CopilotMode>,
    mode_given: bool,
    width: Bind<f32>,
    width_given: bool,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    storage_key: Option<String>,
    hotkey: Option<char>,
    hotkey_target: Option<gui::Interaction>,
    labels: CopilotDrawerLabels,
}

/// A copilot drawer around the page `page` builds. Mark the parts it reads with [`copilot_target`], and put a
/// [`copilot_drawer_trigger`] in the page's header.
pub fn copilot_drawer<E: IntoElement + 'static>(page: impl Fn() -> E + 'static) -> CopilotDrawer {
    CopilotDrawer {
        chat: Chat::default(),
        page: Rc::new(move || page().into_element()),
        on_send: None,
        context: Value::Fixed(Vec::new()),
        excluded: Bind::default().with_default(Vec::new()),
        open: Bind::default(),
        mode: Bind::default().with_default(CopilotMode::Push),
        mode_given: false,
        width: Bind::default().with_default(COPILOT_WIDTH),
        width_given: false,
        default_width: COPILOT_WIDTH,
        min_width: 320.0,
        max_width: 640.0,
        storage_key: Some("copilot-drawer".to_owned()),
        hotkey: Some('i'),
        hotkey_target: None,
        labels: CopilotDrawerLabels::default(),
    }
}

impl CopilotDrawer {
    chat_setters!();
    suggestion_setter!();

    /// Hears what is sent, with the parts left in.
    pub fn on_send(mut self, f: impl Fn(String, Vec<CopilotContextItem>) + 'static) -> Self {
        self.on_send = Some(Callback::new(move |(t, c)| f(t, c)));
        self
    }

    /// The parts it reads (a value or a closure).
    pub fn context<M>(mut self, items: impl IntoValue<Vec<CopilotContextItem>, M>) -> Self {
        self.context = items.into_value();
        self
    }

    /// The ids left out are the caller's, both ways.
    pub fn excluded(mut self, ids: impl Into<Model<Vec<String>>>) -> Self {
        self.excluded = self.excluded.with_model(ids);
        self
    }

    /// The ids left out at first, kept by the drawer.
    pub fn default_excluded(mut self, ids: Vec<String>) -> Self {
        self.excluded = self.excluded.with_default(ids);
        self
    }

    /// Hears every change of the ids left out.
    pub fn on_excluded_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.excluded = self.excluded.on_change(Callback::new(f));
        self
    }

    /// Whether it is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// It starts open (or not), kept by the drawer.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every open and close.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.open = self.open.on_change(Callback::new(f));
        self
    }

    /// Docked or floating is the caller's, both ways.
    pub fn mode(mut self, mode: impl Into<Model<CopilotMode>>) -> Self {
        self.mode = self.mode.with_model(mode);
        self.mode_given = true;
        self
    }

    /// Docked or floating at first (what the memory holds wins).
    pub fn default_mode(mut self, mode: CopilotMode) -> Self {
        self.mode = self.mode.with_default(mode);
        self
    }

    /// Hears every switch of mode.
    pub fn on_mode_change(mut self, f: impl Fn(CopilotMode) + 'static) -> Self {
        self.mode = self.mode.on_change(Callback::new(f));
        self
    }

    /// The width, in px, is the caller's, both ways.
    pub fn width(mut self, width: impl Into<Model<f32>>) -> Self {
        self.width = self.width.with_model(width);
        self.width_given = true;
        self
    }

    /// The width at first, in px (what the memory holds wins).
    pub fn default_width(mut self, width: f32) -> Self {
        self.width = self.width.with_default(width);
        self.default_width = width;
        self
    }

    /// Hears every resize.
    pub fn on_width_change(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.width = self.width.on_change(Callback::new(f));
        self
    }

    /// The narrowest and widest it resizes to, in px.
    pub fn width_range(mut self, min: f32, max: f32) -> Self {
        self.min_width = min.min(max);
        self.max_width = max.max(min);
        self
    }

    /// Where width and mode are remembered in the provided [`CopilotMemory`]; `None` turns it off.
    pub fn storage_key(mut self, key: Option<String>) -> Self {
        self.storage_key = key;
        self
    }

    /// The letter that with Mod toggles it; `None` turns it off.
    pub fn hotkey(mut self, key: Option<char>) -> Self {
        self.hotkey = key;
        self
    }

    /// Handle the shortcut only while focus is inside the node tracking this interaction.
    pub fn hotkey_target(mut self, target: gui::Interaction) -> Self {
        self.hotkey_target = Some(target);
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: CopilotDrawerLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The width after `key` on the edge from `width` (the drawer sits at the inline end, so the arrow toward the page
/// widens it). `None` for a key the edge ignores.
#[must_use]
pub fn resized(key: NamedKey, shift: bool, width: f32, min: f32, max: f32, default: f32) -> Option<f32> {
    let step = if shift { 64.0 } else { 16.0 };
    let w = match key {
        NamedKey::ArrowLeft => width + step,
        NamedKey::ArrowRight => width - step,
        NamedKey::Home => min,
        NamedKey::End => max,
        NamedKey::Enter => default,
        _ => return None,
    };
    Some(w.clamp(min, max))
}

impl IntoElement for CopilotDrawer {
    fn into_element(self) -> Element {
        let Self {
            chat,
            page,
            on_send,
            context,
            excluded,
            open,
            mut mode,
            mode_given,
            mut width,
            width_given,
            default_width,
            min_width,
            max_width,
            storage_key,
            hotkey,
            hotkey_target,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let memory = storage_key
                .clone()
                .and_then(|k| gui::component::use_context::<CopilotMemory>().map(|m| (m, k)));
            if let Some((m, k)) = &memory
                && let Some((w, md)) = m.get(k)
            {
                if !width_given {
                    width = width.with_default(w);
                }
                if !mode_given {
                    mode = mode.with_default(md);
                }
            }
            let open = once::use_model(open);
            let mode = once::use_model(mode);
            let width = once::use_model(width);
            let excluded = once::use_model(excluded);
            let is_open = move || open.get().unwrap_or(false);
            let w_now = move || width.get().unwrap_or(COPILOT_WIDTH).clamp(min_width, max_width);
            let mode_now = move || mode.get().unwrap_or_default();
            if let Some((m, k)) = memory {
                let _remember = gui::watch(move || (w_now(), mode_now()), move |(w, md), _| m.set(&k, *w, *md));
            }
            let labels = Rc::new(labels);
            let targets: Signal<BTreeMap<String, Bounds>> = Signal::new(BTreeMap::new());
            gui::component::provide(Reach {
                open,
                targets,
                labels: labels.clone(),
            });
            let host: Signal<Bounds> = Signal::new(Bounds::default());
            let narrow = move || host.get().width > 0.0 && host.get().width < COPILOT_SHEET_BELOW;
            let docked = move || mode_now() == CopilotMode::Push && !narrow();

            // Focus: to the input on open, back to what had it on close.
            let field = TextField::new("");
            let opener: Signal<Option<gui::focus::FocusId>> = Signal::new(None);
            let _focus = gui::watch(is_open, move |now, _| {
                if *now {
                    opener.set(gui::untrack(gui::focus::focused));
                    field.focus.focus();
                } else if let Some(to) = opener.get_untracked() {
                    gui::focus::set_focus(Some(to), true);
                }
            });

            // The ring: the pointed chip's part, or a part that just joined.
            let pointed: Signal<Option<String>> = Signal::new(None);
            let flash: Signal<Option<String>> = Signal::new(None);
            let scope = Scope::new();
            let timer: Signal<Option<TimerId>> = Signal::new(None);
            let items = {
                let context = context.clone();
                move || crate::read(&context)
            };
            let _joined = {
                let items = items.clone();
                gui::watch(
                    move || items().into_iter().map(|i| (i.id, i.target)).collect::<Vec<_>>(),
                    move |now, before| {
                        let new = now
                            .iter()
                            .find(|(id, t)| t.is_some() && !before.iter().any(|(b, _)| b == id));
                        if let Some((id, _)) = new {
                            if let Some(t) = timer.get_untracked() {
                                gui::clock::cancel(t);
                            }
                            flash.set(Some(id.clone()));
                            let t = scope.run(|| gui::clock::after(COPILOT_FLASH, move || flash.set(None)));
                            timer.set(Some(t));
                        }
                    },
                )
            };
            let ringed = {
                let items = items.clone();
                move || {
                    let id = pointed.get().or_else(|| flash.get())?;
                    let target = items().into_iter().find(|i| i.id == id)?.target?;
                    let b = targets.with(|t| t.get(&target).copied())?;
                    let h = host.get();
                    Some(Bounds {
                        x: b.x - h.x - 4.0,
                        y: b.y - h.y - 4.0,
                        width: b.width + 8.0,
                        height: b.height + 8.0,
                    })
                }
            };
            let ring_at = gui::Computed::new(ringed);
            let page_el = page();
            let ring = move || {
                let at = move || ring_at.get().unwrap_or_default();
                div()
                    .named("copilot-drawer-ring")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(move || Length::Px(at().x))
                    .top(move || Length::Px(at().y))
                    .width(move || at().width)
                    .height(move || at().height)
                    .border(2.0)
                    .border_color(move || c.get().status.blue.fg)
                    .radius(move || c.get().radius.lg)
                    .transition(Properties::INSET | Properties::WIDTH | Properties::HEIGHT)
                    .duration_ms(if motion::reduced() { 0.0 } else { 220.0 })
                    .ease(motion::EASE_OUT)
            };

            let drawer = {
                let chat = chat.clone();
                move || {
                    let send = on_send.clone();
                    let take = items.clone();
                    let sender = Sender::new(&chat, move |t| {
                        let out = gui::untrack(|| excluded.get()).unwrap_or_default();
                        let left_in: Vec<_> = gui::untrack(&take)
                            .into_iter()
                            .filter(|i| !out.contains(&i.id))
                            .collect();
                        call(send.as_ref(), (t, left_in));
                    });
                    let pick = sender.clone();
                    let stop = chat.clone();
                    let (sugg, heading) = (chat.suggestions.clone(), labels.suggestions.clone());
                    let is_out = move |id: &str| excluded.get().unwrap_or_default().iter().any(|x| x == id);
                    let chips = {
                        let labels = labels.clone();
                        let items = items.clone();
                        each(
                            items,
                            |i| i.id.clone(),
                            move |row| {
                                let labels = labels.clone();
                                let i = Interaction::new();
                                let id = row.key();
                                let left_out = {
                                    let id = id.clone();
                                    gui::Computed::new(move || is_out(&id))
                                };
                                let out = move || left_out.get();
                                let mine = id.clone();
                                // A chip that goes away (the drawer closes, the part leaves) takes its ring.
                                let gone = id.clone();
                                gui::on_cleanup(move || {
                                    if pointed.is_alive() && pointed.get_untracked().as_deref() == Some(gone.as_str()) {
                                        pointed.set(None);
                                    }
                                });
                                let _point = gui::watch(
                                    move || i.hovered() || i.focused(),
                                    move |on, _| {
                                        if *on {
                                            pointed.set(Some(mine.clone()));
                                        } else if pointed.get_untracked().as_deref() == Some(mine.as_str()) {
                                            pointed.set(None);
                                        }
                                    },
                                );
                                let flip = id;
                                div()
                                    .named("copilot-drawer-chip")
                                    .interaction(i)
                                    .role(Role::Button)
                                    .focusable()
                                    .aria_pressed(move || {
                                        Some(if out() { gui::Toggled::False } else { gui::Toggled::True })
                                    })
                                    .aria_label(move || {
                                        let label = row.with_item(|it| {
                                            it.detail
                                                .as_ref()
                                                .map_or_else(|| it.label.clone(), |d| format!("{}, {d}", it.label))
                                        });
                                        let words = if out() { &labels.include } else { &labels.leave_out };
                                        Some(words.replace("{label}", &label))
                                    })
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .height(24.0)
                                    .padding_x(8.0)
                                    .radius(move || c.get().radius.md)
                                    .border(1.0)
                                    .border_color(move || c.get().border)
                                    .background(move || (!out()).then(|| c.get().fill))
                                    .text_size(12.0)
                                    .cursor(Cursor::Pointer)
                                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_click(move |_| {
                                        let mut ids = gui::untrack(|| excluded.get()).unwrap_or_default();
                                        if let Some(p) = ids.iter().position(|x| *x == flip) {
                                            ids.remove(p);
                                        } else {
                                            ids.push(flip.clone());
                                        }
                                        excluded.set(ids);
                                    })
                                    .child(gui::component::dynamic_view(
                                        move || (out(), row.with_item(|it| it.kind.as_deref() == Some("page"))),
                                        move |(o, page)| {
                                            let g = if *o {
                                                Icon::EyeOff
                                            } else if *page {
                                                Icon::File
                                            } else {
                                                Icon::Tag
                                            };
                                            icon(g)
                                                .aria_hidden(true)
                                                .size(12.0)
                                                .text_color(move || c.get().fg_muted)
                                        },
                                    ))
                                    .child(
                                        text_bound(move || row.with_item(|it| it.label.clone()))
                                            .line_through(out)
                                            .text_color(move || if out() { c.get().fg_muted } else { c.get().fg }),
                                    )
                            },
                        )
                    };
                    let reads = {
                        let labels = labels.clone();
                        let items = items.clone();
                        move || {
                            let all = items();
                            let out = excluded.get().unwrap_or_default();
                            let n = all.iter().filter(|i| !out.contains(&i.id)).count();
                            reads_label(&labels, n, all.len())
                        }
                    };
                    let header = div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .padding_left(16.0)
                        .padding_right(8.0)
                        .height(48.0)
                        .flex_shrink(0.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(icon(Icon::Sparkles).aria_hidden(true).size(16.0))
                        .child(
                            text(labels.title.clone())
                                .named("copilot-drawer-title")
                                .flex_grow(1.0)
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(show(move || !narrow(), {
                            let labels = labels.clone();
                            move || {
                                let labels = labels.clone();
                                let g =
                                    div()
                                        .display(Display::Flex)
                                        .child(gui::component::dynamic_view(mode_now, |m| {
                                            icon(if *m == CopilotMode::Push {
                                                glyphs::picture_in_picture()
                                            } else {
                                                glyphs::panel_right()
                                            })
                                        }));
                                crate::conversation::parts::icon_button(
                                    c,
                                    "copilot-drawer-mode",
                                    28.0,
                                    move || {
                                        if mode_now() == CopilotMode::Push {
                                            labels.float.clone()
                                        } else {
                                            labels.dock.clone()
                                        }
                                    },
                                    g,
                                )
                                .on_click(move |_| {
                                    mode.set(if mode_now() == CopilotMode::Push {
                                        CopilotMode::Overlay
                                    } else {
                                        CopilotMode::Push
                                    });
                                })
                            }
                        }))
                        .child(quiet_button(
                            c,
                            "copilot-drawer-close",
                            labels.close.clone(),
                            Icon::X,
                            move || {
                                open.set(false);
                            },
                        ));
                    let edge = {
                        let resize = labels.resize.clone();
                        let i = Interaction::new();
                        let start: Signal<(f32, f32)> = Signal::new((0.0, 0.0));
                        move || {
                            let resize = resize.clone();
                            div()
                                .named("copilot-drawer-edge")
                                .interaction(i)
                                .role(Role::Splitter)
                                .focusable()
                                .aria_label(resize)
                                .aria_orientation(gui::style::Axis::Vertical)
                                .aria_value_range(move || {
                                    ValueRange::default()
                                        .now(Some(f64::from(w_now())))
                                        .min(f64::from(min_width))
                                        .max(f64::from(max_width))
                                })
                                .position(Position::Absolute)
                                .top(0.0)
                                .bottom(0.0)
                                .left(-3.0)
                                .width(6.0)
                                .cursor(Cursor::ResizeEastWest)
                                .background(move || (i.hovered() || i.focus_visible()).then(|| c.get().status.blue.fg))
                                .on_key_down(move |e: &KeyEvent| {
                                    let Key::Named(k) = &e.key else { return false };
                                    let now = gui::untrack(w_now);
                                    match resized(*k, e.modifiers.shift, now, min_width, max_width, default_width) {
                                        Some(w) => {
                                            width.set(w);
                                            true
                                        }
                                        None => false,
                                    }
                                })
                                .on_drag(move |e| match e.phase {
                                    DragPhase::Start => start.set((e.x, gui::untrack(w_now))),
                                    DragPhase::Move | DragPhase::End => {
                                        let (x0, w0) = start.get_untracked();
                                        width.set((w0 + x0 - e.x).clamp(min_width, max_width));
                                    }
                                    DragPhase::Cancel => {}
                                })
                        }
                    };
                    div()
                        .named("copilot-drawer")
                        .role(Role::Complementary)
                        .aria_label(labels.title.clone())
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .flex_shrink(0.0)
                        .height(pct(100.0))
                        .width(move || if narrow() { pct(100.0) } else { Length::Px(w_now()) })
                        .position(move || {
                            if docked() {
                                Position::Relative
                            } else {
                                Position::Absolute
                            }
                        })
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .background(move || Some(c.get().bg))
                        .border_left(move || if narrow() { 0.0 } else { 1.0 })
                        .border_color(move || c.get().border)
                        .shadow(move || {
                            if docked() {
                                gui::Shadows::new()
                            } else {
                                c.shadcn().shadow(shadcn::theme::ShadowStep::Lg)
                            }
                        })
                        .animation(if motion::reduced() {
                            motion::fade_in(motion::FAST)
                        } else {
                            motion::enter(motion::PANEL)
                        })
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Escape) {
                                if !stop.stop() {
                                    open.set(false);
                                }
                                return true;
                            }
                            false
                        })
                        .child(header)
                        .child(thread(
                            c,
                            &chat,
                            ThreadParts::new(
                                ["copilot-drawer-thread", "copilot-drawer-error", "copilot-drawer-retry"],
                                labels.title.clone(),
                                labels.try_again.clone(),
                            )
                            .measure(720.0, 16.0)
                            .empty(move || starters(sugg.clone(), heading.clone(), &pick)),
                        ))
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(8.0)
                                .padding(12.0)
                                .flex_shrink(0.0)
                                .child(composer(
                                    &chat,
                                    ComposerParts {
                                        label: labels.placeholder.clone(),
                                        placeholder: Value::Fixed(labels.placeholder.clone()),
                                        variant: PromptInputVariant::Default,
                                        field,
                                    },
                                    &sender,
                                ))
                                .child(
                                    div()
                                        .named("copilot-drawer-chips")
                                        .role(Role::Group)
                                        .display(Display::Flex)
                                        .flex_wrap(true)
                                        .gap(6.0)
                                        .child(chips),
                                )
                                .child(
                                    text_bound(reads)
                                        .named("copilot-drawer-reads")
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(show(move || !narrow(), edge))
                }
            };
            let toggle = hotkey.map(|k| k.to_ascii_lowercase().to_string());
            div()
                .named("copilot-drawer-host")
                .position(Position::Relative)
                .width(pct(100.0))
                .height(pct(100.0))
                .display(Display::Flex)
                .overflow(Overflow::Hidden)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if host.get_untracked() != *b {
                        host.set(*b);
                    }
                })
                .on_window_key(move |e: &KeyEvent| {
                    if hotkey_target.is_some_and(|target| !target.focus_within()) {
                        return false;
                    }
                    let Some(k) = &toggle else { return false };
                    match &e.key {
                        Key::Character(ch) if e.modifiers.primary() && ch.eq_ignore_ascii_case(k) => {
                            open.set(!gui::untrack(is_open));
                            true
                        }
                        _ => false,
                    }
                })
                .child(
                    div()
                        .named("copilot-drawer-page")
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .height(pct(100.0))
                        .overflow(Overflow::Hidden)
                        .child(page_el),
                )
                .child(show(is_open, drawer))
                .child(show(move || ring_at.get().is_some(), ring))
        })
        .into_element()
    }
}
