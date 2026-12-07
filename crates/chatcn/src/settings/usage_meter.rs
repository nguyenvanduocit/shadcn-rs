//! Usage-meter.
use super::parts::{action, card, col, countdown, fraction, heading, meter, quiet, remaining, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Live, text_bound};
use std::time::SystemTime;
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct UsageMeterItem {
    /// What is metered (`Messages`).
    pub label: String,
    /// How much is used.
    pub used: f64,
    /// How much the plan allows.
    pub limit: f64,
    /// The unit the amounts are in.
    pub unit: Option<String>,
    /// When the allowance resets.
    pub resets_at: Option<SystemTime>,
    /// How the reset is written, in place of the time until it.
    pub reset_label: Option<String>,
    /// The share used (0 to 1) from which the meter warns.
    pub warn_at: f64,
    /// What happens past the limit.
    pub overage: Option<String>,
    /// A note from the workspace admin.
    pub admin_note: Option<String>,
    /// Called when the allowance has reset.
    pub on_reset: Option<gui::Callback<()>>,
}
impl Default for UsageMeterItem {
    fn default() -> Self {
        Self {
            label: Default::default(),
            used: Default::default(),
            limit: 1.0,
            unit: Default::default(),
            resets_at: Default::default(),
            reset_label: Default::default(),
            warn_at: 0.8,
            overage: Default::default(),
            admin_note: Default::default(),
            on_reset: Default::default(),
        }
    }
}
impl UsageMeterItem {
    setters!(label: String, used: f64, limit: f64, unit: Option<String>, resets_at: Option<SystemTime>, reset_label: Option<String>, warn_at: f64, overage: Option<String>, admin_note: Option<String>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_reset(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reset = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Options and live data for usage-meter.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct UsageMeterProps {
    /// The plan's name.
    pub plan: String,
    /// The metered allowances.
    pub items: Vec<UsageMeterItem>,
    /// The upgrade action.
    pub action: Option<gui::Callback<()>>,
}

impl UsageMeterProps {
    setters!(plan: String, items: Vec<UsageMeterItem>, action: Option<gui::Callback<()>>);
}
/// Build the usage-meter.
pub fn usage_meter<M>(props: impl IntoValue<UsageMeterProps, M>) -> Element {
    let props: Value<UsageMeterProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let items = Computed::new(move || data.with(|p| p.items.clone()));
        card("usage-meter")
            .child(heading(move || {
                data.with(|p| {
                    if p.plan.is_empty() {
                        "Plan usage".to_owned()
                    } else {
                        format!("{} usage", p.plan)
                    }
                })
            }))
            .child(windowed(72.0, 400.0, items, |item| item.label.clone(), item_view))
            .child(show(
                move || data.with(|p| p.action.is_some()),
                move || {
                    action("usage-meter-upgrade", "Upgrade", move || {
                        if let Some(f) = latest.now(|p| p.action.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
    })
    .into_element()
}

fn item_view(item: Computed<UsageMeterItem>) -> Div {
    let c = crate::use_chatcn();
    let at = Computed::new(move || item.with(|p| p.resets_at));
    let left = remaining(at, move || {
        if let Some(f) = item.with_untracked(|p| p.on_reset.clone()) {
            f.call(());
        }
    });
    let percent = move || item.with(|p| fraction(p.used, p.limit));
    col(5.0)
        .child(heading(move || item.with(|p| p.label.clone())))
        .child(text_bound(move || {
            item.with(|p| match (&p.unit, percent()) {
                (_, None) => "Limit unknown".to_owned(),
                (Some(unit), Some(_)) => format!("{} / {} {unit}", p.used, p.limit),
                (None, Some(value)) => format!("{:.0}%", value * 100.0),
            })
        }))
        .child(meter(move || item.with(|p| p.label.clone()), percent))
        .child(quiet(c, move || {
            item.with(|p| {
                let warning = match percent() {
                    Some(v) if v >= 1.0 => "Limit reached",
                    Some(v) if v >= p.warn_at => "Near limit",
                    _ => "",
                };
                [Some(warning.to_owned()), p.overage.clone(), p.admin_note.clone()]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
        }))
        .child(col(0.0).aria_live(Live::Polite).child(quiet(c, move || {
            item.with(|p| {
                p.reset_label
                    .clone()
                    .or_else(|| {
                        left.get().map(|s| {
                            if s == 0 {
                                "Limit reset".to_owned()
                            } else {
                                format!("Resets in {}", countdown(s))
                            }
                        })
                    })
                    .unwrap_or_default()
            })
        })))
}
