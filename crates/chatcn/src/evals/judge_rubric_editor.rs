//! Judge rubric editor: the rubric an LLM judge grades by. Weighted criteria, each with a name, what it checks and a
//! weight shown as its share of the total as you edit, a scale (1 to 5, 1 to 10, or pass or fail), and a test on one
//! sample before the rubric grades a dataset: each criterion comes back with its score and the judge's reason.
//!
//! The rubric is controlled (`value` with `on_value_change`) or kept by the editor (`default_value`). The test is the
//! app's: `on_test` hears the rubric and the app answers by setting `test`. A result carries the rubric it graded,
//! so a result for a rubric edited since says so instead of passing for the current one.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option};

use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One thing the judge checks.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RubricCriterion {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What the judge looks for.
    pub description: String,
    /// Its weight, 0 to 100; its share is this over the sum.
    pub weight: f64,
}

impl RubricCriterion {
    /// Criterion `id` named `name`, weighted `weight`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, weight: f64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            weight: clamp_weight(weight),
        }
    }
    setters!(description: String);
}

/// What a criterion is scored on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RubricScale {
    /// 1 to 5.
    #[default]
    FivePoint,
    /// 1 to 10.
    TenPoint,
    /// Pass or fail.
    PassFail,
}

impl RubricScale {
    const ALL: [Self; 3] = [Self::FivePoint, Self::TenPoint, Self::PassFail];

    const fn key(self) -> &'static str {
        match self {
            Self::FivePoint => "5",
            Self::TenPoint => "10",
            Self::PassFail => "pass",
        }
    }

    /// How it reads.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FivePoint => "1 to 5",
            Self::TenPoint => "1 to 10",
            Self::PassFail => "Pass or fail",
        }
    }

    /// A score on it in words (`4 of 5`, `Pass`).
    #[must_use]
    pub fn score(self, v: f64) -> String {
        match self {
            Self::FivePoint => format!("{} of 5", trim(v)),
            Self::TenPoint => format!("{} of 10", trim(v)),
            Self::PassFail => (if v >= 0.5 { "Pass" } else { "Fail" }).to_owned(),
        }
    }

    /// `v` as a share of the scale's top.
    fn share(self, v: f64) -> f64 {
        let top = match self {
            Self::FivePoint => 5.0,
            Self::TenPoint => 10.0,
            Self::PassFail => 1.0,
        };
        (v / top).clamp(0.0, 1.0)
    }
}

fn trim(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_owned)
}

/// The one clamp every weight goes through: finite, 0 to 100.
fn clamp_weight(w: f64) -> f64 {
    if w.is_finite() { w.clamp(0.0, 100.0) } else { 0.0 }
}

/// A rubric.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Rubric {
    /// The criteria in order.
    pub criteria: Vec<RubricCriterion>,
    /// What each is scored on.
    pub scale: RubricScale,
}

impl Rubric {
    /// `criteria` on `scale`.
    #[must_use]
    pub fn new(criteria: Vec<RubricCriterion>, scale: RubricScale) -> Self {
        Self { criteria, scale }
    }

    /// Criterion `id`'s share of the total weight, 0 to 1; even shares when every weight is zero.
    #[must_use]
    pub fn share(&self, id: &str) -> f64 {
        let total: f64 = self.criteria.iter().map(|c| c.weight).sum();
        let n = self.criteria.len();
        self.criteria.iter().find(|c| c.id == id).map_or(0.0, |c| {
            if total > 0.0 {
                c.weight / total
            } else if n > 0 {
                1.0 / crate::data::parts::fl(n)
            } else {
                0.0
            }
        })
    }
}

/// What the judge graded.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct RubricSample {
    /// What was asked.
    pub input: String,
    /// The answer graded.
    pub output: String,
}

impl RubricSample {
    /// `output` answering `input`.
    #[must_use]
    pub fn new(input: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            input: input.into(),
            output: output.into(),
        }
    }
}

/// One criterion's grade.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CriterionGrade {
    /// The criterion's id.
    pub id: String,
    /// Its score on the rubric's scale.
    pub score: f64,
    /// The judge's reason.
    pub reason: String,
}

impl CriterionGrade {
    /// Criterion `id` scored `score` because `reason`.
    #[must_use]
    pub fn new(id: impl Into<String>, score: f64, reason: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            score,
            reason: reason.into(),
        }
    }
}

/// Where the test on the sample is.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum RubricTest {
    /// Not run.
    #[default]
    Idle,
    /// The judge is grading.
    Running,
    /// Graded: the rubric it graded by and each criterion's grade.
    Done(Rubric, Vec<CriterionGrade>),
    /// The judge did not answer; the message says what to do.
    Failed(String),
}

