//! Persona picker (Pro): choose which agent answers, from the composer. A To line above the text names the agent and
//! its model in words; typing `@` at the start of a word opens the agents inline (the mention menu), filtered as you
//! type by name and then by role; Enter or Tab picks, and the mention leaves the text. The toolbar button opens the
//! same list as a picker with search beside a detail pane: what the agent is for, its model and its tools, the ones
//! that wait for approval marked "Asks first". Picking another agent offers a way back to the default. Under it all is
//! the composer: Enter sends (never while an input method composes), Shift+Enter is a new line, Send becomes Stop.
//!
//! While the inline list is open the text area is a combobox pointing at the highlighted agent. Escape closes a list
//! and keeps the text; from the picker focus goes back to the toolbar button. The lists open with the kit's popup
//! motion (only the fade under reduced motion); the detail pane swaps without movement.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, Model, Role, Signal, TextField, div, icon, text, text_bound, text_input,
};

use super::files::call;
use super::glyphs;
use super::inline_chip::InlineChipKind;
use super::mention_menu::{MentionItem, MentionMenuHandle, MentionMenuProps, MenuSide, mention_menu, trigger_at};
use super::picker_parts::quiet_trigger;
use super::prompt_input::{PromptEditor, PromptInputProps, prompt_input, prompt_input_submit};
use super::send_button::SendStatus;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Whether a tool runs on its own or asks first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolAccess {
    /// Runs without asking.
    #[default]
    Auto,
    /// Waits for approval.
    Asks,
}

/// A tool an agent can use.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PersonaTool {
    /// Its name.
    pub name: String,
    /// Its glyph.
    pub icon: Option<Icon>,
    /// Runs on its own or asks first.
    pub access: ToolAccess,
}

impl PersonaTool {
    setters!(icon: Option<Icon>, access: ToolAccess);

    /// A tool named `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            icon: None,
            access: ToolAccess::Auto,
        }
    }
}

/// An agent that can answer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Persona {
    /// Its id.
    pub id: String,
    /// Its name: Ledger.
    pub name: String,
    /// Its role: Finance analyst.
    pub role: Option<String>,
    /// What it is for.
    pub description: Option<String>,
    /// The model it runs on.
    pub model: Option<String>,
    /// Its tools.
    pub tools: Vec<PersonaTool>,
    /// The letters in its avatar; its name's first letter by default.
    pub avatar: Option<String>,
}

impl Persona {
    setters!(
        role: Option<String>,
        description: Option<String>,
        model: Option<String>,
        tools: Vec<PersonaTool>,
        avatar: Option<String>,
    );

    /// Agent `id` named `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            role: None,
            description: None,
            model: None,
            tools: Vec::new(),
            avatar: None,
        }
    }

    fn initials(&self) -> String {
        self.avatar
            .clone()
            .unwrap_or_else(|| self.name.chars().next().map(String::from).unwrap_or_default())
    }
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PersonaPickerLabels {
    /// Before the agent on the To line.
    pub to: String,
    /// The toolbar button's name.
    pub choose: String,
    /// The picker's search.
    pub search: String,
    /// The way back, before the default agent's name.
    pub back: String,
    /// Beside a tool that waits for approval.
    pub asks_first: String,
    /// When nothing matches.
    pub no_match: String,
    /// The text area's placeholder.
    pub placeholder: String,
}

impl Default for PersonaPickerLabels {
    fn default() -> Self {
        Self {
            to: "To".to_owned(),
            choose: "Choose agent".to_owned(),
            search: "Search agents".to_owned(),
            back: "Back to".to_owned(),
            asks_first: "Asks first".to_owned(),
            no_match: "No agent matches".to_owned(),
            placeholder: "Ask anything, or type @ to pick an agent\u{2026}".to_owned(),
        }
    }
}

impl PersonaPickerLabels {
    setters!(
        to: String,
        choose: String,
        search: String,
        back: String,
        asks_first: String,
        no_match: String,
        placeholder: String,
    );
}

