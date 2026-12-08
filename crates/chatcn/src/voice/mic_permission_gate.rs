//! Microphone permission.

use super::live_captions::{hint, panel, status_text, voice_action};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Permission and availability state of the microphone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MicGateStatus {
    /// Microphone permission can be requested.
    #[default]
    Prompt,
    /// A microphone permission request is in progress.
    Requesting,
    /// Microphone access has been granted.
    Granted,
    /// Microphone access was denied.
    Denied,
    /// System settings are blocking microphone access.
    SystemBlocked,
    /// No microphone was found.
    NotFound,
    /// Another application is using the microphone.
    InUse,
    /// Microphone capture is unavailable on this system.
    Unsupported,
}
/// Layout of the microphone permission prompt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MicGateVariant {
    /// Show the permission prompt as a card.
    #[default]
    Card,
    /// Show the permission prompt inline.
    Inline,
}
/// Platform used to choose microphone recovery instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MicPlatform {
    /// Use generic platform instructions.
    #[default]
    Other,
    /// Use macOS instructions.
    Mac,
    /// Use Windows instructions.
    Windows,
    /// Use Linux instructions.
    Linux,
    /// Use iOS instructions.
    Ios,
    /// Use Android instructions.
    Android,
}

/// A microphone permission request that can report its result.
#[derive(Clone)]
pub struct MicGateRequest(gui::Callback<Option<MicGateStatus>>);

impl MicGateRequest {
    /// Publishes the host result if this exact permission request is still current.
    pub fn finish(&self, result: Option<MicGateStatus>) {
        self.0.call(result);
    }
}

fn recovery(status: MicGateStatus) -> &'static str {
    match status {
        MicGateStatus::Denied => "Microphone access was denied.",
        MicGateStatus::SystemBlocked => "System settings are blocking the microphone.",
        MicGateStatus::NotFound => "No microphone was found.",
        MicGateStatus::InUse => "Another app is using the microphone.",
        MicGateStatus::Unsupported => "Microphone capture is unavailable here.",
        _ => "",
    }
}

fn recovery_steps(status: MicGateStatus, browser: Option<&str>, platform: MicPlatform) -> String {
    match status {
        MicGateStatus::Denied => match browser {
            Some("safari") => "Open Safari settings, choose Websites, and allow Microphone for this site.",
            Some("firefox") => "Clear the microphone block from the permissions icon in the address bar.",
            Some("edge" | "chrome") => "Open site permissions beside the address and set Microphone to Allow.",
            _ => "Open this site's microphone permissions and allow access.",
        }
        .to_owned(),
        MicGateStatus::SystemBlocked => match platform {
            MicPlatform::Mac => "Open System Settings, then Privacy & Security, and enable Microphone for this app.",
            MicPlatform::Windows => {
                "Open Settings, then Privacy & security, and allow microphone access for desktop apps."
            }
            MicPlatform::Ios | MicPlatform::Android => "Allow Microphone in the app's system permissions.",
            _ => "Check microphone permissions in your system settings.",
        }
        .to_owned(),
        MicGateStatus::NotFound => "Connect a microphone, then try again.".to_owned(),
        MicGateStatus::InUse => "Close the app using your microphone, then try again.".to_owned(),
        MicGateStatus::Unsupported => "Use text or open this call in an app with microphone support.".to_owned(),
        _ => String::new(),
    }
}

/// Inputs and callbacks for microphone permission.
#[derive(Clone)]
#[non_exhaustive]
pub struct MicPermissionGateProps {
    disabled: Value<bool>,
    status: Value<Option<MicGateStatus>>,
    on_status_change: Option<gui::Callback<MicGateStatus>>,
    on_request: Option<gui::Callback<MicGateRequest>>,
    variant: Value<MicGateVariant>,
    title: Value<String>,
    description: Value<String>,
    privacy_note: Value<Option<String>>,
    allow_label: Value<String>,
    on_skip: Option<gui::Callback<()>>,
    skip_label: Value<String>,
    browser: gui::Bind<Option<String>>,
    platform: Value<MicPlatform>,
    default_steps_open: bool,
    children: Option<Element>,
}

impl Default for MicPermissionGateProps {
    fn default() -> Self {
        Self {
            disabled: Value::Fixed(false),
            status: Value::Fixed(None),
            on_status_change: None,
            on_request: None,
            variant: Value::Fixed(MicGateVariant::Card),
            title: Value::Fixed("Allow microphone access".to_owned()),
            description: Value::Fixed("Use your microphone to speak in this call.".to_owned()),
            privacy_note: Value::Fixed(Some("Your microphone is used during the call.".to_owned())),
            allow_label: Value::Fixed("Allow microphone".to_owned()),
            on_skip: None,
            skip_label: Value::Fixed("Type instead".to_owned()),
            browser: gui::Bind::default_value(Some("other".to_owned())),
            platform: Value::Fixed(MicPlatform::Other),
            default_steps_open: false,
            children: None,
        }
    }
}