/// A judge rubric editor's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct JudgeRubricEditorProps {
    /// The rubric, controlled; `None` lets the editor keep it.
    pub value: Option<Rubric>,
    /// The first rubric when the editor keeps it.
    pub default_value: Rubric,
    /// Told every edit.
    pub on_value_change: Option<Callback<Rubric>>,
    /// What the test grades.
    pub sample: Option<RubricSample>,
    /// Asked to grade the sample by the rubric; shows Test.
    pub on_test: Option<Callback<Rubric>>,
    /// The test, as the app reports it.
    pub test: RubricTest,
}

impl JudgeRubricEditorProps {
    setters!(value: Option<Rubric>, default_value: Rubric, sample: Option<RubricSample>, test: RubricTest);

    /// Tell `f` every edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Rubric) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Ask `f` to test the rubric.
    #[must_use]
    pub fn on_test(mut self, f: impl Fn(Rubric) + 'static) -> Self {
        self.on_test = Some(Callback::new(f));
        self
    }
}

type Commit = Rc<dyn Fn(Rubric)>;

/// An id no criterion has.
fn fresh_id(r: &Rubric) -> String {
    let mut n = r.criteria.len().saturating_add(1);
    loop {
        let id = format!("criterion-{n}");
        if r.criteria.iter().all(|c| c.id != id) {
            return id;
        }
        n = n.saturating_add(1);
    }
}

/// A judge rubric editor.
#[must_use]
pub fn judge_rubric_editor<M>(props: impl IntoValue<JudgeRubricEditorProps, M>) -> Element {
    let source: Value<JudgeRubricEditorProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_value.clone())));
        let rubric = Computed::new(move || data.with(|p| p.value.clone()).unwrap_or_else(|| local.get()));
        let s1 = source.clone();
        let commit: Commit = Rc::new(move |next: Rubric| {
            let p = now(&s1);
            if p.value.is_none() {
                local.set(next.clone());
            }
            if let Some(f) = p.on_value_change {
                let _ = f.call(next);
            }
        });
        let c_add = commit.clone();
        let c_scale = commit.clone();
        div()
            .named("judge-rubric-editor")
            .role(Role::Group)
            .aria_label("Judge rubric")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .gap(12.0)
                    .child(
                        text("Criteria")
                            .role(Role::Heading)
                            .text_size(14.0)
                            .font_weight(600)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(text("Scale").text_size(12.5).text_color(move || c.get().fg_muted))
                            .child(
                                native_select(|| {
                                    RubricScale::ALL
                                        .iter()
                                        .map(|s| native_select_option(s.key(), s.label()))
                                        .collect::<Vec<_>>()
                                })
                                .value(move || rubric.with(|r| r.scale.key().to_owned()))
                                .on_change(move |v: String| {
                                    if let Some(s) = RubricScale::ALL.into_iter().find(|s| s.key() == v) {
                                        let mut next = rubric.get_untracked();
                                        next.scale = s;
                                        c_scale(next);
                                    }
                                })
                                .class(|d, chevron| {
                                    (
                                        d.named("judge-rubric-editor-scale").aria_label("Scale").width(140.0),
                                        chevron,
                                    )
                                }),
                            ),
                    ),
            )
            .child(each(
                move || rubric.with(|r| r.criteria.iter().map(|k| k.id.clone()).collect::<Vec<_>>()),
                Clone::clone,
                move |row| criterion_row(c, rubric, commit.clone(), row.key()),
            ))
            .child(
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("judge-rubric-editor-add")
                        .child(icon(Icon::Plus).aria_hidden(true))
                        .child("Add criterion")
                        .on_click(move |_| {
                            let mut next = rubric.get_untracked();
                            let id = fresh_id(&next);
                            next.criteria.push(RubricCriterion::new(id, "", 10.0));
                            c_add(next);
                        }),
                ),
            )
            .child(test_block(c, data, rubric, source))
            .into_element()
    })
    .into_element()
}

/// A text field that follows the rubric and writes typing back.
fn field(read: impl Fn() -> String + Clone + 'static, multiline: bool) -> (shadcn::Input, Signal<String>) {
    let read2 = read.clone();
    let draft = Signal::new(gui::untracked(read2));
    let _ = gui::watch(read, move |v, _| {
        if draft.with_untracked(|d| d != v) {
            draft.set(v.clone());
        }
    });
    let input = if multiline { shadcn::textarea() } else { shadcn::input() };
    (input.model(draft), draft)
}

