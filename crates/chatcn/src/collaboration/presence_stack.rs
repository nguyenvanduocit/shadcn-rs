//! Participants in a shared thread and their current activity.

use crate::agents::parts::Latest;
use crate::{motion, read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, div, text_bound};

/// A participant in a shared conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollabMember {
    /// Stable identity in the room.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether the participant is an agent.
    pub agent: bool,
    /// A decoded avatar photo supplied by the caller.
    pub avatar: Option<gui::ImageSource>,
    /// Provider mark for an agent.
    pub mark: Option<String>,
    /// Team role.
    pub role: Option<String>,
    /// Whether this participant is the viewer.
    pub you: bool,
}

// ImageSource compares the identity of its immutable pixel buffer.
impl Eq for CollabMember {}

impl CollabMember {
    /// Create a named human participant.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }
    setters!(agent: bool, avatar: Option<gui::ImageSource>, mark: Option<String>, role: Option<String>, you: bool);
}

pub(super) fn row(gap: f32) -> Div {
    div().display(Display::Flex).align_items(Align::Center).gap(gap)
}

pub(super) fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

pub(super) fn panel() -> Div {
    let c = use_chatcn();
    column(10.0)
        .padding(12.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .text_size(13.0)
}

pub(super) fn muted(words: impl Fn() -> String + 'static) -> gui::Text {
    let c = use_chatcn();
    text_bound(words).text_size(12.0).text_color(move || c.get().fg_muted)
}

pub(super) fn action(
    name: &'static str,
    words: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + 'static,
    click: impl Fn() + 'static,
) -> Element {
    let c = use_chatcn();
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .disabled(disabled)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.md)
        .on_click(move |_| click())
        .child(text_bound(words))
        .into_element()
}

pub(super) fn avatar(member: impl Fn() -> CollabMember + Clone + 'static, side: f32) -> Div {
    avatar_bound(member, move || side)
}

#[derive(Clone, Debug, PartialEq)]
struct AvatarPhoto(Option<gui::ImageSource>);
impl Eq for AvatarPhoto {}

fn avatar_bound(member: impl Fn() -> CollabMember + Clone + 'static, side: impl Fn() -> f32 + Copy + 'static) -> Div {
    let c = use_chatcn();
    let shape = member.clone();
    let font = member.clone();
    let photo = member.clone();
    row(0.0)
        .size(side)
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .flex_shrink(0.0)
        .justify_content(Justify::Center)
        .aria_hidden(true)
        .radius(move || {
            if shape().agent {
                c.get().radius.md.min(side() / 3.0)
            } else {
                side() / 2.0
            }
        })
        .background(move || c.get().fill_active)
        .text_color(move || c.get().fg_muted)
        .font_family(move || {
            if font().agent {
                c.mono()
            } else {
                c.shadcn().font(shadcn::design::FontRole::Sans)
            }
        })
        .text_size(move || side() * 0.42)
        .font_weight(500)
        .child(text_bound(move || {
            let m = member();
            m.mark.filter(|_| m.agent).unwrap_or_else(|| {
                m.name
                    .split_whitespace()
                    .take(2)
                    .filter_map(|s| s.chars().next())
                    .flat_map(char::to_uppercase)
                    .collect()
            })
        }))
        .child(dynamic_view(
            move || {
                let m = photo();
                AvatarPhoto(if m.agent && m.mark.is_some() { None } else { m.avatar })
            },
            move |photo| {
                photo.0.clone().map(|image| {
                    gui::image(image)
                        .position(Position::Absolute)
                        .inset(0.0)
                        .size(pct(100.0))
                        .aria_hidden(true)
                })
            },
        ))
}

pub(super) fn rise(seconds: f32, distance: f32) -> Animation {
    let from = gui::motion::Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(Calc::px(distance)))
    };
    Animation::new(vec![gui::motion::Keyframe::new(0.0, from)], seconds, motion::EASE_OUT)
}

pub(super) fn names(items: &[String], locale: &str) -> String {
    let and = match locale.split(['-', '_']).next() {
        Some("es") => " y ",
        Some("fr") => " et ",
        Some("de") => " und ",
        _ => " and ",
    };
    match items.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{}{and}{last}", rest.join(", ")),
        None => String::new(),
    }
}

pub(super) fn windowed<T: Clone + PartialEq + Default + 'static>(
    items: Computed<Vec<T>>,
    key: impl Fn(&T) -> &str + Copy + 'static,
    estimate: f32,
    height: f32,
    render: impl Fn(Computed<T>) -> Div + 'static,
) -> Element {
    windowed_with(&ListState::new(estimate), items, key, height, render)
}

