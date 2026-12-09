//! A landing-page composer that routes a first draft to the host.
use super::section::{Slot, after, button, column, row, section};
use crate::composer::{
    AttachmentProps, AttachmentVariant, ComposerFile, FileDrop, FileRules, ModelOption, ModelPickerProps, PromptEditor,
    PromptInputProps, PromptInputVariant, SendStatus, model_picker, prompt_input, prompt_input_attach_button,
    prompt_input_submit,
};
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::{Bind, Callback, Element, Interaction, Scope, Signal, TextField, text};

/// The first message and the selected model, ready for the host to route.
#[derive(Clone, Debug, PartialEq)]
pub struct HeroComposerSubmit {
    /// Text content.
    pub text: String,
    /// Model identifier or selection binding.
    pub model: Option<String>,
    /// Files attached to this submission.
    pub files: Vec<ComposerFile>,
}

/// Copy, suggestions and composer options.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroComposerProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Suggested prompts.
    pub examples: Vec<String>,
    /// Delay between automatic advances in milliseconds.
    pub interval: u64,
    /// Accessible label for the example prompts.
    pub examples_label: String,
    /// Initial value.
    pub default_value: String,
    /// Placeholder shown in an empty input.
    pub placeholder: String,
    /// Accessible label for the input.
    pub input_label: String,
    /// Available models.
    pub models: Vec<ModelOption>,
    /// Model identifier or selection binding.
    pub model: Option<Bind<String>>,
    /// Called with the submitted value.
    pub on_submit: Option<Callback<HeroComposerSubmit>>,
    /// Current status.
    pub status: gui::value::Value<SendStatus>,
    /// Whether the controls are disabled.
    pub disabled: gui::value::Value<bool>,
    /// Whether the file controls are shown.
    pub attachments: bool,
    /// File type and extension filters.
    pub accept: String,
    /// Maximum number of attachments.
    pub max_files: usize,
    /// Host callback for opening a file picker.
    pub on_pick: Option<Callback<FileDrop>>,
    /// Optional footer content.
    pub footnote: Option<Slot>,
    /// Optional content below the primary controls.
    pub children: Option<Slot>,
    /// Host visibility gate for playback.
    pub visible: gui::value::Value<bool>,
}
impl Default for HeroComposerProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            examples: Vec::new(),
            interval: 3200,
            examples_label: "Try".to_owned(),
            default_value: String::new(),
            placeholder: "Ask anything…".to_owned(),
            input_label: "Message".to_owned(),
            models: Vec::new(),
            model: None,
            on_submit: None,
            status: gui::value::Value::Fixed(SendStatus::Idle),
            disabled: gui::value::Value::Fixed(false),
            attachments: true,
            accept: String::new(),
            max_files: 5,
            on_pick: None,
            footnote: None,
            children: None,
            visible: gui::value::Value::Fixed(true),
        }
    }
}
impl HeroComposerProps {
    setters!(title: String, description: String, examples: Vec<String>, interval: u64, examples_label: String,
        default_value: String, placeholder: String, input_label: String, models: Vec<ModelOption>,
        attachments: bool, accept: String, max_files: usize, footnote: Option<Slot>, children: Option<Slot>);
    /// Set the model binding.
    pub fn model(mut self, value: impl Into<Bind<String>>) -> Self {
        self.model = Some(value.into());
        self
    }
    /// Set the status binding.
    pub fn status<M>(mut self, value: impl gui::value::IntoValue<SendStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }
    /// Set the disabled binding.
    pub fn disabled<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
    /// Set the visible binding.
    pub fn visible<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.visible = value.into_value();
        self
    }
    /// Set the submit callback.
    pub fn on_submit(mut self, action: impl Fn(HeroComposerSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(action));
        self
    }
    /// Set the pick callback.
    pub fn on_pick(mut self, action: impl Fn(FileDrop) + 'static) -> Self {
        self.on_pick = Some(Callback::new(action));
        self
    }
}

#[derive(Clone, Copy)]
struct Rotation {
    scope: Scope,
    selected: Signal<usize>,
    timer: Signal<Option<gui::clock::TimerId>>,
    len: usize,
    interval: u64,
}
impl Rotation {
    fn stop(self) {
        if let Some(id) = self.timer.get_untracked() {
            gui::clock::cancel(id);
        }
        self.timer.set(None);
    }
    fn start(self) {
        self.stop();
        self.timer.set(Some(after(self.scope, self.interval, move || {
            self.selected
                .update(|index| *index = index.saturating_add(1).checked_rem(self.len).unwrap_or(0));
            self.start();
        })));
    }
}

