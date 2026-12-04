//! Source document: a document source with the page it cites, as a chip in prose or a card in a source list. It opens
//! the document in a dialog with the cited passage marked and scrolled to the middle, or (`viewer` none) calls
//! `on_open` so a [`document_viewer`](crate::research::document_viewer) elsewhere follows it.
//!
//! The chip is a button named "Open <title>, page 4" that opens a dialog; in panel mode it is a toggle whose pressed
//! state is `active`. The dialog is labelled by the document's title, traps focus, and Escape closes it and returns
//! focus to the chip. Pressing scales the chip to 0.97 over 100 ms; the dialog grows from 0.96 over 220 ms.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, HasPopup, Icon, Model, NamedKey, Role, Toggled, div, icon, text_bound,
};

use crate::motion;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::research::document_viewer::{DocumentHighlight, DocumentSource, DocumentViewerProps, document_viewer};
use crate::research::parts::Latest;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A chip in prose or a card in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SourceDocumentVariant {
    /// Inline in a sentence.
    #[default]
    Chip,
    /// A row for a source list, with the quote.
    Card,
}

/// Where the document opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SourceDocumentViewer {
    /// A dialog with a document viewer.
    #[default]
    Dialog,
    /// Nowhere: `on_open` tells the app, whose panel follows.
    None,
}

/// What a source document shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SourceDocumentProps {
    /// The document.
    pub document: DocumentSource,
    /// The cited page, shown as "p. 4".
    pub page: Option<u32>,
    /// The cited words: marked in the viewer, quoted on the card.
    pub quote: Option<String>,
    /// A citation number shown in place of the file glyph.
    pub index: Option<usize>,
    /// Chip or card.
    pub variant: SourceDocumentVariant,
    /// Dialog or none.
    pub viewer: SourceDocumentViewer,
    /// Hide the title: a short chip.
    pub hide_title: bool,
    /// The selected state, for a chip that drives a panel.
    pub active: bool,
    /// The viewer's page skeletons, while its text loads.
    pub viewer_loading: bool,
    /// The viewer's error.
    pub viewer_error: Option<String>,
    /// Called on every open.
    pub on_open: Option<Callback<()>>,
    /// The viewer's Retry.
    pub on_viewer_retry: Option<Callback<()>>,
}

impl SourceDocumentProps {
    setters!(
        document: DocumentSource,
        page: Option<u32>,
        quote: Option<String>,
        index: Option<usize>,
        variant: SourceDocumentVariant,
        viewer: SourceDocumentViewer,
        hide_title: bool,
        active: bool,
        viewer_loading: bool,
        viewer_error: Option<String>,
    );

    /// A source pointing at `document`.
    #[must_use]
    pub fn new(document: DocumentSource) -> Self {
        Self {
            document,
            ..Self::default()
        }
    }