pub(super) fn windowed_with<T: Clone + Default + PartialEq + 'static>(
    list: &ListState,
    items: Computed<Vec<T>>,
    key: impl Fn(&T) -> &str + Copy + 'static,
    height: f32,
    render: impl Fn(Computed<T>) -> Div + 'static,
) -> Element {
    list.fit_rows(Some(height));
    let indices = Computed::new(move || {
        items.with(|rows| {
            rows.iter()
                .enumerate()
                .map(|(i, entry)| (key(entry).to_owned(), i))
                .collect::<std::collections::HashMap<_, _>>()
        })
    });
    virtual_each(
        list,
        move || items.with(|v| u64::try_from(v.len()).unwrap_or(u64::MAX)),
        move |i| {
            items.with(|v| {
                usize::try_from(i)
                    .ok()
                    .and_then(|i| v.get(i))
                    .map_or(0, |x| gui::key_of(key(x)))
            })
        },
        move |row| {
            let id = items
                .with_untracked(|v| {
                    usize::try_from(row.index_untracked())
                        .ok()
                        .and_then(|i| v.get(i))
                        .map(|x| key(x).to_owned())
                })
                .unwrap_or_default();
            render(Computed::new(move || {
                let at = indices.with(|map| map.get(&id).copied());
                items.with(|v| at.and_then(|i| v.get(i)).cloned().unwrap_or_default())
            }))
        },
    )
    .into_element()
}

pub(super) fn editor(
    field: gui::TextField,
    name: &'static str,
    label: impl Fn() -> String + Clone + 'static,
    disabled: impl Fn() -> bool + Clone + 'static,
    submit: impl Fn() + Clone + 'static,
) -> Element {
    shadcn::textarea()
        .field(field)
        .named(name)
        .placeholder(label.clone())
        .disabled(disabled.clone())
        .map(move |input| {
            let label = label.clone();
            let disabled = disabled.clone();
            let submit = submit.clone();
            input.aria_label(move || Some(label())).on_key_down(move |ev| {
                if !disabled()
                    && ev.is(gui::NamedKey::Enter)
                    && !ev.modifiers.shift
                    && !ev.modifiers.alt
                    && !ev.modifiers.primary()
                    && !field.edit.with_untracked(|e| e.preedit().is_some())
                {
                    submit();
                    true
                } else {
                    false
                }
            })
        })
        .into_element()
}

pub(super) fn list_skeleton(rows: usize) -> Div {
    column(8.0)
        .role(Role::Status)
        .aria_busy(true)
        .child(shadcn::skeleton().height(12.0).width(90.0))
        .children((0..rows).map(|_| {
            row(8.0).child(shadcn::skeleton().size(24.0).radius(12.0)).child(
                column(5.0)
                    .child(shadcn::skeleton().height(10.0).width(110.0))
                    .child(shadcn::skeleton().height(10.0).width(186.0)),
            )
        }))
}

/// Presence state, ordered by the urgency of the badge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresenceState {
    /// Waiting for a person.
    Waiting,
    /// An agent is working.
    Working,
    /// Participating.
    #[default]
    Here,
    /// Still connected.
    Idle,
    /// Temporarily away.
    Away,
    /// Disconnected.
    Offline,
}

impl PresenceState {
    pub(super) fn shape(self) -> &'static str {
        match self {
            Self::Waiting => "◆",
            Self::Working => "◔",
            Self::Here => "●",
            Self::Idle => "○",
            Self::Away | Self::Offline => "",
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Waiting => 0,
            Self::Working => 1,
            Self::Here => 2,
            Self::Idle => 3,
            Self::Away => 4,
            Self::Offline => 5,
        }
    }
}

/// A member and their state in the thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceMember {
    /// Participant.
    pub member: CollabMember,
    /// Current presence.
    pub state: PresenceState,
    /// Current activity.
    pub activity: Option<String>,
    /// Formatted elapsed time.
    pub since: Option<String>,
}

/// Stack translations.
#[derive(Clone, Debug, PartialEq)]
pub struct PresenceStackLabels {
    /// Title of the list.
    pub title: String,
    /// Tag for agents.
    pub agent: String,
    /// Tag for the viewer.
    pub you: String,
    /// State descriptions in urgency order.
    pub states: [String; 6],
    /// Count formatter for the button.
    pub count: gui::Derive<usize, String>,
    /// Count formatter for the summary.
    pub here: gui::Derive<usize, String>,
    /// Format the working member names.
    pub working: gui::Derive<String, String>,
}
impl Default for PresenceStackLabels {
    fn default() -> Self {
        Self {
            title: "In this thread".into(),
            agent: "agent".into(),
            you: "(you)".into(),
            states: ["Needs you", "Working", "Here", "Idle", "Away", "Offline"].map(str::to_owned),
            count: gui::Derive::new(|n| format!("{n} in this thread")),
            here: gui::Derive::new(|n| format!("{n} here")),
            working: gui::Derive::new(|s| format!("{s} working")),
        }
    }
}

