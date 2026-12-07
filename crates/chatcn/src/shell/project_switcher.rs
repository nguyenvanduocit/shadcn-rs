//! A dropdown for selecting the project associated with a chat.

use super::shell_parts::control;
use super::shell_parts::{binding, handler, reactive};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_label, menu_radio_item, menu_trigger};
use crate::read;
use gui::component::dynamic_view;
use gui::component::once::{component, use_model};
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement, Signal};

/// Project metadata shown in the menu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatProject {
    /// Stable project id.
    pub id: String,
    /// Project name.
    pub name: String,
    /// Number of files.
    pub files_count: Option<u32>,
    /// Whether custom instructions exist.
    pub has_instructions: bool,
    /// Number of files currently indexing.
    pub indexing_count: Option<u32>,
    /// Whether the project is shared.
    pub shared: bool,
    /// Whether selection is disabled.
    pub disabled: bool,
}
/// Configuration for project switcher.
#[non_exhaustive]
#[derive(Clone)]
pub struct ProjectSwitcherProps {
    /// Available projects.
    pub projects: Value<Vec<ChatProject>>,
    /// Selected project id.
    pub value: Bind<Option<String>>,
    /// Request a new project.
    pub on_create: Option<Callback<()>>,
    /// Manage the selected project.
    pub on_manage: Option<Callback<String>>,
    /// Allow clearing the selection.
    pub allow_none: Value<bool>,
    /// Label for no project.
    pub none_label: Value<String>,
    /// Projects are loading.
    pub loading: Value<bool>,
    /// Disable the trigger.
    pub disabled: Value<bool>,
    /// Use a compact trigger.
    pub compact: Value<bool>,
    /// Menu placement edge.
    pub side: gui::Side,
    /// Menu alignment.
    pub align: gui::SideAlign,
    /// Menu visibility.
    pub open: Bind<bool>,
}

impl Default for ProjectSwitcherProps {
    fn default() -> Self {
        Self {
            projects: Value::Fixed(Vec::new()),
            value: Bind::default_value(None),
            on_create: None,
            on_manage: None,
            allow_none: Value::Fixed(true),
            none_label: Value::Fixed("No project".into()),
            loading: Value::Fixed(false),
            disabled: Value::Fixed(false),
            compact: Value::Fixed(false),
            side: gui::Side::Bottom,
            align: gui::SideAlign::Start,
            open: Bind::default_value(false),
        }
    }
}

impl ProjectSwitcherProps {
    setters!(side: gui::Side, align: gui::SideAlign);
    reactive!(projects: Vec<ChatProject>, allow_none: bool, none_label: String, loading: bool, disabled: bool, compact: bool);
    handler!(on_create: (), on_manage: String);
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(value, Option<String>, value_model, default_value, on_value_change);
}

/// A dropdown for selecting the project associated with a chat.
pub fn project_switcher(props: ProjectSwitcherProps) -> Element {
    component(move || {
        let selected = use_model(props.value);
        let list = props.projects.clone();
        let title_list = list.clone();
        let no_project = props.none_label.clone();
        let title = move || {
            selected
                .get()
                .flatten()
                .and_then(|id| read(&title_list).into_iter().find(|p| p.id == id).map(|p| p.name))
                .unwrap_or_else(|| read(&no_project))
        };
        let compact_title = title.clone();
        let open = use_model(props.open);
        let shown = Signal::new(gui::untrack(|| open.get().unwrap_or_default()));
        let _sync = gui::watch(move || open.get().unwrap_or_default(), move |on, _| shown.set(*on));
        let choice = Signal::new(gui::untrack(|| selected.get().flatten().unwrap_or_default()));
        let _choice = gui::watch(
            move || selected.get().flatten().unwrap_or_default(),
            move |id, _| choice.set(id.clone()),
        );
        let data = move || (read(&list), read(&props.allow_none), read(&props.none_label));
        dynamic_view(data, move |(projects, allow_none, none_label)| {
            let compact_title = compact_title.clone();
            let title = title.clone();
            let compact = props.compact.clone();
            let disabled = props.disabled.clone();
            let loading = props.loading.clone();
            let on_create = props.on_create.clone();
            let on_manage = props.on_manage.clone();
            let update_open = move |value| {
                shown.set(open.get_untracked().unwrap_or_default());
                open.set(value);
            };
            menu()
                .open(shown)
                .on_open_change(update_open)
                .child(menu_trigger(
                    control("project-switcher-trigger", move || {
                        if read(&compact) { "▣".into() } else { compact_title() }
                    })
                    .aria_label(move || Some(title()))
                    .disabled(move || read(&disabled) || read(&loading)),
                ))
                .child(
                    menu_content()
                        .side(props.side)
                        .align(props.align)
                        .child(menu_label("Projects"))
                        .child(
                            shadcn::dropdown_menu_radio_group()
                                .model(choice)
                                .on_change(move |id: String| {
                                    choice.set(selected.get_untracked().flatten().unwrap_or_default());
                                    selected.set((!id.is_empty()).then_some(id));
                                })
                                .children({
                                    let mut items = Vec::new();
                                    if *allow_none {
                                        items.push(menu_radio_item(none_label, "", false));
                                    }
                                    items.extend(projects.iter().map(|p| {
                                        let label = format!(
                                            "{}{}{}{}{}",
                                            p.name,
                                            p.files_count.map(|n| format!(" · {n} files")).unwrap_or_default(),
                                            if p.has_instructions { " · Instructions" } else { "" },
                                            if p.shared { " · Shared" } else { "" },
                                            p.indexing_count
                                                .filter(|n| *n > 0)
                                                .map(|n| format!(" · Indexing {n}"))
                                                .unwrap_or_default()
                                        );
                                        menu_radio_item(&label, &p.id, p.disabled)
                                    }));
                                    items
                                }),
                        )
                        .children(on_create.into_iter().map(|f| {
                            menu_item("New project…", shadcn::MenuItem::default())
                                .on_select(move |_| {
                                    f.call(());
                                })
                                .child("New project…")
                        }))
                        .children(on_manage.into_iter().map(|f| {
                            menu_item("Project settings…", shadcn::MenuItem::default())
                                .on_select(move |_| {
                                    if let Some(id) = selected.get_untracked().flatten() {
                                        f.call(id);
                                    }
                                })
                                .child("Project settings…")
                        })),
                )
        })
    })
    .into_element()
}
