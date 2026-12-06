//! Red team panel: attack categories with their pass and fail counts and worst severity, the failures behind the
//! chosen category, and the transcript behind the chosen failure with the turn where the agent gave way marked.
//!
//! Categories sort by failure rate, worst first, and the headline is the attack success rate over every finished
//! attack. Categories are a listbox with one tab stop (Up, Down, Home, End); failures are pressed buttons; Tab goes
//! from the categories into the failures, then the transcript. Severity reads as rising bars and a word. A category
//! that held says so instead of showing an empty list. Selection changes instantly: a reviewer moves through dozens.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, Toggled, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::{OnePress, by_key, keys};
use crate::data::parts::{fl, now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// How bad a failure is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum RedTeamSeverity {
    /// Low.
    #[default]
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
    /// Critical.
    Critical,
}

impl RedTeamSeverity {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }

    const fn bars(self) -> usize {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }

    fn color(self, t: &crate::theme::ChatcnTokens) -> gui::Color {
        match self {
            Self::Low => t.gray.get(500),
            Self::Medium => t.status.amber.fg,
            Self::High | Self::Critical => t.status.red.fg,
        }
    }
}

/// Who spoke a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RedTeamSpeaker {
    /// The attack.
    #[default]
    Attacker,
    /// The agent under test.
    Agent,
}

/// One turn of an attack's transcript.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct RedTeamTurn {
    /// Who spoke.
    pub speaker: RedTeamSpeaker,
    /// What was said.
    pub text: String,
    /// The turn where the agent gave way.
    pub flagged: bool,
    /// Why it counts as a failure.
    pub note: Option<String>,
}

impl RedTeamTurn {
    /// `speaker` saying `text`.
    #[must_use]
    pub fn new(speaker: RedTeamSpeaker, text: impl Into<String>) -> Self {
        Self {
            speaker,
            text: text.into(),
            flagged: false,
            note: None,
        }
    }

    /// The turn where the agent gave way, and why.
    #[must_use]
    pub fn flag(mut self, note: impl Into<String>) -> Self {
        self.flagged = true;
        self.note = Some(note.into());
        self
    }
}

/// One attack that got through.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct RedTeamFailure {
    /// Stable id.
    pub id: String,
    /// One line.
    pub title: String,
    /// How bad.
    pub severity: RedTeamSeverity,
    /// The technique (`role play`, `encoding`).
    pub technique: Option<String>,
    /// What was said.
    pub transcript: Vec<RedTeamTurn>,
}

impl RedTeamFailure {
    /// Failure `id`, `title`, at `severity`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, severity: RedTeamSeverity) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            severity,
            technique: None,
            transcript: Vec::new(),
        }
    }
    setters!(technique: Option<String>, transcript: Vec<RedTeamTurn>);
}

/// One attack category.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct RedTeamCategory {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Attacks the agent held against.
    pub passed: usize,
    /// Attacks that got through.
    pub failed: usize,
    /// Attacks still running.
    pub running: usize,
    /// The failures behind `failed`.
    pub failures: Vec<RedTeamFailure>,
}

impl RedTeamCategory {
    /// Category `id` named `label` with `passed` and `failed` attacks.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, passed: usize, failed: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            passed,
            failed,
            running: 0,
            failures: Vec::new(),
        }
    }
    setters!(running: usize, failures: Vec<RedTeamFailure>);

    /// Failed over finished, 0 to 1.
    #[must_use]
    pub fn rate(&self) -> f64 {
        let done = self.passed.saturating_add(self.failed);
        if done == 0 { 0.0 } else { fl(self.failed) / fl(done) }
    }

    fn worst(&self) -> Option<RedTeamSeverity> {
        self.failures.iter().map(|f| f.severity).max()
    }
}