/// What is sent: the text and the agent it goes to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PersonaSubmit {
    /// The message.
    pub text: String,
    /// The agent's id.
    pub persona: String,
}

/// What the persona picker offers.
#[derive(Clone)]
#[non_exhaustive]
pub struct PersonaPickerProps {
    /// The agents, fixed for the picker's life; the first is the default.
    pub personas: Vec<Persona>,
    /// Open the picker on mount (previews).
    pub default_picker_open: bool,
    /// Idle, sending or streaming: Send becomes Stop (a value or a closure).
    pub status: Value<SendStatus>,
    /// Off (a value or a closure).
    pub disabled: Value<bool>,
    /// Every string.
    pub labels: PersonaPickerLabels,
    /// The message and the agent it goes to.
    pub on_submit: Option<Callback<PersonaSubmit>>,
    /// Stop.
    pub on_stop: Option<Callback<()>>,
}

impl Default for PersonaPickerProps {
    fn default() -> Self {
        Self {
            personas: Vec::new(),
            default_picker_open: false,
            status: Value::Fixed(SendStatus::Idle),
            disabled: Value::Fixed(false),
            labels: PersonaPickerLabels::default(),
            on_submit: None,
            on_stop: None,
        }
    }
}

impl PersonaPickerProps {
    setters!(personas: Vec<Persona>, default_picker_open: bool, labels: PersonaPickerLabels);

    /// `personas`, the first the default.
    #[must_use]
    pub fn new(personas: Vec<Persona>) -> Self {
        Self {
            personas,
            ..Self::default()
        }
    }

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<SendStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(PersonaSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
}

/// A part the caller adds to the composer.
type Part = Rc<dyn Fn() -> Element>;

/// A persona picker being built.
#[must_use]
pub struct PersonaPicker {
    props: PersonaPickerProps,
    persona: Bind<String>,
    draft: Option<Model<String>>,
    default_draft: Option<String>,
    tools: Option<Part>,
    actions: Option<Part>,
    attachments: Option<(Value<bool>, Part)>,
}

/// A composer that says which agent answers.
pub fn persona_picker(props: PersonaPickerProps) -> PersonaPicker {
    let first = props.personas.first().map(|p| p.id.clone()).unwrap_or_default();
    PersonaPicker {
        props,
        persona: Bind::default_value(first),
        draft: None,
        default_draft: None,
        tools: None,
        actions: None,
        attachments: None,
    }
}

impl PersonaPicker {
    /// Who answers is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.persona = self.persona.with_model(model);
        self
    }

    /// Who answers is the caller's value (a closure or a value); a pick only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.persona = self.persona.with_value(value);
        self
    }

    /// The agent that answers at first (and that "Back to" returns to), kept by the picker.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.persona = self.persona.with_default(id.into());
        self
    }

    /// Hears every change of agent (`onPersonaChange`).
    pub fn on_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.persona = self.persona.on_change(f);
        self
    }

    /// The draft is the caller's, both ways.
    pub fn draft(mut self, model: impl Into<Model<String>>) -> Self {
        self.draft = Some(model.into());
        self
    }

    /// The draft starts as `text`.
    pub fn default_draft(mut self, text: impl Into<String>) -> Self {
        self.default_draft = Some(text.into());
        self
    }

    /// The toolbar's start, after the agent button.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Before Send.
    pub fn actions<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || part().into_element()));
        self
    }

    /// Above the text, shown while `shown` holds.
    pub fn attachments<M, E: IntoElement>(
        mut self,
        shown: impl IntoValue<bool, M>,
        part: impl Fn() -> E + 'static,
    ) -> Self {
        self.attachments = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }
}