fn criterion_row(c: ChatcnHandle, rubric: Computed<Rubric>, commit: Commit, id: String) -> Div {
    let id = Rc::new(id);
    let me = {
        let id = id.clone();
        Computed::new(move || rubric.with(|r| r.criteria.iter().find(|k| *k.id == *id).cloned().unwrap_or_default()))
    };
    let number = {
        let id = id.clone();
        Computed::new(move || {
            rubric
                .with(|r| r.criteria.iter().position(|k| *k.id == *id))
                .map_or(0, |n| n.saturating_add(1))
        })
    };
    let share = {
        let id = id.clone();
        Computed::new(move || rubric.with(|r| r.share(&id)))
    };
    let commit_remove = commit.clone();
    let edit = {
        let id = id.clone();
        move |f: &dyn Fn(&mut RubricCriterion)| {
            let mut next = rubric.get_untracked();
            if let Some(k) = next.criteria.iter_mut().find(|k| *k.id == *id) {
                f(k);
                commit(next);
            }
        }
    };
    let edit = Rc::new(edit);
    let (name, _) = field(move || me.with(|k| k.name.clone()), false);
    let (desc, _) = field(move || me.with(|k| k.description.clone()), true);
    let (weight, _) = field(move || me.with(|k| trim(k.weight)), false);
    let (e1, e2, e3) = (edit.clone(), edit.clone(), edit);
    div()
        .named("judge-rubric-editor-criterion")
        .role(Role::Group)
        .aria_label(move || Some(format!("Criterion {}", number.get())))
        .display(Display::Flex)
        .gap(10.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    name.named("judge-rubric-editor-name")
                        .placeholder("Name")
                        .on_change(move |v: String| e1(&move |k: &mut RubricCriterion| k.name.clone_from(&v)))
                        .map(move |t| t.aria_label(move || Some(format!("Name, criterion {}", number.get())))),
                )
                .child(
                    desc.named("judge-rubric-editor-description")
                        .placeholder("What the judge looks for")
                        .on_change(move |v: String| e2(&move |k: &mut RubricCriterion| k.description.clone_from(&v)))
                        .map(move |t| {
                            t.aria_label(move || Some(format!("Description, criterion {}", number.get())))
                                .min_height(52.0)
                        }),
                ),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .gap(6.0)
                .width(96.0)
                .flex_shrink(0.0)
                .child(
                    weight
                        .named("judge-rubric-editor-weight")
                        .on_change(move |v: String| {
                            // Only a number commits; the one clamp keeps it in range.
                            if let Ok(w) = v.trim().parse::<f64>() {
                                let w = clamp_weight(w);
                                e3(&move |k: &mut RubricCriterion| k.weight = w);
                            }
                        })
                        .map(move |t| {
                            t.aria_label(move || Some(format!("Weight, criterion {}", number.get())))
                                .text_align(TextAlign::Right)
                        }),
                )
                .child(
                    text_bound(move || format!("{:.0}% of total", share.get() * 100.0))
                        .named("judge-rubric-editor-share")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconSm)
                        .named("judge-rubric-editor-remove")
                        .aria_label(move || {
                            let n = me.with(|k| k.name.clone());
                            Some(if n.is_empty() {
                                format!("Remove criterion {}", number.get())
                            } else {
                                format!("Remove {n}")
                            })
                        })
                        .child(icon(Icon::Trash2).aria_hidden(true))
                        .on_click(move |_| {
                            let mut next = rubric.get_untracked();
                            next.criteria.retain(|k| *k.id != *id);
                            commit_remove(next);
                        }),
                ),
        )
}

fn test_block(
    c: ChatcnHandle,
    data: Computed<JudgeRubricEditorProps>,
    rubric: Computed<Rubric>,
    source: Value<JudgeRubricEditorProps>,
) -> Div {
    let running = move || data.with(|p| p.test == RubricTest::Running);
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_top(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| p.sample.is_some()),
            move || {
                let source = source.clone();
                div()
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .justify_content(Justify::Between)
                    .gap(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .min_width(0.0)
                            .child(
                                text("Test on a sample")
                                    .text_size(13.0)
                                    .font_weight(600)
                                    .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        p.sample.as_ref().map(|s| format!("Q: {}", s.input)).unwrap_or_default()
                                    })
                                })
                                .named("judge-rubric-editor-sample-input")
                                .text_size(12.5)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        p.sample
                                            .as_ref()
                                            .map(|s| format!("A: {}", s.output))
                                            .unwrap_or_default()
                                    })
                                })
                                .named("judge-rubric-editor-sample-output")
                                .text_size(12.5)
                                .text_color(move || c.get().fg),
                            ),
                    )
                    .child(show(
                        move || data.with(|p| p.on_test.is_some()),
                        move || {
                            let source = source.clone();
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("judge-rubric-editor-test")
                                .child(show(running, || icon(Icon::LoaderCircle).aria_hidden(true)))
                                .child(text_bound(move || {
                                    if running() { "Testing" } else { "Test rubric" }.to_owned()
                                }))
                                .into_div()
                                .unavailable(running)
                                .on_click(move |_| {
                                    let p = now(&source);
                                    if p.test != RubricTest::Running
                                        && let Some(f) = p.on_test
                                    {
                                        let _ = f.call(rubric.get_untracked());
                                    }
                                })
                        },
                    ))
            },
        ))
        .child(results(c, data, rubric))
}

