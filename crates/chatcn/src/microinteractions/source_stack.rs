//! Source stack interaction.

use super::run_check::{column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Key, NamedKey, Signal, div, text_bound};

/// One discovered site.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceStackItem {
    /// Stable key.
    pub id: String,
    /// Result title.
    pub title: String,
    /// Publisher.
    pub site: String,
    /// Optional source icon.
    pub icon: Option<Icon>,
}
impl SourceStackItem {
    /// Add a discovered result.
    pub fn new(id: impl Into<String>, title: impl Into<String>, site: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            site: site.into(),
            icon: None,
        }
    }
    setters!(icon:Option<Icon>);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SourceStackProps {
    /// sources setting.
    pub sources: Vec<SourceStackItem>,
    /// searching setting.
    pub searching: bool,
    /// visible setting.
    pub visible: usize,
    /// open setting.
    pub open: Option<bool>,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
}
impl Default for SourceStackProps {
    fn default() -> Self {
        Self {
            sources: Default::default(),
            searching: Default::default(),
            visible: 5,
            open: Default::default(),
            on_open_change: None,
        }
    }
}
impl SourceStackProps {
    setters!(sources: Vec<SourceStackItem>, searching: bool, visible: usize, open: Option<bool>);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the source stack.
pub fn source_stack<M>(props: impl IntoValue<SourceStackProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let hover = Signal::new(false);
        let expanded = Signal::new(false);
        let focus = gui::Interaction::new();
        let closed = Signal::new(false);
        let shown = move || {
            p.with(|p| p.open)
                .unwrap_or_else(|| expanded.get() || (!closed.get() && (hover.get() || focus.focus_within())))
        };
        let update = move |open| {
            if source.now(|p| p.open.is_none()) {
                expanded.set(open);
                closed.set(!open);
            }
            if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                let _ = f.call(open);
            }
        };
        let cards = move || {
            p.with(|p| {
                p.sources
                    .iter()
                    .skip(p.sources.len().saturating_sub(p.visible))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        };
        let ids = move || p.with(|p| p.sources.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
        let new = Signal::new(Vec::<String>::new());
        let _watch = gui::watch(ids, move |next, old| {
            new.set(if pointer_motion() {
                let old = old.iter().collect::<std::collections::BTreeSet<_>>();
                next.iter().filter(|id| !old.contains(id)).cloned().collect()
            } else {
                vec![]
            });
        });
        let label = move || {
            p.with(|p| {
                format!(
                    "{}{} {}",
                    if p.searching { "Searching · " } else { "" },
                    p.sources.len(),
                    if p.sources.len() == 1 { "source" } else { "sources" }
                )
            })
        };
        column()
            .named("source-stack")
            .interaction(focus)
            .on_hover(move |on| {
                hover.set(on);
                if !on {
                    closed.set(false);
                }
            })
            .on_key_down(move |e| {
                if e.key == Key::Named(NamedKey::Escape) {
                    update(false);
                    true
                } else {
                    false
                }
            })
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("source-stack-trigger")
                    .aria_label(label)
                    .aria_expanded(move || Some(shown()))
                    .child(
                        row()
                            .child(row().gap(move || if shown() { 7.0 } else { -7.0 }).child(each(
                                cards,
                                |s| s.id.clone(),
                                move |item| {
                                    let id = item.key();
                                    let tile = div()
                                        .size(21.0)
                                        .radius(10.0)
                                        .background(move || c.get().fill_active)
                                        .display(Display::Flex)
                                        .justify_content(Justify::Center)
                                        .align_items(Align::Center)
                                        .aria_hidden(true)
                                        .child(dynamic_view(
                                            move || item.with_item(|s| s.icon),
                                            |icon| icon_mark(icon.unwrap_or(Icon::Globe), 13.0),
                                        ));
                                    if gui::untrack(|| new.with(|new| new.contains(&id))) {
                                        tile.animation(
                                            gui::Animation::enter()
                                                .slide(gui::motion::Slide::Y(gui::style::Calc::px(-9.0)))
                                                .duration(0.42),
                                        )
                                    } else {
                                        tile
                                    }
                                },
                            )))
                            .child(text_bound(label)),
                    )
                    .on_click(move |_| update(!shown())),
            )
            .child(show(shown, move || {
                crate::commerce::parts::windowed(
                    26.0,
                    180.0,
                    Computed::new(move || p.with(|p| p.sources.clone())),
                    |s| s.id.clone(),
                    move |item| row().child(note(move || item.with(|s| format!("{} · {}", s.title, s.site)))),
                )
            }))
            .into_element()
    })
    .into_element()
}