/// The agents as the mention menu lists them: by name, then by role.
fn items(personas: &[Persona]) -> Vec<MentionItem> {
    personas
        .iter()
        .map(|p| {
            let mut m = MentionItem::new(p.id.clone(), InlineChipKind::Agent, p.name.clone());
            m.detail = p.role.clone();
            m.keywords = p.role.iter().cloned().collect();
            m
        })
        .collect()
}

impl IntoElement for PersonaPicker {
    fn into_element(self) -> Element {
        let Self {
            props,
            persona,
            draft,
            default_draft,
            tools,
            actions,
            attachments,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let persona = once::use_model(persona);
            let first = gui::untrack(|| persona.get()).unwrap_or_default();
            let personas = Rc::new(props.personas.clone());
            // The field starts with the composer's text: the composer's render must not write it.
            let field = TextField::new(
                draft
                    .as_ref()
                    .map_or_else(|| default_draft.clone().unwrap_or_default(), Model::get_untracked),
            );
            let labels = props.labels.clone();
            let find = {
                let personas = personas.clone();
                Rc::new(move |id: &str| personas.iter().find(|p| p.id == id).cloned())
            };
            // The inline `@` list: its trigger at the caret, closed by Escape until the trigger moves.
            let inline = MentionMenuHandle::new();
            let trigger = move || {
                let (t, caret) = field.edit.with(|e| (e.text().to_owned(), e.caret));
                trigger_at(&t, caret, '@')
            };
            // A trigger that goes away (sent, deleted) or moves forgets the dismissal.
            let dismissed = super::mention_menu::trigger_dismissal(trigger);
            let open_inline = move || trigger().is_some_and(|t| dismissed.get() != Some(t.start));
            let pick_inline = move |m: MentionItem| {
                if let Some(t) = gui::untrack(trigger) {
                    let (now, caret) = field.edit.with_untracked(|e| (e.text().to_owned(), e.caret));
                    let head = now.get(..t.start).unwrap_or_default();
                    let tail = now.get(caret..).unwrap_or_default().trim_start();
                    field.set_text(format!("{head}{tail}"));
                    field.edit.update(|e| e.place(t.start, false));
                }
                persona.set(m.id);
            };
            let inline_menu = {
                mention_menu(
                    MentionMenuProps::default()
                        .items(items(&personas))
                        .query(move || trigger().map(|t| t.query).unwrap_or_default())
                        .open(open_inline)
                        .empty_hint(Some(labels.no_match.clone()))
                        .anchored(true)
                        .side(MenuSide::Top)
                        .handle(Some(inline))
                        .on_select(pick_inline)
                        .on_open_change(move |o: bool| {
                            if !o {
                                dismissed.set(gui::untrack(trigger).map(|t| t.start));
                            }
                        }),
                )
            };
            let editor = PromptEditor::default()
                .field(field)
                .keys(move |_, ev| inline.key(ev))
                .area(move |_, area| {
                    area.role(Role::ComboBox)
                        .aria_expanded(move || Some(inline.is_open()))
                        .active_descendant(move || inline.active_node())
                });
            let on_submit = props.on_submit.clone();
            let send_field = field;
            let uncontrolled = draft.is_none();
            let composer_props = PromptInputProps {
                status: props.status.clone(),
                disabled: props.disabled.clone(),
                ..PromptInputProps::default()
            };
            let composer_props = composer_props
                .placeholder(labels.placeholder.clone())
                .on_submit(move |p| {
                    let who = gui::untrack(|| persona.get()).unwrap_or_default();
                    call(
                        on_submit.as_ref(),
                        PersonaSubmit {
                            text: p.text,
                            persona: who,
                        },
                    );
                    if uncontrolled {
                        send_field.set_text("");
                    }
                });
            let composer_props = match props.on_stop.clone() {
                Some(f) => composer_props.on_stop(move || {
                    let _ = f.call(());
                }),
                None => composer_props,
            };
            // The toolbar picker.
            let picker_open = Signal::new(props.default_picker_open);
            let to_line = {
                let (find, labels) = (find.clone(), labels.clone());
                move || to_line(c, persona, find.clone(), first.clone(), &labels)
            };
            let picker = {
                let (personas, labels) = (personas, labels);
                let find = find.clone();
                move || picker(c, &personas, &labels, persona, picker_open, find.clone())
            };
            let tools_part = tools.clone();
            let mut composer = prompt_input(composer_props)
                .editor(editor)
                .header(true, to_line)
                .tools(move || {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .min_width(0.0)
                        .child(picker())
                        .when_some(tools_part.clone(), |d, f| d.child(f()))
                })
                .actions(move || {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .when_some(actions.clone(), |d, f| d.child(f()))
                        .child(prompt_input_submit())
                });
            if let Some((shown, part)) = attachments.clone() {
                composer = composer.attachments(move || crate::read(&shown), move || part());
            }
            if let Some(m) = draft {
                composer = composer.model(m);
            } else if let Some(t) = default_draft.clone() {
                composer = composer.default_value(t);
            }
            div()
                .named("persona-picker")
                .position(Position::Relative)
                .width(pct(100.0))
                .child(composer)
                .child(inline_menu)
        })
        .into_element()
    }
}

