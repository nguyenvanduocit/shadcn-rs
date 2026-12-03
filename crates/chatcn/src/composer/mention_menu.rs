//! Mention menu: the `@` popup for files, folders, symbols, people, agents and connectors. Grouped, fuzzy filtered
//! with the matched characters emphasized, recent first while the query is empty, locked rows that say why.
//!
//! Focus stays in the text the user types in: that input forwards its keys to the menu's [`MentionMenuHandle`]
//! (`handle.key(ev)` is `true` when the menu took the key) and names the active row with
//! `.active_descendant(move || handle.active_node())`. Keys: ArrowDown/ArrowUp and Ctrl+N/Ctrl+P move, looping and
//! skipping locked rows; Enter or Tab picks; Escape closes. The menu opens from typing, so it appears, filters and
//! moves its active row instantly.
//!
//! [`crate::composer::slash_menu`] is the same list with command rows; the rich prompt input wires both.

use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Div, Element, Icon, Key, KeyEvent, Keyed, Live, NamedKey, NodeRef, Positioning, Role, Side, SideAlign,
    Signal, div, icon, span, text, text_bound, text_spans,
};

use super::inline_chip::InlineChipKind;
use crate::theme::{ChatcnHandle, Radii, use_chatcn};

/// Something the menu can mention.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct MentionItem {
    /// Unique among the items.
    pub id: String,
    /// What it is: its icon and its chip.
    pub kind: InlineChipKind,
    /// Its name.
    pub label: String,
    /// A quiet second part: a file's folder, an agent's role.
    pub detail: Option<String>,
    /// What the model reads (a file's path); the label when none.
    pub value: Option<String>,
    /// More words it is found by.
    pub keywords: Vec<String>,
    /// Its group's heading; by kind when none ("Files", "Agents").
    pub group: Option<String>,
    /// An icon in place of the kind's.
    pub icon: Option<Icon>,
    /// Shown but not pickable.
    pub disabled: bool,
    /// Why it cannot be picked ("Connect Notion to mention pages").
    pub disabled_reason: Option<String>,
}

impl MentionItem {
    /// An item `id` of `kind` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: InlineChipKind, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(
        detail: Option<String>,
        value: Option<String>,
        keywords: Vec<String>,
        group: Option<String>,
        icon: Option<Icon>,
        disabled: bool,
        disabled_reason: Option<String>,
    );

    /// What the model reads: the value, or the label.
    #[must_use]
    pub fn inserted(&self) -> &str {
        self.value.as_deref().unwrap_or(&self.label)
    }

    /// The heading it is listed under.
    #[must_use]
    pub fn heading(&self) -> String {
        self.group.clone().unwrap_or_else(|| {
            match self.kind {
                InlineChipKind::File => "Files",
                InlineChipKind::Folder => "Folders",
                InlineChipKind::Symbol => "Symbols",
                InlineChipKind::Person => "People",
                InlineChipKind::Agent => "Agents",
                InlineChipKind::Connector => "Connectors",
                InlineChipKind::Url => "Links",
                InlineChipKind::Command => "Commands",
                InlineChipKind::Variable => "Variables",
            }
            .to_owned()
        })
    }
}

/// Which side of the anchor a menu opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MenuSide {
    /// Above, flipping below when there is no room (a composer sits low in its window).
    #[default]
    Auto,
    /// Above.
    Top,
    /// Below.
    Bottom,
}

/// A fuzzy match of `query` in `text`: its score (higher is better) and the matched characters' indices; `None`
/// when the query's characters are not all in it in order. Case is ignored; a prefix and a run of adjacent
/// characters score more.
#[must_use]
pub fn fuzzy(text: &str, query: &str) -> Option<(u32, Vec<usize>)> {
    let q: Vec<char> = query
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !c.is_whitespace())
        .collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut at = q.iter().peekable();
    let mut hits = Vec::new();
    let mut score = 0_u32;
    let mut last: Option<usize> = None;
    let mut prev_char: Option<char> = None;
    for (i, ch) in text.chars().enumerate() {
        let Some(&&want) = at.peek() else { break };
        if ch.to_lowercase().eq(std::iter::once(want)) || ch.to_lowercase().next() == Some(want) {
            let run = last.is_some_and(|l| l.saturating_add(1) == i);
            let word = prev_char.is_none_or(|p| !p.is_alphanumeric());
            // A hit is 1, a run adds 4, a word start 3, the first letter 6.
            let points = [(true, 1_u32), (run, 4), (word, 3), (i == 0, 6)];
            score = points
                .iter()
                .filter(|(on, _)| *on)
                .fold(score, |s, (_, p)| s.saturating_add(*p));
            hits.push(i);
            last = Some(i);
            at.next();
        }
        prev_char = Some(ch);
    }
    at.peek().is_none().then_some((score, hits))
}

