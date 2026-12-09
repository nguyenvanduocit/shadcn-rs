//! Approve stamp interaction.

use super::run_check::{column, note, phase};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};
use std::time::Duration;

/// Decision supplied by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApproveStampStatus {
    /// Awaiting the decision.
    #[default]
    Pending,
    /// Accepted.
    Approved,
    /// Rejected.
    Declined,
}
/// Placement of the stamp within the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApproveStampAlign {
    /// Leading edge.
    Start,
    /// Centre.
    Center,
    /// Trailing edge.
    #[default]
    End,
}
/// Text for the two decisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApproveStampLabels {
    /// Accepted label.
    pub approved: String,
    /// Rejected label.
    pub declined: String,
}
impl Default for ApproveStampLabels {
    fn default() -> Self {
        Self {
            approved: "Approved".into(),
            declined: "Declined".into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ApproveStampProps {
    /// status setting.
    pub status: ApproveStampStatus,
    /// labels setting.
    pub labels: ApproveStampLabels,
    /// note setting.
    pub note: String,
    /// align setting.
    pub align: ApproveStampAlign,
    /// content setting.
    pub content: Option<MicrointeractionContent>,
}
impl Default for ApproveStampProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            labels: Default::default(),
            note: "".into(),
            align: Default::default(),
            content: Default::default(),
        }
    }
}
impl ApproveStampProps {
    setters!(status: ApproveStampStatus, labels: ApproveStampLabels, note: String, align: ApproveStampAlign, content: Option<MicrointeractionContent>);
}

/// Build the approve stamp.
pub fn approve_stamp<M>(props: impl IntoValue<ApproveStampProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|p| p.status);
        let label = move || {
            p.with(|p| match p.status {
                ApproveStampStatus::Pending => String::new(),
                ApproveStampStatus::Approved => p.labels.approved.clone(),
                ApproveStampStatus::Declined => p.labels.declined.clone(),
            })
        };
        let (at, tick) = phase(state, Duration::from_millis(460), |_, new| {
            *new != ApproveStampStatus::Pending
        });
        let moment = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                at.get().map_or(1.0, |at| {
                    (tick.get().saturating_sub(at).as_secs_f32() / 0.46).clamp(0.0, 1.0)
                })
            }
        };
        let ink = move || {
            if state() == ApproveStampStatus::Approved {
                c.get().status.green.fg
            } else {
                c.get().status.red.fg
            }
        };
        column()
            .named("approve-stamp")
            .padding(12.0)
            .radius(move || c.get().radius.md)
            .background(move || c.get().card)
            .border(1.0)
            .border_color(move || c.get().border)
            .translate_y(move || gui::style::Calc::px((1.0 - (moment() - 0.66).abs() * 8.0).max(0.0) * 3.0))
            .child(dynamic_view(
                move || p.with(|p| p.content.clone()),
                |child| child.as_ref().map(MicrointeractionContent::render),
            ))
            .child(show(
                move || state() != ApproveStampStatus::Pending,
                move || {
                    column()
                        .gap(2.0)
                        .align_self(move || match p.with(|p| p.align) {
                            ApproveStampAlign::Start => Align::Start,
                            ApproveStampAlign::Center => Align::Center,
                            ApproveStampAlign::End => Align::End,
                        })
                        .child(
                            div()
                                .position(Position::Relative)
                                .padding_x(10.0)
                                .padding_y(5.0)
                                .border(2.0)
                                .border_color(ink)
                                .radius(4.0)
                                .rotate(-7.0)
                                .opacity(move || (moment() * 4.0).min(1.0))
                                .scale(move || {
                                    if moment() < 0.64 {
                                        1.25 - 0.18 * moment()
                                    } else {
                                        1.0 + 0.08 * (1.0 - moment())
                                    }
                                })
                                .translate_y(move || {
                                    gui::style::Calc::px(-24.0 * (1.0 - (moment() / 0.64).min(1.0).powi(2)))
                                })
                                .child(
                                    text_bound(label)
                                        .text_color(ink)
                                        .font_weight(720)
                                        .role(Role::Status)
                                        .aria_live(gui::Live::Polite),
                                )
                                .child(
                                    crate::data::parts::canvas(move || {
                                        (0..13_u8)
                                            .map(|i| {
                                                let x = f32::from(i.wrapping_mul(37) % 71) + 5.0;
                                                let y = f32::from(i.wrapping_mul(19) % 22) + 4.0;
                                                gui::Path::circle(x, y, 0.65).fill(ink().opacity(0.18))
                                            })
                                            .collect()
                                    })
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(0.0)
                                    .width(90.0)
                                    .height(32.0)
                                    .inert(true)
                                    .aria_hidden(true),
                                ),
                        )
                        .child(note(move || p.with(|p| p.note.clone())))
                },
            ))
            .into_element()
    })
    .into_element()
}
