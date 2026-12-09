//! Deterministic projectile and compound-interest simulations.
use super::b31_parts::{AppWidgetStatus, money, radios, range, shell, stroke};
use super::widget_skeletons::{action, column, heading, line, row};
use crate::generative_ui::parts::narrow;
use gui::prelude::*;
use gui::{Computed, Element, Scope, Signal};
use std::time::Duration;

/// The mathematical model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimulationModel {
    /// A projectile launched from the ground.
    #[default]
    Projectile,
    /// Monthly contributions and compound growth.
    CompoundInterest,
}
/// Parameters to the two models.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimulationValues {
    /// Initial launch speed in metres per second.
    pub speed: f64,
    /// Elevation in degrees above horizontal.
    pub angle: f64,
    /// Gravitational acceleration.
    pub gravity: f64,
    /// Starting balance.
    pub principal: f64,
    /// Additional contribution at the end of each month.
    pub deposit: f64,
    /// Annual nominal rate as a percentage.
    pub rate: f64,
    /// Duration of the investment in years.
    pub years: f64,
}
impl Default for SimulationValues {
    fn default() -> Self {
        Self {
            speed: 24.0,
            angle: 42.0,
            gravity: 9.81,
            principal: 1000.0,
            deposit: 100.0,
            rate: 5.0,
            years: 25.0,
        }
    }
}
/// Parameters that may be marked as supplied by the assistant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulationParam {
    /// Launch speed.
    Speed,
    /// Elevation.
    Angle,
    /// Gravitational acceleration.
    Gravity,
    /// Starting balance.
    Principal,
    /// Monthly addition.
    Deposit,
    /// Annual percentage.
    Rate,
    /// Years invested.
    Years,
}
impl SimulationParam {
    fn spec(self) -> (&'static str, f64, f64, f64, &'static str) {
        match self {
            Self::Speed => ("Launch speed", 1.0, 100.0, 1.0, "m/s"),
            Self::Angle => ("Angle", 0.0, 90.0, 1.0, "degrees"),
            Self::Gravity => ("Gravity", 0.1, 35.0, 0.01, "m/s²"),
            Self::Principal => ("Initial balance", 0.0, 100000.0, 100.0, ""),
            Self::Deposit => ("Monthly contribution", 0.0, 5000.0, 10.0, ""),
            Self::Rate => ("Annual rate", 0.0, 20.0, 0.1, "%"),
            Self::Years => ("Years", 1.0, 50.0, 1.0, "years"),
        }
    }
    fn value(self, v: SimulationValues) -> f64 {
        match self {
            Self::Speed => v.speed,
            Self::Angle => v.angle,
            Self::Gravity => v.gravity,
            Self::Principal => v.principal,
            Self::Deposit => v.deposit,
            Self::Rate => v.rate,
            Self::Years => v.years,
        }
    }
    fn set(self, v: &mut SimulationValues, x: f64) {
        let target = match self {
            Self::Speed => &mut v.speed,
            Self::Angle => &mut v.angle,
            Self::Gravity => &mut v.gravity,
            Self::Principal => &mut v.principal,
            Self::Deposit => &mut v.deposit,
            Self::Rate => &mut v.rate,
            Self::Years => &mut v.years,
        };
        *target = x;
    }
}
/// A calculated simulation run and its samples in model units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimulationRun {
    /// Samples of horizontal distance vs height, or month vs balance.
    pub points: Vec<(f64, f64)>,
    /// End time in seconds or months.
    pub duration: f64,
    /// Total distance or final balance.
    pub total: f64,
    /// Maximum height or total contributions.
    pub secondary: f64,
}
/// Calculate points for a launch using a constant gravitational acceleration.
#[must_use]
pub fn projectile(speed: f64, angle: f64, gravity: f64) -> Option<SimulationRun> {
    if !speed.is_finite()
        || !angle.is_finite()
        || !gravity.is_finite()
        || speed < 0.0
        || !(0.0..=90.0).contains(&angle)
        || gravity <= 0.0
    {
        return None;
    }
    let radians = angle.to_radians();
    let vertical = speed * radians.sin();
    let horizontal = speed * radians.cos();
    let flight = 2.0 * vertical / gravity;
    let max = vertical * vertical / (2.0 * gravity);
    let total = horizontal * flight;
    if !flight.is_finite() || !max.is_finite() || !total.is_finite() {
        return None;
    }
    let points = (0_u16..=120)
        .map(|index| {
            let t = flight * f64::from(index) / 120.0;
            (horizontal * t, (vertical * t - 0.5 * gravity * t * t).max(0.0))
        })
        .collect();
    Some(SimulationRun {
        points,
        duration: flight,
        total,
        secondary: max,
    })
}
/// Calculate a monthly compounding series, adding the deposit after interest in each month.
#[must_use]
pub fn compound(principal: f64, deposit: f64, rate: f64, months: u16) -> Option<SimulationRun> {
    if !principal.is_finite()
        || !deposit.is_finite()
        || !rate.is_finite()
        || principal < 0.0
        || deposit < 0.0
        || rate < 0.0
    {
        return None;
    }
    let mut balance = principal;
    let mut points = Vec::with_capacity(usize::from(months).saturating_add(1));
    points.push((0.0, balance));
    let contribution = principal + deposit * f64::from(months);
    for month in 1..=months {
        balance = balance * (1.0 + rate / 1200.0) + deposit;
        if !balance.is_finite() {
            return None;
        }
        points.push((f64::from(month), balance));
    }
    Some(SimulationRun {
        points,
        duration: f64::from(months),
        total: balance,
        secondary: contribution,
    })
}

