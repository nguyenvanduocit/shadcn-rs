//! Keep a document viewport aligned with a participant's published anchor.

use super::presence_stack::{CollabMember, PresenceState, action, avatar, column, muted, panel, row, windowed};
use crate::{motion, read};
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Div, Element, NamedKey, Role, ScrollHandle, Signal, div};
use std::collections::BTreeMap;

/// A teammate's published location.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FollowMember {
    /// Participant.
    pub member: CollabMember,
    /// Availability.
    pub presence: PresenceState,
    /// Human-readable location.
    pub location: Option<String>,
    /// Anchor identifier shared with the viewport.
    pub anchor: Option<String>,
}
/// Why a following selection changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowReason {
    /// Viewer followed a participant.
    Picked,
    /// Viewer chose to stop or pressed Escape.
    Stopped,
    /// Viewer interacted with the document.
    Interacted,
    /// The participant left.
    Left,
}
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowModeLabels {
    /// Text for follow.
    pub follow: String,
    /// Text for following.
    pub following: String,
    /// Text for viewing.
    pub viewing: String,
    /// Text for stop.
    pub stop: String,
    /// Text for took over.
    pub took_over: String,
    /// Text for left.
    pub left: String,
    /// Text for again.
    pub again: String,
    /// Text for agent.
    pub agent: String,
    /// Text for nobody.
    pub nobody: String,
    /// Text for view.
    pub view: String,
}
impl Default for FollowModeLabels {
    fn default() -> Self {
        Self {
            follow: "Follow".into(),
            following: "Following".into(),
            viewing: "Viewing".into(),
            stop: "Stop following".into(),
            took_over: "You took over".into(),
            left: "left the view".into(),
            again: "Follow again".into(),
            agent: "agent".into(),
            nobody: "Nobody to follow".into(),
            view: "Shared document".into(),
        }
    }
}
/// Configures FollowMode.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct FollowModeProps {
    /// The members setting.
    pub members: Vec<FollowMember>,
    /// The following setting.
    pub following: Bind<Option<String>>,
    /// The on following change setting.
    pub on_following_change: Option<Callback<(Option<String>, FollowReason)>>,
    /// The anchors setting.
    pub anchors: BTreeMap<String, f32>,
    /// The height setting.
    pub height: f32,
    /// The break on interact setting.
    pub break_on_interact: bool,
    /// The viewport name setting.
    pub viewport_name: Option<&'static str>,
    /// Localized wording.
    pub labels: FollowModeLabels,
}
impl Default for FollowModeProps {
    fn default() -> Self {
        Self {
            members: Default::default(),
            following: Default::default(),
            on_following_change: Default::default(),
            anchors: Default::default(),
            height: 360.0,
            break_on_interact: true,
            viewport_name: Default::default(),
            labels: FollowModeLabels::default(),
        }
    }
}
impl FollowModeProps {
    setters!(members: Vec<FollowMember>, following: Bind<Option<String>>, on_following_change: Option<Callback<(Option<String>, FollowReason)>>, anchors: BTreeMap<String, f32>, height: f32, break_on_interact: bool, viewport_name: Option<&'static str>, labels: FollowModeLabels);
}

impl FollowModeProps {
    /// Follow this participant at mount.
    pub fn default_following(self, id: Option<String>) -> Self {
        self.following(Bind::default_value(id))
    }
}

/// Avatars in the margin of an anchor. The caller positions this next to its document block.
pub fn follow_marker<M>(members: impl IntoValue<Vec<FollowMember>, M>, anchor: impl Into<String>) -> Div {
    let members = members.into_value();
    let anchor = anchor.into();
    row(4.0).named("follow-marker").child(each(
        move || {
            read(&members)
                .into_iter()
                .filter(|m| m.anchor.as_deref() == Some(anchor.as_str()))
                .take(5)
                .collect::<Vec<_>>()
        },
        |m| m.member.id.clone(),
        move |m| {
            row(4.0)
                .child(avatar(move || m.with_item(|m| m.member.clone()), 16.0))
                .child(muted(move || m.with_item(|m| m.member.name.clone())))
        },
    ))
}

/// Wrap a shared view and scroll to offsets published in the caller's anchor map.
pub fn follow_mode<M>(props: impl IntoValue<FollowModeProps, M>, children: impl IntoElement) -> Element {
    follow_mode_sections(props, [children])
}

/// Give a direct section of the shared view an anchor used by teammates.
pub fn follow_anchor(id: &str, content: impl IntoElement) -> Div {
    div().key(gui::key_of(id)).child(content)
}

/// Wrap document sections. A section produced by [`follow_anchor`] is measured by the viewport.
pub fn follow_mode_sections<M, E: IntoElement>(
    props: impl IntoValue<FollowModeProps, M>,
    sections: impl IntoIterator<Item = E>,
) -> Element {
    let props = props.into_value();
    let sections: Vec<_> = sections.into_iter().map(IntoElement::into_element).collect();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let current = use_model(initial.following);
        let scroller = ScrollHandle::new();
        let measured = Signal::new(std::collections::HashMap::<gui::ElementKey, f32>::new());
        let notice = Signal::new(None::<(FollowReason, String, String)>);
        let members = Computed::new(move || {
            data.with(|p| {
                p.members
                    .iter()
                    .filter(|p| !p.member.you && p.presence != PresenceState::Offline)
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let followed = Computed::new(move || {
            let id = current.get().flatten();
            members.with(|m| m.iter().find(|m| Some(&m.member.id) == id.as_ref()).cloned())
        });
        let change = move |new: Option<String>, reason| {
            if new == current.get_untracked().flatten() {
                return;
            }
            let previous = current.get_untracked().flatten();
            if reason == FollowReason::Interacted
                && let Some(m) = followed.get_untracked()
            {
                notice.set(Some((reason, m.member.id, m.member.name)));
            } else if reason == FollowReason::Left
                && let Some(id) = previous
            {
                let name = notice.with_untracked(|n| {
                    n.as_ref()
                        .filter(|(_, previous, _)| previous == &id)
                        .map_or_else(|| id.clone(), |(_, _, label)| label.clone())
                });
                notice.set(Some((reason, id, name)));
            } else {
                notice.set(None);
            }
            if new.is_none() {
                scroller.scroll_to(scroller.offset());
            }
            current.set(new.clone());
            if let Some(cb) = latest.now(|p| p.on_following_change.clone()) {
                cb.call((new, reason));
            }
        };
        let offset = move || {
            followed.with(|m| {
                m.as_ref()
                    .and_then(|m| m.anchor.as_ref())
                    .and_then(|id| {
                        data.with(|p| p.anchors.get(id).copied())
                            .or_else(|| measured.with(|positions| positions.get(&gui::key_of(id)).copied()))
                    })
                    .filter(|y| y.is_finite())
                    .map(|y| y.max(0.0))
            })
        };
        let scroll_to = move |where_to: Option<f32>| {
            if let Some(y) = where_to {
                if motion::reduced() {
                    scroller.scroll_to((0.0, y));
                } else {
                    scroller.glide_to((0.0, y));
                }
            }
        };
        scroller.on_layout(move |layout| {
            measured.set(
                layout
                    .children
                    .iter()
                    .filter_map(|child| {
                        let key = child.key?;
                        let top = child.bounds.y - layout.padding.top;
                        Some((key, top))
                    })
                    .collect(),
            );
            false
        });
        let _anchor = gui::watch(offset, move |&where_to, _| scroll_to(where_to));
        gui::on_mounted(move || {
            if current.get_untracked().flatten().is_some() && followed.with_untracked(Option::is_none) {
                change(None, FollowReason::Left);
            } else {
                scroll_to(gui::untrack(offset));
            }
        });
        let _departures = gui::watch(
            move || (current.get().flatten(), followed.get()),
            move |(id, member), (_, previous)| {
                if id.is_some() && member.is_none() {
                    if let Some(m) = previous {
                        notice.set(Some((FollowReason::Left, m.member.id.clone(), m.member.name.clone())));
                    }
                    change(None, FollowReason::Left);
                }
            },
        );
        let take_over = move || {
            if data.with_untracked(|p| p.break_on_interact) {
                change(None, FollowReason::Interacted);
            }
        };
        let c = crate::use_chatcn();
        panel()
            .named("follow-mode")
            .on_key_down(move |key| {
                if key.is(NamedKey::Escape) && current.get_untracked().flatten().is_some() {
                    change(None, FollowReason::Stopped);
                    true
                } else {
                    false
                }
            })
            .child(
                column(5.0)
                    .role(Role::Toolbar)
                    .aria_label(move || Some(data.with(|p| p.labels.follow.clone())))
                    .child(show(
                        move || followed.with(Option::is_some),
                        move || {
                            row(8.0)
                                .role(Role::Status)
                                .child(
                                    muted(move || {
                                        followed.with(|m| {
                                            m.as_ref().map_or(String::new(), |m| {
                                                data.with(|p| {
                                                    let location = m.location.as_ref().map_or(String::new(), |what| {
                                                        format!(" · {} {what}", p.labels.viewing)
                                                    });
                                                    format!("{} {}{location}", p.labels.following, m.member.name)
                                                })
                                            })
                                        })
                                    })
                                    .flex_grow(1.0)
                                    .truncate(true),
                                )
                                .child(action(
                                    "follow-mode-stop",
                                    move || data.with(|p| p.labels.stop.clone()),
                                    || false,
                                    move || change(None, FollowReason::Stopped),
                                ))
                        },
                    ))
                    .child(show(
                        move || followed.with(Option::is_none),
                        move || {
                            column(5.0)
                                .child(show(
                                    move || notice.with(Option::is_some),
                                    move || {
                                        row(6.0)
                                            .role(Role::Status)
                                            .child(muted(move || {
                                                notice.with(|entry| match entry {
                                                    Some((FollowReason::Left, _, name)) => {
                                                        data.with(|p| format!("{name} {}", p.labels.left))
                                                    }
                                                    Some(_) => data.with(|p| p.labels.took_over.clone()),
                                                    None => String::new(),
                                                })
                                            }))
                                            .child(show(
                                                move || {
                                                    notice.with(|n| matches!(n, Some((FollowReason::Interacted, _, _))))
                                                },
                                                move || {
                                                    action(
                                                        "follow-mode-again",
                                                        move || data.with(|p| p.labels.again.clone()),
                                                        move || {
                                                            !notice.with(|n| {
                                                                n.as_ref().is_some_and(|(_, id, _)| {
                                                                    members
                                                                        .with(|m| m.iter().any(|m| &m.member.id == id))
                                                                })
                                                            })
                                                        },
                                                        move || {
                                                            if let Some((_, id, _)) = notice.get_untracked() {
                                                                change(Some(id), FollowReason::Picked);
                                                            }
                                                        },
                                                    )
                                                },
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || members.with(Vec::is_empty),
                                    move || muted(move || data.with(|p| p.labels.nobody.clone())),
                                ))
                                .child(windowed(
                                    members,
                                    |m| &m.member.id,
                                    36.0,
                                    108.0,
                                    move |m| {
                                        row(6.0)
                                            .child(avatar(move || m.with(|m| m.member.clone()), 20.0))
                                            .child(action(
                                                "follow-mode-pick",
                                                move || {
                                                    m.with(|m| {
                                                        data.with(|p| {
                                                            let tag = if m.member.agent {
                                                                format!(" · {}", p.labels.agent)
                                                            } else {
                                                                String::new()
                                                            };
                                                            format!("{} {}{tag}", p.labels.follow, m.member.name)
                                                        })
                                                    })
                                                },
                                                || false,
                                                move || {
                                                    change(Some(m.with(|m| m.member.id.clone())), FollowReason::Picked)
                                                },
                                            ))
                                    },
                                ))
                        },
                    )),
            )
            .child(
                div()
                    .named(initial.viewport_name.unwrap_or("follow-mode-view"))
                    .role(Role::ScrollView)
                    .aria_label(move || Some(data.with(|p| p.labels.view.clone())))
                    .focusable()
                    .track_scroll(&scroller)
                    .overflow(Overflow::Scroll)
                    .height(move || data.with(|p| p.height))
                    .padding(10.0)
                    .border(1.0)
                    .border_color(move || {
                        if followed.with(Option::is_some) {
                            c.get().accent
                        } else {
                            c.get().border
                        }
                    })
                    .on_wheel(move |_| {
                        take_over();
                        false
                    })
                    .on_mouse_down(move |_| take_over())
                    .on_key_down(move |e| {
                        if e.text.is_some()
                            || [
                                NamedKey::ArrowUp,
                                NamedKey::ArrowDown,
                                NamedKey::PageUp,
                                NamedKey::PageDown,
                                NamedKey::Home,
                                NamedKey::End,
                            ]
                            .into_iter()
                            .any(|k| e.is(k))
                        {
                            take_over();
                        }
                        false
                    })
                    .children(sections),
            )
    })
    .into_element()
}