/// Mount the landing composer.
#[must_use]
pub fn hero_composer(props: HeroComposerProps) -> Element {
    component(move || {
        let p = props;
        let default_model = p.models.first().map_or_else(String::new, |model| model.id.clone());
        let model = use_model(p.model.unwrap_or_else(|| Bind::default_value(default_model)));
        let field = TextField::new(p.default_value);
        let interaction = Interaction::new();
        let files = Signal::new(Vec::<(u64, ComposerFile)>::new());
        let next_file = Signal::new(0_u64);
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let viewport = super::section::Visibility::new();
        let selected = Signal::new(0);
        let rotation = Rotation {
            scope: Scope::new(),
            selected,
            timer: Signal::new(None),
            len: p.examples.len(),
            interval: p.interval,
        };
        let visible = p.visible;
        let running = move || {
            rotation.len > 1
                && viewport.share() > 0.0
                && crate::read(&visible)
                && !field.focus.is_focused()
                && field.with_value(str::is_empty)
        };
        let initial = running.clone();
        gui::on_mounted(move || {
            if initial() {
                rotation.start();
            }
        });
        let _watch = gui::watch(running, move |on, _| {
            if *on {
                rotation.start();
            } else {
                rotation.stop();
            }
        });
        let examples = p.examples.clone();
        let placeholder = p.placeholder;
        let disabled = p.disabled.clone();
        let can_attach = p.attachments && p.max_files > 0;
        let file_drop = crate::composer::FileDrop::new();
        let mut input = PromptInputProps::default()
            .status(move || crate::read(&p.status))
            .disabled(move || crate::read(&disabled))
            .has_content(move || files.with(|files| !files.is_empty()))
            .placeholder(move || {
                if field.focus.is_focused() {
                    return placeholder.clone();
                }
                examples
                    .get(selected.get())
                    .cloned()
                    .unwrap_or_else(|| placeholder.clone())
            })
            .variant(PromptInputVariant::Hero)
            .label(p.input_label)
            .clear_on_submit(false)
            .rules(FileRules::accept(&p.accept).max_files(Some(p.max_files)))
            .drop(file_drop);
        if let Some(submit) = p.on_submit {
            input = input.on_submit(move |request| {
                let model = model.get_untracked().filter(|id| !id.is_empty());
                guard.run(|| {
                    submit.call(HeroComposerSubmit {
                        text: request.text,
                        model,
                        files: files.with_untracked(|files| files.iter().map(|(_, file)| file.clone()).collect()),
                    });
                });
            });
        }
        if can_attach {
            let max_files = p.max_files;
            input = input.on_files(move |batch, _| {
                let remaining = files.with_untracked(|all| max_files.saturating_sub(all.len()));
                let mut id = next_file.get_untracked();
                let additions: Vec<_> = batch
                    .into_iter()
                    .take(remaining)
                    .map(|file| {
                        let key = id;
                        id = id.wrapping_add(1);
                        (key, file)
                    })
                    .collect();
                next_file.set(id);
                files.update(|all| all.extend(additions));
            });
            if let Some(pick) = p.on_pick {
                input = input.on_pick(move || {
                    pick.call(file_drop);
                });
            }
        }
        let models = p.models;
        let model_disabled = p.disabled.clone();
        let file_chips = p.disabled.clone();
        let prompt = prompt_input(input)
            .editor(PromptEditor::default().field(field))
            .attachments(
                move || files.with(|all| !all.is_empty()),
                move || {
                    let disabled = file_chips.clone();
                    crate::composer::attachment_list(
                        Some(field.focus),
                        gui::component::each(
                            move || files.get(),
                            |(id, _)| *id,
                            move |row| {
                                let (id, file) = row.item_untracked();
                                let props = AttachmentProps::of(&file).variant(AttachmentVariant::Chip);
                                let disabled = disabled.clone();
                                gui::div()
                                    .inert(move || crate::read(&disabled))
                                    .child(crate::composer::attachment(props.on_remove(move || {
                                        files.update(|files| files.retain(|(key, _)| *key != id));
                                    })))
                            },
                        ),
                    )
                },
            )
            .tools(move || {
                let mut tools = row(8.0);
                if can_attach {
                    tools = tools.child(prompt_input_attach_button());
                }
                if let [only] = models.as_slice() {
                    tools = tools.child(text(only.name.clone()));
                } else if models.len() > 1 {
                    let disabled = model_disabled.clone();
                    tools = tools.child(
                        model_picker(
                            ModelPickerProps::default()
                                .models(models.clone())
                                .show_legend(false)
                                .disabled(move || crate::read(&disabled)),
                        )
                        .value(move || model.get().unwrap_or_default())
                        .on_change(move |id| model.set(id)),
                    );
                }
                tools
            })
            .actions(prompt_input_submit);
        let mut stage = column(12.0)
            .interaction(interaction)
            .on_measured(move |gui::Placed { bounds, .. }| viewport.update(bounds))
            .named("hero-composer")
            .child(prompt);
        if !p.examples.is_empty() {
            let chips = p.examples.into_iter().enumerate().map(|(index, example)| {
                let label = example.clone();
                let disabled = p.disabled.clone();
                button(
                    "hero-composer-example",
                    move || label.clone(),
                    move || {
                        field.set_text(example.clone());
                        field.focus.focus();
                        selected.set(index);
                    },
                )
                .disabled(move || crate::read(&disabled))
            });
            stage = stage.child(row(8.0).child(text(p.examples_label)).children(chips));
        }
        if let Some(footnote) = p.footnote {
            stage = stage.child(footnote());
        }
        if let Some(children) = p.children {
            stage = stage.child(children());
        }
        section(&p.title, &p.description, None, stage, true, false, false)
    })
    .into_element()
}
