//! Visual edits made in the preview, collected as numbered markers on the page and one batch above the composer:
//! review each before and after, undo one, discard all, or save them to code without spending credits.

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Interaction, Role, Signal, div, text_bound};

use super::glyphs;
use super::parts::{Latest, Rect, color_value, glyph, icon_button, row, swatch, text_button};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What an edit changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditKind {
    /// A number with its unit.
    #[default]
    Value,
    /// A colour: drawn as swatches, read out as values.
    Color,
    /// Text.
    Text,
}

/// One visual edit waiting to be saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingEdit {
    /// Stable id, shared with its marker.
    pub id: String,
    /// The element's name (`Headline`).
    pub target: String,
    /// Its tag (`h1`).
    pub tag: String,
    /// The property (`Font size`).
    pub property: String,
    /// The value in the code.
    pub from: String,
    /// The value now.
    pub to: String,
    /// What kind of value.
    pub kind: EditKind,
}

impl PendingEdit {
    /// An edit `id` of `property` on `tag target`, `from` to `to`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        tag: impl Into<String>,
        target: impl Into<String>,
        property: impl Into<String>,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            tag: tag.into(),
            target: target.into(),
            property: property.into(),
            from: from.into(),
            to: to.into(),
            kind: EditKind::Value,
        }
    }

    /// Say what kind of value it changes.
    #[must_use]
    pub const fn kind(mut self, kind: EditKind) -> Self {
        self.kind = kind;
        self
    }

    /// The edit in words: `Headline font size, 46 px to 40 px`.
    #[must_use]
    pub fn words(&self) -> String {
        format!(
            "{} {}, {} to {}",
            self.target,
            self.property.to_lowercase(),
            self.from,
            self.to
        )
    }
}

/// Where saving stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SaveStatus {
    /// Not saving.
    #[default]
    Idle,
    /// Writing the edits to code.
    Saving,
    /// Written.
    Saved,
    /// It failed.
    Error,
}

/// The bar's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PendingEditsProps {
    /// The edits, in marker order.
    pub edits: Vec<PendingEdit>,
    /// Where saving stands.
    pub status: SaveStatus,
    /// Where they were saved (`app/page.tsx`).
    pub saved_to: Option<String>,
    /// What went wrong and how to fix it.
    pub error: Option<String>,
    /// The line under the count.
    pub note: Option<String>,
    /// Sits flush on the composer: bottom corners square. Default true.
    pub attached: bool,
    /// The edit lit here and on its marker.
    pub active_id: Option<String>,
    /// Hears the edit the pointer or focus lights.
    pub on_active_change: Option<Callback<Option<String>>>,
    /// Hears Save.
    pub on_save: Option<Callback<()>>,
    /// Hears Undo with the edit's id.
    pub on_discard: Option<Callback<String>>,
    /// Hears Discard all.
    pub on_discard_all: Option<Callback<()>>,
    /// Hears Retry save.
    pub on_retry: Option<Callback<()>>,
}

impl Default for PendingEditsProps {
    fn default() -> Self {
        Self {
            edits: Vec::new(),
            status: SaveStatus::Idle,
            saved_to: None,
            error: None,
            note: Some("Saving writes them to code, no credits used".to_owned()),
            attached: true,
            active_id: None,
            on_active_change: None,
            on_save: None,
            on_discard: None,
            on_discard_all: None,
            on_retry: None,
        }
    }
}

impl PendingEditsProps {
    setters!(
        edits: Vec<PendingEdit>,
        status: SaveStatus,
        saved_to: Option<String>,
        error: Option<String>,
        note: Option<String>,
        attached: bool,
        active_id: Option<String>
    );

    /// Hear the lit edit.
    #[must_use]
    pub fn on_active_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_active_change = Some(Callback::new(f));
        self
    }

    /// Hear Save.
    #[must_use]
    pub fn on_save(mut self, f: impl Fn() + 'static) -> Self {
        self.on_save = Some(Callback::new(move |()| f()));
        self
    }

    /// Hear Undo.
    #[must_use]
    pub fn on_discard(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_discard = Some(Callback::new(f));
        self
    }

    /// Hear Discard all.
    #[must_use]
    pub fn on_discard_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_discard_all = Some(Callback::new(move |()| f()));
        self
    }

    /// Hear Retry save.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// A builder for the bar.
#[must_use]
pub struct PendingEdits {
    props: Value<PendingEditsProps>,
    expanded: Bind<bool>,
}

/// The pending edits bar, for above the composer.
pub fn pending_edits<M>(props: impl IntoValue<PendingEditsProps, M>) -> PendingEdits {
    PendingEdits {
        props: props.into_value(),
        expanded: Bind::default().with_default(false),
    }
}

