//! A host-authorized spending grant, its usage, and its revoke confirmation.
use super::b31_parts::{list, money_minor, radios, unix_seconds};
use super::widget_skeletons::{action, card, column, heading, line, row, status, toggle};
use crate::evals::scores_parts::OnePress;
use gui::prelude::*;
use gui::{Computed, Element, Scope, Signal};
use std::time::Duration;

/// Merchant accepted by the grant provider.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelegatedMerchant {
    /// Provider ID.
    pub id: String,
    /// Merchant name.
    pub label: String,
    /// Optional scope explanation.
    pub detail: String,
}
/// Deadline option expressed in UNIX seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelegatedExpiry {
    /// Option ID.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Absolute expiry.
    pub until: i64,
}
/// The actual permission being issued. Limit is in currency minor units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelegatedGrant {
    /// Spend limit.
    pub limit: u64,
    /// Allowed merchant IDs.
    pub merchants: Vec<String>,
    /// Selected expiry ID.
    pub expiry: String,
}
/// One settled charge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelegatedCharge {
    /// Stable charge ID.
    pub id: String,
    /// Merchant name.
    pub merchant: String,
    /// Charged amount, in minor units.
    pub amount: u64,
    /// UNIX seconds at which it settled.
    pub at: i64,
    /// Optional description.
    pub label: String,
}
/// Provider status of the grant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DelegatedStatus {
    /// Review a request.
    #[default]
    Request,
    /// Waiting for the provider.
    Granting,
    /// Grant can be used.
    Active,
    /// Provider revoked the grant.
    Revoked,
    /// The grant's deadline passed.
    Expired,
    /// The last provider operation failed.
    Error,
}
/// Grant terms and host callbacks. Amounts use minor units.
#[derive(Clone)]
#[non_exhaustive]
pub struct DelegatedPaymentProps {
    /// Agent.
    pub agent: String,
    /// Status.
    pub status: gui::value::Value<DelegatedStatus>,
    /// Merchants.
    pub merchants: gui::value::Value<Vec<DelegatedMerchant>>,
    /// Expiries.
    pub expiries: gui::value::Value<Vec<DelegatedExpiry>>,
    /// Presets.
    pub presets: Vec<u64>,
    /// Grant.
    pub grant: gui::Bind<DelegatedGrant>,
    /// On approve.
    pub on_approve: Option<gui::Callback<DelegatedGrant>>,
    /// On decline.
    pub on_decline: Option<gui::Callback<()>>,
    /// Token id.
    pub token_id: gui::value::Value<String>,
    /// Charges.
    pub charges: gui::value::Value<Vec<DelegatedCharge>>,
    /// Time left.
    pub time_left: gui::value::Value<String>,
    /// Ended at.
    pub ended_at: gui::value::Value<String>,
    /// On revoke.
    pub on_revoke: Option<gui::Callback<()>>,
    /// Error.
    pub error: gui::value::Value<String>,
    /// Currency.
    pub currency: String,
    /// Locale.
    pub locale: String,
}
impl Default for DelegatedPaymentProps {
    fn default() -> Self {
        Self {
            agent: "Agent".to_owned(),
            status: gui::value::Value::Fixed(DelegatedStatus::Request),
            merchants: gui::value::Value::Fixed(Vec::new()),
            expiries: gui::value::Value::Fixed(Vec::new()),
            presets: vec![2500, 5000, 10000, 25000],
            grant: Default::default(),
            on_approve: None,
            on_decline: None,
            token_id: gui::value::Value::Fixed(String::new()),
            charges: gui::value::Value::Fixed(Vec::new()),
            time_left: gui::value::Value::Fixed(String::new()),
            ended_at: gui::value::Value::Fixed(String::new()),
            on_revoke: None,
            error: gui::value::Value::Fixed(String::new()),
            currency: "EUR".to_owned(),
            locale: "en-GB".to_owned(),
        }
    }
}
impl DelegatedPaymentProps {
    setters!(agent: String, presets: Vec<u64>, currency: String, locale: String);
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<DelegatedStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the merchants.
    pub fn merchants<M>(mut self, v: impl gui::value::IntoValue<Vec<DelegatedMerchant>, M>) -> Self {
        self.merchants = v.into_value();
        self
    }
    /// Set the expiries.
    pub fn expiries<M>(mut self, v: impl gui::value::IntoValue<Vec<DelegatedExpiry>, M>) -> Self {
        self.expiries = v.into_value();
        self
    }
    /// Set the controlled or default grant.
    pub fn grant(mut self, v: impl Into<gui::Bind<DelegatedGrant>>) -> Self {
        self.grant = v.into();
        self
    }
    /// Set the on approve callback.
    pub fn on_approve(mut self, f: impl Fn(DelegatedGrant) + 'static) -> Self {
        self.on_approve = Some(gui::Callback::new(f));
        self
    }
    /// Set the on decline callback.
    pub fn on_decline(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_decline = Some(gui::Callback::new(f));
        self
    }
    /// Set the token id.
    pub fn token_id<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.token_id = v.into_value();
        self
    }
    /// Set the charges.
    pub fn charges<M>(mut self, v: impl gui::value::IntoValue<Vec<DelegatedCharge>, M>) -> Self {
        self.charges = v.into_value();
        self
    }
    /// Set the time left.
    pub fn time_left<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.time_left = v.into_value();
        self
    }
    /// Set the ended at.
    pub fn ended_at<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.ended_at = v.into_value();
        self
    }
    /// Set the on revoke callback.
    pub fn on_revoke(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_revoke = Some(gui::Callback::new(f));
        self
    }
    /// Set the error.
    pub fn error<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.error = v.into_value();
        self
    }
}

