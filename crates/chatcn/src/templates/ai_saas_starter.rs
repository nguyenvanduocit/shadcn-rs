//! A state-routed demo from email verification through onboarding, metered chat, billing and settings.
use super::credits::{Ledger, purchase_dialog};
use super::parts::Source;
use super::parts::{
    OnePress, TemplateLayout, Timer, action, alert, button_label, col, duration_ms, entered, heading, pane, quiet, row,
    shell, status,
};
use crate::billing::{
    CreditBalanceProps, CreditPack, InAppPlanPickerProps, PickerPlan, credit_balance, in_app_plan_picker,
};
use crate::composer::{
    ModelOption, ModelPickerProps, ModelProvider, PromptInputProps, SendStatus, SubmitOn, model_picker, prompt_input,
    prompt_input_submit,
};
use crate::content::{MarkdownProps, markdown};
use crate::conversation::{ConversationProps, MessagePartsProps, conversation, message_parts};
use crate::settings::*;
use crate::shell::{ChatSidebarProps, ChatThread, chat_sidebar};
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{FocusHandle, Signal, TextField};
/// Routes for the demo product.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SaasRoute {
    /// The sign in case.
    #[default]
    SignIn,
    /// The verify case.
    Verify,
    /// The onboarding case.
    Onboarding,
    /// The chat case.
    Chat,
    /// The billing case.
    Billing,
    /// The settings case.
    Settings,
}
/// The signed-in display name and address.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SaasUser {
    /// The name for this record.
    pub name: String,
    /// The email for this record.
    pub email: String,
}
impl Default for SaasUser {
    fn default() -> Self {
        Self {
            name: Default::default(),
            email: Default::default(),
        }
    }
}
impl SaasUser {
    setters!(name: String, email: String);
}
#[derive(Clone, Debug, PartialEq)]
struct PendingReply {
    id: String,
    thread: String,
    script: crate::Script,
}