/// A round avatar with the agent's letters.
fn avatar(c: ChatcnHandle, p: &Persona, side: f32) -> Div {
    div()
        .aria_hidden(true)
        .size(side)
        .flex_shrink(0.0)
        .radius(side / 2.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().fill_active)
        .text_color(move || c.get().fg)
        .text_size(side * 0.55)
        .font_weight(600)
        .child(text(p.initials()))
}

/// Finds a persona by id.
type Find = Rc<dyn Fn(&str) -> Option<Persona>>;

/// The To line: who answers and on which model, and the way back to the default.
fn to_line(
    c: ChatcnHandle,
    persona: once::UseModel<String>,
    find: Find,
    default: String,
    labels: &PersonaPickerLabels,
) -> Div {
    let to = labels.to.clone();
    let back = labels.back.clone();
    let default_name = find(&default).map(|p| p.name).unwrap_or_default();
    let back_to = default.clone();
    div()
        .named("persona-to")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .width(pct(100.0))
        .min_width(0.0)
        .padding_x(8.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(text(to).text_color(move || c.get().fg_subtle))
        .child(dynamic_view(
            move || persona.get().unwrap_or_default(),
            move |id| {
                let Some(p) = find(id) else {
                    return Element::Empty;
                };
                div()
                    .named("persona-to-agent")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .min_width(0.0)
                    .child(avatar(c, &p, 18.0))
                    .child(text(p.name.clone()).font_weight(500).text_color(move || c.get().fg))
                    .when_some(p.model.clone(), |d, m| {
                        d.child(text("\u{b7}").aria_hidden(true))
                            .child(text(m).named("persona-to-model").truncate(true))
                    })
                    .into_element()
            },
        ))
        .child(show(
            move || persona.get().is_some_and(|p| p != default),
            move || {
                let back_to = back_to.clone();
                let i = Interaction::new();
                div()
                    .named("persona-back")
                    .interaction(i)
                    .focusable()
                    .role(Role::Button)
                    .margin_left(Length::Auto)
                    .padding_x(6.0)
                    .height(24.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.sm)
                    .text_size(12.0)
                    .cursor(Cursor::Pointer)
                    .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| persona.set(back_to.clone()))
                    .child(text(format!("{back} {default_name}")))
            },
        ))
}