fn results(c: ChatcnHandle, data: Computed<JudgeRubricEditorProps>, rubric: Computed<Rubric>) -> Div {
    let done = Computed::new(move || match data.with(|p| p.test.clone()) {
        RubricTest::Done(r, g) => Some((r, g)),
        _ => None,
    });
    let overall = move || {
        done.with(|d| {
            d.as_ref().map(|(r, grades)| {
                let v: f64 = grades.iter().map(|g| r.share(&g.id) * r.scale.share(g.score)).sum();
                v
            })
        })
    };
    div()
        .named("judge-rubric-editor-results")
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(show(
            move || data.with(|p| matches!(p.test, RubricTest::Failed(_))),
            move || {
                div()
                    .named("judge-rubric-editor-error")
                    .display(Display::Flex)
                    .gap(8.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().status.red.bg)
                    .child(
                        icon(Icon::CircleAlert)
                            .aria_hidden(true)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(
                        text_bound(move || match data.with(|p| p.test.clone()) {
                            RubricTest::Failed(m) => format!("The judge did not answer. {m}"),
                            _ => String::new(),
                        })
                        .text_size(12.5)
                        .text_color(move || c.get().fg),
                    )
            },
        ))
        .child(show(
            move || done.with(Option::is_some),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .child(
                        text_bound(move || format!("Weighted score {:.0}%", overall().unwrap_or(0.0) * 100.0))
                            .named("judge-rubric-editor-overall")
                            .text_size(13.0)
                            .font_weight(600)
                            .text_color(move || c.get().fg),
                    )
                    .child(show(
                        move || done.with(|d| d.as_ref().is_some_and(|(r, _)| rubric.with(|now| now != r))),
                        move || {
                            text("The rubric changed after this test. Test again to grade by the current one.")
                                .named("judge-rubric-editor-stale")
                                .text_size(12.0)
                                .text_color(move || c.get().status.amber.fg)
                        },
                    ))
                    .child(each(
                        move || {
                            done.with(|d| {
                                d.as_ref()
                                    .map(|(_, g)| g.iter().map(|x| x.id.clone()).collect())
                                    .unwrap_or_else(Vec::new)
                            })
                        },
                        Clone::clone,
                        move |row| {
                            let id = row.key();
                            let line = Computed::new(move || {
                                done.with(|d| {
                                    d.as_ref().and_then(|(r, g)| {
                                        let grade = g.iter().find(|x| x.id == id)?;
                                        let name = r
                                            .criteria
                                            .iter()
                                            .find(|k| k.id == id)
                                            .map_or_else(|| id.clone(), |k| k.name.clone());
                                        Some((
                                            name,
                                            r.scale.score(grade.score),
                                            grade.reason.clone(),
                                            r.scale.share(grade.score),
                                        ))
                                    })
                                })
                                .unwrap_or_default()
                            });
                            div()
                                .named("judge-rubric-editor-grade")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .justify_content(Justify::Between)
                                        .gap(8.0)
                                        .child(
                                            text_bound(move || line.with(|l| l.0.clone()))
                                                .text_size(12.5)
                                                .font_weight(500)
                                                .text_color(move || c.get().fg),
                                        )
                                        .child(
                                            text_bound(move || line.with(|l| l.1.clone()))
                                                .text_size(12.5)
                                                .tabular_nums(true)
                                                .text_color(move || {
                                                    let t = c.get();
                                                    let s = line.with(|l| l.3);
                                                    if s >= 0.7 {
                                                        t.status.green.fg
                                                    } else if s >= 0.4 {
                                                        t.status.amber.fg
                                                    } else {
                                                        t.status.red.fg
                                                    }
                                                }),
                                        ),
                                )
                                .child(
                                    text_bound(move || line.with(|l| l.2.clone()))
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                        },
                    ))
            },
        ))
}