/// A menu trigger the caret sits in: `@que|` or `/rev|`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Trigger {
    /// The trigger character.
    pub ch: char,
    /// The byte where the trigger character is.
    pub start: usize,
    /// The text typed after it, up to the caret.
    pub query: String,
}

/// The trigger `ch` the caret (a byte offset in `text`) sits after: typed at the start or after white space, with
/// no white space between it and the caret. What `useChatcnMentionTrigger` finds, from gui's caret.
#[must_use]
pub fn trigger_at(text: &str, caret: usize, ch: char) -> Option<Trigger> {
    let before = text.get(..caret)?;
    let start = before.rfind(ch)?;
    let query = before.get(start.saturating_add(ch.len_utf8())..)?;
    if query.chars().any(char::is_whitespace) {
        return None;
    }
    let lead = before.get(..start)?.chars().next_back();
    lead.is_none_or(char::is_whitespace).then(|| Trigger {
        ch,
        start,
        query: query.to_owned(),
    })
}

/// The trigger a menu was closed for (Escape, a click outside), as the byte of its character: the menu stays closed
/// while that trigger lasts. A trigger that ends (deleted, sent, the caret left it) or moves forgets it, so the next
/// `@` typed, even at the same byte, opens the menu again. Set it from `on_open_change(false)` with the trigger's
/// `start`, and open the menu while `trigger().is_some_and(|t| dismissed.get() != Some(t.start))`.
#[must_use]
pub fn trigger_dismissal(trigger: impl Fn() -> Option<Trigger> + 'static) -> Signal<Option<usize>> {
    let dismissed = Signal::new(None::<usize>);
    gui::watch(
        move || trigger().map(|t| t.start),
        move |start, _| {
            if dismissed.get_untracked().is_some_and(|d| Some(d) != *start) {
                dismissed.set(None);
            }
        },
    );
    dismissed
}

/// One row as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct MenuRow {
    pub id: String,
    pub group: String,
    pub label: String,
    /// The matched characters of `label`.
    pub hits: Vec<usize>,
    pub detail: Option<String>,
    pub icon: Option<Icon>,
    /// A slash before the name (a command).
    pub slash: bool,
    /// Keys shown at the row's end (hidden from readers).
    pub shortcut: Vec<String>,
    pub disabled: bool,
    pub reason: Option<String>,
}

/// What the list was asked to do by a key or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    Pick(String),
    Close,
}

/// The menu's keyboard and active row, for the input that keeps focus while it is open (the menu's `menuRef`).
/// Make it where the input is made ([`MentionMenuHandle::new`]) and give it to the menu.
#[derive(Clone, Copy)]
pub struct MentionMenuHandle {
    rows: Signal<Vec<MenuRow>>,
    active: Signal<Option<String>>,
    nodes: Keyed<String, NodeRef>,
    list: NodeRef,
    sink: Signal<Option<Callback<MenuAction>>>,
}

impl MentionMenuHandle {
    /// A handle owned by the running scope.
    #[must_use]
    #[expect(clippy::new_without_default, reason = "made where its owner is")]
    pub fn new() -> Self {
        Self {
            rows: Signal::new(Vec::new()),
            active: Signal::new(None),
            nodes: Keyed::new(),
            list: NodeRef::new(),
            sink: Signal::new(None),
        }
    }