fn masked(token: &str) -> String {
    let end: String = token
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if token.chars().count() > 4 {
        format!("•••• {end}")
    } else {
        "••••".to_owned()
    }
}
/// Build the grant review. Only the host issues or revokes the credential.
pub fn delegated_payment(props: DelegatedPaymentProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let grant = gui::use_model(p.grant);
        let stage = Computed::new(move || crate::read(&p.status));
        let merchants = Computed::new(move || crate::read(&p.merchants));
        let expiries = Computed::new(move || crate::read(&p.expiries));
        let charges = Computed::new(move || crate::read(&p.charges));
        let token_id = Computed::new(move || crate::read(&p.token_id));
        let clock = crate::agents::parts::use_now(Duration::from_secs(1), move || {
            matches!(
                stage.get(),
                DelegatedStatus::Request | DelegatedStatus::Active | DelegatedStatus::Error
            )
        });
        let approved = OnePress::new(move || stage.get());
        let revocation_target = move || (stage.get(), token_id.get());
        let revoked = OnePress::new(revocation_target);
        let currency = std::rc::Rc::<str>::from(p.currency);
        let locale = std::rc::Rc::<str>::from(p.locale);
        let amount = move |minor| money_minor(minor, &currency, &locale);
        let review = move || matches!(stage.get(), DelegatedStatus::Request | DelegatedStatus::Error);
        let frozen = move || !review() || approved.held();
        let valid = move || {
            let mut grant = grant.get().unwrap_or_default();
            if grant.limit == 0 {
                return None;
            }
            let until = expiries.with(|options| {
                options
                    .iter()
                    .find(|option| option.id == grant.expiry)
                    .map(|option| option.until)
            })?;
            if until <= unix_seconds(gui::clock::wall_time()) {
                return None;
            }
            grant
                .merchants
                .retain(|id| merchants.with(|all| all.iter().any(|merchant| &merchant.id == id)));
            grant.merchants.sort();
            grant.merchants.dedup();
            (!grant.merchants.is_empty()).then_some(grant)
        };
        let valid_display = move || {
            let _clock = clock.get();
            valid().is_some()
        };
        let presets = p.presets;
        let limit_format = amount.clone();
        let limit = radios(
            "delegated-limit",
            "Spend limit",
            move || {
                presets
                    .iter()
                    .map(|minor| (minor.to_string(), limit_format(*minor), false))
                    .collect()
            },
            move || grant.with(|grant| grant.limit.to_string()),
            frozen,
            move |id| {
                if let Ok(limit) = id.parse() {
                    grant.update(|g| g.limit = limit);
                }
            },
        );
        let merchants_ui = gui::component::each(
            move || merchants.get(),
            |merchant| merchant.id.clone(),
            move |item| {
                let key = item.key();
                let picked = Computed::new(move || grant.with(|g| g.merchants.contains(&key)).unwrap_or(false));
                let ident = item.key();
                toggle(
                    "delegated-merchant",
                    move || item.with_item(|m| m.label.clone()),
                    move || picked.get(),
                    move || {
                        if !frozen() {
                            grant.update(|g| {
                                if g.merchants.contains(&ident) {
                                    g.merchants.retain(|id| id != &ident);
                                } else {
                                    g.merchants.push(ident.clone());
                                }
                            });
                        }
                    },
                )
                .aria_description(move || item.with_item(|m| m.detail.clone()))
                .disabled(frozen)
            },
        );
        let expiry = radios(
            "delegated-expiry",
            "Expires",
            move || {
                expiries.with(|all| {
                    let _clock = clock.get();
                    let now = unix_seconds(gui::clock::wall_time());
                    all.iter()
                        .filter(|expiry| expiry.until > now)
                        .map(|e| (e.id.clone(), e.label.clone(), false))
                        .collect()
                })
            },
            move || grant.with(|g| g.expiry.clone()),
            frozen,
            move |id| grant.update(|g| g.expiry = id),
        );
        let summary_amount = amount.clone();
        let summary = move || {
            grant
                .with(|g| {
                    let names = merchants.with(|all| {
                        all.iter()
                            .filter(|m| g.merchants.contains(&m.id))
                            .map(|m| m.label.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                    let until = expiries.with(|all| {
                        all.iter()
                            .find(|e| e.id == g.expiry)
                            .map_or_else(|| "no expiry selected".to_owned(), |e| e.label.clone())
                    });
                    format!(
                        "Allow {} at {} · {}",
                        summary_amount(g.limit),
                        if names.is_empty() { "no merchants" } else { &names },
                        until
                    )
                })
                .unwrap_or_default()
        };
        let confirm_amount = amount.clone();
        let can_approve = p.on_approve.is_some();
        let approve = p.on_approve;
        let mut form = column()
            .display(move || if review() { Display::Flex } else { Display::None })
            .child(limit)
            .child(row().role(gui::Role::Group).aria_label("Merchants").child(merchants_ui))
            .child(expiry)
            .child(gui::div().aria_live(gui::Live::Polite).child(line(summary)))
            .child(
                action(
                    "delegated-allow",
                    move || format!("Allow {}", confirm_amount(grant.with(|g| g.limit).unwrap_or(0))),
                    move || {
                        if !frozen()
                            && let Some(grant) = valid()
                            && let Some(approve) = &approve
                            && approved.take()
                        {
                            approve.call(grant);
                        }
                    },
                )
                .disabled(move || frozen() || !valid_display() || !can_approve),
            );
        if let Some(decline) = p.on_decline {
            form = form.child(
                action(
                    "delegated-decline",
                    || "Decline".to_owned(),
                    move || {
                        if !frozen() {
                            decline.call(());
                        }
                    },
                )
                .disabled(frozen),
            );
        }

        let deadline = Signal::new(None::<u64>);
        let scope = Scope::new();
        let timeout = Signal::new(None::<gui::clock::TimerId>);
        let _reset = gui::watch(revocation_target, move |_, _| {
            if let Some(timer) = timeout.get_untracked() {
                gui::clock::cancel(timer);
            }
            timeout.set(None);
            deadline.set(None);
        });
        let revoke = p.on_revoke;
        let has_revoke = revoke.is_some();
        let active = move || {
            let _clock = clock.get();
            stage.get() == DelegatedStatus::Active
                && grant
                    .with(|g| {
                        expiries.with(|all| {
                            all.iter()
                                .find(|e| e.id == g.expiry)
                                .is_none_or(|e| e.until > unix_seconds(gui::clock::wall_time()))
                        })
                    })
                    .unwrap_or(false)
        };
        let armed = move || deadline.get().is_some();
        let confirm = action(
            "delegated-revoke",
            move || if armed() { "Confirm revoke" } else { "Revoke" }.to_owned(),
            move || {
                if !active() || revoked.held() {
                    return;
                }
                let now = gui::clock::current_nanos();
                if deadline.get_untracked().is_some_and(|deadline| now < deadline) {
                    deadline.set(None);
                    if let Some(timer) = timeout.get_untracked() {
                        gui::clock::cancel(timer);
                    }
                    timeout.set(None);
                    if let Some(revoke) = &revoke
                        && revoked.take()
                    {
                        revoke.call(());
                    }
                } else {
                    deadline.set(Some(now.saturating_add(4_000_000_000)));
                    if let Some(timer) = timeout.get_untracked() {
                        gui::clock::cancel(timer);
                    }
                    timeout.set(Some(
                        scope.run(|| gui::clock::after(Duration::from_secs(4), move || deadline.set(None))),
                    ));
                }
            },
        )
        .aria_description("Confirming revocation stops the token immediately")
        .disabled(move || !active() || revoked.held());
        let spent = Computed::new(move || {
            charges.with(|charges| charges.iter().fold(0_u64, |sum, c| sum.saturating_add(c.amount)))
        });
        let limit = move || grant.with(|grant| grant.limit).unwrap_or(0);
        let left = amount.clone();
        let report = move || {
            format!(
                "{} spent · {} remaining",
                left(spent.get()),
                left(limit().saturating_sub(spent.get()))
            )
        };
        let c = crate::use_chatcn();
        let focus = Signal::new(None::<String>);
        let marks = gui::component::each(
            move || charges.get(),
            |charge| charge.id.clone(),
            move |charge| {
                let id = charge.key();
                let hover = id.clone();
                gui::div()
                    .aria_hidden(true)
                    .height(7.0)
                    .min_width(2.0)
                    .flex_grow(move || {
                        charge.with_item(|charge| {
                            crate::generative_ui::parts::narrow(charge.amount.to_string().parse::<f64>().unwrap_or(1.0))
                        })
                    })
                    .background(move || {
                        if spent.get() >= limit() {
                            c.get().status.red.fg
                        } else if u128::from(spent.get()).saturating_mul(5) >= u128::from(limit()).saturating_mul(4) {
                            c.get().status.amber.fg
                        } else {
                            c.get().primary
                        }
                    })
                    .opacity(move || {
                        if focus.with(|focus| focus.as_ref().is_none_or(|focus| focus == &id)) {
                            1.0
                        } else {
                            0.4
                        }
                    })
                    .on_hover(move |over| focus.set(over.then(|| hover.clone())))
            },
        );
        let charge_amount = amount;
        let charge_rows = list(
            charges,
            |charge| charge.id.clone(),
            35.0,
            210.0,
            move |charge| {
                let format = charge_amount.clone();
                gui::div()
                    .on_hover(move |hover| {
                        focus.set(if hover {
                            charge.with(|c| c.as_ref().map(|c| c.id.clone()))
                        } else {
                            None
                        })
                    })
                    .child(line(move || {
                        charge.with(|charge| {
                            charge.as_ref().map_or_else(String::new, |c| {
                                format!("{} · {} · {}", c.merchant, format(c.amount), c.label)
                            })
                        })
                    }))
            },
        );
        let token = Computed::new(move || masked(&token_id.get()));
        let time_left = Computed::new(move || crate::read(&p.time_left));
        let ended = Computed::new(move || crate::read(&p.ended_at));
        let error = Computed::new(move || crate::read(&p.error));
        let mut details = column()
            .display(move || {
                if matches!(
                    stage.get(),
                    DelegatedStatus::Active | DelegatedStatus::Expired | DelegatedStatus::Revoked
                ) {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .child(line(move || format!("Token {} · {}", token.get(), time_left.get())))
            .child(
                column()
                    .role(gui::Role::Meter)
                    .aria_label(report)
                    .child(row().child(marks)),
            )
            .child(line(move || {
                if spent.get() >= limit() {
                    "Limit reached"
                } else if u128::from(spent.get()).saturating_mul(5) >= u128::from(limit()).saturating_mul(4) {
                    "Near the limit"
                } else {
                    "Within limit"
                }
                .to_owned()
            }))
            .child(charge_rows);
        if has_revoke {
            details = details.child(confirm);
        }
        card("delegated-payment")
            .aria_busy(move || stage.get() == DelegatedStatus::Granting || approved.held())
            .child(heading(move || format!("Spending access · {}", p.agent)))
            .child(form)
            .child(details)
            .child(status("delegated-status", move || match stage.get() {
                DelegatedStatus::Granting => Some("Granting access…".to_owned()),
                DelegatedStatus::Expired => Some(format!("Expired · {}", ended.get())),
                DelegatedStatus::Revoked => Some(format!("Revoked · {}", ended.get())),
                DelegatedStatus::Active if !active() => Some("Expired".to_owned()),
                DelegatedStatus::Error => Some(error.get()),
                _ => None,
            }))
    })
    .into_element()
}
