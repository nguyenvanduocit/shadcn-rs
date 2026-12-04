//! Task composer: where a coding task starts. What to do, then which repository and branch, where it runs (a
//! cloud sandbox, this machine or a host over SSH), which model and how many attempts, then Ask or Code. More than
//! one attempt pairs with Best of n. An offline place stays listed; choosing it says what to do instead.
//!
//! The text is the composer's prompt input: Enter runs Code, Cmd or Ctrl+Enter runs Ask, Shift+Enter is a new line,
//! and nothing sends while an input method composes. Each selector names what it sets and its value; an error is an
//! alert tied to the field. Menus open from their trigger.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::MenuItem;

use crate::code::parts::{ghost, solid};
use crate::code::{EnvironmentOption, EnvironmentStatus};
use crate::composer::{
    ModelOption, ModelPickerProps, ModelProvider, PromptEditor, PromptInputProps, SubmitOn, model_picker, prompt_input,
    use_prompt_input,
};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A repository a task can run on.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TaskRepo {
    /// Stable id.
    pub id: String,
    /// `owner/name`.
    pub name: String,
    /// Private.
    pub private: bool,
    /// Its branches, the default first.
    pub branches: Vec<String>,
}

impl TaskRepo {
    /// Repository `id` named `owner/name` with `branches`, the default first.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, branches: Vec<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            private: false,
            branches,
        }
    }

    setters!(private: bool,);

    fn short(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
}

/// Ask a question about the code, or change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TaskMode {
    /// Answer without changing files.
    Ask,
    /// Change the code.
    #[default]
    Code,
}

impl TaskMode {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Ask => "Ask",
            Self::Code => "Code",
        }
    }
}

/// What a task starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TaskSubmission {
    /// What to do.
    pub text: String,
    /// Ask or Code.
    pub mode: TaskMode,
    /// The repository's id.
    pub repo: String,
    /// The branch.
    pub branch: String,
    /// The place's id.
    pub environment: String,
    /// The model's id.
    pub model: String,
    /// How many attempts.
    pub attempts: u32,
}

/// What a task composer shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TaskComposerProps {
    /// The repositories.
    pub repos: Vec<TaskRepo>,
    /// Where tasks can run.
    pub environments: Vec<EnvironmentOption>,
    /// The models (fixed for the composer's life).
    pub models: Vec<ModelOption>,
    /// Their providers.
    pub providers: Vec<ModelProvider>,
    /// The most attempts at once.
    pub max_attempts: u32,
    /// The mode being sent.
    pub submitting: Option<TaskMode>,
    /// Why the task did not start, with the fix.
    pub error: Option<String>,
    /// Off.
    pub disabled: bool,
    /// Why it is off.
    pub disabled_reason: Option<String>,
    /// The hint in the empty field.
    pub placeholder: String,
}

impl Default for TaskComposerProps {
    fn default() -> Self {
        Self {
            repos: Vec::new(),
            environments: Vec::new(),
            models: Vec::new(),
            providers: Vec::new(),
            max_attempts: 4,
            submitting: None,
            error: None,
            disabled: false,
            disabled_reason: None,
            placeholder: "Describe a task\u{2026}".to_owned(),
        }
    }
}

impl TaskComposerProps {
    setters!(
        repos: Vec<TaskRepo>,
        environments: Vec<EnvironmentOption>,
        models: Vec<ModelOption>,
        providers: Vec<ModelProvider>,
        max_attempts: u32,
        submitting: Option<TaskMode>,
        error: Option<String>,
        disabled: bool,
        disabled_reason: Option<String>,
        placeholder: String,
    );

    /// A composer over `repos` and `environments`.
    #[must_use]
    pub fn new(repos: Vec<TaskRepo>, environments: Vec<EnvironmentOption>) -> Self {
        Self {
            repos,
            environments,
            ..Self::default()
        }
    }
}

/// A task composer being built.
#[must_use]
pub struct TaskComposer {
    props: Value<TaskComposerProps>,
    value: Option<Model<String>>,
    default_text: Option<String>,
    on_text: Option<Callback<String>>,
    repo: Bind<String>,
    branch: Bind<String>,
    environment: Bind<String>,
    model: Bind<String>,
    attempts: Bind<u32>,
    on_submit: Option<Callback<TaskSubmission>>,
    disabled_action: Option<(String, Callback<()>)>,
}