    /// Whether a menu is open on it now (tracked).
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.sink.with(Option::is_some)
    }

    /// The active row's id (tracked).
    #[must_use]
    pub fn active(&self) -> Option<String> {
        self.active.get()
    }

    /// The active row's node, for the input's `active_descendant` (tracked).
    #[must_use]
    pub fn active_node(&self) -> Option<NodeRef> {
        if !self.is_open() {
            return None;
        }
        let id = self.active.get()?;
        self.nodes.peek(&id)
    }

    /// The list's node, for the input's `controls`.
    #[must_use]
    pub fn list_node(&self) -> NodeRef {
        self.list
    }

    /// Take `ev` if the open menu uses it: move, pick or close. `false` with no menu open.
    pub fn key(&self, ev: &KeyEvent) -> bool {
        if !gui::untrack(|| self.is_open()) {
            return false;
        }
        let m = ev.modifiers;
        let letter = |l: &str| matches!(&ev.key, Key::Character(c) if c.eq_ignore_ascii_case(l));
        let plain = !m.shift && !m.alt && !m.command && !m.control;
        if (ev.is(NamedKey::ArrowDown) && plain) || (m.control && letter("n")) {
            self.step(true);
            return true;
        }
        if (ev.is(NamedKey::ArrowUp) && plain) || (m.control && letter("p")) {
            self.step(false);
            return true;
        }
        // Only a plain Enter or Tab picks: with Shift or Alt they reach the field (a new line), with the primary
        // modifier the composer (send).
        if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Tab)) && plain {
            let Some(id) = self.active.get_untracked() else {
                return ev.is(NamedKey::Tab);
            };
            self.send(MenuAction::Pick(id));
            return true;
        }
        if ev.is(NamedKey::Escape) {
            self.send(MenuAction::Close);
            return true;
        }
        false
    }

    /// Pick the row `id` as Enter would.
    pub fn pick(&self, id: &str) {
        let enabled = self
            .rows
            .with_untracked(|rows| rows.iter().any(|r| r.id == id && !r.disabled));
        if enabled {
            self.send(MenuAction::Pick(id.to_owned()));
        }
    }

    /// Close the open menu as Escape would.
    pub fn close(&self) {
        self.send(MenuAction::Close);
    }

    fn send(&self, action: MenuAction) {
        if let Some(f) = self.sink.get_untracked() {
            let _ = f.call(action);
        }
    }

    /// Move the active row to the next (or previous) pickable one, looping.
    fn step(&self, down: bool) {
        let next = self.rows.with_untracked(|rows| {
            let on: Vec<&MenuRow> = rows.iter().filter(|r| !r.disabled).collect();
            let n = on.len();
            if n == 0 {
                return None;
            }
            let now = self
                .active
                .with_untracked(|a| a.as_ref().and_then(|a| on.iter().position(|r| r.id == *a)));
            let i = match (now, down) {
                (None, true) => 0,
                (None, false) => n.saturating_sub(1),
                (Some(i), true) => i.saturating_add(1).checked_rem(n).unwrap_or(0),
                (Some(i), false) => i.checked_sub(1).unwrap_or(n.saturating_sub(1)),
            };
            on.get(i).map(|r| r.id.clone())
        });
        if next.is_some() {
            self.active.set(next);
        }
    }

    /// Keep the rows the list shows; the active row stays if it still can be picked, else the first that can.
    fn show_rows(&self, rows: Vec<MenuRow>, reset: bool) {
        let keep = !reset
            && self.active.with_untracked(|a| {
                a.as_ref()
                    .is_some_and(|a| rows.iter().any(|r| r.id == *a && !r.disabled))
            });
        if !keep {
            let first = rows.iter().find(|r| !r.disabled).map(|r| r.id.clone());
            if self.active.with_untracked(|a| *a != first) {
                self.active.set(first);
            }
        }
        if self.rows.with_untracked(|r| *r != rows) {
            self.rows.set(rows);
        }
    }
}

/// How a list looks and what it says when it has nothing.
pub(crate) struct ListLook {
    pub name: &'static str,
    pub label: &'static str,
    pub width: f32,
    pub max_height: f32,
    pub query: Value<String>,
    pub loading: Value<bool>,
    pub empty_hint: Option<String>,
    pub anchored: bool,
    pub side: MenuSide,
}

