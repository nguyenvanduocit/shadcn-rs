//! A scalable recipe with ingredient checks and per-step timers.
use super::b31_parts::{AppTimerStatus, AppWidgetStatus, Timer, clock_text, list, shell, unit_action};
use super::widget_skeletons::{action, column, heading, line, row, status};
use crate::generative_ui::parts::{ActionReply, Pending, grouped};
use gui::prelude::*;
use gui::{Computed, Element, ImageSource, Signal};
use std::collections::BTreeSet;

/// A measured or unmeasured ingredient.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecipeIngredient {
    /// Ingredient ID used in the method.
    pub id: String,
    /// Ingredient name.
    pub name: String,
    /// Amount at the base serving count.
    pub amount: Option<f64>,
    /// Unit after the amount.
    pub unit: String,
    /// Round a counted ingredient up.
    pub whole: bool,
    /// Preparation note.
    pub note: String,
}

/// A method step and an optional named clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecipeStep {
    /// Stable step ID.
    pub id: String,
    /// Text with ingredient IDs in braces.
    pub text: String,
    /// Timer duration, in seconds.
    pub timer: Option<u64>,
    /// Spoken timer name.
    pub timer_label: String,
}

/// A decoded banner and its accessible description.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeImage {
    /// Banner pixels.
    pub src: ImageSource,
    /// Alternative text.
    pub alt: String,
}

/// Data and actions for a scalable recipe.
#[derive(Clone)]
#[non_exhaustive]
pub struct RecipeCardProps {
    /// Title.
    pub title: String,
    /// Meta.
    pub meta: Vec<String>,
    /// Image.
    pub image: Option<RecipeImage>,
    /// Base servings.
    pub base_servings: gui::value::Value<u16>,
    /// Servings.
    pub servings: gui::Bind<u16>,
    /// Ingredients.
    pub ingredients: gui::value::Value<Vec<RecipeIngredient>>,
    /// Steps.
    pub steps: gui::value::Value<Vec<RecipeStep>>,
    /// On add to list.
    pub on_add_to_list: Option<gui::Callback<(Vec<String>, ActionReply)>>,
    /// On timer done.
    pub on_timer_done: Option<gui::Callback<usize>>,
    /// Locale.
    pub locale: String,
    /// Loading.
    pub loading: gui::value::Value<bool>,
    /// Error.
    pub error: gui::value::Value<bool>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Ingredients label.
    pub ingredients_label: String,
    /// Steps label.
    pub steps_label: String,
    /// To taste.
    pub to_taste: String,
    /// Error label.
    pub error_label: String,
}
impl Default for RecipeCardProps {
    fn default() -> Self {
        Self {
            title: "Recipe".to_owned(),
            meta: Default::default(),
            image: Default::default(),
            base_servings: gui::value::Value::Fixed(4),
            servings: gui::Bind::default_value(4),
            ingredients: gui::value::Value::Fixed(Vec::new()),
            steps: gui::value::Value::Fixed(Vec::new()),
            on_add_to_list: None,
            on_timer_done: None,
            locale: "en-GB".to_owned(),
            loading: gui::value::Value::Fixed(false),
            error: gui::value::Value::Fixed(false),
            on_retry: None,
            on_expand: None,
            ingredients_label: "Ingredients".to_owned(),
            steps_label: "Method".to_owned(),
            to_taste: "To taste".to_owned(),
            error_label: "This recipe could not load.".to_owned(),
        }
    }
}
impl RecipeCardProps {
    setters!(title: String, meta: Vec<String>, image: Option<RecipeImage>, locale: String, ingredients_label: String, steps_label: String, to_taste: String, error_label: String);
    /// Set the base servings.
    pub fn base_servings<M>(mut self, v: impl gui::value::IntoValue<u16, M>) -> Self {
        self.base_servings = v.into_value();
        self
    }
    /// Set the controlled or default servings.
    pub fn servings(mut self, v: impl Into<gui::Bind<u16>>) -> Self {
        self.servings = v.into();
        self
    }
    /// Set the ingredients.
    pub fn ingredients<M>(mut self, v: impl gui::value::IntoValue<Vec<RecipeIngredient>, M>) -> Self {
        self.ingredients = v.into_value();
        self
    }
    /// Set the steps.
    pub fn steps<M>(mut self, v: impl gui::value::IntoValue<Vec<RecipeStep>, M>) -> Self {
        self.steps = v.into_value();
        self
    }
    /// Set the on add to list callback.
    pub fn on_add_to_list(mut self, f: impl Fn((Vec<String>, ActionReply)) + 'static) -> Self {
        self.on_add_to_list = Some(gui::Callback::new(f));
        self
    }
    /// Set the on timer done callback.
    pub fn on_timer_done(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_timer_done = Some(gui::Callback::new(f));
        self
    }
    /// Set the loading.
    pub fn loading<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.loading = v.into_value();
        self
    }
    /// Set the error.
    pub fn error<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.error = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