/// The toolbar button and its picker: search, the list, and the highlighted agent's detail.
fn picker(
    c: ChatcnHandle,
    personas: &Rc<Vec<Persona>>,
    labels: &PersonaPickerLabels,
    persona: once::UseModel<String>,
    open: Signal<bool>,
    find: Find,
) -> Element {
    let search = TextField::new("");
    let list = MentionMenuHandle::new();
    let active: Signal<Option<String>> = Signal::new(None);
    gui::watch(
        move || open.get(),
        move |o, _| {
            if !*o {
                search.set_text("");
            }
        },
    );
    let trigger = quiet_trigger(c, false, move || open.get())
        .named("persona-picker-trigger")
        .aria_label(labels.choose.clone())
        .icon_size(16.0)
        .child(icon(glyphs::user_round()));
    let menu = mention_menu(
        MentionMenuProps::default()
            .items(items(personas))
            .query(move || search.text())
            .open(true)
            .empty_hint(Some(labels.no_match.clone()))
            .handle(Some(list))
            .on_select(move |m: MentionItem| {
                persona.set(m.id);
                open.set(false);
            })
            .on_active_change(move |a: Option<String>| active.set(a)),
    );
    let asks = labels.asks_first.clone();
    let search_label = labels.search.clone();
    let field = text_input(&search)
        .named("persona-picker-search")
        .role(Role::ComboBox)
        .aria_label(search_label.clone())
        .aria_expanded(Some(true))
        .active_descendant(move || list.active_node())
        .placeholder(search_label)
        .placeholder_color(move || Some(c.get().fg_subtle))
        .text_size(13.0)
        .flex_grow(1.0)
        .min_width(0.0)
        // Escape is the popover's: it closes and gives focus back to the button.
        .on_key_down(move |ev| !ev.is(gui::NamedKey::Escape) && list.key(ev));
    let detail = dynamic_view(
        move || active.get().or_else(|| persona.get()),
        move |id| match id.as_deref().and_then(|id| find(id)) {
            Some(p) => detail(c, &p, &asks).into_element(),
            None => Element::Empty,
        },
    );
    popover(trigger, move |p| {
        p.side(gui::Side::Top).align(gui::SideAlign::Start).padding(0.0).child(
            div()
                .named("persona-picker-panel")
                .display(Display::Flex)
                .width(520.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(260.0)
                        .flex_shrink(0.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .height(36.0)
                                .padding_x(10.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(icon(Icon::Search))
                                .child(field),
                        )
                        .child(div().padding(4.0).child(menu)),
                )
                .child(
                    div()
                        .named("persona-detail")
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .padding(12.0)
                        .border_left(1.0)
                        .border_color(move || c.get().border)
                        .child(detail),
                ),
        )
    })
    .open(open)
    .into_element()
}

/// What an agent is for, its model and its tools.
fn detail(c: ChatcnHandle, p: &Persona, asks: &str) -> Div {
    let tools = p.tools.iter().fold(
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0),
        |d, t| {
            let asks_first = t.access == ToolAccess::Asks;
            d.child(
                div()
                    .named("persona-tool")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .icon_size(14.0)
                    .text_size(13.0)
                    .child(icon(t.icon.unwrap_or_else(glyphs::wrench)).aria_hidden(true))
                    .child(text(t.name.clone()))
                    .when(asks_first, |d| {
                        d.child(
                            text(asks.to_owned())
                                .named("persona-tool-asks")
                                .margin_left(Length::Auto)
                                .text_size(11.0)
                                .font_weight(500)
                                .padding_x(6.0)
                                .radius(move || c.get().radius.xs)
                                .text_color(move || c.get().status.amber.fg)
                                .background(move || c.get().status.amber.bg),
                        )
                    }),
            )
        },
    );
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(avatar(c, p, 28.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(
                            text(p.name.clone())
                                .named("persona-detail-name")
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .when_some(p.role.clone(), |d, r| d.child(text(r).text_size(12.0))),
                ),
        )
        .when_some(p.description.clone(), |d, t| d.child(text(t)))
        .when_some(p.model.clone(), |d, m| {
            d.child(
                text_bound(move || m.clone())
                    .named("persona-detail-model")
                    .font_family(c.mono())
                    .text_size(12.0),
            )
        })
        .child(tools)
}