    /// Set [`on_open`](Self::on_open).
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_viewer_retry`](Self::on_viewer_retry).
    #[must_use]
    pub fn on_viewer_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_viewer_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The chip's name: "Open Help center readability study, page 4".
    #[must_use]
    pub fn name(&self) -> String {
        match self.page {
            Some(p) => format!("Open {}, page {p}", self.document.title),
            None => format!("Open {}", self.document.title),
        }
    }

    /// The file's kind for the card's tile: its extension upper case (`PDF`), `DOC` without one.
    #[must_use]
    pub fn kind(&self) -> String {
        self.document
            .filename
            .as_deref()
            .and_then(|f| f.rsplit_once('.'))
            .map(|(_, ext)| ext.to_uppercase())
            .filter(|e| !e.is_empty() && e.len() <= 4)
            .unwrap_or_else(|| "DOC".to_owned())
    }
}

/// A source document being built: the dialog's open state is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct SourceDocument {
    props: Value<SourceDocumentProps>,
    open: Bind<bool>,
}

/// A source document showing `props` (a value or a closure).
pub fn source_document<M>(props: impl IntoValue<SourceDocumentProps, M>) -> SourceDocument {
    SourceDocument {
        props: props.into_value(),
        open: Bind::default(),
    }
}

impl SourceDocument {
    /// Whether the dialog is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The dialog starts open (or not), kept by the source.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

impl IntoElement for SourceDocument {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let open = once::use_model(open);
            let shown = gui::Signal::new(open.get_untracked().unwrap_or(false));
            let _from_model = gui::watch(move || open.get(), move |v, _| shown.set(v.unwrap_or(false)));
            let told = move || {
                if let Some(f) = latest.now(|p| p.on_open.clone()) {
                    let _ = f.call(());
                }
            };
            let panel = Computed::new(move || data.with(|p| p.viewer) == SourceDocumentViewer::None);
            // Chip or card, panel or dialog: the shape changes the tree, so it is the branch's key. It is held in a
            // signal a watch writes, not read from `data`: a `dynamic_view` keyed on a Computed that re-ran to an
            // equal value stalls its branch, and the chip then no longer opens its dialog (issues 310 and 455,
            // GUI-SHOW-DEDUP; the agents' render_tool_part does the same).
            let read_shape = move || {
                data.with(|p| {
                    (
                        p.viewer == SourceDocumentViewer::None,
                        p.variant == SourceDocumentVariant::Card,
                    )
                })
            };
            let shape = gui::Signal::new(gui::untrack(read_shape));
            let _shape = gui::watch(read_shape, move |v: &(bool, bool), _| shape.set(*v));
            gui::component::dynamic_view(
                move || shape.get(),
                move |&(is_panel, is_card): &(bool, bool)| {
                    let trigger = trigger(c, data, panel, told, is_card);
                    if is_panel {
                        return trigger.into_element();
                    }
                    let viewer = move || {
                        div()
                            .named("source-document-viewer")
                            .height(560.0)
                            .margin(-24.0)
                            .overflow(Overflow::Hidden)
                            .child(document_viewer(move || {
                                data.with(|p| {
                                    let mut v = DocumentViewerProps::new(p.document.clone())
                                        .loading(p.viewer_loading)
                                        .error(p.viewer_error.clone())
                                        .highlight(match (p.page, &p.quote) {
                                            (Some(page), Some(q)) => Some(DocumentHighlight::new(page, q.clone())),
                                            _ => None,
                                        });
                                    // The handler is read from the live props when Retry is pressed: a callback
                                    // carried through `data` keeps the first one (Callback::eq is always true, issue
                                    // 288, GUI-SHOW-DEDUP).
                                    if p.on_viewer_retry.is_some() {
                                        v = v.on_retry(move || {
                                            if let Some(f) = latest.now(|p| p.on_viewer_retry.clone()) {
                                                let _ = f.call(());
                                            }
                                        });
                                    }
                                    v
                                })
                            }))
                    };
                    dialog(
                        DialogSize::Xl,
                        text_bound(move || data.with(|p| p.document.title.clone())),
                        move |p| p.named("source-document-dialog").child(viewer()),
                    )
                    .trigger(trigger)
                    .open(shown)
                    .on_open_change(move |v: bool| {
                        open.set(v);
                        if v {
                            told();
                        }
                    })
                    .into_element()
                },
            )
        })
        .into_element()
    }
}

/// The chip or the card that opens the document.
fn trigger(
    c: ChatcnHandle,
    data: Computed<SourceDocumentProps>,
    panel: Computed<bool>,
    told: impl Fn() + Copy + 'static,
    card: bool,
) -> Div {
    {
        let i = Interaction::new();
        let base = div()
            .named("source-document")
            .role(Role::Button)
            .focusable()
            .interaction(i)
            .aria_label(move || Some(data.with(SourceDocumentProps::name)))
            .when(!gui::untrack(|| panel.get()), |d| d.aria_has_popup(HasPopup::Dialog))
            .aria_pressed(move || {
                panel.get().then(|| {
                    if data.with(|p| p.active) {
                        Toggled::True
                    } else {
                        Toggled::False
                    }
                })
            })
            .cursor(Cursor::Pointer)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0);
        // A panel chip calls back itself; a dialog chip opens through the dialog, which tells `on_open`.
        let base = base
            .on_click(move |_| {
                if gui::untrack(|| panel.get()) {
                    told();
                }
            })
            .on_key_down(move |ev| {
                if gui::untrack(|| panel.get()) && (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) {
                    told();
                    true
                } else {
                    false
                }
            });
        let base = motion::pressable(base, i, motion::PRESS_SCALE);
        if card {
            card_look(c, data, i, base)
        } else {
            chip_look(c, data, i, base)
        }
    }
}

fn chip_look(c: ChatcnHandle, data: Computed<SourceDocumentProps>, i: Interaction, base: Div) -> Div {
    let active = move || data.with(|p| p.active);
    base.inline(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(22.0)
        .padding_x(7.0)
        .margin_x(2.0)
        .radius(move || c.get().radius.sm)
        .background(move || {
            let t = c.get();
            if active() {
                t.fg
            } else if i.hovered() {
                t.fill_hover
            } else {
                t.fill
            }
        })
        .text_size(11.0)
        .font_weight(500)
        .icon_size(12.0)
        .text_color(move || if active() { c.get().bg } else { c.get().fg_muted })
        .child(gui::component::dynamic_view(
            move || data.with(|p| p.index),
            move |n: &Option<usize>| match n {
                Some(n) => gui::text(n.to_string()).tabular_nums(true).into_element(),
                None => div().aria_hidden(true).child(icon(Icon::FileText)).into_element(),
            },
        ))
        .child(show(
            move || data.with(|p| !p.hide_title),
            move || {
                text_bound(move || data.with(|p| p.document.title.clone()))
                    .nowrap(true)
                    .text_color(move || if active() { c.get().bg } else { c.get().fg_muted })
            },
        ))
        .child(show(
            move || data.with(|p| p.page.is_some()),
            move || {
                text_bound(move || data.with(|p| format!("p.\u{a0}{}", p.page.unwrap_or_default())))
                    .named("source-document-page")
                    .font_family(move || c.mono())
                    .tabular_nums(true)
                    .font_weight(400)
                    .text_color(move || if active() { c.get().bg } else { c.get().fg_subtle })
            },
        ))
}

fn card_look(c: ChatcnHandle, data: Computed<SourceDocumentProps>, i: Interaction, base: Div) -> Div {
    base.display(Display::Flex)
        .align_items(Align::Start)
        .gap(12.0)
        .padding(12.0)
        .border(1.0)
        .border_color(move || {
            if data.with(|p| p.active) || i.hovered() {
                c.get().border_hover
            } else {
                c.get().border
            }
        })
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .child(
            text_bound(move || data.with(SourceDocumentProps::kind))
                .aria_hidden(true)
                .flex_shrink(0.0)
                .size(32.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().fill)
                .text_size(10.0)
                .font_weight(600)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(
                            text_bound(move || data.with(|p| p.document.title.clone()))
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .line_clamp(1)
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(show(
                            move || data.with(|p| p.page.is_some()),
                            move || {
                                text_bound(move || data.with(|p| format!("Page {}", p.page.unwrap_or_default())))
                                    .named("source-document-page")
                                    .flex_shrink(0.0)
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let mut parts = Vec::new();
                            if let Some(f) = &p.document.filename {
                                parts.push(f.clone());
                            }
                            let n = p.document.count();
                            if n > 0 {
                                parts.push(if n == 1 {
                                    "1 page".to_owned()
                                } else {
                                    format!("{n} pages")
                                });
                            }
                            parts.join(" \u{b7} ")
                        })
                    })
                    .text_size(11.0)
                    .line_clamp(1)
                    .text_color(move || c.get().fg_subtle),
                )
                .child(show(
                    move || data.with(|p| p.quote.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.quote.clone().unwrap_or_default()))
                            .named("source-document-quote")
                            .margin_top(6.0)
                            .padding_left(10.0)
                            .border_left(2.0)
                            .border_color(move || c.get().border_strong)
                            .text_size(12.0)
                            .line_clamp(2)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
}