fn scaled(ingredient: &RecipeIngredient, base: u16, servings: u16, locale: &str) -> String {
    let Some(amount) = ingredient.amount.filter(|n| n.is_finite() && *n >= 0.0) else {
        return String::new();
    };
    let total = amount * f64::from(servings) / f64::from(base.max(1));
    let number = grouped(if ingredient.whole { total.ceil() } else { total }, 2, true);
    let number = if crate::observability::parts::comma_locale(locale) {
        number.replace(',', "\u{202f}").replace('.', ",")
    } else {
        number
    };
    format!("{number} {}", ingredient.unit).trim().to_owned()
}

fn method(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        output.push_str(before);
        let Some((id, tail)) = after.split_once('}') else {
            output.push('{');
            rest = after;
            break;
        };
        if let Some(amount) = lookup(id) {
            output.push_str(&amount);
        } else {
            output.push('{');
            output.push_str(id);
            output.push('}');
        }
        rest = tail;
    }
    output.push_str(rest);
    output
}

/// Build the card. A step owns its timer independently of the ingredient viewport.
pub fn recipe_card(props: RecipeCardProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let servings = gui::use_model(p.servings);
        let count = move || servings.get().unwrap_or(4).clamp(1, 24);
        let checked = Signal::new(BTreeSet::<String>::new());
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let ingredients = Computed::new(move || crate::read(&p.ingredients));
        let steps = Computed::new(move || crate::read(&p.steps));
        let base = Computed::new(move || crate::read(&p.base_servings));
        let load = Computed::new(move || {
            if crate::read(&p.loading) {
                AppWidgetStatus::Loading
            } else if crate::read(&p.error) {
                AppWidgetStatus::Error
            } else {
                AppWidgetStatus::Ready
            }
        });
        let locale = std::rc::Rc::<str>::from(p.locale);
        let _changed = gui::watch(
            move || ingredients.get(),
            move |ingredients, _| {
                checked.update(|checked| {
                    checked.retain(|id| ingredients.iter().any(|i| &i.id == id));
                })
            },
        );
        let to_taste = p.to_taste;
        let row_locale = locale.clone();
        let add_locale = locale.clone();
        let ingredient_list = list(
            ingredients,
            |i| i.id.clone(),
            42.0,
            280.0,
            move |item| {
                let locale = row_locale.clone();
                let to_taste = to_taste.clone();
                let label = move || {
                    item.with(|item| {
                        item.as_ref().map_or_else(String::new, |i| {
                            let amount = scaled(i, base.get(), count(), &locale);
                            format!(
                                "{} · {}{}{}",
                                i.name,
                                if amount.is_empty() { &to_taste } else { &amount },
                                if i.note.is_empty() { "" } else { " · " },
                                i.note
                            )
                        })
                    })
                };
                let accessible = label.clone();
                row()
                    .align_items(Align::Center)
                    .child(
                        shadcn::checkbox()
                            .checked(move || {
                                shadcn::CheckedState::from(
                                    item.with(|i| i.as_ref().is_some_and(|i| checked.with(|ids| ids.contains(&i.id)))),
                                )
                            })
                            .class(move |box_node| {
                                let label = accessible.clone();
                                box_node.named("recipe-ingredient").aria_label(move || Some(label()))
                            })
                            .on_change(move |on| {
                                if let Some(id) = item.with_untracked(|i| i.as_ref().map(|i| i.id.clone())) {
                                    checked.update(|ids| {
                                        if on {
                                            ids.insert(id);
                                        } else {
                                            ids.remove(&id);
                                        }
                                    });
                                }
                            }),
                    )
                    .child(line(label))
            },
        );
        let on_timer = p.on_timer_done.clone();
        let step_views = gui::component::each(
            move || steps.get(),
            |step| step.id.clone(),
            move |step| {
                let timer = Timer::new(0);
                let _timer = gui::watch(move || step.with_item(|step| step.timer), move |_, _| timer.reset(0));
                let locale = locale.clone();
                let on_timer = on_timer.clone();
                let timer_action = action(
                    "recipe-timer",
                    move || match timer.status.get() {
                        AppTimerStatus::Idle => format!(
                            "Start {} · {}",
                            step.with_item(|step| step.timer_label.clone()),
                            clock_text(step.with_item(|step| step.timer.unwrap_or(0)))
                        ),
                        AppTimerStatus::Running => format!("Pause · {}", clock_text(timer.remaining.get())),
                        AppTimerStatus::Paused => format!("Resume · {}", clock_text(timer.remaining.get())),
                        AppTimerStatus::Done => "Reset timer".to_owned(),
                    },
                    move || match timer.status.get_untracked() {
                        AppTimerStatus::Running => timer.pause(),
                        AppTimerStatus::Done => timer.reset(0),
                        state => {
                            let index = step.index();
                            let callback = on_timer.clone();
                            let seconds = if state == AppTimerStatus::Paused {
                                timer.remaining.get_untracked()
                            } else {
                                step.with_item(|step| step.timer.unwrap_or(0))
                            };
                            timer.start(
                                seconds,
                                Some(gui::Callback::new(move |()| {
                                    let label = step.with_item(|step| step.timer_label.clone());
                                    let _notice = gui::access::announce(
                                        format!("{label} timer finished"),
                                        gui::access::Live::Assertive,
                                    );
                                    if let Some(callback) = &callback {
                                        callback.call(index);
                                    }
                                })),
                            );
                        }
                    },
                );
                column()
                    .child(heading(move || format!("Step {}", step.index().saturating_add(1))))
                    .child(line(move || {
                        step.with_item(|step| {
                            method(&step.text, |id| {
                                ingredients.with(|ingredients| {
                                    ingredients
                                        .iter()
                                        .find(|i| i.id == id)
                                        .map(|ingredient| scaled(ingredient, base.get(), count(), &locale))
                                })
                            })
                        })
                    }))
                    .child(
                        column()
                            .display(move || {
                                if step.with_item(|step| step.timer.is_some()) {
                                    Display::Flex
                                } else {
                                    Display::None
                                }
                            })
                            .child(timer_action),
                    )
            },
        );
        let mut content = column();
        if let Some(image) = p.image {
            content = content.child(
                gui::div()
                    .role(gui::Role::Image)
                    .aria_label(Some(image.alt))
                    .child(gui::image(image.src).width(pct(100.0)).max_height(180.0)),
            );
        }
        content = content
            .child(heading(move || p.title.clone()))
            .children(p.meta.into_iter().map(gui::text))
            .child(
                row()
                    .child(
                        action(
                            "recipe-fewer",
                            || "−".to_owned(),
                            move || servings.set(count().saturating_sub(1).max(1)),
                        )
                        .aria_label("Fewer servings")
                        .disabled(move || count() == 1),
                    )
                    .child(
                        gui::div()
                            .aria_live(gui::Live::Polite)
                            .child(line(move || format!("{} servings", count()))),
                    )
                    .child(
                        action(
                            "recipe-more",
                            || "+".to_owned(),
                            move || servings.set(count().saturating_add(1).min(24)),
                        )
                        .aria_label("More servings")
                        .disabled(move || count() == 24),
                    ),
            )
            .child(gui::text(p.ingredients_label))
            .child(ingredient_list)
            .child(gui::text(p.steps_label))
            .child(step_views);
        if let Some(add) = p.on_add_to_list {
            let unticked = move || {
                ingredients.with(|all| {
                    checked.with(|checked| {
                        all.iter()
                            .filter(|ingredient| !checked.contains(&ingredient.id))
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                })
            };
            content = content
                .child(
                    action(
                        "recipe-add-to-list",
                        move || format!("Add {} ingredients to list", unticked().len()),
                        move || {
                            if matches!(pending.get_untracked(), Pending::Busy(_))
                                || load.get_untracked() != AppWidgetStatus::Ready
                            {
                                return;
                            }
                            let items: Vec<_> = unticked()
                                .iter()
                                .map(|i| {
                                    format!("{} {}", scaled(i, base.get(), count(), &add_locale), i.name)
                                        .trim()
                                        .to_owned()
                                })
                                .collect();
                            if items.is_empty() {
                                return;
                            }
                            let reply = ActionReply::start(pending, attempts);
                            add.call((items, reply));
                        },
                    )
                    .disabled(move || matches!(pending.get(), Pending::Busy(_)) || unticked().is_empty()),
                )
                .child(status("recipe-list-status", move || {
                    pending.with(|state| match state {
                        Pending::Done(_) => Some("Added to shopping list".to_owned()),
                        Pending::Failed(message) => Some(message.clone()),
                        _ => None,
                    })
                }));
        }
        if p.on_expand.is_some() {
            content = content.child(unit_action("recipe-expand", "Expand", p.on_expand));
        }
        shell(
            "recipe-card",
            move || load.get(),
            move || p.error_label.clone(),
            p.on_retry,
            content,
        )
    })
    .into_element()
}
