//! Agent card: who an agent is. Its name and a neutral monogram (so agents stay apart without colour), what it does
//! (clamped to three lines), the model behind it, the tools it may call (chips, then "+3" with the rest in a
//! tooltip whose button names every hidden tool) and what it is doing now, always as a word beside its glyph.
//!
//! The card is a group labelled by the agent's name; model and tools are a definition list. Only the spinner on a
//! running agent moves.

use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Element, Icon, Role, div, icon, text, text_bound};

use crate::planning::glyphs;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What an agent is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentStatus {
    /// Ready, not working.
    #[default]
    Idle,
    /// Working.
    Running,
    /// Waiting for the user.
    Waiting,
    /// Finished its last task.
    Done,
    /// Its last task failed.
    Failed,
    /// Not reachable.
    Offline,
}

impl AgentStatus {
    /// Every status.
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Running,
        Self::Waiting,
        Self::Done,
        Self::Failed,
        Self::Offline,
    ];

    /// The word beside the glyph.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Offline => "Offline",
        }
    }
}

/// A card for a grid, or a row for rosters and pickers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AgentCardVariant {
    /// The card.
    #[default]
    Card,
    /// One row.
    Row,
}

/// What an agent card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentCardProps {
    /// The name; its first letter is the monogram.
    pub name: String,
    /// What it does; clamped to three lines.
    pub description: Option<String>,
    /// The model, set in mono.
    pub model: Option<String>,
    /// The tools it may call.
    pub tools: Vec<String>,
    /// How many tool chips show before "+n".
    pub max_tools: usize,
    /// What it is doing.
    pub status: AgentStatus,
    /// Card or row.
    pub variant: AgentCardVariant,
}

impl Default for AgentCardProps {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: None,
            model: None,
            tools: Vec::new(),
            max_tools: 4,
            status: AgentStatus::Idle,
            variant: AgentCardVariant::Card,
        }
    }
}

impl AgentCardProps {
    setters!(
        name: String,
        description: Option<String>,
        model: Option<String>,
        tools: Vec<String>,
        max_tools: usize,
        status: AgentStatus,
        variant: AgentCardVariant,
    );

    /// An agent named `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The monogram: the name's first letter, upper case.
    #[must_use]
    pub fn monogram(&self) -> String {
        self.name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default()
    }

    /// The chips shown and the tools hidden behind "+n".
    #[must_use]
    pub fn split_tools(&self) -> (Vec<String>, Vec<String>) {
        let at = self.max_tools.min(self.tools.len());
        let (shown, rest) = self.tools.split_at(at);
        (shown.to_vec(), rest.to_vec())
    }
}

/// An agent card being built: your own mark instead of the monogram, and actions.
#[must_use]
pub struct AgentCard {
    props: Value<AgentCardProps>,
    avatar: Option<Element>,
    actions: Vec<Element>,
}

/// An agent card showing `props` (a value, or a closure).
pub fn agent_card<M>(props: impl IntoValue<AgentCardProps, M>) -> AgentCard {
    AgentCard {
        props: props.into_value(),
        avatar: None,
        actions: Vec::new(),
    }
}

impl AgentCard {
    /// Your own mark in place of the monogram.
    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        self.avatar = Some(avatar.into_element());
        self
    }

    /// A button in the footer (or at the row's end).
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_element());
        self
    }
}

impl IntoElement for AgentCard {
    fn into_element(self) -> Element {
        let Self { props, avatar, actions } = self;
        let c = use_chatcn();
        let data = std::rc::Rc::new(props);
        let read = move || crate::read(&data);
        let name = read.clone();
        div()
            .named("agent-card")
            .role(Role::Group)
            .aria_label(move || Some(name().name))
            .child(dynamic_view(
                {
                    let read = read.clone();
                    move || read().variant
                },
                move |v| match v {
                    AgentCardVariant::Card => card(c, read.clone(), avatar.clone(), actions.clone()),
                    AgentCardVariant::Row => row(c, read.clone(), avatar.clone(), actions.clone()),
                },
            ))
            .into_element()
    }
}

