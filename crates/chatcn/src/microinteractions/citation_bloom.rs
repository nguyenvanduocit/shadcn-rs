//! Citation bloom interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, text_bound};
use std::time::Duration;

/// Evidence represented by a footnote chip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CitationBloomSource {
    /// Page heading.
    pub title: String,
    /// Target URL, opened by the host.
    pub url: String,
    /// Optional display name of the publisher.
    pub site: Option<String>,
    /// Quoted passage.
    pub quote: Option<String>,
    /// Optional source glyph.
    pub icon: Option<Icon>,
}
impl CitationBloomSource {
    /// A citation with its required title and target.
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
            ..Self::default()
        }
    }
    setters!(site:Option<String>,quote:Option<String>,icon:Option<Icon>);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CitationBloomProps {
    /// index setting.
    pub index: u64,
    /// source setting.
    pub source: CitationBloomSource,
    /// open setting.
    pub open: Option<bool>,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
    /// on open link setting.
    pub on_open_link: Option<gui::Callback<String>>,
}
impl Default for CitationBloomProps {
    fn default() -> Self {
        Self {
            index: 1,
            source: Default::default(),
            open: Default::default(),
            on_open_change: None,
            on_open_link: None,
        }
    }
}
impl CitationBloomProps {
    setters!(index: u64, source: CitationBloomSource, open: Option<bool>);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on open link callback.
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(gui::Callback::new(f));
        self
    }
}

/// Build the citation bloom.
pub fn citation_bloom<M>(props: impl IntoValue<CitationBloomProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let focus = gui::Interaction::new();
        let model = Signal::new(gui::untrack(|| p.with(|p| p.open.unwrap_or(false))));
        let controlled = move || p.with(|p| p.open);
        let pointer_in = Signal::new(false);
        let panel_in = Signal::new(false);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let _controlled = gui::watch(controlled, move |next, _| {
            if let Some(v) = next {
                model.set(*v);
            }
        });
        let _report = gui::watch(move || model.get(), {
            let timer = timer.clone();
            move |next, _| {
                timer.stop();
                if controlled() == Some(*next) {
                    return;
                }
                if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                    let _ = f.call(*next);
                }
                if let Some(value) = controlled() {
                    model.set(value);
                }
            }
        });
        let _hover = gui::watch(
            move || pointer_in.get() || panel_in.get(),
            move |on, _| {
                timer.stop();
                let on = *on;
                if on || !focus.focused() {
                    timer.start(Duration::from_millis(if on { 120 } else { 160 }), move || model.set(on));
                }
            },
        );
        let _focus = gui::watch(
            move || focus.focused(),
            move |on, _| {
                if *on && gui::focus::modality() == gui::focus::Modality::Keyboard {
                    model.set(true);
                } else if !*on && !pointer_in.get_untracked() && !panel_in.get_untracked() {
                    model.set(false);
                }
            },
        );
        let trigger = shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
            .named("citation-bloom-chip")
            .aria_label(move || p.with(|p| format!("Source {} · {}", p.index, p.source.title)))
            .child(text_bound(move || p.with(|p| p.index.to_string())).text_size(11.0))
            .into_div()
            .interaction(focus)
            .on_hover(move |on| pointer_in.set(on));
        crate::primitives::popover::popover(trigger, move |panel| {
            panel
                .open_auto_focus(false)
                .width(280.0)
                .padding(12.0)
                .animation(move || {
                    if pointer_motion() {
                        Some(crate::motion::enter(0.30))
                    } else {
                        None
                    }
                })
                .exit_animation(move || {
                    if pointer_motion() {
                        Some(crate::motion::exit(0.20))
                    } else {
                        None
                    }
                })
                .child(
                    column()
                        .named("citation-bloom-panel")
                        .on_hover(move |on| panel_in.set(on))
                        .role(Role::Note)
                        .aria_label(move || p.with(|p| p.source.title.clone()))
                        .child(
                            row()
                                .child(dynamic_view(
                                    move || p.with(|p| p.source.icon),
                                    |icon| icon.map(|i| icon_mark(i, 16.0)),
                                ))
                                .child(note(move || {
                                    p.with(|p| p.source.site.clone().unwrap_or_else(|| p.source.url.clone()))
                                })),
                        )
                        .child(text_bound(move || p.with(|p| p.source.title.clone())).font_weight(650))
                        .child(show(
                            move || p.with(|p| p.source.quote.is_some()),
                            move || note(move || p.with(|p| p.source.quote.clone().unwrap_or_default())),
                        ))
                        .child(show(
                            move || p.with(|p| !p.source.url.is_empty()),
                            move || {
                                button(
                                    "citation-bloom-link",
                                    || "Open source".into(),
                                    move || {
                                        let (callback, url) =
                                            source.now(|p| (p.on_open_link.clone(), p.source.url.clone()));
                                        if let Some(f) = callback {
                                            let _ = f.call(url);
                                        }
                                    },
                                )
                                .role(Role::Link)
                                .disabled(move || p.with(|p| p.on_open_link.is_none()))
                                .text_color(move || c.get().accent)
                            },
                        )),
                )
        })
        .open(model)
        .into_element()
    })
    .into_element()
}
