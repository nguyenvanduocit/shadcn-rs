//! Settings-panel.
use super::parts::{button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SettingsPane {
    /// Its id, the panel's value while it is shown.
    pub value: String,
    /// Its name in the pane list.
    pub title: String,
    /// The line under its title.
    pub description: String,
    /// A short note beside its name (a count, a status).
    pub meta: Option<String>,
    /// Its icon in the pane list.
    pub icon: Option<gui::Icon>,
    /// Its groups of rows.
    pub groups: Vec<SettingsGroup>,
}

impl SettingsPane {
    setters!(value: String, title: String, description: String, meta: Option<String>, icon: Option<gui::Icon>, groups: Vec<SettingsGroup>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SettingsGroup {
    /// The group's heading.
    pub title: String,
    /// The line under its heading.
    pub description: String,
    /// Its rows.
    pub rows: Vec<SettingsRow>,
}

impl SettingsGroup {
    setters!(title: String, description: String, rows: Vec<SettingsRow>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SettingsRow {
    /// What the row sets.
    pub label: String,
    /// The line under its label.
    pub description: String,
    /// A quiet note after the description.
    pub note: String,
    /// Whether its control takes no input.
    pub disabled: bool,
    /// Whether the control sits under the label instead of beside it.
    pub stacked: bool,
    /// The switch's state; none for a row without a switch.
    pub checked: Option<bool>,
    /// Called with the switch's new state.
    pub on_checked_change: Option<gui::Callback<bool>>,
}

impl SettingsRow {
    setters!(label: String, description: String, note: String, disabled: bool, stacked: bool, checked: Option<bool>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_checked_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_checked_change = Some(gui::Callback::new(f));
        self
    }
}
/// Options and live data for settings-panel.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SettingsPanelProps {
    /// The shown pane, when the app owns it.
    pub value: Option<String>,
    /// The pane shown first, when the panel owns it.
    pub default_value: String,
    /// Called with the pane the user opens.
    pub on_value_change: Option<gui::Callback<String>>,
    /// The panel's heading.
    pub title: String,
    /// Its panes.
    pub sections: Vec<SettingsPane>,
    /// A quiet line at the foot of the pane list.
    pub footer: Option<String>,
    /// Whether the pane list stands beside the pane (true) or above it.
    pub vertical: bool,
}
impl Default for SettingsPanelProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            title: "Settings".into(),
            sections: Default::default(),
            footer: Default::default(),
            vertical: true,
        }
    }
}
impl SettingsPanelProps {
    setters!(value: Option<String>, default_value: String, title: String, sections: Vec<SettingsPane>, footer: Option<String>, vertical: bool);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the settings-panel.
pub fn settings_panel<M>(props: impl IntoValue<SettingsPanelProps, M>) -> Element {
    let props: Value<SettingsPanelProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let selected = Signal::new(data.with_untracked(|p| p.default_value.clone()));
        let active = Computed::new(move || {
            data.with(|p| {
                let id = p.value.clone().unwrap_or_else(|| selected.get());
                if p.sections.iter().any(|s| s.value == id) {
                    id
                } else {
                    p.sections.first().map(|s| s.value.clone()).unwrap_or_default()
                }
            })
        });
        let sections = Computed::new(move || data.with(|p| p.sections.clone()));
        let pane = Computed::new(move || {
            sections.with(|s| s.iter().find(|s| s.value == active.get()).cloned().unwrap_or_default())
        });
        let groups = Computed::new(move || pane.with(|p| p.groups.clone()));
        let pick = move |id: String| {
            if latest.now(|p| p.value.is_none()) {
                selected.set(id.clone());
            }
            if let Some(f) = latest.now(|p| p.on_value_change.clone()) {
                f.call(id);
            }
        };
        card("settings-panel")
            .flex_direction(move || {
                if data.with(|p| p.vertical) {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .child(
                col(6.0)
                    .role(Role::TabList)
                    .child(heading(move || data.with(|p| p.title.clone())))
                    .child(windowed(
                        32.0,
                        280.0,
                        sections,
                        |p| p.value.clone(),
                        move |p| {
                            button_label("settings-panel-nav-item", move || {
                                p.with(|p| {
                                    p.meta
                                        .as_ref()
                                        .map_or_else(|| p.title.clone(), |m| format!("{} · {m}", p.title))
                                })
                            })
                            .role(Role::Tab)
                            .aria_selected(move || Some(p.with(|p| p.value == active.get())))
                            .on_click(move |_| pick(p.with_untracked(|p| p.value.clone())))
                            .on_key_down(move |e| {
                                let vertical = data.with_untracked(|p| p.vertical);
                                let forward = match e.key {
                                    gui::Key::Named(gui::NamedKey::ArrowDown) if vertical => true,
                                    gui::Key::Named(gui::NamedKey::ArrowUp) if vertical => false,
                                    gui::Key::Named(gui::NamedKey::ArrowRight) if !vertical => true,
                                    gui::Key::Named(gui::NamedKey::ArrowLeft) if !vertical => false,
                                    _ => return false,
                                };
                                let id = active.get_untracked();
                                let next = sections.with_untracked(|s| {
                                    let pos = s.iter().position(|p| p.value == id)?;
                                    let dest = if forward {
                                        s.get(pos.saturating_add(1)).or_else(|| s.first())
                                    } else {
                                        pos.checked_sub(1).and_then(|i| s.get(i)).or_else(|| s.last())
                                    };
                                    dest.map(|v| v.value.clone())
                                });
                                if let Some(next) = next {
                                    pick(next);
                                }
                                true
                            })
                        },
                    ))
                    .child(quiet(c, move || data.with(|p| p.footer.clone().unwrap_or_default()))),
            )
            .child(
                col(10.0)
                    .named("settings-panel-pane")
                    .role(Role::TabPanel)
                    .flex_grow(1.0)
                    .child(heading(move || pane.with(|p| p.title.clone())))
                    .child(quiet(c, move || pane.with(|p| p.description.clone())))
                    .child(windowed(
                        80.0,
                        420.0,
                        groups,
                        |g| g.title.clone(),
                        move |g| {
                            let rows = Computed::new(move || g.with(|g| g.rows.clone()));
                            col(6.0)
                                .child(heading(move || g.with(|g| g.title.clone())))
                                .child(quiet(c, move || g.with(|g| g.description.clone())))
                                .child(windowed(
                                    42.0,
                                    240.0,
                                    rows,
                                    |r| r.label.clone(),
                                    move |r| {
                                        row(8.0)
                                            .flex_direction(move || {
                                                if r.with(|r| r.stacked) {
                                                    FlexDirection::Column
                                                } else {
                                                    FlexDirection::Row
                                                }
                                            })
                                            .child(
                                                col(4.0)
                                                    .child(heading(move || r.with(|r| r.label.clone())))
                                                    .child(quiet(c, move || r.with(|r| r.description.clone())))
                                                    .child(quiet(c, move || r.with(|r| r.note.clone()))),
                                            )
                                            .child(show(
                                                move || r.with(|r| r.checked.is_some()),
                                                move || {
                                                    shadcn::switch()
                                                        .checked(move || r.with(|r| r.checked.unwrap_or_default()))
                                                        .disabled(move || r.with(|r| r.disabled))
                                                        .class(move |v| {
                                                            v.aria_label(move || Some(r.with(|r| r.label.clone())))
                                                        })
                                                        .on_change(move |v| {
                                                            if let Some(f) =
                                                                r.with_untracked(|r| r.on_checked_change.clone())
                                                            {
                                                                f.call(v);
                                                            }
                                                        })
                                                },
                                            ))
                                    },
                                ))
                        },
                    )),
            )
    })
    .into_element()
}
