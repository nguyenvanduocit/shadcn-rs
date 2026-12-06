//! Prompt variables: a prompt template with `{{variable}}` chips, a test value per variable, a polite summary of the
//! missing ones, and a preview of the prompt exactly as the model gets it with filled values tinted.
//!
//! Variables follow the free prompt template rules (`{{name}}`, `{{ name }}`, `{{name:default}}`); one with a
//! default never counts as missing. Values for variables the template no longer uses are set aside under Not in the
//! template with a remove button instead of piling up. A chip selects the variable's first use in the template.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, TextField, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, FormControl, button};

use crate::composer::{ComposerTemplate, TemplatePart};
use crate::data::parts::{group_number, now};
use crate::playground::template_variables;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Details about one variable.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptVariableInfo {
    /// A line under its field.
    pub description: Option<String>,
    /// The field's placeholder.
    pub example: Option<String>,
    /// A text area instead of a line.
    pub multiline: bool,
}

impl PromptVariableInfo {
    /// No details yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    setters!(description: Option<String>, example: Option<String>, multiline: bool);
}

/// Edit the template, or see the filled prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PromptVariablesView {
    /// The template and the fields.
    #[default]
    Edit,
    /// The filled prompt.
    Preview,
}

/// Counts tokens in a text.
pub type CountTokens = Rc<dyn Fn(&str) -> usize>;

/// A prompt variables editor's props.
#[derive(Clone)]
#[non_exhaustive]
pub struct PromptVariablesProps {
    /// The template, controlled.
    pub value: Option<String>,
    /// The first template when the element keeps it.
    pub default_value: String,
    /// Told each template edit.
    pub on_value_change: Option<Callback<String>>,
    /// Test values by name, controlled.
    pub values: Option<Vec<(String, String)>>,
    /// The first test values when the element keeps them.
    pub default_values: Vec<(String, String)>,
    /// Told each change of the values.
    pub on_values_change: Option<Callback<Vec<(String, String)>>>,
    /// Optional details by name.
    pub variables: Vec<(String, PromptVariableInfo)>,
    /// Controlled view.
    pub view: Option<PromptVariablesView>,
    /// The first view.
    pub default_view: PromptVariablesView,
    /// Default: about four characters per token.
    pub count_tokens: Option<CountTokens>,
    /// Locks the template; values stay editable.
    pub read_only: bool,
}

impl std::fmt::Debug for PromptVariablesProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PromptVariablesProps")
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl PartialEq for PromptVariablesProps {
    fn eq(&self, o: &Self) -> bool {
        self.value == o.value
            && self.default_value == o.default_value
            && self.on_value_change == o.on_value_change
            && self.values == o.values
            && self.default_values == o.default_values
            && self.on_values_change == o.on_values_change
            && self.variables == o.variables
            && self.view == o.view
            && self.default_view == o.default_view
            && match (&self.count_tokens, &o.count_tokens) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.read_only == o.read_only
    }
}

impl Default for PromptVariablesProps {
    fn default() -> Self {
        Self {
            value: None,
            default_value: String::new(),
            on_value_change: None,
            values: None,
            default_values: Vec::new(),
            on_values_change: None,
            variables: Vec::new(),
            view: None,
            default_view: PromptVariablesView::Edit,
            count_tokens: None,
            read_only: false,
        }
    }
}

impl PromptVariablesProps {
    /// An editor starting with `template`.
    #[must_use]
    pub fn new(template: impl Into<String>) -> Self {
        Self {
            default_value: template.into(),
            ..Self::default()
        }
    }
    setters!(
        value: Option<String>,
        values: Option<Vec<(String, String)>>,
        default_values: Vec<(String, String)>,
        variables: Vec<(String, PromptVariableInfo)>,
        view: Option<PromptVariablesView>,
        default_view: PromptVariablesView,
        read_only: bool,
    );

    /// Tell `f` each template edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Tell `f` each change of the values.
    #[must_use]
    pub fn on_values_change(mut self, f: impl Fn(Vec<(String, String)>) + 'static) -> Self {
        self.on_values_change = Some(Callback::new(f));
        self
    }

    /// Count tokens with `f`.
    #[must_use]
    pub fn count_tokens(mut self, f: impl Fn(&str) -> usize + 'static) -> Self {
        self.count_tokens = Some(Rc::new(f));
        self
    }
}