/// Wire an open list to `handle` (in the open branch's setup): `rows` gives the query and the rows, `act` hears
/// picks and closes, `on_active` the active row.
pub(crate) fn wire(
    handle: MentionMenuHandle,
    rows: impl Fn() -> (String, Vec<MenuRow>) + 'static,
    act: impl Fn(MenuAction) + 'static,
    on_active: Option<Callback<Option<String>>>,
) {
    // The handle is the input's (made outside this branch): it is written once mounted, never by the render.
    let rows = Rc::new(rows);
    let first = Rc::clone(&rows);
    let act = Callback::new(act);
    let told = on_active.clone();
    gui::on_mounted(move || {
        let (_, r) = first();
        handle.show_rows(r, true);
        handle.sink.set(Some(act));
        if let Some(f) = &told {
            let _ = f.call(handle.active.get_untracked());
        }
    });
    gui::watch(
        move || rows(),
        move |(q, r), (before, _)| handle.show_rows(r.clone(), before != q),
    );
    gui::on_cleanup(move || {
        if handle.sink.is_alive() {
            handle.sink.set(None);
        }
    });
    if let Some(f) = on_active {
        gui::watch(
            move || handle.active.get(),
            move |a, _| {
                let _ = f.call(a.clone());
            },
        );
    }
}

/// The list: groups of rows under headings, the empty and searching states in a polite live region, and
/// `footer` under it. Anchored to its parent when `look.anchored`.
pub(crate) fn list(handle: MentionMenuHandle, look: ListLook, footer: Option<Element>) -> Element {
    let c = use_chatcn();
    let ListLook {
        name,
        label,
        width,
        max_height,
        query,
        loading,
        empty_hint,
        anchored,
        side,
    } = look;
    let rows = handle.rows;
    let groups = move || {
        rows.with(|r| {
            let mut g: Vec<String> = Vec::new();
            for row in r {
                if !g.contains(&row.group) {
                    g.push(row.group.clone());
                }
            }
            g
        })
    };
    let empty_q = query;
    let searching = loading.clone();
    let searching_shown = loading;
    let listbox = div()
        .named("menu-list")
        .role(Role::ListBox)
        .aria_label(label.to_owned())
        .node_ref(handle.list)
        .display(move || {
            if rows.with(Vec::is_empty) {
                Display::None
            } else {
                Display::Flex
            }
        })
        .flex_direction(FlexDirection::Column)
        .min_height(0.0)
        .flex_shrink(1.0)
        .overflow_y(Overflow::Scroll)
        .padding(4.0)
        .child(each(groups, String::clone, move |g| {
            let heading = g.key();
            let title = NodeRef::new();
            let mine = heading.clone();
            div()
                .named("menu-group")
                .role(Role::Group)
                .labelled_by(title)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .margin_top(move || if g.index() > 0 { 4.0 } else { 0.0 })
                .child(
                    text(heading)
                        .named("menu-group-heading")
                        .node_ref(title)
                        .height(28.0)
                        .padding_x(8.0)
                        .text_size(12.0)
                        .line_height(LineHeight::Px(28.0))
                        .font_weight(500)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(each(
                    move || rows.with(|r| r.iter().filter(|x| x.group == mine).cloned().collect()),
                    |r: &MenuRow| r.id.clone(),
                    move |row| item(c, handle, row),
                ))
        }));
    let status = div()
        .named("menu-status")
        .role(Role::Status)
        .aria_live(Live::Polite)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .named("menu-empty")
                .display(move || {
                    if rows.with(Vec::is_empty) && !crate::read(&searching) {
                        Display::Flex
                    } else {
                        Display::None
                    }
                })
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_x(12.0)
                .padding_y(10.0)
                .child(
                    text_bound(move || {
                        let q = crate::read(&empty_q);
                        if q.is_empty() {
                            "Nothing to show".to_owned()
                        } else {
                            format!("No matches for \u{201c}{q}\u{201d}")
                        }
                    })
                    .text_size(14.0)
                    .font_weight(500),
                )
                .when_some(empty_hint, |d, hint| {
                    d.child(
                        text(hint)
                            .text_size(12.0)
                            .line_height(LineHeight::Px(16.0))
                            .text_color(move || c.get().fg_muted),
                    )
                }),
        )
        .child(
            div()
                .named("menu-searching")
                .display(move || {
                    if crate::read(&searching_shown) {
                        Display::Flex
                    } else {
                        Display::None
                    }
                })
                .align_items(Align::Center)
                .gap(8.0)
                .height(32.0)
                .margin_x(4.0)
                .margin_bottom(4.0)
                .padding_x(8.0)
                .text_size(13.0)
                .icon_size(14.0)
                .text_color(move || c.get().fg_muted)
                .child(shadcn::spinner())
                .child(text("Searching\u{2026}")),
        );
    let surface = div()
        .named(name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(width)
        .max_width(pct(100.0))
        .max_height(max_height)
        .overflow(Overflow::Hidden)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().surface)
        .text_color(move || c.get().fg)
        .border(1.0)
        .border_color(move || c.get().border)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .text_size(14.0)
        .child(listbox)
        .child(status)
        .when_some(footer, Div::child);
    if !anchored {
        return surface.into_element();
    }
    let side = match side {
        MenuSide::Auto | MenuSide::Top => Side::Top,
        MenuSide::Bottom => Side::Bottom,
    };
    gui::deferred(
        Positioning::Anchored {
            side,
            align: SideAlign::Start,
            offset: 6.0,
            match_width: false,
            fit_height: true,
        },
        surface,
    )
    .into_element()
}