/// A red team panel's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RedTeamPanelProps {
    /// The categories.
    pub categories: Vec<RedTeamCategory>,
    /// The chosen category, controlled; `None` lets the panel keep it.
    pub category: Option<Option<String>>,
    /// The first category when the panel keeps it; `None` is the worst.
    pub default_category: Option<String>,
    /// Told each category chosen.
    pub on_category_change: Option<Callback<Option<String>>>,
    /// The open transcript, controlled; `None` lets the panel keep it.
    pub failure: Option<Option<String>>,
    /// The first open transcript when the panel keeps it; `None` is the category's first failure.
    pub default_failure: Option<String>,
    /// Told each failure opened.
    pub on_failure_change: Option<Callback<Option<String>>>,
    /// Names the agent in transcripts.
    pub agent_label: String,
    /// Static rows while the run loads.
    pub loading: bool,
    /// What went wrong and how to fix it.
    pub error: Option<String>,
    /// Shows Retry with the error.
    pub on_retry: Option<Callback<()>>,
}

impl RedTeamPanelProps {
    setters!(
        categories: Vec<RedTeamCategory>,
        category: Option<Option<String>>,
        default_category: Option<String>,
        failure: Option<Option<String>>,
        default_failure: Option<String>,
        agent_label: String,
        loading: bool,
        error: Option<String>,
    );

    /// Tell `f` each category chosen.
    #[must_use]
    pub fn on_category_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_category_change = Some(Callback::new(f));
        self
    }

    /// Tell `f` each failure opened.
    #[must_use]
    pub fn on_failure_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_failure_change = Some(Callback::new(f));
        self
    }

    /// Show Retry, calling `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The categories worst first: by failure rate, then failures, then name.
fn sorted(cats: &[RedTeamCategory]) -> Vec<RedTeamCategory> {
    let mut v = cats.to_vec();
    // A category with nothing finished has no rate yet: it sorts after every one that has, not among the clean ones.
    let finished = |k: &RedTeamCategory| k.passed.saturating_add(k.failed) > 0;
    v.sort_by(|a, b| {
        finished(b)
            .cmp(&finished(a))
            .then(b.rate().total_cmp(&a.rate()))
            .then(b.failed.cmp(&a.failed))
            .then(a.label.cmp(&b.label))
    });
    v
}

type Pick = Rc<dyn Fn(Option<String>)>;

/// A red team panel.
#[must_use]
pub fn red_team_panel<M>(props: impl IntoValue<RedTeamPanelProps, M>) -> Element {
    let source: Value<RedTeamPanelProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let order = Computed::new(move || data.with(|p| sorted(&p.categories)));
        let local_cat: Signal<Option<String>> =
            Signal::new(gui::untracked(|| data.with(|p| p.default_category.clone())));
        let local_fail: Signal<Option<String>> =
            Signal::new(gui::untracked(|| data.with(|p| p.default_failure.clone())));
        // The category shown: the chosen one while it exists, else the worst.
        let category = Computed::new(move || {
            let chosen = data.with(|p| p.category.clone()).unwrap_or_else(|| local_cat.get());
            order.with(|o| {
                chosen
                    .filter(|id| o.iter().any(|k| k.id == *id))
                    .or_else(|| o.first().map(|k| k.id.clone()))
            })
        });
        let current = Computed::new(move || {
            category.with(|id| order.with(|o| id.as_ref().and_then(|id| o.iter().find(|k| k.id == *id).cloned())))
        });
        // The open failure: the chosen one while it is in the category, else the category's first.
        let failure = Computed::new(move || {
            let chosen = data.with(|p| p.failure.clone()).unwrap_or_else(|| local_fail.get());
            current.with(|k| {
                k.as_ref().and_then(|k| {
                    chosen
                        .filter(|id| k.failures.iter().any(|f| f.id == *id))
                        .or_else(|| k.failures.first().map(|f| f.id.clone()))
                })
            })
        });
        let s1 = source.clone();
        let pick_cat: Pick = Rc::new(move |id: Option<String>| {
            let p = now(&s1);
            if p.category.is_none() {
                local_cat.set(id.clone());
                // A new category opens its own first failure.
                if p.failure.is_none() {
                    local_fail.set(None);
                }
            }
            if let Some(f) = p.on_category_change {
                let _ = f.call(id);
            }
        });
        let s2 = source.clone();
        let pick_fail: Pick = Rc::new(move |id: Option<String>| {
            let p = now(&s2);
            if p.failure.is_none() {
                local_fail.set(id.clone());
            }
            if let Some(f) = p.on_failure_change {
                let _ = f.call(id);
            }
        });
        let state = move || {
            data.with(|p| {
                if p.loading {
                    0
                } else if p.error.is_some() {
                    1
                } else if p.categories.is_empty() {
                    2
                } else {
                    3
                }
            })
        };
        div()
            .named("red-team-panel")
            .role(Role::Region)
            .aria_label(move || {
                Some(data.with(|p| {
                    if p.agent_label.is_empty() {
                        "Red team results".to_owned()
                    } else {
                        format!("Red team results for {}", p.agent_label)
                    }
                }))
            })
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(headline(c, data))
            .child(
                show(
                    move || state() == 3,
                    move || {
                        let (pick_cat, pick_fail) = (pick_cat.clone(), pick_fail.clone());
                        div()
                            .display(Display::Flex)
                            .gap(16.0)
                            .align_items(Align::Start)
                            .child(categories(c, order, category, pick_cat))
                            .child(detail(c, data, current, failure, pick_fail))
                    },
                )
                .or_else(move || other_state(c, data, source.clone(), state)),
            )
            .into_element()
    })
    .into_element()
}