impl PendingEdits {
    bind_setters!(expanded: bool, expanded_model, expanded, default_expanded, on_expanded_change);
}

/// Tell the app which edit is lit.
fn light(latest: Latest<PendingEditsProps>, id: Option<String>) {
    let (now, cb) = latest.now(|p| (p.active_id.clone(), p.on_active_change.clone()));
    if now != id
        && let Some(cb) = cb
    {
        cb.call(id);
    }
}

impl IntoElement for PendingEdits {
    fn into_element(self) -> Element {
        let Self { props, expanded } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let expanded = use_model(expanded);
            let open = move || expanded.get().unwrap_or(false);
            // Save is reported once until the status changes or the edits do; an Undo once per id until it leaves.
            let saving = Signal::new(false);
            let undone: Signal<Vec<String>> = Signal::new(Vec::new());
            // Discard all is reported once until the app answers: the status or the edits change.
            let discarding = Signal::new(false);
            let _answered = gui::watch(
                move || (data.with(|p| p.status), data.with(|p| p.edits.clone())),
                move |(_, edits): &(SaveStatus, Vec<PendingEdit>), _| {
                    saving.set(false);
                    discarding.set(false);
                    undone.update(|u| u.retain(|id| edits.iter().any(|e| e.id == *id)));
                },
            );
            let count = Computed::new(move || data.with(|p| p.edits.len()));
            let status = move || data.with(|p| p.status);
            let can_save = move || count.get() > 0 && status() != SaveStatus::Saving && !saving.get();
            let save = move || {
                if !gui::untrack(can_save) {
                    return;
                }
                saving.set(true);
                if let Some(cb) = latest.now(|p| p.on_save.clone()) {
                    cb.call(());
                }
            };
            let retry = move || {
                if gui::untrack(|| status() != SaveStatus::Error || saving.get()) {
                    return;
                }
                saving.set(true);
                if let Some(cb) = latest.now(|p| p.on_retry.clone().or_else(|| p.on_save.clone())) {
                    cb.call(());
                }
            };
            let discard_all = move || {
                if gui::untrack(|| count.get() == 0 || status() == SaveStatus::Saving || discarding.get()) {
                    return;
                }
                discarding.set(true);
                if let Some(cb) = latest.now(|p| p.on_discard_all.clone()) {
                    cb.call(());
                }
            };
            let undo = move |id: String| {
                if undone.with_untracked(|u| u.contains(&id)) || gui::untrack(|| status() == SaveStatus::Saving) {
                    return;
                }
                undone.update(|u| u.push(id.clone()));
                if let Some(cb) = latest.now(|p| p.on_discard.clone()) {
                    cb.call(id);
                }
            };
            let toggle = move || expanded.set(!expanded.get_untracked().unwrap_or(false));
            let i = Interaction::new();
            let head = row(10.0)
                .padding_x(12.0)
                .height(56.0)
                .child(
                    row(2.0)
                        .aria_hidden(true)
                        .child(each(
                            move || (1..=count.get().min(3)).collect::<Vec<usize>>(),
                            |n| *n,
                            move |item| number(c, move || item.with_item(|n| *n), || false),
                        ))
                        .child(show(
                            move || count.get() > 3,
                            move || {
                                text_bound(move || format!("+{}", count.get().saturating_sub(3)))
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(
                    row(6.0)
                        .named("pending-edits-count")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_label(move || Some(edits_words(count.get())))
                        .aria_expanded(move || Some(open()))
                        .cursor(Cursor::Pointer)
                        .padding_x(4.0)
                        .radius(move || c.get().radius.sm)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| toggle())
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .child(
                                    text_bound(move || edits_words(count.get()))
                                        .text_size(13.0)
                                        .font_weight(600),
                                )
                                .child(show(
                                    move || data.with(|p| p.note.is_some()),
                                    move || {
                                        text_bound(move || data.with(|p| p.note.clone()).unwrap_or_default())
                                            .text_size(11.0)
                                            .text_color(move || c.get().fg_subtle)
                                    },
                                )),
                        )
                        .child(
                            glyph(gui::Icon::ChevronDown, 14.0)
                                .text_color(move || c.get().fg_muted)
                                .rotate(move || if open() { 180.0 } else { 0.0 })
                                .transition(Properties::TRANSFORM)
                                .duration_ms(motion::FAST * 1000.0),
                        ),
                )
                .child(div().flex_grow(1.0))
                .child(dynamic_view(status, move |s: &SaveStatus| match s {
                    SaveStatus::Saved => row(6.0)
                        .named("pending-edits-saved")
                        .role(Role::Status)
                        .text_size(12.0)
                        .text_color(move || c.get().status.green.fg)
                        .child(glyph(gui::Icon::Check, 13.0))
                        .child(text_bound(move || match data.with(|p| p.saved_to.clone()) {
                            Some(to) => format!("Saved to {to}"),
                            None => "Saved".to_owned(),
                        })),
                    _ => row(8.0)
                        .child(
                            text_button(
                                c,
                                "pending-edits-discard-all",
                                || "Discard all".to_owned(),
                                None,
                                false,
                                discard_all,
                            )
                            .unavailable(move || count.get() == 0 || status() == SaveStatus::Saving),
                        )
                        .child(
                            text_button(
                                c,
                                "pending-edits-save",
                                move || match (status(), count.get()) {
                                    (SaveStatus::Saving, _) => "Saving…".to_owned(),
                                    (_, 1) => "Save 1 edit".to_owned(),
                                    (_, n) => format!("Save {n} edits"),
                                },
                                None,
                                true,
                                save,
                            )
                            .unavailable(move || !can_save()),
                        ),
                }));
            let alert = move || {
                row(8.0)
                    .named("pending-edits-error")
                    .role(Role::Alert)
                    .padding_x(12.0)
                    .padding_y(8.0)
                    .border_top(1.0)
                    .border_color(move || c.get().status.red.border)
                    .background(move || Some(c.get().status.red.bg))
                    .text_color(move || c.get().status.red.fg)
                    .text_size(12.0)
                    .child(glyph(gui::Icon::CircleAlert, 13.0))
                    .child(
                        text_bound(move || {
                            data.with(|p| p.error.clone()).map_or_else(
                                || "The edits could not be saved.".to_owned(),
                                |e| format!("Not saved. {e}"),
                            )
                        })
                        .flex_grow(1.0),
                    )
                    .child(text_button(
                        c,
                        "pending-edits-retry",
                        || "Retry save".to_owned(),
                        Some(gui::Icon::RotateCcw),
                        false,
                        retry,
                    ))
            };
            let list = move || {
                div()
                    .named("pending-edits-list")
                    .role(Role::List)
                    .aria_label("Visual edits")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .padding_y(4.0)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .animation(motion::enter(motion::POPOVER))
                    .child(each(
                        move || data.with(|p| p.edits.clone()),
                        |e| e.id.clone(),
                        move |item| edit_row(c, data, latest, item, undo),
                    ))
            };
            div()
                .named("pending-edits")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .radius(move || {
                    let r = c.get().radius.xl;
                    let b = if data.with(|p| p.attached) { 0.0 } else { r };
                    gui::Corners {
                        top_left: r,
                        top_right: r,
                        bottom_right: b,
                        bottom_left: b,
                    }
                })
                .child(head)
                .child(show(move || status() == SaveStatus::Error, alert))
                .child(show(move || open() && count.get() > 0, list))
        })
        .into_element()
    }
}

