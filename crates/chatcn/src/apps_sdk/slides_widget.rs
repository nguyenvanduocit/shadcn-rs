//! Slides widget for an app response.

use super::widget_skeletons::{action, card, heading, line, move_index, row, toggle};
use crate::agents::parts::Latest;
use crate::generative_ui::parts::{ActionReply, Pending, release_on_change};
use crate::primitives::dialog::{DialogSize, dialog};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Color, Role, div};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlidesWidgetBar {
    /// label value.
    pub label: String,
    /// value value.
    pub value: f64,
}
impl SlidesWidgetBar {
    setters!(label: String, value: f64);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SlidesWidgetProps {
    /// title setting.
    pub title: String,
    /// slides setting.
    pub slides: Vec<SlidesWidgetSlide>,
    /// total setting.
    pub total: usize,
    /// generating setting.
    pub generating: bool,
    /// deck theme setting.
    pub deck_theme: SlidesWidgetTheme,
    /// formats setting.
    pub formats: Vec<String>,
    /// on export setting.
    pub on_export: Option<Callback<String, Result<(), String>>>,
    /// Export handler that answers when the host has prepared the file.
    pub on_export_request: Option<Callback<(String, ActionReply)>>,
    /// present label setting.
    pub present_label: String,
    /// exit label setting.
    pub exit_label: String,
    /// generating label setting.
    pub generating_label: String,
    /// empty label setting.
    pub empty_label: String,
}
impl Default for SlidesWidgetProps {
    fn default() -> Self {
        Self {
            title: "Presentation".to_owned(),
            slides: Default::default(),
            total: Default::default(),
            generating: Default::default(),
            deck_theme: Default::default(),
            formats: vec!["pdf".into(), "pptx".into(), "gslides".into()],
            on_export: None,
            on_export_request: None,
            present_label: "Present".to_owned(),
            exit_label: "Exit presentation".to_owned(),
            generating_label: "Writing slide".to_owned(),
            empty_label: "No slides".to_owned(),
        }
    }
}
impl SlidesWidgetProps {
    /// Start an export and accept a deferred answer.
    #[must_use]
    pub fn on_export_request(mut self, f: impl Fn(String, ActionReply) + 'static) -> Self {
        self.on_export_request = Some(Callback::new(move |(format, reply)| f(format, reply)));
        self
    }
    setters!(title: String, slides: Vec<SlidesWidgetSlide>, total: usize, generating: bool, deck_theme: SlidesWidgetTheme, formats: Vec<String>, present_label: String, exit_label: String, generating_label: String, empty_label: String);
    /// Install the on export handler.
    #[must_use]
    pub fn on_export(mut self, f: impl Fn(String) -> Result<(), String> + 'static) -> Self {
        self.on_export = Some(Callback::new(f));
        self
    }
}

/// The canvas palette, independent of the chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlidesWidgetTheme {
    /// Paper.
    #[default]
    Light,
    /// Dark projection.
    Dark,
}

/// The content of a slide.
#[derive(Clone, Debug, PartialEq)]
pub enum SlidesWidgetSlide {
    /// Opening slide.
    Title {
        /// Main heading.
        title: String,
        /// Secondary heading.
        subtitle: String,
    },
    /// List of talking points.
    Bullets {
        /// Slide heading.
        title: String,
        /// Points in reading order.
        bullets: Vec<String>,
    },
    /// Headline figure.
    Stat {
        /// Formatted figure.
        value: String,
        /// What the figure measures.
        caption: String,
    },
    /// Labelled data points.
    Chart {
        /// Slide heading.
        title: String,
        /// Unit for the values.
        unit: String,
        /// Points in display order.
        bars: Vec<SlidesWidgetBar>,
    },
    /// Quoted material.
    Quote {
        /// Quotation.
        text: String,
        /// Attribution.
        author: String,
    },
}

impl SlidesWidgetSlide {
    fn words(&self) -> String {
        match self {
            Self::Title { title, subtitle } => format!("{title}\n{subtitle}"),
            Self::Bullets { title, bullets } => format!("{title}\n• {}", bullets.join("\n• ")),
            Self::Stat { value, caption } => format!("{value}\n{caption}"),
            Self::Chart { title, unit, bars } => {
                let values = bars
                    .iter()
                    .map(|b| format!("{}: {} {unit}", b.label, b.value))
                    .collect::<Vec<_>>();
                format!("{title}\n{}", values.join("\n"))
            }
            Self::Quote { text, author } => format!("“{text}”\n{author}"),
        }
    }
}