/// One row: icon, the name with its matched characters emphasized, the detail or why it is locked, shortcut keys.
fn item(c: ChatcnHandle, handle: MentionMenuHandle, row: gui::component::Row<MenuRow, String>) -> Div {
    let id = row.key();
    let (is_active, lit, glyph_lit) = (id.clone(), id.clone(), id.clone());
    let active = move |id: &str| handle.active.with(|a| a.as_deref() == Some(id));
    let (hover_id, click_id) = (id.clone(), id.clone());
    let named = row;
    div()
        .named("menu-item")
        .role(Role::ListBoxOption)
        .node_ref(handle.nodes.hold(&id, NodeRef::new))
        .aria_label(move || {
            named.with_item(|r| {
                Some(match (&r.detail, &r.reason) {
                    (_, Some(why)) if r.disabled => format!("{}{}, {why}", if r.slash { "/" } else { "" }, r.label),
                    (Some(d), _) => format!("{}{}, {d}", if r.slash { "/" } else { "" }, r.label),
                    _ => format!("{}{}", if r.slash { "/" } else { "" }, r.label),
                })
            })
        })
        .aria_selected(move || Some(active(&is_active)))
        .unavailable(move || row.with_item(|r| r.disabled))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(32.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .radius(move || Radii::concentric(c.get().radius.lg, crate::primitives::POPUP_INSET))
        .icon_size(16.0)
        .cursor(Cursor::Default)
        .background(move || active(&lit).then(|| c.get().fill_hover))
        .on_hover(move |inside| {
            if inside
                && !gui::untrack(|| row.with_item(|r| r.disabled))
                && handle.active.with_untracked(|a| a.as_deref() != Some(&hover_id))
            {
                handle.active.set(Some(hover_id.clone()));
            }
        })
        .on_click(move |_| handle.pick(&click_id))
        .child(show(
            move || row.with_item(|r| r.icon.is_some() || r.slash),
            move || {
                let glyph_lit = glyph_lit.clone();
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_shrink(0.0)
                    .size(16.0)
                    .text_color(move || {
                        if active(&glyph_lit) {
                            c.get().fg
                        } else {
                            c.get().fg_subtle
                        }
                    })
                    .child(dynamic_view(
                        move || row.with_item(|r| r.icon),
                        |g: &Option<Icon>| match g {
                            Some(g) => icon(*g).into_element(),
                            None => div().into_element(),
                        },
                    ))
            },
        ))
        .child(
            text_spans(move || {
                let t = c.get();
                row.with_item(|r| {
                    let mut out = Vec::new();
                    if r.slash {
                        out.push(span("/").text_color(t.fg_subtle));
                    }
                    let plain = if r.disabled {
                        t.fg_subtle
                    } else if r.hits.is_empty() {
                        t.fg
                    } else {
                        t.fg_muted
                    };
                    for (i, ch) in r.label.chars().enumerate() {
                        let hit = r.hits.contains(&i);
                        let s = span(ch.to_string()).text_color(if hit && !r.disabled { t.fg } else { plain });
                        out.push(if hit || r.slash { s.font_weight(500) } else { s });
                    }
                    out
                })
            })
            .named("menu-item-label")
            .aria_hidden(true)
            .flex_shrink(0.0)
            .min_width(0.0)
            .nowrap(true),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .icon_size(12.0)
                .text_size(move || if row.with_item(|r| r.slash) { 13.0 } else { 12.0 })
                .text_color(move || c.get().fg_subtle)
                .child(show(
                    move || row.with_item(|r| r.disabled && r.reason.is_some()),
                    || icon(super::glyphs::lock()),
                ))
                .child(
                    text_bound(move || {
                        row.with_item(|r| match (&r.reason, &r.detail) {
                            (Some(why), _) if r.disabled => why.clone(),
                            (_, Some(d)) => d.clone(),
                            _ => String::new(),
                        })
                    })
                    .named("menu-item-detail")
                    .min_width(0.0)
                    .truncate(true),
                ),
        )
        .child(dynamic_view(
            move || row.with_item(|r| r.shortcut.clone()),
            |keys: &Vec<String>| {
                if keys.is_empty() {
                    div().into_element()
                } else {
                    shadcn::kbd_group()
                        .aria_hidden(true)
                        .flex_shrink(0.0)
                        .children(keys.iter().map(|k| shadcn::kbd().child(text(k.clone()))))
                        .into_element()
                }
            },
        ))
}

/// What the mention menu lists and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct MentionMenuProps {
    /// What can be mentioned: a value or a closure.
    pub items: Value<Vec<MentionItem>>,
    /// The text typed after the `@`: a value or a closure.
    pub query: Value<String>,
    /// Open: a value or a closure.
    pub open: Value<bool>,
    /// Ids shown first, under Recent, while the query is empty.
    pub recent: Value<Vec<String>>,
    /// A searching row under the current results.
    pub loading: Value<bool>,
    /// Filter and rank by the query; off when the caller's search already did.
    pub filter: bool,
    /// The most rows shown.
    pub limit: usize,
    /// Its width.
    pub width: f32,
    /// Its greatest height.
    pub max_height: f32,
    /// The second line of the no-matches state.
    pub empty_hint: Option<String>,
    /// Open against its parent (the caret's box) instead of in place.
    pub anchored: bool,
    /// Which side of its parent it opens on, picked once per opening.
    pub side: MenuSide,
    /// The keys and active row, shared with the input (one is made when none is given).
    pub handle: Option<MentionMenuHandle>,
    /// Called with the picked item.
    pub on_select: Option<Callback<MentionItem>>,
    /// Escape and a pick call it with `false`.
    pub on_open_change: Option<Callback<bool>>,
    /// Hears the active row's id.
    pub on_active_change: Option<Callback<Option<String>>>,
}

