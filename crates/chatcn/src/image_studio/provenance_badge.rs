//! Show an image's credential status and signed history.

use super::studio_parts::{action, button, col};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Role, Signal, text_bound};

/// Credential verification status from the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProvenanceStatus {
    /// Successfully verified.
    Verified,
    /// A credential could not be verified.
    Unverified,
    /// The signed content has changed.
    Invalid,
    /// No credentials.
    #[default]
    None,
    /// Verification pending.
    Loading,
}
impl ProvenanceStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Unverified => "Unverified",
            Self::Invalid => "Altered",
            Self::None => "No credentials",
            Self::Loading => "Checking…",
        }
    }
    fn symbol(self) -> &'static str {
        match self {
            Self::Verified => "✓",
            Self::Unverified => "?",
            Self::Invalid => "!",
            Self::None => "○",
            Self::Loading => "…",
        }
    }
}
/// Badge placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProvenanceVariant {
    /// Inline badge.
    #[default]
    Badge,
    /// Filled overlay.
    Overlay,
    /// Symbol with a spoken label.
    Icon,
}
/// A record in the signed provenance history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProvenanceEntry {
    /// Stable event id.
    pub id: String,
    /// Operation shown in the timeline.
    pub action: String,
    /// Tool used.
    pub tool: String,
    /// Actor name.
    pub actor: String,
    /// Formatted event time.
    pub date: String,
    /// Additional details.
    pub detail: String,
    /// Operation used generative tooling.
    pub generative: bool,
}
/// Configuration for provenance badge.
#[non_exhaustive]
#[derive(Clone)]
pub struct ProvenanceBadgeProps {
    /// Host-supplied verification result.
    pub status: Value<ProvenanceStatus>,
    /// Credential issuer.
    pub issuer: Value<Option<String>>,
    /// Signed timestamp label.
    pub signed_at: Value<Option<String>>,
    /// Credential history in order.
    pub history: Value<Vec<ProvenanceEntry>>,
    /// External inspector destination.
    pub inspect_href: Value<Option<String>>,
    /// Open the credential inspector.
    pub on_inspect: Option<Callback<Option<String>>>,
    /// Badge, overlay or icon.
    pub variant: Value<ProvenanceVariant>,
    /// Badge text prefix.
    pub label: Value<String>,
    /// History panel state.
    pub open: Bind<bool>,
    /// Panel side.
    pub side: gui::Side,
    /// Panel alignment.
    pub align: gui::SideAlign,
}

impl Default for ProvenanceBadgeProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(ProvenanceStatus::None),
            issuer: Value::Fixed(None),
            signed_at: Value::Fixed(None),
            history: Value::Fixed(Vec::new()),
            inspect_href: Value::Fixed(None),
            on_inspect: None,
            variant: Value::Fixed(ProvenanceVariant::Badge),
            label: Value::Fixed("Content credentials".into()),
            open: Bind::default_value(false),
            side: gui::Side::Bottom,
            align: gui::SideAlign::Start,
        }
    }
}

impl ProvenanceBadgeProps {
    setters!(side: gui::Side, align: gui::SideAlign);
    reactive!(status: ProvenanceStatus, issuer: Option<String>, signed_at: Option<String>, history: Vec<ProvenanceEntry>, inspect_href: Option<String>, variant: ProvenanceVariant, label: String);
    handler!(on_inspect: Option<String>);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// Show an image's credential status and signed history.
pub fn provenance_badge(props: ProvenanceBadgeProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let shown = move || open.get().unwrap_or_default();
        let bridge = Signal::new(gui::untrack(shown));
        let _open = gui::watch(shown, move |on, _| bridge.set(*on));
        let state = Computed::new(move || read(&props.status));
        let label = Computed::new(move || read(&props.label));
        let variant = Computed::new(move || read(&props.variant));
        let entries = Computed::new(move || read(&props.history));
        let c = crate::use_chatcn();
        let badge = button("provenance-badge-trigger", move || {
            let status = state.get();
            if variant.get() == ProvenanceVariant::Icon {
                status.symbol().into()
            } else {
                format!("{} {}", status.symbol(), status.label())
            }
        })
        .aria_label(move || Some(format!("{}: {}", label.get(), state.get().label())))
        .aria_busy(move || state.get() == ProvenanceStatus::Loading)
        .radius(move || c.get().radius.md)
        .background(move || {
            if variant.get() == ProvenanceVariant::Overlay {
                c.get().surface
            } else {
                c.get().fill
            }
        })
        .text_color(move || match state.get() {
            ProvenanceStatus::Verified => c.get().status.green.fg,
            ProvenanceStatus::Invalid => c.get().status.red.fg,
            ProvenanceStatus::Unverified => c.get().status.amber.fg,
            _ => c.get().fg_muted,
        });
        crate::primitives::popover::popover(badge, move |p| {
            p.side(props.side)
                .align(props.align)
                .padding(10.0)
                .max_width(420.0)
                .child(
                    col(6.0)
                        .named("provenance-badge-details")
                        .child(
                            text_bound(move || format!("{} · {}", label.get(), state.get().label())).font_weight(600),
                        )
                        .child(text_bound(move || read(&props.issuer).unwrap_or_default()))
                        .child(
                            text_bound(move || read(&props.signed_at).unwrap_or_default())
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(show(
                            move || entries.with(Vec::is_empty),
                            move || {
                                text_bound(move || {
                                    match state.get() {
                                        ProvenanceStatus::None => "No credentials available",
                                        ProvenanceStatus::Loading => "Checking credentials…",
                                        ProvenanceStatus::Invalid => "The credential did not verify",
                                        _ => "No history was supplied",
                                    }
                                    .into()
                                })
                            },
                        ))
                        .child(
                            col(5.0)
                                .role(Role::List)
                                .aria_label("Credential history")
                                .max_height(300.0)
                                .overflow(Overflow::Scroll)
                                .child(each(
                                    move || entries.get(),
                                    |e| e.id.clone(),
                                    move |item| {
                                        col(4.0)
                                            .role(Role::ListItem)
                                            .child(
                                                text_bound(move || {
                                                    item.with_item(|e| {
                                                        format!(
                                                            "{}{}",
                                                            e.action,
                                                            if e.generative { " · Generative" } else { "" }
                                                        )
                                                    })
                                                })
                                                .font_weight(500),
                                            )
                                            .child(
                                                text_bound(move || {
                                                    item.with_item(|e| {
                                                        [e.tool.as_str(), e.actor.as_str(), e.date.as_str()]
                                                            .into_iter()
                                                            .filter(|s| !s.is_empty())
                                                            .collect::<Vec<_>>()
                                                            .join(" · ")
                                                    })
                                                })
                                                .text_color(move || c.get().fg_muted),
                                            )
                                            .child(text_bound(move || item.with_item(|e| e.detail.clone())))
                                    },
                                )),
                        )
                        .children(props.on_inspect.into_iter().map(|f| {
                            let href = props.inspect_href.clone();
                            action("provenance-badge-inspect", "Inspect credentials", move || {
                                f.call(read(&href));
                            })
                        })),
                )
        })
        .open(bridge)
        .on_open_change(move |on| {
            bridge.set(gui::untrack(shown));
            open.set(on);
        })
    })
    .into_element()
}