/// Build the slides widget.
pub fn slides_widget<M>(props: impl IntoValue<SlidesWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let index = Signal::new(0_usize);
        let presenting = Signal::new(false);
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let busy = move || pending.with(|state| matches!(state, Pending::Busy(_)));
        release_on_change(
            move || p.with(|p| (p.generating, p.title.clone(), p.slides.clone())),
            pending,
        );
        let current = move || {
            p.with(|p| {
                let count = p.slides.len();
                if p.generating {
                    count.saturating_sub(1)
                } else {
                    index.get().min(count.saturating_sub(1))
                }
            })
        };
        let navigate = move |event: &gui::KeyEvent| {
            match event.key {
                Key::Named(NamedKey::Escape) if presenting.get_untracked() => presenting.set(false),
                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp | NamedKey::PageUp) => {
                    index.set(move_index(current(), p.with(|p| p.slides.len()), true));
                }
                Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown | NamedKey::PageDown | NamedKey::Space) => {
                    index.set(move_index(current(), p.with(|p| p.slides.len()), false));
                }
                _ => return false,
            }
            true
        };
        let _follow = gui::watch(
            move || p.with(|p| (p.generating, p.slides.len())),
            move |&(generating, count), &(was_generating, _)| {
                if generating || was_generating {
                    index.set(count.saturating_sub(1));
                }
            },
        );
        let canvas = move |full: bool| {
            div()
                .named("slides-widget-canvas")
                .padding(24.0)
                .width(pct(100.0))
                .aspect_ratio(16.0 / 9.0)
                .min_height(if full { 420.0 } else { 170.0 })
                .background(move || {
                    if p.with(|p| p.deck_theme == SlidesWidgetTheme::Dark) {
                        Color::BLACK
                    } else {
                        Color::WHITE
                    }
                })
                .child(
                    gui::text_bound(move || {
                        p.with(|p| {
                            p.slides.get(current()).map_or_else(
                                || {
                                    if p.generating {
                                        p.generating_label.clone()
                                    } else {
                                        p.empty_label.clone()
                                    }
                                },
                                SlidesWidgetSlide::words,
                            )
                        })
                    })
                    .text_size(if full { 29.0 } else { 20.0 })
                    .text_color(move || {
                        if p.with(|p| p.deck_theme == SlidesWidgetTheme::Dark) {
                            Color::WHITE
                        } else {
                            Color::BLACK
                        }
                    }),
                )
                .child(gui::component::dynamic_view(
                    move || {
                        p.with(|p| match p.slides.get(current()) {
                            Some(SlidesWidgetSlide::Chart { bars, .. }) => {
                                bars.iter().map(|bar| bar.value.to_bits()).collect::<Vec<_>>()
                            }
                            _ => vec![],
                        })
                    },
                    move |values| {
                        (!values.is_empty()).then(|| {
                            crate::generative_ui::spark_bars(
                                &values.iter().copied().map(f64::from_bits).collect::<Vec<_>>(),
                                None,
                                if full { 380.0 } else { 200.0 },
                                60.0,
                            )
                        })
                    },
                ))
        };
        card("slides-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .on_key_down(navigate)
            .child(canvas(false))
            .child(
                dialog(
                    DialogSize::Full,
                    gui::text_bound(move || {
                        format!(
                            "Slide {} of {}",
                            current().saturating_add(1),
                            p.with(|p| p.slides.len())
                        )
                    }),
                    move |panel| {
                        panel.named("slides-widget-presentation").child(
                            canvas(true).focusable().on_key_down(navigate).on_click(move |_| {
                                index.set(move_index(current(), p.with(|p| p.slides.len()), false));
                            }),
                        )
                    },
                )
                .open(presenting),
            )
            .child(line(move || {
                p.with(|p| {
                    let count = p.total.max(p.slides.len());
                    if p.generating {
                        format!(
                            "{} {} of {count}",
                            p.generating_label,
                            p.slides.len().saturating_add(1).min(count)
                        )
                    } else {
                        format!("{} / {count}", current().saturating_add(1).min(count))
                    }
                })
            }))
            .child(row().role(Role::Toolbar).aria_label("Slides").child(each(
                move || {
                    (0..p.with(|p| {
                        if presenting.get() {
                            0
                        } else {
                            p.total.max(p.slides.len())
                        }
                    }))
                        .collect::<Vec<_>>()
                },
                |i| *i,
                move |item| {
                    let i = item.key();
                    toggle(
                        "slides-widget-slide",
                        move || {
                            format!(
                                "Slide {} of {}",
                                i.saturating_add(1),
                                p.with(|p| p.total.max(p.slides.len()))
                            )
                        },
                        move || current() == i,
                        move || index.set(i),
                    )
                    .disabled(move || p.with(|p| p.generating || i >= p.slides.len()))
                    .tab_stop(move || current() == i)
                },
            )))
            .child(show(
                move || !p.with(|p| p.generating || p.slides.is_empty()),
                move || {
                    row()
                        .child(action(
                            "slides-widget-present",
                            move || {
                                p.with(|p| {
                                    if presenting.get() {
                                        p.exit_label.clone()
                                    } else {
                                        p.present_label.clone()
                                    }
                                })
                            },
                            move || presenting.set(!presenting.get_untracked()),
                        ))
                        .child(each(
                            move || {
                                p.with(|p| {
                                    if (p.on_export.is_some() || p.on_export_request.is_some()) && !presenting.get() {
                                        p.formats.clone()
                                    } else {
                                        vec![]
                                    }
                                })
                            },
                            String::clone,
                            move |item| {
                                let key = item.key();
                                action(
                                    "slides-widget-export",
                                    move || format!("Export {}", item.item()),
                                    move || {
                                        if busy() {
                                            return;
                                        }
                                        let (async_handler, handler) =
                                            source.now(|p| (p.on_export_request.clone(), p.on_export.clone()));
                                        let reply = ActionReply::start(pending, attempts);
                                        if let Some(f) = async_handler {
                                            if f.call((key.clone(), reply)).is_none() {
                                                reply.failed("Export handler is unavailable");
                                            }
                                        } else if let Some(f) = handler {
                                            match f.call(key.clone()) {
                                                Some(Ok(())) => reply.done(None),
                                                Some(Err(reason)) => reply.failed(reason),
                                                None => reply.failed("Export handler is unavailable"),
                                            }
                                        } else {
                                            reply.failed("Export handler is unavailable");
                                        }
                                    },
                                )
                                .disabled(busy)
                            },
                        ))
                },
            ))
            .child(super::widget_skeletons::status(
                "slides-widget-export-status",
                move || {
                    pending.with(|state| match state {
                        Pending::Idle => None,
                        Pending::Busy(_) => Some("Preparing export…".into()),
                        Pending::Done(_) => Some("Export ready".into()),
                        Pending::Failed(error) => Some(error.clone()),
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