impl Default for MentionMenuProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            query: Value::Fixed(String::new()),
            open: Value::Fixed(true),
            recent: Value::Fixed(Vec::new()),
            loading: Value::Fixed(false),
            filter: true,
            limit: 50,
            width: 320.0,
            max_height: 320.0,
            empty_hint: None,
            anchored: false,
            side: MenuSide::Auto,
            handle: None,
            on_select: None,
            on_open_change: None,
            on_active_change: None,
        }
    }
}

impl MentionMenuProps {
    setters!(
        filter: bool,
        limit: usize,
        width: f32,
        max_height: f32,
        empty_hint: Option<String>,
        anchored: bool,
        side: MenuSide,
        handle: Option<MentionMenuHandle>,
    );

    /// Set [`items`](Self::items): a value or a closure.
    #[must_use]
    pub fn items<M>(mut self, items: impl IntoValue<Vec<MentionItem>, M>) -> Self {
        self.items = items.into_value();
        self
    }

    /// Set [`query`](Self::query): a value or a closure.
    #[must_use]
    pub fn query<M>(mut self, query: impl IntoValue<String, M>) -> Self {
        self.query = query.into_value();
        self
    }

    /// Set [`open`](Self::open): a value or a closure.
    #[must_use]
    pub fn open<M>(mut self, open: impl IntoValue<bool, M>) -> Self {
        self.open = open.into_value();
        self
    }

    /// Set [`recent`](Self::recent): a value or a closure.
    #[must_use]
    pub fn recent<M>(mut self, recent: impl IntoValue<Vec<String>, M>) -> Self {
        self.recent = recent.into_value();
        self
    }

    /// Set [`loading`](Self::loading): a value or a closure.
    #[must_use]
    pub fn loading<M>(mut self, loading: impl IntoValue<bool, M>) -> Self {
        self.loading = loading.into_value();
        self
    }

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(MentionItem) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// Set [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_active_change`](Self::on_active_change).
    #[must_use]
    pub fn on_active_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_active_change = Some(Callback::new(f));
        self
    }
}