/// A task composer of `props` (a value, or a closure that reads them as they change; the models are read once).
pub fn task_composer<M>(props: impl IntoValue<TaskComposerProps, M>) -> TaskComposer {
    TaskComposer {
        props: props.into_value(),
        value: None,
        default_text: None,
        on_text: None,
        repo: Bind::default(),
        branch: Bind::default(),
        environment: Bind::default(),
        model: Bind::default(),
        attempts: Bind::default_value(1),
        on_submit: None,
        disabled_action: None,
    }
}

macro_rules! bound {
    ($($field:ident, $default:ident, $change:ident: $t:ty;)*) => {
        $(
            #[doc = concat!("The ", stringify!($field), " is the caller's, both ways.")]
            pub fn $field(mut self, model: impl Into<Model<$t>>) -> Self {
                self.$field = self.$field.with_model(model);
                self
            }

            #[doc = concat!("The ", stringify!($field), " at first.")]
            pub fn $default(mut self, v: impl Into<$t>) -> Self {
                self.$field = self.$field.with_default(v.into());
                self
            }

            #[doc = concat!("Hears the ", stringify!($field), " change.")]
            pub fn $change(mut self, f: impl Into<Callback<$t>>) -> Self {
                self.$field = self.$field.on_change(f);
                self
            }
        )*
    };
}

impl TaskComposer {
    /// The task's text is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = Some(model.into());
        self
    }

    /// The task's text at first.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = Some(text.into());
        self
    }

    /// Hears the text change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.on_text = Some(f.into());
        self
    }

    bound! {
        repo, default_repo, on_repo_change: String;
        branch, default_branch, on_branch_change: String;
        environment, default_environment, on_environment_change: String;
        model, default_model, on_model_change: String;
        attempts, default_attempts, on_attempts_change: u32;
    }

    /// Hears Ask and Code, with everything the task starts with.
    pub fn on_submit(mut self, f: impl Fn(TaskSubmission) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// While disabled, offers `label` beside the reason (Connect a repository).
    pub fn disabled_action(mut self, label: impl Into<String>, f: impl Fn() + 'static) -> Self {
        self.disabled_action = Some((label.into(), Callback::new(move |()| f())));
        self
    }
}

/// One choice of a selector.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choice {
    id: String,
    label: String,
    detail: Option<String>,
    off: bool,
}

/// The composer's state. `Copy`.
#[derive(Clone, Copy)]
struct Task {
    c: ChatcnHandle,
    data: Computed<TaskComposerProps>,
    repo: once::UseModel<String>,
    branch: once::UseModel<String>,
    environment: once::UseModel<String>,
    model: once::UseModel<String>,
    attempts: once::UseModel<u32>,
    /// What an offline place needs, after choosing it.
    notice: Signal<Option<String>>,
}

impl Task {
    fn repo_now(self) -> Option<TaskRepo> {
        let v = self.repo.get().unwrap_or_default();
        self.data
            .with(|p| p.repos.iter().find(|r| r.id == v).or_else(|| p.repos.first()).cloned())
    }

    fn branch_now(self) -> String {
        let v = self.branch.get().unwrap_or_default();
        self.repo_now()
            .map(|r| {
                if r.branches.contains(&v) {
                    v
                } else {
                    r.branches.first().cloned().unwrap_or_default()
                }
            })
            .unwrap_or_default()
    }

    fn env_now(self) -> Option<EnvironmentOption> {
        let v = self.environment.get().unwrap_or_default();
        self.data.with(|p| {
            let online = |e: &&EnvironmentOption| e.status != EnvironmentStatus::Offline;
            p.environments
                .iter()
                .filter(online)
                .find(|e| e.id == v)
                .or_else(|| p.environments.iter().find(online))
                .cloned()
        })
    }

    fn attempts_now(self) -> u32 {
        let max = self.data.with(|p| p.max_attempts.max(1));
        self.attempts.get().unwrap_or(1).clamp(1, max)
    }