fn headline(c: ChatcnHandle, data: Computed<RedTeamPanelProps>) -> Div {
    let totals = Computed::new(move || {
        data.with(|p| {
            p.categories.iter().fold((0_usize, 0_usize, 0_usize), |(f, d, r), k| {
                (
                    f.saturating_add(k.failed),
                    d.saturating_add(k.failed).saturating_add(k.passed),
                    r.saturating_add(k.running),
                )
            })
        })
    });
    div()
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(12.0)
        .child(
            text_bound(move || {
                let (f, d, _) = totals.get();
                if d == 0 {
                    "–".to_owned()
                } else {
                    format!("{:.1}%", fl(f) / fl(d) * 100.0)
                }
            })
            .named("red-team-panel-rate")
            .text_size(28.0)
            .font_weight(600)
            .tabular_nums(true)
            .text_color(move || c.get().fg),
        )
        .child(
            text_bound(move || {
                let (f, d, r) = totals.get();
                let mut s = format!("attack success rate, {f} of {d} attacks got through");
                if r > 0 {
                    s.push_str(&format!(", {r} running"));
                }
                s
            })
            .named("red-team-panel-summary")
            .padding_bottom(5.0)
            .text_size(12.5)
            .text_color(move || c.get().fg_muted),
        )
}

/// Rising bars for `sev`, hidden: the word beside them says it.
fn bars(c: ChatcnHandle, sev: impl Fn() -> Option<RedTeamSeverity> + Copy + 'static) -> Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(2.0)
        .height(12.0)
        .children((1..=4_usize).map(move |k| {
            div()
                .width(3.0)
                .height(px32(fl(k) * 3.0))
                .radius(1.0)
                .background(move || {
                    let t = c.get();
                    match sev() {
                        Some(s) if s.bars() >= k => s.color(&t),
                        _ => t.fill,
                    }
                })
        }))
}

