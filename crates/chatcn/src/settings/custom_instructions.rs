//! Custom-instructions.
use super::parts::{action, button_label, card, col, heading, quiet, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Role, Signal, Toggled};
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct InstructionValues {
    /// What the assistant should know about the user.
    pub about: String,
    /// How the assistant should answer.
    pub style: String,
    /// The id of the chosen personality.
    pub personality: String,
}

impl InstructionValues {
    setters!(about: String, style: String, personality: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct InstructionPersonality {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it is like.
    pub description: String,
    /// A sample answer in its voice.
    pub sample: Option<String>,
}

impl InstructionPersonality {
    setters!(id: String, label: String, description: String, sample: Option<String>);
}
/// Options and live data for custom-instructions.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CustomInstructionsProps {
    /// The saved instructions.
    pub value: InstructionValues,
    /// The personalities to choose from.
    pub personalities: Vec<InstructionPersonality>,
    /// The most characters a field takes.
    pub limit: usize,
    /// Lines the user can add with a press.
    pub suggestions: Vec<String>,
    /// Whether the form takes no input.
    pub disabled: bool,
    /// Called with the instructions to save.
    pub on_save: Option<gui::Callback<InstructionValues>>,
}
impl Default for CustomInstructionsProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            personalities: Default::default(),
            limit: 1500,
            suggestions: Default::default(),
            disabled: Default::default(),
            on_save: Default::default(),
        }
    }
}
impl CustomInstructionsProps {
    setters!(value: InstructionValues, personalities: Vec<InstructionPersonality>, limit: usize, suggestions: Vec<String>, disabled: bool);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_save(mut self, f: impl Fn(InstructionValues) + 'static) -> Self {
        self.on_save = Some(gui::Callback::new(f));
        self
    }
}
/// Build the custom-instructions.
pub fn custom_instructions<M>(props: impl IntoValue<CustomInstructionsProps, M>) -> Element {
    let props: Value<CustomInstructionsProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let value = Computed::new(move || data.with(|p| p.value.clone()));
        let initial = value.get_untracked();
        let about = Signal::new(initial.about);
        let style = Signal::new(initial.style);
        let personality = Signal::new(initial.personality);
        let saved = Signal::new(false);
        let draft = move || {
            InstructionValues::default()
                .about(about.get())
                .style(style.get())
                .personality(personality.get())
        };
        let dirty = move || draft() != value.get();
        let invalid = move || {
            data.with(|p| about.with(|v| v.chars().count() > p.limit) || style.with(|v| v.chars().count() > p.limit))
        };
        let _updated = gui::watch(
            move || value.get(),
            move |next, old| {
                if about.get_untracked() == old.about {
                    about.set(next.about.clone());
                }
                if style.get_untracked() == old.style {
                    style.set(next.style.clone());
                }
                if personality.get_untracked() == old.personality {
                    personality.set(next.personality.clone());
                }
                saved.set(false);
            },
        );
        let personalities = Computed::new(move || data.with(|p| p.personalities.clone()));
        let suggestions = Computed::new(move || data.with(|p| p.suggestions.clone()));
        let guard = crate::evals::scores_parts::OnePress::new(draft);
        let save = move || {
            let next = InstructionValues::default()
                .about(about.get_untracked())
                .style(style.get_untracked())
                .personality(personality.get_untracked());
            let limit = latest.now(|p| p.limit);
            if latest.now(|p| p.disabled || p.value == next)
                || next.about.chars().count() > limit
                || next.style.chars().count() > limit
            {
                return;
            }
            if let Some(f) = latest.now(|p| p.on_save.clone()) {
                guard.run(|| {
                    f.call(next);
                    saved.set(true);
                });
            }
        };
        card("custom-instructions")
            .child(heading(|| "Custom instructions".into()))
            .child(windowed(
                54.0,
                170.0,
                personalities,
                |p| p.id.clone(),
                move |p| {
                    col(5.0)
                        .child(
                            button_label("custom-instructions-personality", move || p.with(|p| p.label.clone()))
                                .disabled(move || data.with(|p| p.disabled))
                                .aria_pressed(move || {
                                    Some(if personality.with(|s| p.with(|p| p.id == *s)) {
                                        Toggled::True
                                    } else {
                                        Toggled::False
                                    })
                                })
                                .on_click(move |_| {
                                    personality.set(p.with_untracked(|p| p.id.clone()));
                                    saved.set(false);
                                }),
                        )
                        .child(quiet(c, move || p.with(|p| p.description.clone())))
                        .child(show(
                            move || p.with(|p| p.sample.is_some() && p.id == personality.get()),
                            move || quiet(c, move || p.with(|p| p.sample.clone().unwrap_or_default())),
                        ))
                },
            ))
            .child(field("About you", "instructions-about", about, data, saved, save))
            .child(field(
                "How should it respond?",
                "instructions-style",
                style,
                data,
                saved,
                save,
            ))
            .child(windowed(33.0, 160.0, suggestions, Clone::clone, move |item| {
                let present = move || style.with(|s| item.with(|v| s.lines().any(|l| l == v)));
                button_label("custom-instructions-suggestion", move || item.get())
                    .disabled(move || data.with(|p| p.disabled))
                    .aria_pressed(move || Some(if present() { Toggled::True } else { Toggled::False }))
                    .on_click(move |_| {
                        let line = item.get_untracked();
                        let mut existing = style.get_untracked();
                        if existing.lines().any(|l| l == line) {
                            existing = existing.lines().filter(|l| *l != line).collect::<Vec<_>>().join("\n");
                        } else {
                            if !existing.is_empty() {
                                existing.push('\n');
                            }
                            existing.push_str(&line);
                        }
                        style.set(existing);
                        saved.set(false);
                    })
            }))
            .child(
                action("custom-instructions-save", "Save", save)
                    .disabled(move || !dirty() || invalid() || data.with(|p| p.disabled || p.on_save.is_none())),
            )
            .child(col(0.0).role(Role::Status).child(quiet(c, move || {
                if invalid() {
                    "Shorten the highlighted field before saving.".into()
                } else if saved.get() {
                    "Save requested".into()
                } else if dirty() {
                    "Unsaved changes".into()
                } else {
                    String::new()
                }
            })))
    })
    .into_element()
}

fn field(
    label: &'static str,
    name: &'static str,
    signal: Signal<String>,
    data: Computed<CustomInstructionsProps>,
    saved: Signal<bool>,
    save: impl Fn() + Copy + 'static,
) -> Div {
    let c = crate::use_chatcn();
    let edit = gui::TextField::new(signal.get_untracked());
    col(5.0)
        .child(heading(move || label.into()))
        .child(
            shadcn::textarea()
                .field(edit)
                .model(signal)
                .named(name)
                .disabled(move || data.with(|p| p.disabled))
                .on_change(move |_: String| saved.set(false))
                .map(move |i| {
                    i.aria_label(label)
                        .aria_invalid(move || signal.with(|s| s.chars().count()) > data.with(|p| p.limit))
                        .on_key_down(move |event| {
                            if matches!(event.key, gui::Key::Named(gui::NamedKey::Enter))
                                && (event.modifiers.command || event.modifiers.control)
                                && !event.repeat
                                && !edit.edit.with_untracked(|state| state.preedit().is_some())
                            {
                                save();
                                return true;
                            }
                            false
                        })
                }),
        )
        .child(quiet(c, move || {
            format!("{} / {}", signal.with(|s| s.chars().count()), data.with(|p| p.limit))
        }))
}
