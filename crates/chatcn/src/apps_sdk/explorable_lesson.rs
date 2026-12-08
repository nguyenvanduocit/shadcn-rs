//! A lesson whose drawing and prose share the same effective values.
use super::b31_parts::{AppWidgetStatus, range, shell};
use super::widget_skeletons::{action, column, heading, line, row};
use gui::prelude::*;
use gui::{Computed, Element, Signal};
use std::{collections::BTreeMap, rc::Rc};

/// Current values, keyed by parameter ID.
pub type LessonValues = BTreeMap<String, f64>;
/// Live data passed to the text and drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LessonFrame {
    /// Shown step index.
    pub step: usize,
    /// Effective normalized values.
    pub values: LessonValues,
    /// Effective values before the last change.
    pub previous: LessonValues,
}
/// Optional drawing factory, called once for the instance.
pub type LessonDrawing = Rc<dyn Fn(Computed<LessonFrame>) -> Element>;

/// One slider.
#[derive(Clone, Debug, PartialEq)]
pub struct LessonParam {
    /// Stable parameter ID.
    pub id: String,
    /// Accessible label.
    pub label: String,
    /// Inclusive minimum.
    pub min: f64,
    /// Inclusive maximum.
    pub max: f64,
    /// Keyboard and pointer increment.
    pub step: f64,
    /// Format the spoken slider value (called while drawing, so a derivation, not a callback).
    pub format: Option<gui::Derive<f64, String>>,
}
/// A step and its explanation.
#[derive(Clone, Debug, PartialEq)]
pub struct LessonStep {
    /// Stable ID.
    pub id: String,
    /// Short title.
    pub title: String,
    /// Explain the live picture (called while drawing, so a derivation, not a callback).
    pub text: gui::Derive<LessonFrame, String>,
    /// Values to apply when opening this step.
    pub values: LessonValues,
    /// Parameters highlighted by this step.
    pub focus: Vec<String>,
}
/// Step, parameters, text and drawing for an interactive lesson.
#[derive(Clone)]
#[non_exhaustive]
pub struct ExplorableLessonProps {
    /// Title.
    pub title: String,
    /// Params.
    pub params: Vec<LessonParam>,
    /// Steps.
    pub steps: Vec<LessonStep>,
    /// Drawing.
    pub drawing: Option<LessonDrawing>,
    /// Values.
    pub values: gui::Bind<LessonValues>,
    /// Step.
    pub step: gui::Bind<usize>,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Error.
    pub error: String,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
}
impl Default for ExplorableLessonProps {
    fn default() -> Self {
        Self {
            title: "Lesson".to_owned(),
            params: Default::default(),
            steps: Default::default(),
            drawing: Default::default(),
            values: Default::default(),
            step: Default::default(),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            error: "The lesson did not load.".to_owned(),
            on_retry: None,
        }
    }
}
impl ExplorableLessonProps {
    setters!(title: String, params: Vec<LessonParam>, steps: Vec<LessonStep>, drawing: Option<LessonDrawing>, error: String);
    /// Set the controlled or default values.
    pub fn values(mut self, v: impl Into<gui::Bind<LessonValues>>) -> Self {
        self.values = v.into();
        self
    }
    /// Set the controlled or default step.
    pub fn step(mut self, v: impl Into<gui::Bind<usize>>) -> Self {
        self.step = v.into();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
}

fn bounded(param: &LessonParam, v: f64) -> f64 {
    let min = param.min;
    let max = param.max;
    if !v.is_finite() {
        return min;
    }
    let step = param.step;
    if step.is_finite() && step > 0.0 {
        (min + ((v.clamp(min, max) - min) / step).round() * step).clamp(min, max)
    } else {
        v.clamp(min, max)
    }
}
/// Build the mounted lesson.
pub fn explorable_lesson(props: ExplorableLessonProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let step = gui::use_model(p.step);
        let values = gui::use_model(p.values);
        let load = Computed::new(move || crate::read(&p.status));
        let params = Rc::new(
            p.params
                .into_iter()
                .filter(|param| param.min.is_finite() && param.max.is_finite() && param.max >= param.min)
                .collect::<Vec<_>>(),
        );
        let parameters = params.clone();
        let live = Computed::new(move || {
            let raw = values.get().unwrap_or_default();
            parameters
                .iter()
                .map(|param| {
                    (
                        param.id.clone(),
                        bounded(param, raw.get(&param.id).copied().unwrap_or(param.min)),
                    )
                })
                .collect::<LessonValues>()
        });
        let previous = Signal::new(LessonValues::new());
        let _previous = gui::watch(move || live.get(), move |_, before| previous.set(before.clone()));
        let initial = move || previous.set(live.get());
        gui::on_mounted(initial);
        let steps = Rc::new(p.steps);
        let max = steps.len().saturating_sub(1);
        let index = move || step.get().unwrap_or(0).min(max);
        let frame = Computed::new(move || LessonFrame {
            step: index(),
            values: live.get(),
            previous: previous.get(),
        });
        let goto_steps = steps.clone();
        let go = Rc::new(move |index: usize| {
            if load.get() != AppWidgetStatus::Ready {
                return;
            }
            let Some(target) = goto_steps.get(index) else {
                return;
            };
            let patch = target.values.clone();
            gui::batch(|| {
                step.set(index);
                if step.get_untracked() == Some(index) && !patch.is_empty() {
                    values.update(|values| values.extend(patch));
                }
            });
        });
        let mut controls = column();
        for param in params.iter() {
            let ids = param.id.clone();
            let update = param.clone();
            let read = Computed::new({
                let ids = ids.clone();
                let min = param.min;
                move || live.with(|live| live.get(&ids).copied().unwrap_or(min))
            });
            let label = param.label.clone();
            let format = param.format.clone();
            let focused = steps.clone();
            controls = controls.child(
                column()
                    .opacity(move || {
                        if focused
                            .get(index())
                            .is_none_or(|step| step.focus.is_empty() || step.focus.contains(&ids))
                        {
                            1.0
                        } else {
                            0.55
                        }
                    })
                    .child(line(move || format!("{label} · {:.2}", read.get())))
                    .child(range(
                        "lesson-slider",
                        param.label.clone(),
                        (
                            param.min,
                            param.max,
                            if param.step > 0.0 && param.step.is_finite() {
                                param.step
                            } else {
                                1.0
                            },
                        ),
                        move || read.get(),
                        move || load.get() != AppWidgetStatus::Ready,
                        move |value| format.as_ref().map_or_else(|| format!("{value:.2}"), |f| f.call(value)),
                        move |value| {
                            if load.get() == AppWidgetStatus::Ready {
                                values.update(|all| {
                                    all.insert(update.id.clone(), bounded(&update, value));
                                });
                            }
                        },
                    )),
            );
        }
        let buttons = steps
            .iter()
            .enumerate()
            .map(|(at, item)| {
                let title = item.title.clone();
                let goto = go.clone();
                action("lesson-step", move || title.clone(), move || goto(at))
                    .aria_current(move || (index() == at).then_some(gui::AriaCurrent::Step))
            })
            .collect::<Vec<_>>();
        let prose = steps;
        let say = move || {
            prose.get(index()).map_or_else(
                || "No steps in this lesson".to_owned(),
                |step| step.text.call(frame.get()),
            )
        };
        let prev = go.clone();
        let mut body = column().child(heading(move || p.title.clone())).child(
            row()
                .role(gui::Role::Navigation)
                .aria_label("Lesson steps")
                .children(buttons),
        );
        if let Some(draw) = p.drawing {
            body = body.child(draw(frame));
        }
        body = body
            .child(
                gui::div()
                    .named("lesson-explanation")
                    .aria_live(gui::Live::Polite)
                    .child(line(say)),
            )
            .child(controls)
            .child(
                row()
                    .child(
                        action(
                            "lesson-previous",
                            || "Previous".to_owned(),
                            move || prev(index().saturating_sub(1)),
                        )
                        .disabled(move || index() == 0),
                    )
                    .child(
                        action(
                            "lesson-next",
                            || "Next".to_owned(),
                            move || go(index().saturating_add(1)),
                        )
                        .disabled(move || index() >= max),
                    ),
            );
        shell(
            "explorable-lesson",
            move || load.get(),
            move || p.error.clone(),
            p.on_retry,
            body,
        )
    })
    .into_element()
}