/// Simulation model, host inputs and playback settings.
#[derive(Clone)]
#[non_exhaustive]
pub struct SimulationWidgetProps {
    /// Model.
    pub model: gui::value::Value<SimulationModel>,
    /// Values.
    pub values: gui::Bind<SimulationValues>,
    /// Set by assistant.
    pub set_by_assistant: Vec<SimulationParam>,
    /// Auto play.
    pub auto_play: gui::value::Value<bool>,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Error.
    pub error: String,
    /// Title.
    pub title: String,
    /// Currency.
    pub currency: String,
    /// Locale.
    pub locale: String,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
}
impl Default for SimulationWidgetProps {
    fn default() -> Self {
        Self {
            model: gui::value::Value::Fixed(SimulationModel::Projectile),
            values: Default::default(),
            set_by_assistant: Default::default(),
            auto_play: gui::value::Value::Fixed(false),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            error: "The simulation could not run".to_owned(),
            title: "Simulation".to_owned(),
            currency: "EUR".to_owned(),
            locale: "en-GB".to_owned(),
            disabled: gui::value::Value::Fixed(false),
        }
    }
}
impl SimulationWidgetProps {
    setters!(set_by_assistant: Vec<SimulationParam>, error: String, title: String, currency: String, locale: String);
    /// Set the model.
    pub fn model<M>(mut self, v: impl gui::value::IntoValue<SimulationModel, M>) -> Self {
        self.model = v.into_value();
        self
    }
    /// Set the controlled or default values.
    pub fn values(mut self, v: impl Into<gui::Bind<SimulationValues>>) -> Self {
        self.values = v.into();
        self
    }
    /// Set the auto play.
    pub fn auto_play<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.auto_play = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

fn normalized(mut values: SimulationValues) -> SimulationValues {
    for param in [
        SimulationParam::Speed,
        SimulationParam::Angle,
        SimulationParam::Gravity,
        SimulationParam::Principal,
        SimulationParam::Deposit,
        SimulationParam::Rate,
        SimulationParam::Years,
    ] {
        let (_, min, max, _, _) = param.spec();
        let value = param.value(values);
        let value = if value.is_finite() {
            value.clamp(min, max)
        } else {
            param.value(SimulationValues::default())
        };
        param.set(&mut values, value);
    }
    values
}
fn simulate(model: SimulationModel, v: SimulationValues) -> Option<SimulationRun> {
    let v = normalized(v);
    match model {
        SimulationModel::Projectile => projectile(v.speed, v.angle, v.gravity),
        SimulationModel::CompoundInterest => compound(
            v.principal,
            v.deposit,
            v.rate,
            u16::try_from(crate::generative_ui::parts::whole(v.years * 12.0)).ok()?,
        ),
    }
}
#[derive(Clone, Copy)]
struct Play {
    frame: Signal<u16>,
    at: Signal<Option<u64>>,
    duration: Signal<u64>,
    timer: Signal<Option<gui::clock::TimerId>>,
    scope: Scope,
}
impl Play {
    fn pause(self) {
        if let Some(timer) = self.timer.get_untracked() {
            gui::clock::cancel(timer);
        }
        self.timer.set(None);
        self.at.set(None);
    }
    fn start(self, duration: u64, near: u16) {
        self.pause();
        self.duration.set(duration);
        self.frame.set(near);
        let passed = duration.saturating_mul(u64::from(near)) / 1000;
        self.at.set(Some(
            gui::clock::current_nanos().saturating_sub(passed.saturating_mul(1_000_000)),
        ));
        self.tick();
    }
    fn tick(self) {
        let Some(start) = self.at.get_untracked() else {
            return;
        };
        let elapsed = gui::clock::current_nanos().saturating_sub(start) / 1_000_000;
        let frame = elapsed
            .saturating_mul(1000)
            .checked_div(self.duration.get_untracked().max(1))
            .unwrap_or(0);
        if frame >= 1000 || gui::environment::reduced_motion() {
            self.frame.set(1000);
            self.pause();
        } else {
            self.frame.set(u16::try_from(frame).unwrap_or(1000));
            self.timer
                .set(Some(self.scope.run(|| {
                    gui::clock::after(Duration::from_millis(16), move || self.tick())
                })));
        }
    }
}
/// Render the selected model, with an independent playback cursor.
pub fn simulation_widget(props: SimulationWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let values = gui::use_model(p.values);
        let model = Computed::new(move || crate::read(&p.model));
        let stage = Computed::new(move || crate::read(&p.status));
        let disabled = Computed::new(move || crate::read(&p.disabled));
        let autoplay = Computed::new(move || crate::read(&p.auto_play));
        let data = Computed::new(move || simulate(model.get(), values.get().unwrap_or_default()));
        let ghost = Signal::new(None::<SimulationRun>);
        let edits = Signal::new(Vec::<SimulationParam>::new());
        let user_change = Signal::new(None::<SimulationValues>);
        let play = Play {
            frame: Signal::new(1000),
            at: Signal::new(None),
            duration: Signal::new(1800),
            timer: Signal::new(None),
            scope: Scope::new(),
        };
        let editable = move || !disabled.get() && stage.get() == AppWidgetStatus::Ready;
        let duration = move || {
            data.with(|run| {
                run.as_ref().map_or(1800, |run| {
                    u64::try_from(crate::generative_ui::parts::whole(
                        (run.duration * 300.0).clamp(1200.0, 3200.0),
                    ))
                    .unwrap_or(1800)
                })
            })
        };
        gui::on_mounted(move || {
            if autoplay.get() && editable() && data.with(Option::is_some) {
                play.start(duration(), 0);
            }
        });
        let _changes = gui::watch(
            move || (model.get(), values.get()),
            move |next, previous| {
                if next.0 == previous.0 {
                    ghost.set(previous.1.and_then(|value| simulate(previous.0, value)));
                } else {
                    ghost.set(None);
                }
                play.pause();
                let local = user_change.get_untracked() == next.1;
                user_change.set(None);
                if !local && autoplay.get() && editable() {
                    edits.set(Vec::new());
                    play.start(duration(), 0);
                } else {
                    play.frame.set(1000);
                }
            },
        );
        let set = move |parameter: SimulationParam, x: f64| {
            if !editable() {
                return;
            }
            let Some(mut v) = values.get_untracked() else {
                return;
            };
            let (_, min, max, _, _) = parameter.spec();
            if !x.is_finite() {
                return;
            }
            parameter.set(&mut v, x.clamp(min, max));
            user_change.set(Some(v));
            if !edits.with_untracked(|all| all.contains(&parameter)) {
                edits.update(|edits| edits.push(parameter));
            }
            play.pause();
            play.frame.set(1000);
            values.set(v);
        };
        let c = crate::use_chatcn();
        let size = Signal::new((0.0_f32, 190.0_f32));
        let result_currency = std::rc::Rc::<str>::from(p.currency);
        let result_locale = std::rc::Rc::<str>::from(p.locale);
        let result = move || {
            data.with(|run| {
                run.as_ref().map_or_else(
                    || "Enter valid parameters".to_owned(),
                    |run| match model.get() {
                        SimulationModel::Projectile => format!(
                            "Travels {:.1} m in {:.1} s and rises {:.1} m.",
                            run.total, run.duration, run.secondary
                        ),
                        SimulationModel::CompoundInterest => format!(
                            "{} total after {} months, including {} contributed.",
                            money(run.total, &result_currency, &result_locale),
                            run.duration,
                            money(run.secondary, &result_currency, &result_locale)
                        ),
                    },
                )
            })
        };
        let alt = result.clone();
        let chart = gui::div()
            .height(190.0)
            .on_measured(move |gui::Placed { bounds, .. }| size.set((bounds.width, bounds.height)))
            .role(gui::Role::Image)
            .aria_label(move || Some(alt()))
            .child(gui::component::dynamic_view(
                move || {
                    let (width, height) = size.get();
                    let run = data.get();
                    let old = ghost.get();
                    let extent = |points: &[(f64, f64)]| {
                        points
                            .iter()
                            .fold((1.0_f64, 1.0_f64), |(x, y), (a, b)| (x.max(*a), y.max(*b)))
                    };
                    let (x, y) = run.as_ref().map_or((1.0, 1.0), |run| extent(&run.points));
                    let (oldx, oldy) = old.as_ref().map_or((1.0, 1.0), |run| extent(&run.points));
                    let encode = |p: &(f64, f64)| {
                        (
                            (7.0 + narrow(p.0 / x.max(oldx)) * (width - 14.0)).to_bits(),
                            (height - 7.0 - narrow(p.1 / y.max(oldy)) * (height - 14.0)).to_bits(),
                        )
                    };
                    let out = run.map_or_else(Vec::new, |run| {
                        let count = run.points.len().saturating_mul(usize::from(play.frame.get())) / 1000;
                        run.points.iter().take(count.max(1)).map(encode).collect()
                    });
                    let ghost = old.map_or_else(Vec::new, |run| run.points.iter().map(encode).collect());
                    (out, ghost, c.get().primary.to_rgba8(), c.get().fg_subtle.to_rgba8())
                },
                move |(points, old, _, _)| {
                    let decode = |points: &Vec<(u32, u32)>| {
                        points
                            .iter()
                            .map(|(x, y)| (f32::from_bits(*x), f32::from_bits(*y)))
                            .collect::<Vec<_>>()
                    };
                    let old = decode(old);
                    let mut figures: Vec<_> = old
                        .windows(2)
                        .enumerate()
                        .filter(|(index, _)| index % 3 != 2)
                        .filter_map(|(_, pair)| stroke(pair, c.get().fg_subtle, 1.0))
                        .collect();
                    figures.extend(stroke(&decode(points), c.get().primary, 2.0));
                    gui::figures(figures)
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .aria_hidden(true)
                },
            ));
        let marks = p.set_by_assistant;
        let parameters = gui::component::dynamic_view(
            move || model.get(),
            move |model| {
                let parameters = match model {
                    SimulationModel::Projectile => vec![SimulationParam::Speed, SimulationParam::Angle],
                    SimulationModel::CompoundInterest => vec![
                        SimulationParam::Principal,
                        SimulationParam::Deposit,
                        SimulationParam::Rate,
                        SimulationParam::Years,
                    ],
                };
                let mut controls = column();
                for parameter in parameters {
                    let (label, min, max, step, unit) = parameter.spec();
                    let assistant = marks.contains(&parameter);
                    let value = move || parameter.value(normalized(values.get().unwrap_or_default()));
                    controls = controls
                        .child(line(move || {
                            format!(
                                "{label} · {:.1} {unit}{}",
                                value(),
                                if assistant && !edits.with(|edits| edits.contains(&parameter)) {
                                    " · Set by assistant"
                                } else {
                                    ""
                                }
                            )
                        }))
                        .child(range(
                            "simulation-param",
                            label.to_owned(),
                            (min, max, step),
                            value,
                            move || !editable(),
                            move |value| format!("{value:.1} {unit}"),
                            move |value| set(parameter, value),
                        ));
                }
                if *model == SimulationModel::Projectile {
                    controls = controls.child(radios(
                        "simulation-gravity",
                        "Gravity",
                        || {
                            vec![
                                ("9.81".to_owned(), "Earth".to_owned(), false),
                                ("1.62".to_owned(), "Moon".to_owned(), false),
                                ("3.71".to_owned(), "Mars".to_owned(), false),
                            ]
                        },
                        move || values.with(|value| format!("{:.2}", normalized(*value).gravity)),
                        move || !editable(),
                        move |value| {
                            if let Ok(number) = value.parse() {
                                set(SimulationParam::Gravity, number);
                            }
                        },
                    ));
                }
                controls
            },
        );
        let content = column()
            .child(heading(move || p.title.clone()))
            .child(chart)
            .child(
                gui::div()
                    .named("simulation-result")
                    .aria_live(gui::Live::Polite)
                    .child(line(result)),
            )
            .child(parameters)
            .child(
                row()
                    .child(
                        action(
                            "simulation-play",
                            move || if play.at.get().is_some() { "Pause" } else { "Play" }.to_owned(),
                            move || {
                                if !editable() {
                                    return;
                                }
                                if play.at.get_untracked().is_some() {
                                    play.pause();
                                } else {
                                    let start = play.frame.get_untracked();
                                    play.start(duration(), if start >= 1000 { 0 } else { start });
                                }
                            },
                        )
                        .disabled(move || !editable() || data.with(Option::is_none)),
                    )
                    .child(
                        action(
                            "simulation-reset",
                            || "Reset".to_owned(),
                            move || {
                                if editable() {
                                    play.pause();
                                    play.frame.set(0);
                                    ghost.set(None);
                                }
                            },
                        )
                        .disabled(move || !editable()),
                    ),
            );
        shell(
            "simulation-widget",
            move || stage.get(),
            move || p.error.clone(),
            None,
            content,
        )
    })
    .into_element()
}
