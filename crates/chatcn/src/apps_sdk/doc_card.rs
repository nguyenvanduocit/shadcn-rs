//! Doc card for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row};
use crate::agents::parts::Latest;
use crate::commerce::parts::windowed;
use crate::generative_ui::parts::{ActionReply, Pending, release_on_change};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Role, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocCardSection {
    /// id value.
    pub id: String,
    /// title value.
    pub title: String,
    /// page value.
    pub page: Option<usize>,
    /// level value.
    pub level: usize,
}
impl DocCardSection {
    setters!(id: String, title: String, page: Option<usize>, level: usize);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocCardQuote {
    /// text value.
    pub text: String,
    /// page value.
    pub page: Option<usize>,
}
impl DocCardQuote {
    setters!(text: String, page: Option<usize>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DocCardProps {
    /// title setting.
    pub title: String,
    /// kind setting.
    pub kind: DocCardKind,
    /// pages setting.
    pub pages: Option<usize>,
    /// owner setting.
    pub owner: Option<String>,
    /// updated setting.
    pub updated: Option<String>,
    /// location setting.
    pub location: Option<String>,
    /// shared with setting.
    pub shared_with: Option<usize>,
    /// access setting.
    pub access: DocCardAccess,
    /// sections setting.
    pub sections: Vec<DocCardSection>,
    /// visible sections setting.
    pub visible_sections: usize,
    /// quote setting.
    pub quote: Option<DocCardQuote>,
    /// thumbnail setting.
    pub thumbnail: Option<gui::ImageSource>,
    /// on open setting.
    pub on_open: Option<Callback<Option<String>, ()>>,
    /// on copy link setting.
    pub on_copy_link: Option<Callback<(), Result<(), String>>>,
    /// on request access setting.
    pub on_request_access: Option<Callback<(), Result<(), String>>>,
    /// Copy request that can finish asynchronously.
    pub on_copy_request: Option<Callback<ActionReply>>,
    /// Access request that can finish asynchronously.
    pub on_access_request: Option<Callback<ActionReply>>,
    /// status setting.
    pub status: DocCardStatus,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// disabled setting.
    pub disabled: bool,
    /// open label setting.
    pub open_label: String,
    /// copy label setting.
    pub copy_label: String,
    /// request label setting.
    pub request_label: String,
    /// retry label setting.
    pub retry_label: String,
}
impl Default for DocCardProps {
    fn default() -> Self {
        Self {
            title: "Document".to_owned(),
            kind: Default::default(),
            pages: Default::default(),
            owner: Default::default(),
            updated: Default::default(),
            location: Default::default(),
            shared_with: Default::default(),
            access: Default::default(),
            sections: Default::default(),
            visible_sections: 4,
            quote: Default::default(),
            thumbnail: Default::default(),
            on_open: None,
            on_copy_link: None,
            on_request_access: None,
            on_copy_request: None,
            on_access_request: None,
            status: Default::default(),
            on_retry: None,
            disabled: Default::default(),
            open_label: "Open document".to_owned(),
            copy_label: "Copy link".to_owned(),
            request_label: "Request access".to_owned(),
            retry_label: "Retry".to_owned(),
        }
    }
}
impl DocCardProps {
    /// Handle copying and report its outcome through the supplied reply.
    #[must_use]
    pub fn on_copy_request(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_copy_request = Some(Callback::new(f));
        self
    }
    /// Request access and report its outcome through the supplied reply.
    #[must_use]
    pub fn on_access_request(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_access_request = Some(Callback::new(f));
        self
    }
    setters!(title: String, kind: DocCardKind, pages: Option<usize>, owner: Option<String>, updated: Option<String>, location: Option<String>, shared_with: Option<usize>, access: DocCardAccess, sections: Vec<DocCardSection>, visible_sections: usize, quote: Option<DocCardQuote>, thumbnail: Option<gui::ImageSource>, status: DocCardStatus, disabled: bool, open_label: String, copy_label: String, request_label: String, retry_label: String);
    /// Install the on open handler.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }
    /// Install the on copy link handler.
    #[must_use]
    pub fn on_copy_link(mut self, f: impl Fn() -> Result<(), String> + 'static) -> Self {
        self.on_copy_link = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on request access handler.
    #[must_use]
    pub fn on_request_access(mut self, f: impl Fn() -> Result<(), String> + 'static) -> Self {
        self.on_request_access = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// Document type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocCardKind {
    /// Text document.
    #[default]
    Document,
    /// PDF.
    Pdf,
    /// Spreadsheet.
    Sheet,
    /// Slide deck.
    Slides,
}
/// Current permissions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocCardAccess {
    /// Editable.
    #[default]
    Edit,
    /// Can comment.
    Comment,
    /// Read only.
    View,
    /// Needs access.
    None,
}
/// Document availability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocCardStatus {
    /// Document is available.
    #[default]
    Ready,
    /// Fetching.
    Loading,
    /// Fetch failed.
    Error,
}

/// Build the doc card.
pub fn doc_card<M>(props: impl IntoValue<DocCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let expanded = Signal::new(false);
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let requesting = Signal::new(false);
        let busy = move || pending.with(|s| matches!(s, Pending::Busy(_)));
        release_on_change(move || p.with(|p| (p.status, p.access, p.disabled)), pending);
        let open = move |section: Option<String>| {
            let cb = source.now(|p| {
                if p.disabled || p.status != DocCardStatus::Ready || p.access == DocCardAccess::None {
                    None
                } else {
                    p.on_open.clone()
                }
            });
            if let Some(cb) = cb {
                let _ = cb.call(section);
            }
        };
        let submit = move |request: bool| {
            if busy() {
                return;
            }
            let (async_handler, handler) = source.now(|p| {
                if p.disabled || p.status != DocCardStatus::Ready {
                    return (None, None);
                }
                if request {
                    (p.on_access_request.clone(), p.on_request_access.clone())
                } else {
                    (p.on_copy_request.clone(), p.on_copy_link.clone())
                }
            });
            if async_handler.is_none() && handler.is_none() {
                return;
            }
            requesting.set(request);
            let reply = ActionReply::start(pending, attempts);
            if let Some(f) = async_handler {
                if f.call(reply).is_none() {
                    reply.failed("Action is unavailable");
                }
            } else if let Some(f) = handler {
                match f.call(()) {
                    Some(Ok(())) => reply.done(None),
                    Some(Err(reason)) => reply.failed(reason),
                    None => reply.failed("Action is unavailable"),
                }
            }
        };
        card("doc-card")
            .child(heading(move || p.with(|p| p.title.clone())).line_clamp(2))
            .child(line(move || {
                p.with(|p| {
                    let mut info = vec![format!("{:?}", p.kind)];
                    info.extend(p.pages.map(|n| format!("{n} pages")));
                    info.extend(p.owner.clone());
                    info.extend(p.updated.clone());
                    info.extend(p.location.clone());
                    info.extend(p.shared_with.map(|n| {
                        if n == 0 {
                            "Only you".into()
                        } else {
                            format!("Shared with {n}")
                        }
                    }));
                    info.join(" · ")
                })
            }))
            .child(
                show(
                    move || p.with(|p| p.status == DocCardStatus::Ready),
                    move || {
                        column()
                            .child(
                                show(
                                    move || p.with(|p| p.access != DocCardAccess::None),
                                    move || {
                                        column()
                                            .child(show(
                                                move || p.with(|p| p.quote.is_some()),
                                                move || {
                                                    line(move || {
                                                        p.with(|p| {
                                                            p.quote.as_ref().map_or_else(String::new, |q| {
                                                                q.page.map_or_else(
                                                                    || q.text.clone(),
                                                                    |page| format!("{} — page {page}", q.text),
                                                                )
                                                            })
                                                        })
                                                    })
                                                    .named("doc-card-quote")
                                                },
                                            ))
                                            .child(dynamic_view(
                                                move || crate::agents::parts::Pic(p.with(|p| p.thumbnail.clone())),
                                                |pic| {
                                                    pic.0.clone().map(|src| {
                                                        gui::image(src)
                                                            .width(pct(100.0))
                                                            .height(128.0)
                                                            .aria_hidden(true)
                                                    })
                                                },
                                            ))
                                            .child(show(
                                                move || p.with(|p| p.thumbnail.is_none()),
                                                move || outline_preview(p),
                                            ))
                                            .child(
                                                column().role(Role::Navigation).aria_label("Document outline").child(
                                                    windowed(
                                                        34.0,
                                                        240.0,
                                                        Computed::new(move || {
                                                            p.with(|p| {
                                                                p.sections
                                                                    .iter()
                                                                    .take(if expanded.get() {
                                                                        usize::MAX
                                                                    } else {
                                                                        p.visible_sections
                                                                    })
                                                                    .cloned()
                                                                    .collect::<Vec<_>>()
                                                            })
                                                        }),
                                                        |section| section.id.clone(),
                                                        move |section| {
                                                            let id = section;
                                                            action(
                                                                "doc-card-section",
                                                                move || {
                                                                    section.with(|s| {
                                                                        s.page.map_or_else(
                                                                            || s.title.clone(),
                                                                            |page| format!("{} · page {page}", s.title),
                                                                        )
                                                                    })
                                                                },
                                                                move || open(Some(id.with_untracked(|s| s.id.clone()))),
                                                            )
                                                            .disabled(move || {
                                                                p.with(|p| p.disabled || p.on_open.is_none())
                                                            })
                                                        },
                                                    ),
                                                ),
                                            )
                                            .child(show(
                                                move || p.with(|p| p.sections.len() > p.visible_sections),
                                                move || {
                                                    action(
                                                        "doc-card-more",
                                                        move || {
                                                            if expanded.get() {
                                                                "Show less".into()
                                                            } else {
                                                                "Show outline".into()
                                                            }
                                                        },
                                                        move || expanded.set(!expanded.get_untracked()),
                                                    )
                                                },
                                            ))
                                            .child(
                                                row()
                                                    .child(
                                                        action(
                                                            "doc-card-open",
                                                            move || p.with(|p| p.open_label.clone()),
                                                            move || open(None),
                                                        )
                                                        .disabled(move || {
                                                            p.with(|p| p.disabled || p.on_open.is_none())
                                                        }),
                                                    )
                                                    .child(show(
                                                        move || {
                                                            p.with(|p| {
                                                                p.on_copy_link.is_some() || p.on_copy_request.is_some()
                                                            })
                                                        },
                                                        move || {
                                                            action(
                                                                "doc-card-copy",
                                                                move || p.with(|p| p.copy_label.clone()),
                                                                move || submit(false),
                                                            )
                                                            .disabled(move || busy() || p.with(|p| p.disabled))
                                                        },
                                                    )),
                                            )
                                    },
                                )
                                .or_else(move || {
                                    action(
                                        "doc-card-request",
                                        move || p.with(|p| p.request_label.clone()),
                                        move || submit(true),
                                    )
                                    .disabled(move || {
                                        busy()
                                            || p.with(|p| {
                                                p.disabled
                                                    || p.on_request_access.is_none() && p.on_access_request.is_none()
                                            })
                                    })
                                }),
                            )
                            .child(super::widget_skeletons::status("doc-card-notice", move || {
                                pending.with(|state| match state {
                                    Pending::Idle => None,
                                    Pending::Busy(_) => Some(if requesting.get() {
                                        "Requesting access…".into()
                                    } else {
                                        "Copying link…".into()
                                    }),
                                    Pending::Done(_) => Some(if requesting.get() {
                                        "Access requested".into()
                                    } else {
                                        "Copied".into()
                                    }),
                                    Pending::Failed(error) => Some(error.clone()),
                                })
                            }))
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || {
                            p.with(|p| {
                                if p.status == DocCardStatus::Loading {
                                    "Loading document".into()
                                } else {
                                    "Document unavailable".into()
                                }
                            })
                        }))
                        .child(show(
                            move || p.with(|p| p.status == DocCardStatus::Error && p.on_retry.is_some()),
                            move || {
                                action(
                                    "doc-card-retry",
                                    move || p.with(|p| p.retry_label.clone()),
                                    move || {
                                        if let Some(f) = source.now(|p| p.on_retry.clone()) {
                                            let _ = f.call(());
                                        }
                                    },
                                )
                            },
                        ))
                }),
            )
            .into_element()
    })
    .into_element()
}

fn outline_preview(p: Computed<DocCardProps>) -> gui::Div {
    let c = crate::use_chatcn();
    let sections = move || p.with(|p| p.sections.iter().take(4).cloned().collect::<Vec<_>>());
    column()
        .named("doc-card-outline-preview")
        .aria_hidden(true)
        .width(move || {
            if p.with(|p| p.kind == DocCardKind::Slides) {
                260.0
            } else {
                170.0
            }
        })
        .min_height(110.0)
        .padding(10.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(line(move || p.with(|p| p.title.clone())).truncate(true))
        .child(gui::component::each(
            sections,
            |section| section.id.clone(),
            move |section| {
                line(move || section.with_item(|s| s.title.clone()))
                    .text_size(9.0)
                    .truncate(true)
            },
        ))
}