/// The monogram, or the caller's mark.
fn mark(c: ChatcnHandle, read: impl Fn() -> AgentCardProps + 'static, avatar: Option<Element>, side: f32) -> Div {
    let base = div()
        .named("agent-monogram")
        .aria_hidden(true)
        .size(side)
        .flex_shrink(0.0)
        .radius(side / 2.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center);
    match avatar {
        Some(a) => base.overflow(Overflow::Hidden).child(a),
        None => base
            .background(move || c.get().fill)
            .border(1.0)
            .border_color(move || c.get().border)
            .text_size(if side > 28.0 { 13.0 } else { 11.0 })
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .child(text_bound(move || read().monogram())),
    }
}

/// The status: its glyph and its word.
fn status(c: ChatcnHandle, read: impl Fn() -> AgentCardProps + Clone + 'static) -> Div {
    let (glyph_of, word, tint) = (read.clone(), read.clone(), read);
    div()
        .named("agent-status")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .flex_shrink(0.0)
        .text_size(12.0)
        .text_color(move || {
            let t = c.get();
            match tint().status {
                AgentStatus::Running | AgentStatus::Waiting => t.fg,
                AgentStatus::Failed => t.status.red.fg,
                _ => t.fg_subtle,
            }
        })
        .child(
            div()
                .aria_hidden(true)
                .size(14.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .icon_size(14.0)
                .child(dynamic_view(move || glyph_of().status, move |s| status_glyph(c, *s))),
        )
        .child(text_bound(move || word().status.label().to_owned()).named("agent-status-label"))
}

fn status_glyph(c: ChatcnHandle, s: AgentStatus) -> Element {
    match s {
        AgentStatus::Idle => div()
            .named("agent-status-idle")
            .size(8.0)
            .radius(4.0)
            .border(1.5)
            .border_color(move || c.get().border_strong)
            .into_element(),
        AgentStatus::Running => div()
            .named("agent-status-spinner")
            .text_color(move || c.get().status.blue.fg)
            .child(shadcn::spinner().size(14.0))
            .into_element(),
        AgentStatus::Waiting => icon(crate::icons::hand())
            .text_color(move || c.get().status.amber.fg)
            .into_element(),
        AgentStatus::Done => icon(Icon::CircleCheck)
            .text_color(move || c.get().status.green.fg)
            .into_element(),
        AgentStatus::Failed => icon(Icon::CircleX).into_element(),
        AgentStatus::Offline => div()
            .size(8.0)
            .radius(4.0)
            .background(move || c.get().fg_faint)
            .into_element(),
    }
}

/// A term of the definition list: its glyph and word.
fn term(c: ChatcnHandle, glyph: Icon, word: &'static str) -> Div {
    div()
        .role(Role::Term)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(20.0)
        .icon_size(13.0)
        .text_color(move || c.get().fg_subtle)
        .child(icon(glyph))
        .child(text(word))
}

/// The tool chips and the "+n" button whose tooltip and name list the rest.
fn tools(c: ChatcnHandle, read: impl Fn() -> AgentCardProps + Clone + 'static) -> Div {
    let (shown, hidden) = (read.clone(), read);
    let chip = move |label: String| {
        div()
            .named("agent-tool")
            .role(Role::ListItem)
            .height(20.0)
            .padding_x(6.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || c.get().radius.xs)
            .background(move || c.get().fill)
            .font_family(move || c.mono())
            .text_size(12.0)
            .text_color(move || c.get().fg_muted)
            .child(text(label))
    };
    let rest = move || hidden().split_tools().1;
    let rest_label = rest.clone();
    let rest_tip = rest.clone();
    let more = rest.clone();
    div()
        .named("agent-tools")
        .role(Role::List)
        .aria_label("Tools".to_owned())
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(4.0)
        .min_width(0.0)
        .child(each(
            move || shown().split_tools().0,
            String::clone,
            move |row| chip(row.item_untracked()),
        ))
        .child(show(
            move || !more().is_empty(),
            move || {
                let (rest_label, rest_tip, rest) = (rest_label.clone(), rest_tip.clone(), rest.clone());
                let i = Interaction::new();
                let trigger = div()
                    .named("agent-tools-more")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(move || {
                        let r = rest_label();
                        let n = r.len();
                        Some(format!(
                            "Show {n} more {}: {}",
                            if n == 1 { "tool" } else { "tools" },
                            r.join(", ")
                        ))
                    })
                    .height(20.0)
                    .padding_x(6.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.xs)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                    .child(text_bound(move || format!("+{}", rest().len())));
                shadcn::tooltip(
                    trigger,
                    text_bound(move || rest_tip().join(", "))
                        .named("agent-tools-rest")
                        .font_family(move || c.mono())
                        .text_size(12.0),
                )
            },
        ))
}

/// The card: mark, name and status, description, model and tools, actions.
fn card(
    c: ChatcnHandle,
    read: impl Fn() -> AgentCardProps + Clone + 'static,
    avatar: Option<Element>,
    actions: Vec<Element>,
) -> Div {
    let (name, desc, has_desc, model, has_model, has_tools) = (
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
        read.clone(),
    );
    let has_actions = !actions.is_empty();
    div()
        .named("agent-card-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .min_width(0.0)
        .text_size(14.0)
        .text_color(move || c.get().fg)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(12.0)
                .min_width(0.0)
                .child(mark(c, read.clone(), avatar, 32.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .min_height(20.0)
                                .child(
                                    text_bound(move || name().name)
                                        .named("agent-name")
                                        .font_weight(500)
                                        .truncate(true)
                                        .min_width(0.0)
                                        .flex_grow(1.0),
                                )
                                .child(status(c, read.clone())),
                        )
                        .child(show(
                            move || has_desc().description.is_some(),
                            move || {
                                let desc = desc.clone();
                                text_bound(move || desc().description.unwrap_or_default())
                                    .named("agent-description")
                                    .text_size(13.0)
                                    .line_clamp(3)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )),
                ),
        )
        .child(
            div()
                .named("agent-details")
                .role(Role::DescriptionList)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding_left(44.0)
                .text_size(13.0)
                .child(show(
                    move || has_model().model.is_some(),
                    move || {
                        let model = model.clone();
                        div()
                            .display(Display::Flex)
                            .gap(12.0)
                            .child(term(c, glyphs::cpu(), "Model").width(56.0))
                            .child(
                                text_bound(move || model().model.unwrap_or_default())
                                    .named("agent-model")
                                    .role(Role::Definition)
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .truncate(true)
                                    .min_width(0.0),
                            )
                    },
                ))
                .child(show(
                    move || !has_tools().tools.is_empty(),
                    move || {
                        let read = read.clone();
                        div()
                            .display(Display::Flex)
                            .gap(12.0)
                            .child(term(c, crate::icons::wrench(), "Tools").width(56.0))
                            .child(
                                div()
                                    .role(Role::Definition)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .child(tools(c, read)),
                            )
                    },
                )),
        )
        .when(has_actions, |d| {
            d.child(
                div()
                    .named("agent-actions")
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .gap(6.0)
                    .padding_left(44.0)
                    .children(actions),
            )
        })
}

/// The row: mark, name, model, status, actions.
fn row(
    c: ChatcnHandle,
    read: impl Fn() -> AgentCardProps + Clone + 'static,
    avatar: Option<Element>,
    actions: Vec<Element>,
) -> Div {
    let (name, model) = (read.clone(), read.clone());
    div()
        .named("agent-card-row")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(44.0)
        .padding_x(10.0)
        .padding_y(6.0)
        .min_width(0.0)
        .text_size(14.0)
        .text_color(move || c.get().fg)
        .radius(move || c.get().radius.md)
        .child(mark(c, read.clone(), avatar, 24.0))
        .child(
            text_bound(move || name().name)
                .named("agent-name")
                .font_weight(500)
                .nowrap(true)
                .flex_shrink(0.0),
        )
        .child(
            text_bound(move || model().model.unwrap_or_default())
                .named("agent-model")
                .font_family(move || c.mono())
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .truncate(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(status(c, read))
        .children(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_past_the_cap_go_behind_a_count() {
        let p = AgentCardProps::new("coding agent").tools(["a", "b", "c", "d", "e", "f"].map(str::to_owned).to_vec());
        let (shown, rest) = p.split_tools();
        assert_eq!(shown.len(), 4);
        assert_eq!(rest, ["e", "f"]);
        assert_eq!(p.monogram(), "C");
    }
}