impl MicPermissionGateProps {
    /// Initial browser value when the component owns it.
    #[must_use]
    pub fn default_browser(mut self, value: Option<String>) -> Self {
        self.browser = self.browser.with_default(value);
        self
    }

    /// Reports a change to browser.
    #[must_use]
    pub fn on_browser_change(mut self, callback: impl Into<gui::Callback<Option<String>>>) -> Self {
        self.browser = self.browser.on_change(callback);
        self
    }

    /// Prevents requests while the host is busy.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<Option<MicGateStatus>, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets on status change.
    #[must_use]
    pub fn on_status_change(mut self, value: impl Into<gui::Callback<MicGateStatus>>) -> Self {
        self.on_status_change = Some(value.into());
        self
    }

    /// Sets on request.
    #[must_use]
    pub fn on_request(mut self, value: impl Into<gui::Callback<MicGateRequest>>) -> Self {
        self.on_request = Some(value.into());
        self
    }

    /// Sets variant.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<MicGateVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Sets title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets description.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.description = value.into_value();
        self
    }

    /// Sets privacy note.
    #[must_use]
    pub fn privacy_note<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.privacy_note = value.into_value();
        self
    }

    /// Sets allow label.
    #[must_use]
    pub fn allow_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.allow_label = value.into_value();
        self
    }

    /// Sets on skip.
    #[must_use]
    pub fn on_skip(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_skip = Some(value.into());
        self
    }

    /// Sets skip label.
    #[must_use]
    pub fn skip_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.skip_label = value.into_value();
        self
    }

    /// Sets browser.
    #[must_use]
    pub fn browser(mut self, value: gui::Bind<Option<String>>) -> Self {
        self.browser = value;
        self
    }

    /// Sets platform.
    #[must_use]
    pub fn platform<M>(mut self, value: impl IntoValue<MicPlatform, M>) -> Self {
        self.platform = value.into_value();
        self
    }

    /// Sets default steps open.
    #[must_use]
    pub fn default_steps_open(mut self, value: bool) -> Self {
        self.default_steps_open = value;
        self
    }

    /// Sets children.
    #[must_use]
    pub fn children(mut self, value: Option<Element>) -> Self {
        self.children = value;
        self
    }
}