fn edits_words(n: usize) -> String {
    match n {
        1 => "1 visual edit".to_owned(),
        n => format!("{n} visual edits"),
    }
}

/// A number in a small circle; filled when `lit`.
fn number(c: ChatcnHandle, n: impl Fn() -> usize + 'static, lit: impl Fn() -> bool + Copy + 'static) -> Div {
    div()
        .size(18.0)
        .flex_shrink(0.0)
        .radius(9.0)
        .border(1.0)
        .border_color(move || c.get().fg_muted)
        .background(move || lit().then(|| c.get().fg))
        .text_color(move || if lit() { c.get().bg } else { c.get().fg })
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_size(10.0)
        .font_weight(600)
        .tabular_nums(true)
        .child(text_bound(move || n().to_string()))
}

fn edit_row(
    c: ChatcnHandle,
    data: Computed<PendingEditsProps>,
    latest: Latest<PendingEditsProps>,
    item: gui::component::Row<PendingEdit, String>,
    undo: impl Fn(String) + Copy + 'static,
) -> Div {
    let id = item.key();
    let lit = {
        let id = id.clone();
        Computed::new(move || data.with(|p| p.active_id.as_deref() == Some(id.as_str())))
    };
    let lit = move || lit.get();
    let e = move || item.with_item(Clone::clone);
    let color = move || item.with_item(|e| e.kind == EditKind::Color);
    let (id_hover, id_undo) = (id.clone(), id);
    row(8.0)
        .named("pending-edits-row")
        .role(Role::ListItem)
        .aria_label(move || Some(item.with_item(PendingEdit::words)))
        .height(36.0)
        .padding_x(12.0)
        .text_size(12.0)
        .background(move || lit().then(|| c.get().fill))
        .on_hover(move |on| light(latest, on.then(|| id_hover.clone())))
        .child(number(c, move || item.index().saturating_add(1), lit))
        .child(
            text_bound(move || item.with_item(|e| e.tag.clone()))
                .font_family(move || c.mono())
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || item.with_item(|e| e.target.clone()))
                .font_weight(600)
                .nowrap(true),
        )
        .child(
            text_bound(move || item.with_item(|e| e.property.clone()))
                .text_color(move || c.get().fg_muted)
                .nowrap(true),
        )
        .child(dynamic_view(color, move |is_color: &bool| {
            if *is_color {
                row(6.0)
                    .aria_hidden(true)
                    .child(swatch(c, move || color_value(&e().from), 12.0))
                    .child(glyph(gui::Icon::ArrowRight, 11.0).text_color(move || c.get().fg_subtle))
                    .child(swatch(c, move || color_value(&e().to), 12.0))
            } else {
                row(6.0)
                    .aria_hidden(true)
                    .font_family(move || c.mono())
                    .child(
                        text_bound(move || e().from)
                            .line_through(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(glyph(gui::Icon::ArrowRight, 11.0).text_color(move || c.get().fg_subtle))
                    .child(text_bound(move || e().to))
            }
        }))
        .child(div().flex_grow(1.0))
        .child(icon_button(
            c,
            "pending-edits-undo",
            move || item.with_item(|e| format!("Undo {} on {}", e.property.to_lowercase(), e.target)),
            glyphs::undo(),
            move || undo(id_undo.clone()),
        ))
}

/// One marker on the preview: an edit's id, the box it changed and its words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditMarker {
    /// The edit's id.
    pub id: String,
    /// The changed element's box on the preview.
    pub rect: Rect,
    /// The edit in words, for the reader.
    pub label: String,
}