/// Configuration for the stack and standalone list.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PresenceStackProps {
    /// Participants.
    pub members: Vec<PresenceMember>,
    /// Avatar limit.
    pub max: usize,
    /// Avatar size.
    pub size: PresenceStackSize,
    /// Display the summary.
    pub summary: bool,
    /// Selection action.
    pub on_member_select: Option<Callback<PresenceMember>>,
    /// Accessible selection verb.
    pub select_label: String,
    /// Controlled popover open model.
    pub open: Option<gui::Model<bool>>,
    /// Initial open state.
    pub default_open: bool,
    /// Open change callback.
    pub on_open_change: Option<Callback<bool>>,
    /// Loading state.
    pub loading: bool,
    /// Name joining locale.
    pub locale: String,
    /// Display strings.
    pub labels: PresenceStackLabels,
}
/// Available avatar sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresenceStackSize {
    /// 24 pixels.
    Small,
    /// 28 pixels.
    #[default]
    Medium,
    /// 32 pixels.
    Large,
}
impl PresenceStackSize {
    fn px(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Medium => 28.0,
            Self::Large => 32.0,
        }
    }
}
impl Default for PresenceStackProps {
    fn default() -> Self {
        Self {
            members: Vec::new(),
            max: 4,
            size: PresenceStackSize::Medium,
            summary: true,
            on_member_select: None,
            select_label: "Follow".into(),
            open: None,
            default_open: false,
            on_open_change: None,
            loading: false,
            locale: "en".into(),
            labels: PresenceStackLabels::default(),
        }
    }
}
impl PresenceStackProps {
    setters!(members: Vec<PresenceMember>, max: usize, size: PresenceStackSize, summary: bool,
        select_label: String, open: Option<gui::Model<bool>>, default_open: bool, loading: bool,
        locale: String, labels: PresenceStackLabels);
    /// Act on a member chosen in the list.
    pub fn on_member_select(mut self, f: impl Fn(PresenceMember) + 'static) -> Self {
        self.on_member_select = Some(Callback::new(f));
        self
    }
    /// Observe the popover's open state.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }
}

fn sorted(p: &PresenceStackProps) -> Vec<PresenceMember> {
    let mut members = p.members.clone();
    members.sort_by_key(|m| m.state);
    members
}

fn summary(p: &PresenceStackProps) -> (String, String) {
    let here = p.members.iter().filter(|m| m.state < PresenceState::Away).count();
    let working: Vec<_> = p
        .members
        .iter()
        .filter(|m| m.state == PresenceState::Working)
        .map(|m| m.member.name.clone())
        .collect();
    (
        p.labels.here.call(here),
        if working.is_empty() {
            String::new()
        } else {
            format!(", {}", p.labels.working.call(names(&working, &p.locale)))
        },
    )
}

fn list(data: Computed<PresenceStackProps>, latest: Latest<PresenceStackProps>) -> Div {
    let members = Computed::new(move || data.with(|p| if p.loading { Vec::new() } else { sorted(p) }));
    column(6.0)
        .named("presence-list")
        .role(Role::List)
        .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
        .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(600))
        .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(16.0)))
        .child(windowed(
            members,
            |m| &m.member.id,
            44.0,
            280.0,
            move |m| {
                let words = move || {
                    m.with(|m| {
                        let p = data.get();
                        let tag = if m.member.agent {
                            format!(" · {}", p.labels.agent)
                        } else if m.member.you {
                            format!(" {}", p.labels.you)
                        } else {
                            String::new()
                        };
                        let state = p.labels.states.get(m.state.index()).map_or("", String::as_str);
                        format!(
                            "{}{tag} · {state} {}",
                            m.member.name,
                            m.since.as_deref().unwrap_or_default()
                        )
                    })
                };
                row(8.0)
                    .role(Role::ListItem)
                    .height(44.0)
                    .padding_x(4.0)
                    .named("presence-list-member")
                    .child(
                        row(0.0)
                            .position(Position::Relative)
                            .child(avatar(move || m.with(|m| m.member.clone()), 28.0).opacity(move || {
                                if m.with(|m| m.state >= PresenceState::Away) {
                                    0.45
                                } else {
                                    1.0
                                }
                            }))
                            .child(presence_badge(move || m.with(|m| m.state), true)),
                    )
                    .child(
                        column(2.0)
                            .flex_grow(1.0)
                            .child(text_bound(words))
                            .child(muted(move || {
                                m.with(|m| m.activity.clone().or(m.member.role.clone()).unwrap_or_default())
                            })),
                    )
                    .child(show(
                        move || data.with(|p| p.on_member_select.is_some()),
                        move || {
                            action(
                                "presence-list-select",
                                move || {
                                    data.with(|p| format!("{} {}", p.select_label, m.with(|m| m.member.name.clone())))
                                },
                                || false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_member_select.clone()) {
                                        cb.call(m.get());
                                    }
                                },
                            )
                        },
                    ))
            },
        ))
}