/// Mounts microphone permission.
#[must_use]
pub fn mic_permission_gate(props: MicPermissionGateProps) -> Element {
    gui::once::component(move || {
        let disabled = gui::Computed::new(super::parts::live(&props.disabled));
        let status = gui::Computed::new(super::parts::live(&props.status));
        let on_status_change = props.on_status_change;
        let on_request = props.on_request;
        let variant = gui::Computed::new(super::parts::live(&props.variant));
        let title = gui::Computed::new(super::parts::live(&props.title));
        let description = gui::Computed::new(super::parts::live(&props.description));
        let privacy_note = gui::Computed::new(super::parts::live(&props.privacy_note));
        let allow_label = gui::Computed::new(super::parts::live(&props.allow_label));
        let on_skip = props.on_skip;
        let skip_label = gui::Computed::new(super::parts::live(&props.skip_label));
        let browser = props.browser;
        let platform = gui::Computed::new(super::parts::live(&props.platform));
        let default_steps_open = props.default_steps_open;
        let children = props.children;
        let local = gui::Signal::new(MicGateStatus::Prompt);
        let active = gui::Signal::new(None::<u64>);
        let counter = gui::Signal::new(0_u64);
        let open = gui::Signal::new(default_steps_open);
        let browser = gui::once::use_model(browser);
        let current = move || status.get().unwrap_or_else(|| local.get());
        let reported_reply = gui::Signal::new(None::<MicGateStatus>);
        let report = on_status_change.clone();
        let _controlled = gui::watch(
            move || status.get(),
            move |now, _| {
                let already_reported = reported_reply.get_untracked();
                reported_reply.set(None);
                if let Some(now) = now {
                    if *now != MicGateStatus::Requesting {
                        active.set(None);
                    }
                    if already_reported != Some(*now)
                        && let Some(report) = &report
                    {
                        report.call(*now);
                    }
                }
            },
        );
        let can_request = on_request.is_some();
        let request = move || {
            if disabled.get()
                || active.get_untracked().is_some()
                || matches!(
                    current(),
                    MicGateStatus::Granted | MicGateStatus::Requesting | MicGateStatus::Unsupported
                )
            {
                return;
            }
            let Some(send) = &on_request else {
                return;
            };
            let Some(next) = counter.get_untracked().checked_add(1) else {
                return;
            };
            counter.set(next);
            active.set(Some(next));
            if status.get().is_none() {
                local.set(MicGateStatus::Requesting);
                if let Some(report) = &on_status_change {
                    report.call(MicGateStatus::Requesting);
                }
            }
            let report = on_status_change.clone();
            send.call(MicGateRequest(gui::Callback::new(
                move |outcome: Option<MicGateStatus>| {
                    if !active.is_alive() || active.get_untracked() != Some(next) {
                        return;
                    }
                    active.set(None);
                    let result = outcome.unwrap_or(MicGateStatus::Prompt);
                    if status.get().is_none() {
                        local.set(result);
                    }
                    if let Some(report) = &report {
                        if status.get() != Some(result) {
                            reported_reply.set(Some(result));
                        }
                        report.call(result);
                    }
                },
            )));
        };
        let requesting = move || active.get().is_some() || current() == MicGateStatus::Requesting;
        let failed = move || {
            !matches!(
                current(),
                MicGateStatus::Prompt | MicGateStatus::Requesting | MicGateStatus::Granted
            )
        };
        let action_label = move || {
            if requesting() {
                "Requesting access…".to_owned()
            } else if failed() {
                "Try again".to_owned()
            } else {
                allow_label.get()
            }
        };
        let granted = children.unwrap_or_else(|| status_text(|| "Microphone ready".to_owned()).into_element());
        let has_skip = on_skip.is_some();
        panel("mic-permission-gate")
            .padding(move || {
                if variant.get() == MicGateVariant::Inline {
                    8.0
                } else {
                    16.0
                }
            })
            .child(gui::component::show(
                move || current() == MicGateStatus::Granted,
                move || granted.clone(),
            ))
            .child(gui::component::show(
                move || current() != MicGateStatus::Granted,
                move || {
                    let request = request.clone();
                    let on_skip = on_skip.clone();
                    crate::observability::parts::col(8.0)
                        .child(gui::text_bound(move || title.get()).font_weight(600))
                        .child(hint(move || description.get()))
                        .child(gui::component::show(failed, move || {
                            gui::text_bound(move || recovery(current()).to_owned()).role(gui::Role::Alert)
                        }))
                        .child(voice_action(
                            "mic-permission-gate-allow",
                            action_label,
                            move || {
                                can_request
                                    && !disabled.get()
                                    && !requesting()
                                    && current() != MicGateStatus::Unsupported
                            },
                            request,
                        ))
                        .child(has_skip.then(|| {
                            voice_action(
                                "mic-permission-gate-skip",
                                move || skip_label.get(),
                                || true,
                                move || {
                                    if let Some(callback) = &on_skip {
                                        callback.call(());
                                    }
                                },
                            )
                        }))
                        .child(gui::component::show(
                            move || privacy_note.get().is_some(),
                            move || hint(move || privacy_note.get().unwrap_or_default()),
                        ))
                        .child(gui::component::show(failed, move || {
                            let options = [
                                ("chrome", "Chrome"),
                                ("edge", "Edge"),
                                ("safari", "Safari"),
                                ("firefox", "Firefox"),
                                ("other", "Other"),
                            ];
                            let devices: Vec<super::mic_selector::AudioDevice> = options
                                .into_iter()
                                .map(|(id, label)| super::mic_selector::AudioDevice {
                                    device_id: id.to_owned(),
                                    label: label.to_owned(),
                                })
                                .collect();
                            crate::observability::parts::col(5.0)
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                        .named("mic-permission-gate-steps")
                                        .aria_expanded(move || Some(open.get()))
                                        .on_click(move |_| open.set(!open.get_untracked()))
                                        .child(gui::text("Recovery steps")),
                                )
                                .child(gui::component::show(
                                    move || open.get() || variant.get() == MicGateVariant::Card,
                                    move || {
                                        super::mic_selector::devices(
                                            gui::Bind::value(move || browser.get().flatten())
                                                .on_change(move |id| browser.set(id)),
                                            Value::Fixed(devices.clone()),
                                            Value::Fixed(false),
                                            "Browser".to_owned(),
                                        )
                                    },
                                ))
                                .child(gui::component::show(
                                    move || open.get() || variant.get() == MicGateVariant::Card,
                                    move || {
                                        hint(move || {
                                            recovery_steps(
                                                current(),
                                                browser.get().flatten().as_deref(),
                                                platform.get(),
                                            )
                                        })
                                    },
                                ))
                        }))
                },
            ))
    })
    .into_element()
}