impl EditMarker {
    /// A marker for edit `id` over `rect`.
    #[must_use]
    pub fn new(id: impl Into<String>, rect: Rect, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rect,
            label: label.into(),
        }
    }
}

/// The markers' props.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PendingEditMarkersProps {
    /// The markers, numbered in order as the bar's rows are.
    pub markers: Vec<EditMarker>,
    /// The lit edit.
    pub active_id: Option<String>,
    /// Hears the edit the pointer or focus lights.
    pub on_active_change: Option<Callback<Option<String>>>,
}

impl PendingEditMarkersProps {
    setters!(markers: Vec<EditMarker>, active_id: Option<String>);

    /// Hear the lit edit.
    #[must_use]
    pub fn on_active_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_active_change = Some(Callback::new(f));
        self
    }
}

/// Numbered markers for a positioned preview: put it over the preview, filling it.
pub fn pending_edit_markers<M>(props: impl IntoValue<PendingEditMarkersProps, M>) -> Element {
    let props: Value<PendingEditMarkersProps> = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let tell = move |id: Option<String>| {
            let (now, cb) = latest.now(|p| (p.active_id.clone(), p.on_active_change.clone()));
            if now != id
                && let Some(cb) = cb
            {
                cb.call(id);
            }
        };
        div()
            .named("pending-edit-markers")
            .position(Position::Absolute)
            .inset(0.0)
            .pass_through()
            .child(each(
                move || data.with(|p| p.markers.iter().map(|m| m.id.clone()).collect::<Vec<_>>()),
                Clone::clone,
                move |item| {
                    let i = Interaction::new();
                    let id = item.key();
                    let me = {
                        let id = id.clone();
                        Computed::new(move || {
                            data.with(|p| p.markers.iter().find(|m| m.id == id).cloned())
                                .unwrap_or_default()
                        })
                    };
                    let lit = {
                        let id = id.clone();
                        Computed::new(move || data.with(|p| p.active_id.as_deref() == Some(id.as_str())))
                    };
                    let lit = move || lit.get();
                    let (id_hover, id_focus) = (id.clone(), id);
                    div()
                        .named("pending-edits-marker")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_label(move || {
                            Some(format!(
                                "Edit {}: {}",
                                item.index().saturating_add(1),
                                me.with(|m| m.label.clone())
                            ))
                        })
                        .position(Position::Absolute)
                        .left(move || me.with(|m| m.rect.x + m.rect.width - 9.0))
                        .top(move || me.with(|m| m.rect.y - 9.0))
                        .hit_slop(Edges::all(10.0))
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .animation(motion::enter(motion::FAST))
                        .on_hover(move |on| tell(on.then(|| id_hover.clone())))
                        .on_click(move |_| tell(Some(id_focus.clone())))
                        .child(number(c, move || item.index().saturating_add(1), lit).border_color(move || c.get().bg))
                },
            ))
    })
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_reads_as_words() {
        let e = PendingEdit::new("1", "h1", "Headline", "Font size", "46 px", "40 px");
        assert_eq!(e.words(), "Headline font size, 46 px to 40 px");
        assert_eq!(edits_words(1), "1 visual edit");
        assert_eq!(edits_words(4), "4 visual edits");
    }
}