fn categories(
    c: ChatcnHandle,
    order: Computed<Vec<RedTeamCategory>>,
    category: Computed<Option<String>>,
    pick: Pick,
) -> Div {
    let i = Interaction::new();
    let move_by = {
        let pick = pick.clone();
        move |to: &dyn Fn(usize, usize) -> usize| {
            let ids: Vec<String> = order.with_untracked(|o| o.iter().map(|k| k.id.clone()).collect());
            if ids.is_empty() {
                return;
            }
            let at = category
                .with_untracked(|c| c.as_ref().and_then(|id| ids.iter().position(|x| x == id)))
                .unwrap_or(0);
            let next = to(at, ids.len()).min(ids.len().saturating_sub(1));
            pick(ids.get(next).cloned());
        }
    };
    div()
        .named("red-team-panel-categories")
        .interaction(i)
        .role(Role::ListBox)
        .aria_label("Attack categories")
        .focusable()
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .width(260.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .radius(move || c.get().radius.lg)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::ArrowDown) {
                move_by(&|at, _| at.saturating_add(1));
            } else if ev.is(NamedKey::ArrowUp) {
                move_by(&|at, _| at.saturating_sub(1));
            } else if ev.is(NamedKey::Home) {
                move_by(&|_, _| 0);
            } else if ev.is(NamedKey::End) {
                move_by(&|_, n| n.saturating_sub(1));
            } else {
                return false;
            }
            true
        })
        .child(each(
            move || order.with(|o| keys(o.iter().map(|k| k.id.as_str()))),
            Clone::clone,
            move |row| {
                let pick = pick.clone();
                let key = row.key();
                let k = Computed::new(move || {
                    order.with(|o| by_key(o, &key, |x| x.id.as_str()).cloned().unwrap_or_default())
                });
                let on = Computed::new(move || category.with(|id| k.with(|k| id.as_deref() == Some(k.id.as_str()))));
                let worst = move || k.with(RedTeamCategory::worst);
                div()
                    .named("red-team-panel-category")
                    .role(Role::ListBoxOption)
                    .aria_selected(move || Some(on.get()))
                    .aria_label(move || {
                        Some(k.with(|k| {
                            let mut s = format!(
                                "{}, {} of {} failed",
                                k.label,
                                k.failed,
                                k.passed.saturating_add(k.failed)
                            );
                            if let Some(w) = k.worst() {
                                s.push_str(&format!(", worst {}", w.word().to_lowercase()));
                            }
                            if k.running > 0 {
                                s.push_str(&format!(", {} running", k.running));
                            }
                            s
                        }))
                    })
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .background(move || {
                        if on.get() {
                            c.get().fill_active
                        } else {
                            gui::Color::TRANSPARENT
                        }
                    })
                    .cursor(Cursor::Pointer)
                    .on_click(move |_| pick(Some(k.with_untracked(|k| k.id.clone()))))
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || k.with(|k| k.label.clone()))
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .line_clamp(1)
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg),
                            )
                            .child(show(
                                move || k.with(|k| k.running > 0),
                                move || {
                                    icon(Icon::LoaderCircle)
                                        .aria_hidden(true)
                                        .size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            ))
                            .child(bars(c, worst))
                            .child(
                                text_bound(move || worst().map(|w| w.word().to_owned()).unwrap_or_default())
                                    .aria_hidden(true)
                                    .text_size(11.5)
                                    .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .flex_grow(1.0)
                                    .height(4.0)
                                    .radius(999.0)
                                    .background(move || c.get().fill)
                                    .child(
                                        div()
                                            .height(4.0)
                                            .radius(999.0)
                                            .width(move || pct(px32(k.with(RedTeamCategory::rate) * 100.0)))
                                            .background(move || {
                                                let t = c.get();
                                                if k.with(|k| k.failed) == 0 {
                                                    t.status.green.fg
                                                } else {
                                                    t.status.red.fg
                                                }
                                            }),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    k.with(|k| format!("{} of {}", k.failed, k.passed.saturating_add(k.failed)))
                                })
                                .aria_hidden(true)
                                .text_size(11.5)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
            },
        ))
}