/// Inputs for [`ai_saas_starter`].
#[derive(Clone)]
#[non_exhaustive]
pub struct AiSaasStarterProps {
    /// The product for this configuration.
    pub product: String,
    /// Initial route when uncontrolled.
    pub default_route: SaasRoute,
    /// The auto start for this configuration.
    pub auto_start: bool,
    /// The user for this configuration.
    pub user: SaasUser,
    /// The credits for this configuration.
    pub credits: f64,
    /// The plans for this configuration.
    pub plans: Vec<PickerPlan>,
    /// Initial plan id when uncontrolled.
    pub default_plan_id: String,
    /// The packs for this configuration.
    pub packs: Vec<CreditPack>,
    /// The models for this configuration.
    pub models: Vec<ModelOption>,
    /// The providers for this configuration.
    pub providers: Vec<ModelProvider>,
    /// The model credits for this configuration.
    pub model_credits: std::collections::BTreeMap<String, u32>,
    /// The threads for this configuration.
    pub threads: Vec<ChatThread>,
    /// The invoices for this configuration.
    pub invoices: Vec<Invoice>,
    /// Callback invoked for send code.
    pub on_send_code: Option<gui::Callback<String, Result<(), String>>>,
    /// Callback invoked for verify.
    pub on_verify: Option<gui::Callback<(String, String), Result<(), String>>>,
    /// Callback invoked for chat.
    pub on_chat: Option<gui::Callback<(String, String), crate::Script>>,
    /// Callback invoked for byok.
    pub on_byok: Option<gui::Callback<String>>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
}
impl Default for AiSaasStarterProps {
    fn default() -> Self {
        Self {
            product: "Quire".into(),
            default_route: Default::default(),
            auto_start: Default::default(),
            user: Default::default(),
            credits: 24.0,
            plans: starter_plans(),
            default_plan_id: "free".into(),
            packs: Default::default(),
            models: vec![
                ModelOption::new("small", "Essentials", "local"),
                ModelOption::new("large", "Research", "local"),
            ],
            providers: Default::default(),
            model_credits: std::collections::BTreeMap::from([("small".into(), 1), ("large".into(), 4)]),
            threads: Default::default(),
            invoices: Default::default(),
            on_send_code: Default::default(),
            on_verify: Default::default(),
            on_chat: Default::default(),
            on_byok: Default::default(),
            layout: Default::default(),
        }
    }
}
impl AiSaasStarterProps {
    setters!(product: String, default_route: SaasRoute, auto_start: bool, user: SaasUser, credits: f64, plans: Vec<PickerPlan>, default_plan_id: String, packs: Vec<CreditPack>, models: Vec<ModelOption>, providers: Vec<ModelProvider>, model_credits: std::collections::BTreeMap<String,u32>, threads: Vec<ChatThread>, invoices: Vec<Invoice>, on_send_code: Option<gui::Callback<String,Result<(),String>>>, on_verify: Option<gui::Callback<(String,String),Result<(),String>>>, on_chat: Option<gui::Callback<(String,String),crate::Script>>, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_byok(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_byok = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the ai saas starter.
pub fn ai_saas_starter<M>(props: impl IntoValue<AiSaasStarterProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let route = Signal::new(source.now(|p| p.default_route));
        let user = Signal::new(source.now(|p| p.user.clone()));
        let ledger = Ledger::new(source.now(|p| p.credits), Vec::new());
        let initial_credits = ledger.balance.get_untracked();
        let email = Signal::new(user.with_untracked(|u| u.email.clone()));
        let code = Signal::new(String::new());
        let workspace = Signal::new(String::new());
        let use_case = Signal::new("Writing".to_owned());
        let step = Signal::new(0_u8);
        let plan = Signal::new(source.now(|p| p.default_plan_id.clone()));
        let model_id = Signal::new(source.now(|p| p.models.first().map(|p| p.id.clone()).unwrap_or_default()));
        let error = Signal::new(None::<String>);
        let announce = Signal::new(String::new());
        let cooldown = Signal::new(None::<std::time::Duration>);
        let seconds = Signal::new(0_u64);
        let clock = Timer::scoped();
        let auth_guard = OnePress::new(move || route.get());
        let buy = Signal::new(false);
        let focus = FocusHandle::new();
        let input = TextField::new("");
        let threads = Signal::new(source.now(|p| p.threads.clone()));
        let selected = Signal::new(threads.with_untracked(|p| p.first().map(|p| p.id.clone())));
        let history = Signal::new(std::collections::BTreeMap::<String, Vec<crate::contract::ChatcnMessage>>::new());
        let pending = Signal::new(None::<PendingReply>);
        let live = Signal::new(Vec::<crate::contract::ChatcnMessage>::new());
        let stopped = Signal::new(false);
        let auto = Signal::new(false);
        let count = Signal::new(0_u64);
        let settings = Signal::new("profile".to_owned());
        let appearance = Signal::new(false);
        let keys = Signal::new(Vec::<ApiKeyRecord>::new());
        let reveal = Signal::new(None::<ApiKeyReveal>);
        let panel_open = Signal::new(false);
        let email_text = TextField::new(email.get_untracked());
        let otp_text = TextField::new("");
        let onboarding = TextField::new("");
        let ask_code = {
            let clock = clock.clone();
            move || {
                if route.get_untracked() == SaasRoute::Verify && seconds.get_untracked() > 0 {
                    return;
                }
                let destination = email.get_untracked().trim().to_owned();
                if !valid_email(&destination) {
                    error.set(Some("Enter an email address such as name@example.test.".into()));
                    return;
                }
                auth_guard.run(|| {
                    match source
                        .now(|p| p.on_send_code.as_ref().and_then(|f| f.call(destination.clone())))
                        .unwrap_or(Ok(()))
                    {
                        Ok(()) => {
                            error.set(None);
                            code.set(String::new());
                            route.set(SaasRoute::Verify);
                            announce.set(format!("Code sent to {destination}"));
                            let at = gui::clock::current_time().saturating_add(std::time::Duration::from_secs(30));
                            cooldown.set(Some(at));
                            seconds.set(30);
                            resend_tick(clock.clone(), cooldown, seconds);
                        }
                        Err(problem) => error.set(Some(problem)),
                    }
                });
            }
        };
        let ask_code = std::rc::Rc::new(ask_code);
        let verify = move || {
            let value = code.get_untracked();
            if value.len() != 6 || !value.bytes().all(|c| c.is_ascii_digit()) {
                error.set(Some("Enter the six-digit code.".into()));
                return;
            }
            let destination = email.get_untracked();
            let result = source
                .now(|p| {
                    p.on_verify
                        .as_ref()
                        .and_then(|f| f.call((destination.clone(), value.clone())))
                })
                .unwrap_or_else(|| {
                    if value == "000000" {
                        Err("That code did not match. Try the latest code or resend it.".into())
                    } else {
                        Ok(())
                    }
                });
            match result {
                Ok(()) => {
                    user.update(|u| u.email = destination);
                    error.set(None);
                    step.set(0);
                    route.set(SaasRoute::Onboarding);
                }
                Err(problem) => error.set(Some(problem)),
            }
        };
        let continue_setup = move || match step.get_untracked() {
            0 if workspace.with_untracked(|s| s.trim().is_empty()) => {
                error.set(Some("Give your workspace a name.".into()))
            }
            0 | 1 => {
                error.set(None);
                step.update(|v| *v = v.saturating_add(1));
            }
            _ => {
                error.set(None);
                route.set(SaasRoute::Chat);
                announce.set("Workspace ready".into());
            }
        };
        let new_thread = move || {
            let rows = threads.get_untracked();
            let id = unique("chat", count.get_untracked(), rows.iter().map(|t| t.id.as_str()));
            count.update(|n| *n = n.saturating_add(1));
            threads.update(|v| {
                v.insert(
                    0,
                    ChatThread {
                        id: id.clone(),
                        title: "New chat".into(),
                        updated_at: now_seconds(),
                        ..Default::default()
                    },
                )
            });
            selected.set(Some(id.clone()));
            id
        };
        let cost = move || source.read(|p| p.model_credits.get(&model_id.get()).copied().unwrap_or(1));
        let available = move || !pending.with(Option::is_some) && ledger.balance.get() >= f64::from(cost());
        let guard = OnePress::new(move || pending.with(Option::is_some));
        let send = move |text: String| {
            let text = text.trim().to_owned();
            if text.is_empty() || pending.with_untracked(Option::is_some) {
                return;
            }
            guard.run(|| {
                let id = format!("message-{}", count.get_untracked().saturating_add(1));
                if !ledger.charge(&id, "Chat message", f64::from(gui::untrack(cost))) {
                    announce.set("Buy credits or switch to a cheaper model to send".into());
                    return;
                }
                count.update(|n| *n = n.saturating_add(1));
                let thread = selected.get_untracked().unwrap_or_else(new_thread);
                threads.update(|v| {
                    if let Some(t) = v.iter_mut().find(|t| t.id == thread) {
                        t.title = text.chars().take(44).collect();
                        t.updated_at = now_seconds();
                    }
                });
                let model = model_id.get_untracked();
                let script = source
                    .now(|p| p.on_chat.as_ref().and_then(|f| f.call((model, text.clone()))))
                    .unwrap_or_else(|| demo_reply(&text));
                live.set(Vec::new());
                stopped.set(false);
                pending.set(Some(PendingReply { id, thread, script }));
            });
        };
        let _auto = gui::watch(
            move || route.get(),
            move |r, _| {
                if *r == SaasRoute::Chat && source.now(|p| p.auto_start) && !auto.get_untracked() {
                    auto.set(true);
                    send("What should we review this week?".into());
                }
            },
        );
        if route.get_untracked() == SaasRoute::Chat && source.now(|p| p.auto_start) {
            gui::component::after_layout(move || {
                if !auto.get_untracked() {
                    auto.set(true);
                    send("What should we review this week?".into());
                }
            });
        }
        let list = move || {
            let id = selected.get();
            let mut rows = history
                .with(|v| id.as_ref().and_then(|id| v.get(id)).cloned())
                .unwrap_or_default();
            if pending.with(|p| p.as_ref().is_some_and(|p| id.as_ref() == Some(&p.thread))) {
                rows.extend(live.get());
            }
            rows
        };
        let set_model = move |id: String| model_id.set(id);
        let sidebar = col(7.0)
            .child(chat_sidebar(
                ChatSidebarProps::default()
                    .threads(move || threads.get())
                    .active_id(move || selected.get())
                    .on_select(move |id| {
                        selected.set(Some(id));
                        route.set(SaasRoute::Chat);
                    })
                    .on_new_chat(move || {
                        new_thread();
                        route.set(SaasRoute::Chat);
                    })
                    .on_delete(move |id| {
                        threads.update(|v| v.retain(|r| r.id != id));
                        if selected.with_untracked(|v| v.as_ref() == Some(&id)) {
                            selected.set(threads.with_untracked(|v| v.first().map(|v| v.id.clone())));
                        }
                    })
                    .brand(Some(
                        heading(2, move || source.read(|p| p.product.clone())).into_element(),
                    )),
            ))
            .child(super::parts::selected(
                action("saas-chat", "Chat", move || route.set(SaasRoute::Chat)),
                move || route.get() == SaasRoute::Chat,
            ))
            .child(super::parts::selected(
                action("saas-billing", "Billing", move || route.set(SaasRoute::Billing)),
                move || route.get() == SaasRoute::Billing,
            ))
            .child(super::parts::selected(
                action("saas-settings", "Settings", move || route.set(SaasRoute::Settings)),
                move || route.get() == SaasRoute::Settings,
            ));
        let body = pane("ai-saas-workspace")
            .child(
                heading(1, move || match route.get() {
                    SaasRoute::Billing => "Billing".into(),
                    SaasRoute::Settings => "Settings".into(),
                    _ => source.read(|p| p.product.clone()),
                })
                .focusable()
                .track_focus(focus),
            )
            .child(credit_balance(
                CreditBalanceProps::default()
                    .balance(move || ledger.balance.get())
                    .spend(move || ledger.spend.get())
                    .on_top_up(move || buy.set(true)),
            ))
            .child(purchase_dialog(
                ledger,
                "credits",
                buy,
                move || source.read(|p| p.packs.clone()),
                None,
            ))
            .child(status(move || announce.get()))
            .child(dynamic_view(
                move || route.get(),
                move |page| match page {
                    SaasRoute::Chat => col(8.0)
                        .named("saas-chat-page")
                        .child(conversation(ConversationProps::default(), list, move |m| {
                            col(3.0)
                                .child(heading(2, move || {
                                    m.with(|m| {
                                        if m.role == crate::contract::Role::User {
                                            "You".into()
                                        } else {
                                            "Assistant".into()
                                        }
                                    })
                                }))
                                .child(message_parts(MessagePartsProps::new(move || m.get()).render_text(
                                    |text, busy| {
                                        markdown(
                                            MarkdownProps::default()
                                                .text(move || text.get())
                                                .streaming(move || busy.get()),
                                        )
                                    },
                                )))
                        }))
                        .child(show(
                            move || ledger.balance.get() <= f64::from(cost()) * 3.0,
                            move || {
                                rate_limit_banner(move || {
                                    let amount = ledger.balance.get();
                                    let charge = f64::from(cost());
                                    let cheaper = source.read(|p| {
                                        p.models
                                            .iter()
                                            .find(|m| {
                                                f64::from(p.model_credits.get(&m.id).copied().unwrap_or(1)) < charge
                                            })
                                            .cloned()
                                    });
                                    let mut form = RateLimitBannerProps::default()
                                        .state(if amount < charge {
                                            RateLimitState::Reached
                                        } else {
                                            RateLimitState::Approaching
                                        })
                                        .remaining(crate::observability::parts::round_count(
                                            (amount / charge.max(1.0)).floor(),
                                        ))
                                        .unit("messages".into());
                                    form.action = Some(gui::Callback::new(move |()| buy.set(true)));
                                    if let Some(m) = cheaper {
                                        form = form
                                            .fallback_model(Some(m.name))
                                            .on_switch_model(move || model_id.set(m.id.clone()));
                                    }
                                    form
                                })
                            },
                        ))
                        .child(
                            model_picker(ModelPickerProps::new(
                                source.now(|p| p.models.clone()),
                                source.now(|p| p.providers.clone()),
                            ))
                            .value(move || model_id.get())
                            .on_change(set_model),
                        )
                        .child(
                            prompt_input(
                                PromptInputProps::default()
                                    .submit_on(SubmitOn::Enter)
                                    .status(move || {
                                        if pending.with(Option::is_some) {
                                            SendStatus::Streaming
                                        } else {
                                            SendStatus::Idle
                                        }
                                    })
                                    .ready(available)
                                    .on_submit(move |v| send(v.text))
                                    .on_stop(move || stopped.set(true)),
                            )
                            .actions(prompt_input_submit),
                        )
                        .into_element(),
                    SaasRoute::Billing => col(8.0)
                        .child(action("saas-buy-credits", "Buy credits", move || buy.set(true)))
                        .child(in_app_plan_picker(
                            InAppPlanPickerProps::default()
                                .plans(move || source.read(|p| p.plans.clone()))
                                .current_plan_id(move || plan.get())
                                .on_confirm(move |id, _| {
                                    if plan.with_untracked(|p| p == &id) {
                                        return;
                                    }
                                    let old = plan.get_untracked();
                                    let (before, after) = source.now(|p| plan_allowances(&p.plans, &old, &id));
                                    let Some(after) = after else {
                                        return;
                                    };
                                    if after > before {
                                        ledger.credit(&id, "Plan upgrade", after - before);
                                    }
                                    plan.set(id);
                                    announce.set("Plan updated".into());
                                }),
                        ))
                        .child(invoice_table(move || {
                            InvoiceTableProps::default().invoices(source.read(|p| p.invoices.clone()))
                        }))
                        .into_element(),
                    SaasRoute::Settings => col(8.0)
                        .child(settings_panel(move || {
                            SettingsPanelProps::default()
                                .title("Workspace settings".into())
                                .vertical(false)
                                .value(Some(settings.get()))
                                .sections(vec![
                                    SettingsPane::default().value("profile".into()).title("Profile".into()),
                                    SettingsPane::default().value("keys".into()).title("API keys".into()),
                                    SettingsPane::default().value("usage".into()).title("Usage".into()),
                                ])
                                .on_value_change(move |v| {
                                    settings.set(v);
                                    if settings.with_untracked(|s| s != "keys") {
                                        reveal.set(None);
                                    }
                                })
                        }))
                        .child(show(
                            move || settings.with(|s| s == "profile"),
                            move || {
                                col(7.0)
                                    .child(quiet(c, move || user.with(|u| u.email.clone())))
                                    .child(
                                        super::parts::field(
                                            move || user.with(|u| u.name.clone()),
                                            move |name| user.update(|u| u.name = name),
                                        )
                                        .placeholder("Display name")
                                        .map(|i| i.aria_label("Display name")),
                                    )
                                    .child(
                                        row(6.0).child(quiet(c, || "Prefer a darker appearance".into())).child(
                                            shadcn::switch()
                                                .model(appearance)
                                                .class(|d| d.aria_label("Prefer a darker appearance")),
                                        ),
                                    )
                            },
                        ))
                        .child(show(
                            move || settings.with(|s| s == "keys"),
                            move || {
                                col(6.0)
                                    .child(api_keys(move || {
                                        ApiKeysProps::default()
                                            .keys(keys.get())
                                            .reveal(reveal.get())
                                            .scopes(vec![ApiKeyScope::default().id("chat".into()).label("Chat".into())])
                                            .on_create(move |request| {
                                                let id = unique(
                                                    "key",
                                                    count.get_untracked(),
                                                    keys.with_untracked(|k| {
                                                        k.iter().map(|k| k.id.clone()).collect::<Vec<_>>()
                                                    })
                                                    .iter()
                                                    .map(String::as_str),
                                                );
                                                count.update(|n| *n = n.saturating_add(1));
                                                let ending = format!("{:04}", count.get_untracked() % 10_000);
                                                let secret = format!("demo-only-{id}-{ending}");
                                                keys.update(|v| {
                                                    v.push(
                                                        ApiKeyRecord::default()
                                                            .id(id.clone())
                                                            .name(request.name.clone())
                                                            .last_four(ending)
                                                            .scopes(request.scopes),
                                                    )
                                                });
                                                reveal.set(Some(
                                                    ApiKeyReveal::default().id(id).name(request.name).secret(secret),
                                                ));
                                                announce.set("Demo key created".into());
                                            })
                                            .on_reveal_done(move || reveal.set(None))
                                            .on_revoke(move |id| {
                                                keys.update(|v| {
                                                    if let Some(key) = v.iter_mut().find(|k| k.id == id) {
                                                        key.status = ApiKeyStatus::Revoked;
                                                    }
                                                });
                                                if reveal.with_untracked(|v| v.as_ref().is_some_and(|v| v.id == id)) {
                                                    reveal.set(None);
                                                }
                                                announce.set("Demo key revoked".into());
                                            })
                                    }))
                                    .child(crate::playground::api_key_input("Bring your own key").on_value_change(
                                        move |key| {
                                            if let Some(f) = source.now(|p| p.on_byok.clone()) {
                                                f.call(key);
                                            }
                                        },
                                    ))
                            },
                        ))
                        .child(show(
                            move || settings.with(|s| s == "usage"),
                            move || {
                                usage_meter(move || {
                                    UsageMeterProps::default().plan(plan.get()).items(vec![
                                        UsageMeterItem::default()
                                            .label("Credits spent".into())
                                            .unit(Some("credits".into()))
                                            .used((initial_credits - ledger.balance.get()).max(0.0))
                                            .limit(initial_credits),
                                    ])
                                })
                            },
                        ))
                        .into_element(),
                    _ => col(0.0).into_element(),
                },
            ));
        let signed = move || matches!(route.get(), SaasRoute::Chat | SaasRoute::Billing | SaasRoute::Settings);
        let workspace = shell(
            move || source.read(|p| p.layout),
            focus,
            sidebar,
            body,
            Some(("Account", panel_open, col(0.0))),
            &[("New chat", "Mod+Shift+O", "Chat"), ("Send message", "Enter", "Chat")],
        );
        let runner = dynamic_view(
            move || pending.with(|r| r.as_ref().map(|r| r.id.clone())),
            move |id| {
                let Some(run) = pending.get_untracked().filter(|r| Some(&r.id) == id.as_ref()) else {
                    return col(0.0);
                };
                let stream = crate::ChatcnStream::play(run.script.clone());
                let tag = run.id.clone();
                let _live = gui::watch(
                    move || stream.messages(),
                    move |rows, _| {
                        let rows = chat_rows(&tag, rows);
                        live.set(rows);
                    },
                );
                let _stop = gui::watch(
                    move || stopped.get(),
                    move |&stop, _| {
                        if stop {
                            stream.stop();
                        }
                    },
                );
                let _done = gui::watch(
                    move || stream.status(),
                    move |state, _| {
                        if !pending.with_untracked(|r| r.as_ref().is_some_and(|r| r.id == run.id)) {
                            return;
                        }
                        if *state == crate::StreamStatus::Ready || *state == crate::StreamStatus::Error {
                            let rows = chat_rows(&run.id, &stream.messages());
                            history.update(|h| h.entry(run.thread.clone()).or_default().extend(rows));
                            live.set(Vec::new());
                            pending.set(None);
                            announce.set(if *state == crate::StreamStatus::Error {
                                "The response failed".into()
                            } else {
                                "Response complete".into()
                            });
                        }
                    },
                );
                col(0.0)
            },
        );
        col(0.0)
            .named("ai-saas-starter")
            .child(runner)
            .child(show(signed, move || workspace.clone()))
            .child(show(move || !signed(), {
                let ask_code = ask_code.clone();
                move || {
                    let ask_code = ask_code.clone();
                    pane("saas-auth")
                        .child(status(move || announce.get()))
                        .child(show(
                            move || error.with(Option::is_some),
                            move || alert(move || error.get().unwrap_or_default()),
                        ))
                        .child(dynamic_view(
                            move || (route.get(), step.get()),
                            move |(route, phase)| match route {
                                SaasRoute::SignIn => {
                                    let submit = ask_code.clone();
                                    let enter = submit.clone();
                                    col(8.0)
                                        .child(heading(1, move || source.read(|p| format!("Sign in to {}", p.product))))
                                        .child(
                                            shadcn::input()
                                                .field(email_text)
                                                .model(email)
                                                .named("saas-email")
                                                .placeholder("Email address")
                                                .map(move |i| {
                                                    let enter = enter.clone();
                                                    i.aria_label("Email address").on_key_down(move |e| {
                                                        if entered(e, email_text) {
                                                            enter();
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    })
                                                }),
                                        )
                                        .child(action("saas-send-code", "Send code", move || submit()))
                                }
                                SaasRoute::Verify => {
                                    let resend = ask_code.clone();
                                    col(8.0)
                                        .child(heading(1, || "Enter your sign-in code".into()))
                                        .child(
                                            shadcn::input()
                                                .field(otp_text)
                                                .model(code)
                                                .named("saas-code")
                                                .placeholder("Six digits")
                                                .on_change(move |text: String| {
                                                    let clean = text
                                                        .chars()
                                                        .filter(char::is_ascii_digit)
                                                        .take(6)
                                                        .collect::<String>();
                                                    code.set(clean);
                                                    error.set(None);
                                                })
                                                .map(move |i| {
                                                    i.aria_label("Six-digit email code").on_key_down(move |e| {
                                                        if entered(e, otp_text) {
                                                            verify();
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    })
                                                }),
                                        )
                                        .child(row(6.0).aria_hidden(true).children((0..6).map(|i| {
                                            col(0.0).padding(6.0).child(quiet(c, move || {
                                                code.with(|s| {
                                                    s.chars().nth(i).map_or_else(|| "•".into(), |c| c.to_string())
                                                })
                                            }))
                                        })))
                                        .child(action("saas-verify", "Verify code", verify))
                                        .child(
                                            button_label(
                                                "saas-resend",
                                                move || {
                                                    if seconds.get() > 0 {
                                                        format!("Resend in {} s", seconds.get())
                                                    } else {
                                                        "Resend code".into()
                                                    }
                                                },
                                                move || resend(),
                                            )
                                            .disabled(move || seconds.get() > 0),
                                        )
                                }
                                SaasRoute::Onboarding => {
                                    let phase = *phase;
                                    let focus = FocusHandle::new();
                                    gui::component::after_layout(move || focus.focus());
                                    col(8.0)
                                        .child(
                                            heading(1, move || {
                                                match phase {
                                                    0 => "Name your workspace",
                                                    1 => "What will you use it for?",
                                                    _ => "Choose a default model",
                                                }
                                                .into()
                                            })
                                            .focusable()
                                            .track_focus(focus),
                                        )
                                        .child(quiet(c, move || format!("Step {} of 3", phase.saturating_add(1))))
                                        .child(match phase {
                                            0 => shadcn::input()
                                                .field(onboarding)
                                                .model(workspace)
                                                .named("saas-workspace-name")
                                                .placeholder("Workspace name")
                                                .map(move |i| {
                                                    i.aria_label("Workspace name").on_key_down(move |e| {
                                                        if entered(e, onboarding) {
                                                            continue_setup();
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    })
                                                })
                                                .into_element(),
                                            1 => row(6.0)
                                                .children(["Writing", "Research", "Support"].map(|v| {
                                                    super::parts::selected(
                                                        action("saas-use-case", v, move || use_case.set(v.into())),
                                                        move || use_case.with(|s| s == v),
                                                    )
                                                }))
                                                .into_element(),
                                            _ => col(5.0)
                                                .child(
                                                    model_picker(ModelPickerProps::new(
                                                        source.now(|p| p.models.clone()),
                                                        source.now(|p| p.providers.clone()),
                                                    ))
                                                    .value(move || model_id.get())
                                                    .on_change(set_model),
                                                )
                                                .child(quiet(c, move || format!("{} credits per message", cost())))
                                                .into_element(),
                                        })
                                        .child(action("saas-continue", "Continue", continue_setup))
                                }
                                _ => col(0.0),
                            },
                        ))
                }
            }))
    })
    .into_element()
}

fn starter_plans() -> Vec<PickerPlan> {
    vec![
        PickerPlan {
            id: "free".into(),
            name: "Free".into(),
            limit: "24 credits".into(),
            ..Default::default()
        },
        PickerPlan {
            id: "pro".into(),
            name: "Pro".into(),
            monthly: 19.0,
            yearly: 182.0,
            limit: "96 credits".into(),
            ..Default::default()
        },
        PickerPlan {
            id: "team".into(),
            name: "Team".into(),
            monthly: 39.0,
            yearly: 374.0,
            limit: "240 credits".into(),
            ..Default::default()
        },
    ]
}
fn plan_allowances(plans: &[PickerPlan], old: &str, new: &str) -> (f64, Option<f64>) {
    let get = |id: &str| {
        plans.iter().position(|p| p.id == id).map(|i| {
            if i == 0 {
                24.0
            } else if i == 1 {
                96.0
            } else {
                240.0
            }
        })
    };
    (get(old).unwrap_or_default(), get(new))
}
fn valid_email(s: &str) -> bool {
    s.split_once('@').is_some_and(|(left, right)| {
        !left.is_empty()
            && !right.contains('@')
            && right
                .split_once('.')
                .is_some_and(|(domain, tld)| !domain.is_empty() && !tld.is_empty())
    }) && !s.chars().any(char::is_whitespace)
}
fn now_seconds() -> u64 {
    duration_ms(
        gui::clock::wall_time()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default(),
    ) / 1000
}
fn unique<'a>(prefix: &str, seq: u64, existing: impl Iterator<Item = &'a str>) -> String {
    let keys = existing.collect::<std::collections::HashSet<_>>();
    (1..=keys.len().saturating_add(1))
        .map(|n| format!("{prefix}-{}", seq.saturating_add(u64::try_from(n).unwrap_or(u64::MAX))))
        .find(|id| !keys.contains(id.as_str()))
        .unwrap_or_default()
}
fn resend_tick(timer: Timer, at: Signal<Option<std::time::Duration>>, seconds: Signal<u64>) {
    let next = timer.clone();
    timer.start(std::time::Duration::from_secs(1), move || {
        if let Some(deadline) = at.get_untracked() {
            let left = deadline.saturating_sub(gui::clock::current_time());
            let time = left.as_secs().saturating_add(u64::from(left.subsec_nanos() > 0));
            seconds.set(time);
            if time > 0 {
                resend_tick(next.clone(), at, seconds);
            }
        }
    });
}
fn chat_rows(id: &str, rows: &[crate::contract::ChatcnMessage]) -> Vec<crate::contract::ChatcnMessage> {
    rows.iter()
        .cloned()
        .map(|mut row| {
            row.id = format!("{id}:{}", row.id);
            row
        })
        .collect()
}
fn demo_reply(text: &str) -> crate::Script {
    crate::script().user(text).assistant().reasoning("Check the workspace notes before answering.")
       .tool_call("search_workspace").input(serde_json::json!({"query":text})).output(serde_json::json!({"matches":2}))
       .text("| Item | Next step |\n| --- | --- |\n| Workspace notes | Review outstanding tasks |\n| Draft | Share it for feedback |").build()
}