/// Display the participants without a popover.
pub fn presence_list<M>(props: impl IntoValue<PresenceStackProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        list(Computed::new(move || read(&props)), latest)
    })
    .into_element()
}

fn presence_badge(state: impl Fn() -> PresenceState + Copy + 'static, mark_here: bool) -> Div {
    let c = use_chatcn();
    row(0.0)
        .position(Position::Absolute)
        .bottom(-1.0)
        .right(-1.0)
        .aria_hidden(true)
        .child(show(
            move || state() == PresenceState::Working,
            move || shadcn::spinner().size(9.0).text_color(move || c.get().status.blue.fg),
        ))
        .child(show(
            move || {
                state() != PresenceState::Working
                    && state() < PresenceState::Away
                    && (mark_here || state() != PresenceState::Here)
            },
            move || {
                text_bound(move || state().shape().to_owned())
                    .text_size(9.0)
                    .radius(5.0)
                    .background(move || c.get().card)
                    .text_color(move || {
                        if state() == PresenceState::Waiting {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_muted
                        }
                    })
            },
        ))
}

/// Display the most urgent avatars and open the participant list.
pub fn presence_stack<M>(props: impl IntoValue<PresenceStackProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        // The popover owns the bind selected at mount; all displayed data follows the source.
        let initial = gui::untrack(|| read(&props));
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let interaction = gui::Interaction::new();
        let side = move || data.with(|p| p.size.px());
        let reduced = motion::reduced();
        let trigger = row(0.0)
            .named("presence-stack-trigger")
            .interaction(interaction)
            .disabled(move || data.with(|p| p.loading))
            .hit_slop(Edges::all(8.0))
            .aria_label(move || {
                Some(data.with(|p| {
                    let (here, work) = summary(p);
                    format!("{}. {here}{work}", p.labels.count.call(p.members.len()))
                }))
            })
            .child(each(
                move || {
                    data.with(|p| {
                        if p.loading {
                            Vec::new()
                        } else {
                            sorted(p).into_iter().take(p.max).collect::<Vec<_>>()
                        }
                    })
                },
                |m| m.member.id.clone(),
                move |item| {
                    row(0.0)
                        .position(Position::Relative)
                        .margin_left(move || if item.index() == 0 { 0.0 } else { -4.0 })
                        .translate_x(move || {
                            let spread = if !reduced && (interaction.hovered() || interaction.focused()) {
                                f32::from(u16::try_from(item.index()).unwrap_or(u16::MAX)) * 3.0
                            } else {
                                0.0
                            };
                            Calc::px(spread)
                        })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(200.0)
                        .ease(motion::EASE_OUT)
                        .animation(motion::enter(0.2))
                        .opacity(move || {
                            if item.with_item(|m| m.state >= PresenceState::Away) {
                                0.45
                            } else {
                                1.0
                            }
                        })
                        .child(avatar_bound(move || item.with_item(|m| m.member.clone()), side))
                        .child(presence_badge(move || item.with_item(|m| m.state), false))
                },
            ))
            .child(show(
                move || data.with(|p| !p.loading && p.members.len() > p.max),
                move || {
                    row(0.0)
                        .padding_x(5.0)
                        .height(move || data.with(|p| p.size.px()))
                        .radius(20.0)
                        .background(move || c.get().fill_active)
                        .child(muted(move || {
                            data.with(|p| format!("+{}", p.members.len().saturating_sub(p.max)))
                        }))
                },
            ));
        let pop = crate::primitives::popover::popover(trigger, move |p| p.width(320.0).child(list(data, latest)))
            .default_open(initial.default_open)
            .on_open_change(move |open| {
                if let Some(cb) = latest.now(|p| p.on_open_change.clone()) {
                    cb.call(open);
                }
            });
        let pop = if let Some(open) = initial.open {
            pop.open(open)
        } else {
            pop
        };
        row(6.0)
            .named("presence-stack")
            .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(16.0)))
            .child(pop)
            .child(show(
                move || data.with(|p| p.summary && !p.loading),
                move || {
                    row(0.0)
                        .child(muted(move || data.with(|p| summary(p).0)).nowrap(true).flex_shrink(0.0))
                        .child(muted(move || data.with(|p| summary(p).1)).truncate(true))
                },
            ))
    })
    .into_element()
}