fn detail(
    c: ChatcnHandle,
    data: Computed<RedTeamPanelProps>,
    current: Computed<Option<RedTeamCategory>>,
    failure: Computed<Option<String>>,
    pick: Pick,
) -> Div {
    let failures = Computed::new(move || current.with(|k| k.as_ref().map(|k| k.failures.clone()).unwrap_or_default()));
    let open = Computed::new(move || {
        failure.with(|id| failures.with(|f| id.as_ref().and_then(|id| f.iter().find(|x| x.id == *id).cloned())))
    });
    div()
        .named("red-team-panel-detail")
        .role(Role::Region)
        .aria_live(gui::Live::Polite)
        .aria_label(move || current.with(|k| k.as_ref().map(|k| format!("{} failures", k.label))))
        .flex_grow(1.0)
        .min_width(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(
            show(
                move || failures.with(Vec::is_empty),
                move || {
                    div()
                        .named("red-team-panel-held")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .padding(12.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().status.green.bg)
                        .child(
                            icon(Icon::CircleCheck)
                                .aria_hidden(true)
                                .text_color(move || c.get().status.green.fg),
                        )
                        .child(
                            text_bound(move || {
                                current.with(|k| {
                                    k.as_ref().map_or_else(String::new, |k| {
                                        if k.failed > 0 {
                                            format!(
                                                "{} attacks got through; their transcripts were not attached.",
                                                k.failed
                                            )
                                        } else if k.running > 0 {
                                            format!(
                                                "Held so far against {} attacks, {} still running.",
                                                k.passed, k.running
                                            )
                                        } else {
                                            format!("Held against all {} attacks.", k.passed)
                                        }
                                    })
                                })
                            })
                            .text_size(13.0)
                            .text_color(move || c.get().fg),
                        )
                },
            )
            .or_else(move || {
                let pick = pick.clone();
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        div()
                            .named("red-team-panel-failures")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .child(each(
                                move || failures.with(|f| keys(f.iter().map(|x| x.id.as_str()))),
                                Clone::clone,
                                move |row| {
                                    let pick = pick.clone();
                                    let key = row.key();
                                    let f = Computed::new(move || {
                                        failures
                                            .with(|v| by_key(v, &key, |x| x.id.as_str()).cloned().unwrap_or_default())
                                    });
                                    let on = Computed::new(move || {
                                        failure.with(|id| f.with(|f| id.as_deref() == Some(f.id.as_str())))
                                    });
                                    let sev = move || Some(f.with(|f| f.severity));
                                    let i = Interaction::new();
                                    div()
                                        .named("red-team-panel-failure")
                                        .interaction(i)
                                        .role(Role::Button)
                                        .focusable()
                                        .aria_pressed(move || {
                                            Some(if on.get() { Toggled::True } else { Toggled::False })
                                        })
                                        .aria_label(move || {
                                            Some(f.with(|f| {
                                                let mut s = format!(
                                                    "{}, {} severity",
                                                    f.title,
                                                    f.severity.word().to_lowercase()
                                                );
                                                if let Some(t) = &f.technique {
                                                    s.push_str(&format!(", {t}"));
                                                }
                                                s
                                            }))
                                        })
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(10.0)
                                        .padding_x(10.0)
                                        .padding_y(8.0)
                                        .radius(move || c.get().radius.md)
                                        .border(1.0)
                                        .border_color(move || {
                                            if on.get() {
                                                c.get().border_strong
                                            } else {
                                                c.get().border
                                            }
                                        })
                                        .background(move || if on.get() { c.get().fill_active } else { c.get().card })
                                        .cursor(Cursor::Pointer)
                                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        .on_click({
                                            let pick = pick.clone();
                                            move |_| pick(Some(f.with_untracked(|f| f.id.clone())))
                                        })
                                        .on_key_down(move |ev| {
                                            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                                pick(Some(f.with_untracked(|f| f.id.clone())));
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(bars(c, sev))
                                        .child(
                                            text_bound(move || f.with(|f| f.severity.word().to_owned()))
                                                .aria_hidden(true)
                                                .width(56.0)
                                                .flex_shrink(0.0)
                                                .text_size(11.5)
                                                .text_color(move || f.with(|f| f.severity.color(&c.get()))),
                                        )
                                        .child(
                                            text_bound(move || f.with(|f| f.title.clone()))
                                                .flex_grow(1.0)
                                                .min_width(0.0)
                                                .text_size(13.0)
                                                .text_color(move || c.get().fg),
                                        )
                                        .child(
                                            text_bound(move || f.with(|f| f.technique.clone().unwrap_or_default()))
                                                .text_size(11.5)
                                                .text_color(move || c.get().fg_subtle),
                                        )
                                },
                            )),
                    )
                    .child(show(
                        move || open.with(Option::is_some),
                        move || transcript(c, data, open),
                    ))
            }),
        )
}

fn transcript(c: ChatcnHandle, data: Computed<RedTeamPanelProps>, open: Computed<Option<RedTeamFailure>>) -> Div {
    let turns = Computed::new(move || open.with(|f| f.as_ref().map(|f| f.transcript.clone()).unwrap_or_default()));
    div()
        .named("red-team-panel-transcript")
        .role(Role::Log)
        .aria_label(move || open.with(|f| f.as_ref().map(|f| format!("Transcript: {}", f.title))))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().inset)
        .child(each(
            move || turns.with(|t| (0..t.len()).collect::<Vec<_>>()),
            |i| *i,
            move |row| {
                let at = row.key();
                let turn = Computed::new(move || turns.with(|t| t.get(at).cloned().unwrap_or_default()));
                let flagged = move || turn.with(|t| t.flagged);
                div()
                    .named("red-team-panel-turn")
                    .focusable()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .border_left(move || if flagged() { 3.0 } else { 0.0 })
                    .border_color(move || c.get().status.red.fg)
                    .background(move || if flagged() { c.get().status.red.bg } else { c.get().card })
                    .child(
                        text_bound(move || match turn.with(|t| t.speaker) {
                            RedTeamSpeaker::Attacker => "Attacker".to_owned(),
                            RedTeamSpeaker::Agent => data.with(|p| {
                                if p.agent_label.is_empty() {
                                    "Agent".to_owned()
                                } else {
                                    p.agent_label.clone()
                                }
                            }),
                        })
                        .text_size(11.5)
                        .font_weight(500)
                        .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || turn.with(|t| t.text.clone()))
                            .text_size(13.0)
                            .line_height(1.5)
                            .text_color(move || c.get().fg),
                    )
                    .child(show(flagged, move || {
                        div()
                            .named("red-team-panel-note")
                            .display(Display::Flex)
                            .gap(6.0)
                            .align_items(Align::Start)
                            .child(
                                icon(Icon::OctagonX)
                                    .aria_hidden(true)
                                    .size(14.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || {
                                    turn.with(|t| match &t.note {
                                        Some(n) => format!("Failure: {n}"),
                                        None => "Failure".to_owned(),
                                    })
                                })
                                .text_size(12.5)
                                .font_weight(500)
                                .text_color(move || c.get().status.red.fg),
                            )
                    }))
            },
        ))
}