fn value_of(values: &[(String, String)], name: &str) -> String {
    values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

/// Writes the whole set of test values, as (name, value) pairs.
type SetValues = Rc<dyn Fn(Vec<(String, String)>)>;

/// The byte range of the first use of `name` in `template`, braces included.
fn first_use(template: &str, name: &str) -> Option<(usize, usize)> {
    let mut from = 0_usize;
    while let Some(open) = template
        .get(from..)
        .and_then(|r| r.find("{{"))
        .map(|i| i.saturating_add(from))
    {
        let close = template
            .get(open..)
            .and_then(|r| r.find("}}"))
            .map(|i| i.saturating_add(open))?;
        let inner = template.get(open.saturating_add(2)..close).unwrap_or_default();
        let n = inner.split(':').next().unwrap_or_default().trim();
        if n == name {
            return Some((open, close.saturating_add(2)));
        }
        from = close.saturating_add(2);
    }
    None
}

/// A prompt variables editor.
#[must_use]
pub fn prompt_variables<M>(props: impl IntoValue<PromptVariablesProps, M>) -> Element {
    let source: Value<PromptVariablesProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let field = TextField::new(gui::untracked(|| {
            data.with(|p| p.value.clone().unwrap_or_else(|| p.default_value.clone()))
        }));
        let _ = gui::watch(
            move || data.with(|p| p.value.clone()),
            move |v, _| {
                if let Some(v) = v
                    && field.with_value(|t| t != v)
                {
                    field.set_text(v.clone());
                }
            },
        );
        let template = Computed::new(move || field.text());
        let local_values = Signal::new(gui::untracked(|| data.with(|p| p.default_values.clone())));
        let values = Computed::new(move || data.with(|p| p.values.clone()).unwrap_or_else(|| local_values.get()));
        let local_view = Signal::new(gui::untracked(|| data.with(|p| p.default_view)));
        let view = Computed::new(move || data.with(|p| p.view).unwrap_or_else(|| local_view.get()));
        let vars = Computed::new(move || template.with(|t| template_variables(t)));
        let missing = Computed::new(move || {
            vars.with(|vs| {
                values.with(|vals| {
                    vs.iter()
                        .filter(|v| v.default.is_none() && value_of(vals, &v.name).trim().is_empty())
                        .map(|v| v.name.clone())
                        .collect::<Vec<_>>()
                })
            })
        });
        let stray = Computed::new(move || {
            vars.with(|vs| {
                values.with(|vals| {
                    vals.iter()
                        .filter(|(n, _)| !vs.iter().any(|v| v.name == *n))
                        .map(|(n, _)| n.clone())
                        .collect::<Vec<_>>()
                })
            })
        });
        let filled = Computed::new(move || template.with(|t| values.with(|v| crate::playground::fill_template(t, v))));
        let tokens = Computed::new(move || {
            let text = filled.get();
            data.with(|p| {
                p.count_tokens
                    .as_ref()
                    .map_or_else(|| text.chars().count().div_ceil(4), |f| f(&text))
            })
        });
        let s1 = source.clone();
        let set_values: SetValues = Rc::new(move |v: Vec<(String, String)>| {
            let p = now(&s1);
            if p.values.is_none() {
                local_values.set(v.clone());
            }
            if let Some(f) = p.on_values_change {
                let _ = f.call(v);
            }
        });
        let set_one = {
            let set_values = set_values.clone();
            Rc::new(move |name: String, v: String| {
                let mut all = values.get_untracked();
                match all.iter_mut().find(|(n, _)| *n == name) {
                    Some(slot) => slot.1 = v,
                    None => all.push((name, v)),
                }
                set_values(all);
            })
        };
        let remove = {
            let set_values = set_values.clone();
            Rc::new(move |name: String| {
                let mut all = values.get_untracked();
                all.retain(|(n, _)| *n != name);
                set_values(all);
            })
        };
        let s2 = source.clone();
        let told = move |v: String| {
            if let Some(f) = now(&s2).on_value_change {
                let _ = f.call(v);
            }
        };
        let s3 = source;
        let set_view = move |v| {
            if now(&s3).view.is_none() {
                local_view.set(v);
            }
        };
        let select = move |name: String| {
            if let Some((a, b)) = template.with_untracked(|t| first_use(t, &name)) {
                field.edit.update(|e| {
                    e.place(a, false);
                    e.place(b, true);
                });
                field.focus.focus();
            }
        };
        let tab = move |label: &'static str, name: &'static str, v: PromptVariablesView| {
            let set = set_view.clone();
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named(name)
                .child(text(label))
                .on_click(move |_| set(v))
                .into_div()
                .aria_pressed(move || Some(view.get() == v))
                .background(move || {
                    if view.get() == v {
                        c.get().fill_active
                    } else {
                        gui::Color::TRANSPARENT
                    }
                })
        };
        div()
            .named("prompt-variables")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .padding(14.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(
                        div()
                            .role(Role::Group)
                            .aria_label("View")
                            .display(Display::Flex)
                            .gap(2.0)
                            .child(tab("Edit", "prompt-variables-edit", PromptVariablesView::Edit))
                            .child(tab("Preview", "prompt-variables-preview", PromptVariablesView::Preview)),
                    )
                    .child(div().flex_grow(1.0))
                    .child(
                        text_bound(move || {
                            format!("About {} tokens", group_number(crate::data::parts::fl(tokens.get()), 0))
                        })
                        .named("prompt-variables-tokens")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                    ),
            )
            .child(
                show(
                    move || view.get() == PromptVariablesView::Edit,
                    move || {
                        let told = told.clone();
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .child(
                                shadcn::textarea()
                                    .field(field)
                                    .named("prompt-variables-template")
                                    .read_only(move || data.with(|p| p.read_only))
                                    .on_change(move |v: String| told(v))
                                    .map(move |t| {
                                        t.aria_label("Prompt template")
                                            .min_height(110.0)
                                            .max_height(320.0)
                                            .font_family(move || c.mono())
                                            .text_size(13.0)
                                    }),
                            )
                            .child(
                                div()
                                    .named("prompt-variables-chips")
                                    .role(Role::List)
                                    .aria_label("Variables")
                                    .display(Display::Flex)
                                    .flex_wrap(true)
                                    .gap(6.0)
                                    .child(each(
                                        move || vars.with(|v| v.iter().map(|x| x.name.clone()).collect::<Vec<_>>()),
                                        Clone::clone,
                                        move |row| {
                                            let name = row.key();
                                            let n2 = name.clone();
                                            let lacking = {
                                                let name = name.clone();
                                                move || missing.with(|m| m.contains(&name))
                                            };
                                            let l2 = lacking.clone();
                                            div().role(Role::ListItem).child(
                                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                                    .named("prompt-variables-chip")
                                                    .aria_label(move || {
                                                        Some(format!(
                                                            "{{{{{n2}}}}}{}, select in template",
                                                            if lacking() { ", missing" } else { "" }
                                                        ))
                                                    })
                                                    .child(
                                                        text(format!("{{{{{name}}}}}"))
                                                            .font_family(move || c.mono())
                                                            .text_size(12.0)
                                                            .text_color(move || {
                                                                if l2() { c.get().status.amber.fg } else { c.get().fg }
                                                            }),
                                                    )
                                                    .on_click(move |_| select(name.clone())),
                                            )
                                        },
                                    )),
                            )
                            .into_element()
                    },
                )
                .or_else(move || preview(c, template, values))
                .into_element(),
            )
            .child(fields(c, data, vars, values, missing, set_one))
            .child(
                text_bound(move || {
                    missing.with(|m| match m.len() {
                        0 => "Every variable has a value.".to_owned(),
                        1 => format!("1 value missing: {}", m.join(", ")),
                        n => format!("{n} values missing: {}", m.join(", ")),
                    })
                })
                .named("prompt-variables-missing")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .text_size(12.5)
                .text_color(move || {
                    if missing.with(Vec::is_empty) {
                        c.get().fg_muted
                    } else {
                        c.get().status.amber.fg
                    }
                }),
            )
            .child(show(
                move || !stray.with(Vec::is_empty),
                move || {
                    let remove = remove.clone();
                    div()
                        .named("prompt-variables-stray")
                        .role(Role::Group)
                        .aria_label("Not in the template")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .child(
                            text("Not in the template")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(each(
                            move || stray.get(),
                            Clone::clone,
                            move |row| {
                                let name = row.key();
                                let remove = remove.clone();
                                let n2 = name.clone();
                                let n3 = name.clone();
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .child(
                                        text_bound(move || format!("{n3}: {}", values.with(|v| value_of(v, &n3))))
                                            .flex_grow(1.0)
                                            .text_size(12.5)
                                            .font_family(move || c.mono())
                                            .text_color(move || c.get().fg_muted),
                                    )
                                    .child(
                                        button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                            .named("prompt-variables-remove")
                                            .aria_label(format!("Remove the value for {n2}"))
                                            .child(icon(Icon::X).aria_hidden(true))
                                            .on_click(move |_| remove(name.clone())),
                                    )
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}

fn fields(
    c: ChatcnHandle,
    data: Computed<PromptVariablesProps>,
    vars: Computed<Vec<crate::playground::TemplateVariable>>,
    values: Computed<Vec<(String, String)>>,
    missing: Computed<Vec<String>>,
    set_one: Rc<dyn Fn(String, String)>,
) -> Div {
    div()
        .named("prompt-variables-fields")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(each(
            move || vars.with(|v| v.iter().map(|x| x.name.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |row| {
                let name = row.key();
                let set_one = set_one.clone();
                let info = {
                    let name = name.clone();
                    Computed::new(move || {
                        data.with(|p| p.variables.iter().find(|(n, _)| *n == name).map(|(_, i)| i.clone()))
                            .unwrap_or_default()
                    })
                };
                let default = {
                    let name = name.clone();
                    Computed::new(move || {
                        vars.with(|v| v.iter().find(|x| x.name == name).and_then(|x| x.default.clone()))
                    })
                };
                let current = {
                    let name = name.clone();
                    move || values.with(|v| value_of(v, &name))
                };
                let field = TextField::new(gui::untracked(current.clone()));
                let _ = gui::watch(current, move |v: &String, _| {
                    if field.with_value(|t| t != v) {
                        field.set_text(v.clone());
                    }
                });
                let lacking = {
                    let name = name.clone();
                    move || missing.with(|m| m.contains(&name))
                };
                let n2 = name.clone();
                let n3 = name.clone();
                let commit = move |v: String| set_one(n3.clone(), v);
                let placeholder = move || {
                    info.with(|i| i.example.clone())
                        .or_else(|| default.get().map(|d| format!("Default: {d}")))
                        .unwrap_or_default()
                };
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text(name)
                            .text_size(12.5)
                            .font_family(move || c.mono())
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        show(move || info.with(|i| i.multiline), {
                            let commit = commit.clone();
                            let n2 = n2.clone();
                            let lacking = lacking.clone();
                            move || {
                                let commit = commit.clone();
                                let n2 = n2.clone();
                                let lacking = lacking.clone();
                                shadcn::textarea()
                                    .field(field)
                                    .named("prompt-variables-value")
                                    .placeholder(placeholder)
                                    .on_change(move |v: String| commit(v))
                                    .map(move |t| {
                                        let n2 = n2.clone();
                                        let lacking = lacking.clone();
                                        t.aria_label(move || Some(format!("Test value for {n2}")))
                                            .aria_invalid(lacking)
                                            .min_height(60.0)
                                            .text_size(13.0)
                                    })
                            }
                        })
                        .or_else(move || {
                            let commit = commit.clone();
                            let n2 = n2.clone();
                            shadcn::input()
                                .field(field)
                                .named("prompt-variables-value")
                                .placeholder(placeholder)
                                .invalid(lacking.clone())
                                .on_change(move |v: String| commit(v))
                                .map(move |t| {
                                    let n2 = n2.clone();
                                    t.aria_label(move || Some(format!("Test value for {n2}")))
                                })
                        })
                        .into_element(),
                    )
                    .child(show(
                        move || info.with(|i| i.description.is_some()),
                        move || {
                            text_bound(move || info.with(|i| i.description.clone().unwrap_or_default()))
                                .text_size(11.5)
                                .text_color(move || c.get().fg_subtle)
                        },
                    ))
            },
        ))
}

fn preview(c: ChatcnHandle, template: Computed<String>, values: Computed<Vec<(String, String)>>) -> Div {
    // (text, filled, missing) runs in order.
    let runs = Computed::new(move || {
        template.with(|t| {
            let vars = template_variables(t);
            values.with(|vals| {
                ComposerTemplate::new("", "", t.as_str())
                    .parts()
                    .into_iter()
                    .map(|p| match p {
                        TemplatePart::Text(s) => (s, false, false),
                        TemplatePart::Slot { name, default } => {
                            let v = value_of(vals, &name);
                            if !v.trim().is_empty() {
                                (v, true, false)
                            } else if let Some(d) =
                                default.or_else(|| vars.iter().find(|x| x.name == name).and_then(|x| x.default.clone()))
                            {
                                (d, true, false)
                            } else {
                                (format!("{{{{{name}}}}}"), false, true)
                            }
                        }
                    })
                    .collect::<Vec<_>>()
            })
        })
    });
    div()
        .named("prompt-variables-filled")
        .role(Role::Region)
        .aria_label("Filled prompt")
        .padding(12.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .display(Display::Flex)
        .flex_wrap(true)
        .child(each(
            move || runs.with(|r| (0..r.len()).collect::<Vec<_>>()),
            |i| *i,
            move |row| {
                let i = row.key();
                let run = Computed::new(move || runs.with(|r| r.get(i).cloned()).unwrap_or_default());
                text_bound(move || run.with(|r| r.0.clone()))
                    .named("prompt-variables-run")
                    .text_size(13.0)
                    .font_family(move || c.mono())
                    .background(move || {
                        run.with(|r| {
                            if r.1 {
                                c.get().status.blue.bg
                            } else if r.2 {
                                c.get().status.amber.bg
                            } else {
                                gui::Color::TRANSPARENT
                            }
                        })
                    })
                    .text_color(move || {
                        if run.with(|r| r.2) {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg
                        }
                    })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_use_finds_a_variable_with_spaces_or_a_default() {
        assert_eq!(first_use("Hi {{ name }} and {{tone:calm}}", "name"), Some((3, 13)));
        assert_eq!(first_use("Hi {{ name }} and {{tone:calm}}", "tone"), Some((18, 31)));
        assert_eq!(first_use("Hi", "name"), None);
    }
}