    fn ready(self) -> bool {
        self.data.with(|p| !p.disabled && p.submitting.is_none()) && self.repo_now().is_some()
    }
}

impl IntoElement for TaskComposer {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            default_text,
            on_text,
            repo,
            branch,
            environment,
            model,
            attempts,
            on_submit,
            disabled_action,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let t = Task {
                c,
                data,
                repo: once::use_model(repo),
                branch: once::use_model(branch),
                environment: once::use_model(environment),
                model: once::use_model(model),
                attempts: once::use_model(attempts),
                notice: Signal::new(None),
            };
            let (models, providers) = data.with_untracked(|p| (p.models.clone(), p.providers.clone()));
            let first_model = models.first().map(|m| m.id.clone()).unwrap_or_default();
            let mode = Signal::new(TaskMode::Code);
            let send = on_submit.clone();
            let submit = move |text: String| {
                if !gui::untrack(move || t.ready()) {
                    return;
                }
                let first_model = first_model.clone();
                let sub = gui::untrack(move || TaskSubmission {
                    text,
                    mode: mode.get(),
                    repo: t.repo_now().map(|r| r.id).unwrap_or_default(),
                    branch: t.branch_now(),
                    environment: t.env_now().map(|e| e.id).unwrap_or_default(),
                    model: t
                        .model
                        .get()
                        .filter(|m| !m.is_empty())
                        .unwrap_or_else(|| first_model.clone()),
                    attempts: t.attempts_now(),
                });
                if let Some(f) = &send {
                    let _ = f.call(sub);
                }
            };
            // The model picker keeps its choice in a model of its own, kept equal to ours both ways.
            let picked = Signal::new(t.model.get_untracked().unwrap_or_default());
            let _p = gui::watch(
                move || t.model.get().unwrap_or_default(),
                move |m, _| picked.set(m.clone()),
            );
            let has_models = !models.is_empty();
            let picker_models = models;
            let picker_providers = providers;
            let tools = move || {
                div()
                    .named("task-composer-selectors")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .flex_wrap(true)
                    .gap(2.0)
                    .child(repo_selector(t))
                    .child(branch_selector(t))
                    .child(env_selector(t))
                    .child(show(move || has_models, {
                        let (m, p) = (picker_models.clone(), picker_providers.clone());
                        move || {
                            model_picker(
                                ModelPickerProps::new(m.clone(), p.clone()).disabled(move || data.with(|p| p.disabled)),
                            )
                            .model(Model::bind(picked).on_change(move |m: String| t.model.set(m)))
                        }
                    }))
                    .child(attempts_selector(t))
            };
            let actions = move || {
                let handle = use_prompt_input();
                let (ask_handle, code_handle) = (handle.clone(), handle);
                let busy = move |m: TaskMode| data.with(|p| p.submitting == Some(m));
                let can = move || t.ready();
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(
                        ghost("task-composer-ask")
                            .aria_label(move || Some(if busy(TaskMode::Ask) { "Asking" } else { "Ask" }.to_owned()))
                            .aria_description("Cmd or Ctrl+Enter")
                            .unavailable(move || !can())
                            .on_click(move |_| {
                                mode.set(TaskMode::Ask);
                                if let Some(h) = &ask_handle {
                                    let _ = h.submit();
                                }
                            })
                            .child(show(move || busy(TaskMode::Ask), spinner))
                            .child(text("Ask")),
                    )
                    .child(
                        solid("task-composer-code")
                            .aria_label(move || Some(if busy(TaskMode::Code) { "Coding" } else { "Code" }.to_owned()))
                            .aria_description("Enter")
                            .unavailable(move || !can())
                            .on_click(move |_| {
                                mode.set(TaskMode::Code);
                                if let Some(h) = &code_handle {
                                    let _ = h.submit();
                                }
                            })
                            .child(show(move || busy(TaskMode::Code), spinner))
                            .child(text("Code")),
                    )
            };
            let error = move || data.with(|p| p.error.clone()).or_else(|| t.notice.get());
            let action = disabled_action.clone();
            div()
                .named("task-composer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(
                    prompt_input(
                        PromptInputProps::default()
                            .label("Task".to_owned())
                            .submit_on(SubmitOn::Enter)
                            .placeholder(move || data.with(|p| p.placeholder.clone()))
                            .disabled(move || data.with(|p| p.disabled))
                            // No repository (or a send in flight) refuses the task, so the composer keeps the
                            // draft until one arrives instead of clearing a task nobody took.
                            .ready(move || t.ready())
                            .status(move || {
                                if data.with(|p| p.submitting.is_some()) {
                                    crate::composer::SendStatus::Submitting
                                } else {
                                    crate::composer::SendStatus::Idle
                                }
                            })
                            .on_submit(move |s| submit(s.text)),
                    )
                    .map_text(value.clone(), default_text.clone(), on_text)
                    .editor(
                        PromptEditor::default()
                            .keys(move |h, ev| {
                                let m = ev.modifiers;
                                if ev.is(NamedKey::Enter) && (m.command || m.control) {
                                    mode.set(TaskMode::Ask);
                                    let _ = h.submit();
                                    return true;
                                }
                                if ev.is(NamedKey::Enter) && !m.shift {
                                    mode.set(TaskMode::Code);
                                }
                                false
                            })
                            .area(move |_, a| a.aria_description(move || error().unwrap_or_default())),
                    )
                    .tools(tools)
                    .actions(actions),
                )
                .child(show(
                    move || error().is_some(),
                    move || {
                        div()
                            .named("task-composer-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Start)
                            .gap(6.0)
                            .padding_x(4.0)
                            .text_size(12.5)
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(Icon::CircleAlert).size(13.0).flex_shrink(0.0).margin_top(3.0))
                            .child(text_bound(move || error().unwrap_or_default()))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.disabled && p.disabled_reason.is_some()),
                    move || {
                        let action = action.clone();
                        let has = action.is_some();
                        div()
                            .named("task-composer-disabled")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_x(4.0)
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || {
                                data.with(|p| p.disabled_reason.clone().unwrap_or_default())
                            }))
                            .child(show(
                                move || has,
                                move || {
                                    let action = action.clone();
                                    let label = action.as_ref().map(|a| a.0.clone()).unwrap_or_default();
                                    crate::code::parts::outline("task-composer-disabled-action")
                                        .aria_label(label.clone())
                                        .on_click(move |_| {
                                            if let Some((_, f)) = &action {
                                                let _ = f.call(());
                                            }
                                        })
                                        .child(text(label))
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}

/// The task text's model, default and listener, handed to the prompt input as given.
trait MapText {
    fn map_text(self, model: Option<Model<String>>, default: Option<String>, change: Option<Callback<String>>) -> Self;
}

impl MapText for crate::composer::PromptInput {
    fn map_text(self, model: Option<Model<String>>, default: Option<String>, change: Option<Callback<String>>) -> Self {
        let p = match model {
            Some(m) => self.model(m),
            None => self,
        };
        let p = match default {
            Some(d) => p.default_value(d),
            None => p,
        };
        match change {
            Some(f) => p.on_value_change(f),
            None => p,
        }
    }
}

fn spinner() -> gui::IconElement {
    icon(Icon::LoaderCircle).size(13.0).aria_hidden(true)
}

/// A selector: a trigger naming what it sets and its value, and a menu of `choices`.
#[expect(
    clippy::too_many_arguments,
    reason = "the three selectors differ in every one of these; a struct would only rename them"
)]
fn selector(
    t: Task,
    name: &'static str,
    what: &'static str,
    glyph: Icon,
    mono: bool,
    choices: impl Fn() -> Vec<Choice> + 'static,
    current: impl Fn() -> String + Copy + 'static,
    pick: impl Fn(String) + Clone + 'static,
) -> Element {
    let c = t.c;
    let data = t.data;
    dynamic_view(choices, move |list| {
        let pick = pick.clone();
        let empty = list.is_empty();
        let trigger = shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
            .named(name)
            .into_div()
            .aria_label(move || Some(format!("{what}: {}", current())))
            .unavailable(move || data.with(|p| p.disabled) || empty)
            .text_color(move || c.get().fg_muted)
            .child(icon(glyph).size(13.0).aria_hidden(true))
            .child({
                let value = text_bound(current);
                if mono {
                    value.font_family(move || c.mono())
                } else {
                    value
                }
            })
            .child(icon(Icon::ChevronDown).size(12.0).aria_hidden(true));
        let content = list.iter().fold(menu_content(), move |m, ch| {
            let pick = pick.clone();
            let id = ch.id.clone();
            let mut item = menu_item(&ch.id, MenuItem::default())
                .on_select(move |_| pick(id.clone()))
                .child(ch.label.clone());
            if let Some(d) = &ch.detail {
                item = item.child(
                    text(d.clone())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .margin_left(8.0),
                );
            }
            if ch.off {
                item = item.child(
                    text("Offline")
                        .text_size(12.0)
                        .text_color(move || c.get().status.amber.fg)
                        .margin_left(8.0),
                );
            }
            m.child(item)
        });
        menu().child(menu_trigger(trigger)).child(content).into_element()
    })
    .into_element()
}

fn repo_selector(t: Task) -> Element {
    selector(
        t,
        "task-composer-repo",
        "Repository",
        Icon::FolderCode,
        false,
        move || {
            t.data.with(|p| {
                p.repos
                    .iter()
                    .map(|r| Choice {
                        id: r.id.clone(),
                        label: r.name.clone(),
                        detail: r.private.then(|| "Private".to_owned()),
                        off: false,
                    })
                    .collect()
            })
        },
        move || {
            t.repo_now()
                .map(|r| r.short().to_owned())
                .unwrap_or_else(|| "No repository".to_owned())
        },
        move |id| {
            t.repo.set(id);
            // A new repository starts on its default branch.
            t.branch.set(String::new());
        },
    )
}

fn branch_selector(t: Task) -> Element {
    selector(
        t,
        "task-composer-branch",
        "Branch",
        Icon::GitBranch,
        true,
        move || {
            t.repo_now()
                .map(|r| {
                    r.branches
                        .iter()
                        .map(|b| Choice {
                            id: b.clone(),
                            label: b.clone(),
                            detail: None,
                            off: false,
                        })
                        .collect()
                })
                .unwrap_or_default()
        },
        move || t.branch_now(),
        move |b| t.branch.set(b),
    )
}

fn env_selector(t: Task) -> Element {
    selector(
        t,
        "task-composer-environment",
        "Runs on",
        Icon::Cloud,
        false,
        move || {
            t.data.with(|p| {
                p.environments
                    .iter()
                    .map(|e| Choice {
                        id: e.id.clone(),
                        label: e.name.clone(),
                        detail: e.detail.clone(),
                        off: e.status == EnvironmentStatus::Offline,
                    })
                    .collect()
            })
        },
        move || {
            t.env_now()
                .map(|e| e.name)
                .unwrap_or_else(|| "No place to run".to_owned())
        },
        move |id| {
            let offline = t.data.with_untracked(|p| {
                p.environments
                    .iter()
                    .find(|e| e.id == id && e.status == EnvironmentStatus::Offline)
                    .map(|e| {
                        format!(
                            "{} is offline. {}",
                            e.name,
                            e.status_text
                                .clone()
                                .unwrap_or_else(|| "Bring it back online or pick another place to run.".to_owned())
                        )
                    })
            });
            match offline {
                Some(why) => t.notice.set(Some(why)),
                None => {
                    t.notice.set(None);
                    t.environment.set(id);
                }
            }
        },
    )
}

fn attempts_selector(t: Task) -> Element {
    selector(
        t,
        "task-composer-attempts",
        "Attempts",
        Icon::Layers,
        false,
        move || {
            let max = t.data.with(|p| p.max_attempts.max(1));
            (1..=max)
                .map(|n| Choice {
                    id: n.to_string(),
                    label: format!("{n}x"),
                    detail: (n > 1).then(|| "Best of n".to_owned()),
                    off: false,
                })
                .collect()
        },
        move || format!("{}x", t.attempts_now()),
        move |n| t.attempts.set(n.parse().unwrap_or(1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repo_names_itself_short_and_modes_have_words() {
        let r = TaskRepo::new("1", "tidewater/harbor-ledger", vec!["main".to_owned()]);
        assert_eq!(r.short(), "harbor-ledger");
        assert_eq!(TaskMode::Ask.word(), "Ask");
    }
}