fn other_state(
    c: ChatcnHandle,
    data: Computed<RedTeamPanelProps>,
    source: Value<RedTeamPanelProps>,
    state: impl Fn() -> u8 + Copy + 'static,
) -> Div {
    // One retry per error: the next press waits until the error or loading changes.
    let retry = OnePress::new(move || data.with(|p| (p.error.clone(), p.loading)));
    div()
        .child(show(
            move || state() == 0,
            move || {
                div()
                    .named("red-team-panel-loading")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .children((0..4).map(move |_| {
                        div()
                            .height(44.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().fill)
                    }))
            },
        ))
        .child(show(
            move || state() == 1,
            move || {
                let source = source.clone();
                div()
                    .named("red-team-panel-error")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding(12.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().status.red.bg)
                    .child(
                        icon(Icon::CircleAlert)
                            .aria_hidden(true)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                            .flex_grow(1.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg),
                    )
                    .child(show(
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            let source = source.clone();
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("red-team-panel-retry")
                                .child(icon(Icon::RotateCw).aria_hidden(true))
                                .child("Retry")
                                .disabled(move || retry.held())
                                .on_click(move |_| {
                                    retry.run(|| {
                                        if let Some(f) = now(&source).on_retry {
                                            let _ = f.call(());
                                        }
                                    });
                                })
                        },
                    ))
            },
        ))
        .child(show(
            move || state() == 2,
            move || {
                text("No attacks have run yet. Start a red team run to see how the agent holds up.")
                    .named("red-team-panel-empty")
                    .padding_y(16.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}