/// The mention rows for `items` under `query`: recent first while it is empty, else ranked by match, at most
/// `limit`.
pub(crate) fn mention_rows(
    items: &[MentionItem],
    query: &str,
    recent: &[String],
    filter: bool,
    limit: usize,
) -> Vec<MenuRow> {
    let row = |m: &MentionItem, group: String, hits: Vec<usize>| MenuRow {
        id: m.id.clone(),
        group,
        label: m.label.clone(),
        hits,
        detail: m.detail.clone(),
        icon: m.icon.or_else(|| m.kind.icon()),
        slash: false,
        shortcut: Vec::new(),
        disabled: m.disabled,
        reason: m.disabled_reason.clone(),
    };
    let q = query.trim();
    let mut out: Vec<MenuRow> = Vec::new();
    if q.is_empty() || !filter {
        if q.is_empty() {
            for id in recent {
                if let Some(m) = items.iter().find(|m| m.id == *id) {
                    out.push(row(m, "Recent".to_owned(), Vec::new()));
                }
            }
        }
        for m in items {
            if !out.iter().any(|r| r.id == m.id) {
                let hits = if q.is_empty() {
                    Vec::new()
                } else {
                    fuzzy(&m.label, q).map(|(_, h)| h).unwrap_or_default()
                };
                out.push(row(m, m.heading(), hits));
            }
        }
    } else {
        let mut found: Vec<(u32, usize, &MentionItem, Vec<usize>)> = items
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                if let Some((s, h)) = fuzzy(&m.label, q) {
                    return Some((s.saturating_add(10), i, m, h));
                }
                // Keywords match fuzzily; the path and the detail only as typed (a path holds most letters).
                let lower = q.to_lowercase();
                let typed = m
                    .value
                    .iter()
                    .chain(m.detail.iter())
                    .any(|v| v.to_lowercase().contains(&lower))
                    .then_some(1);
                let other = m
                    .keywords
                    .iter()
                    .filter_map(|k| fuzzy(k, q).map(|(s, _)| s))
                    .max()
                    .or(typed)?;
                Some((other, i, m, Vec::new()))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        out = found.into_iter().map(|(_, _, m, h)| row(m, m.heading(), h)).collect();
    }
    // Rows of one group stay together, groups in the order their best row came.
    let mut order: Vec<String> = Vec::new();
    for r in &out {
        if !order.contains(&r.group) {
            order.push(r.group.clone());
        }
    }
    let mut grouped: Vec<MenuRow> = Vec::with_capacity(out.len());
    for g in &order {
        grouped.extend(out.iter().filter(|r| r.group == *g).cloned());
    }
    grouped.truncate(limit);
    grouped
}

/// A mention menu. Names: `mention-menu`, its rows `menu-item`, its states `menu-empty` and `menu-searching`.
#[must_use]
pub fn mention_menu(props: MentionMenuProps) -> Element {
    once::component(move || {
        let handle = props.handle.unwrap_or_else(MentionMenuHandle::new);
        let props = Rc::new(props);
        let open = props.open.clone();
        show(
            move || crate::read(&open),
            move || {
                let p = Rc::clone(&props);
                let source = Rc::clone(&props);
                wire(
                    handle,
                    move || {
                        let q = crate::read(&p.query);
                        let items = crate::read(&p.items);
                        let recent = crate::read(&p.recent);
                        let rows = mention_rows(&items, &q, &recent, p.filter, p.limit);
                        (q, rows)
                    },
                    move |action| match action {
                        MenuAction::Pick(id) => {
                            let item = gui::untrack(|| crate::read(&source.items))
                                .into_iter()
                                .find(|m| m.id == id);
                            if let (Some(item), Some(f)) = (item, &source.on_select) {
                                let _ = f.call(item);
                            }
                        }
                        MenuAction::Close => {
                            if let Some(f) = &source.on_open_change {
                                let _ = f.call(false);
                            }
                        }
                    },
                    props.on_active_change.clone(),
                );
                list(
                    handle,
                    ListLook {
                        name: "mention-menu",
                        label: "Mentions",
                        width: props.width,
                        max_height: props.max_height,
                        query: props.query.clone(),
                        loading: props.loading.clone(),
                        empty_hint: props.empty_hint.clone(),
                        anchored: props.anchored,
                        side: props.side,
                    },
                    None,
                )
            },
        )
    })
    .into_element()
}
