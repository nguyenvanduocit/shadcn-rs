//! Run variation, upscale, remix, and download actions with per-action feedback.

use super::generation_parts::{StudioAnswer, hotkey_scope};
use super::preference_pair::PreferenceHotkeys;
use super::studio_parts::{button, character, row, step_index};
use super::studio_parts::{handler, reactive};
use crate::read;
use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element};
use gui::{Computed, FocusHandle, Role, Signal};
use std::collections::BTreeMap;

/// One generation action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VariationAction {
    /// Similar variation.
    VarySubtle,
    /// Strong variation.
    VaryStrong,
    /// Double dimensions.
    Upscale2x,
    /// Quadruple dimensions.
    Upscale4x,
    /// Remix the prompt.
    Remix,
    /// Add a reference.
    Reference,
    /// Save the image.
    Download,
}
impl VariationAction {
    const ALL: [Self; 7] = [
        Self::VarySubtle,
        Self::VaryStrong,
        Self::Upscale2x,
        Self::Upscale4x,
        Self::Remix,
        Self::Reference,
        Self::Download,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::VarySubtle => "Vary subtle",
            Self::VaryStrong => "Vary strong",
            Self::Upscale2x => "Upscale 2×",
            Self::Upscale4x => "Upscale 4×",
            Self::Remix => "Remix",
            Self::Reference => "Use as reference",
            Self::Download => "Download",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Self::VarySubtle => "≈",
            Self::VaryStrong => "✦",
            Self::Upscale2x => "2×",
            Self::Upscale4x => "4×",
            Self::Remix => "↻",
            Self::Reference => "+",
            Self::Download => "↓",
        }
    }
    fn shortcut(self) -> ActionShortcut {
        match self {
            Self::VarySubtle => ActionShortcut { key: 'v', shift: false },
            Self::VaryStrong => ActionShortcut { key: 'v', shift: true },
            Self::Upscale2x => ActionShortcut { key: 'u', shift: false },
            Self::Upscale4x => ActionShortcut { key: 'u', shift: true },
            Self::Remix => ActionShortcut { key: 'r', shift: false },
            Self::Reference => ActionShortcut { key: 'i', shift: false },
            Self::Download => ActionShortcut { key: 'd', shift: false },
        }
    }
}
/// Action key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionShortcut {
    /// Character in either case.
    pub key: char,
    /// Require Shift.
    pub shift: bool,
}
/// Visual state of an action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ActionStatus {
    /// Ready.
    #[default]
    Idle,
    /// Request in flight.
    Running,
    /// Completion acknowledged.
    Done,
    /// Failed with a reason.
    Error(String),
}
/// Toolbar appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VariationVariant {
    /// Verb labels.
    #[default]
    Labels,
    /// Symbol with a spoken label.
    Icons,
}
/// One request from this toolbar.
#[derive(Clone, Debug)]
pub struct VariationRequest {
    /// Requested operation.
    pub action: VariationAction,
    /// Complete or reject the request.
    pub answer: StudioAnswer<()>,
}
/// Action runs for this component.
#[derive(Clone, Copy)]
pub(super) struct ActionRuns<K: 'static> {
    states: Signal<BTreeMap<K, (u64, ActionStatus)>>,
    epoch: Signal<u64>,
}
impl<K: Copy + Ord + 'static> ActionRuns<K> {
    /// Provide new handling for action runs.
    pub(super) fn new() -> Self {
        Self {
            states: Signal::new(BTreeMap::new()),
            epoch: Signal::new(0),
        }
    }
    /// Provide status handling for action runs.
    pub(super) fn status(self, key: K) -> ActionStatus {
        self.states
            .with(|all| all.get(&key).map(|(_, phase)| phase.clone()).unwrap_or_default())
    }
    /// Provide running handling for action runs.
    pub(super) fn running(self, key: K) -> bool {
        self.status(key) == ActionStatus::Running
    }
    /// Provide start handling for action runs.
    pub(super) fn start(self, key: K, done_ms: u64) -> StudioAnswer<()> {
        let version = self.epoch.get_untracked().saturating_add(1);
        self.epoch.set(version);
        self.states.update(|all| {
            all.insert(key, (version, ActionStatus::Running));
        });
        StudioAnswer(Callback::new(move |result: Result<(), String>| {
            if !self.states.is_alive()
                || !self
                    .states
                    .with_untracked(|all| all.get(&key) == Some(&(version, ActionStatus::Running)))
            {
                return;
            }
            let done = result.is_ok();
            self.states.update(|all| {
                all.insert(
                    key,
                    (
                        version,
                        match result {
                            Ok(()) => ActionStatus::Done,
                            Err(error) => ActionStatus::Error(error),
                        },
                    ),
                );
            });
            if done {
                gui::clock::after(std::time::Duration::from_millis(done_ms), move || {
                    if self.states.is_alive() {
                        self.states.update(|all| {
                            if all.get(&key) == Some(&(version, ActionStatus::Done)) {
                                all.remove(&key);
                            }
                        });
                    }
                });
            }
        }))
    }
}
/// Configuration for variation actions.
#[non_exhaustive]
#[derive(Clone)]
pub struct VariationActionsProps {
    /// Actions in display order.
    pub actions: Value<Vec<VariationAction>>,
    /// Receive an action with a completion handle.
    pub on_action: Option<Callback<VariationRequest>>,
    /// Optional per-action state overrides.
    pub status: Value<BTreeMap<VariationAction, ActionStatus>>,
    /// Disable all actions.
    pub disabled: Value<bool>,
    /// Disable selected actions.
    pub disabled_actions: Value<Vec<VariationAction>>,
    /// Shortcut scope.
    pub hotkeys: Value<PreferenceHotkeys>,
    /// Text or icon controls.
    pub variant: Value<VariationVariant>,
    /// Visible label overrides.
    pub labels: Value<BTreeMap<VariationAction, String>>,
    /// Shortcut overrides.
    pub shortcuts: Value<BTreeMap<VariationAction, Option<ActionShortcut>>>,
    /// Completion confirmation time.
    pub done_ms: Value<u64>,
}

impl Default for VariationActionsProps {
    fn default() -> Self {
        Self {
            actions: Value::Fixed(VariationAction::ALL.to_vec()),
            on_action: None,
            status: Value::Fixed(BTreeMap::new()),
            disabled: Value::Fixed(false),
            disabled_actions: Value::Fixed(Vec::new()),
            hotkeys: Value::Fixed(PreferenceHotkeys::Scoped),
            variant: Value::Fixed(VariationVariant::Labels),
            labels: Value::Fixed(BTreeMap::new()),
            shortcuts: Value::Fixed(BTreeMap::new()),
            done_ms: Value::Fixed(2000),
        }
    }
}

impl VariationActionsProps {
    reactive!(actions: Vec<VariationAction>, status: BTreeMap<VariationAction,ActionStatus>, disabled: bool, disabled_actions: Vec<VariationAction>, hotkeys: PreferenceHotkeys, variant: VariationVariant, labels: BTreeMap<VariationAction,String>, shortcuts: BTreeMap<VariationAction,Option<ActionShortcut>>, done_ms: u64);
    handler!(on_action: VariationRequest);
}

/// Run variation, upscale, remix, and download actions with per-action feedback.
pub fn variation_actions(props: VariationActionsProps) -> Element {
    component(move || {
        let actions = Computed::new(move || read(&props.actions));
        let status = Computed::new(move || read(&props.status));
        let disabled = Computed::new(move || read(&props.disabled));
        let disabled_keys = Computed::new(move || read(&props.disabled_actions));
        let duration = Computed::new(move || read(&props.done_ms));
        let labels = Computed::new(move || read(&props.labels));
        let shortcuts = Computed::new(move || read(&props.shortcuts));
        let icons = Computed::new(move || read(&props.variant) == VariationVariant::Icons);
        let scope = Computed::new(move || read(&props.hotkeys));
        let local = ActionRuns::new();
        let selected = Signal::new(None::<VariationAction>);
        let focus_request = Signal::new(None::<VariationAction>);
        let request = props.on_action;
        let present = request.is_some();
        let phase = move |key| {
            status
                .with(|all| all.get(&key).cloned())
                .unwrap_or_else(|| local.status(key))
        };
        let enabled = move |key| {
            present
                && !disabled.get()
                && !disabled_keys.with(|keys| keys.contains(&key))
                && actions.with(|a| a.contains(&key))
                && phase(key) != ActionStatus::Running
                && !local.running(key)
        };
        let run = Callback::new(move |key: VariationAction| {
            if !gui::untrack(|| enabled(key)) {
                return;
            }
            if let Some(f) = &request {
                f.call(VariationRequest {
                    action: key,
                    answer: local.start(key, duration.get_untracked()),
                });
            }
        });
        let jump = run.clone();
        let key = move |e: &gui::KeyEvent| {
            if e.repeat || e.modifiers.primary() || e.modifiers.alt {
                return false;
            }
            let action = actions.with(|all| {
                all.iter()
                    .find(|&&a| {
                        shortcuts
                            .with(|keys| keys.get(&a).copied().unwrap_or_else(|| Some(a.shortcut())))
                            .is_some_and(|key| key.shift == e.modifiers.shift && character(e, &key.key.to_string()))
                    })
                    .copied()
            });
            if let Some(action) = action {
                jump.call(action);
                true
            } else {
                false
            }
        };
        let window_key = key.clone();
        let c = crate::use_chatcn();
        row(5.0)
            .named("variation-actions")
            .role(Role::Toolbar)
            .aria_label("Variation actions")
            .on_key_down(move |e| {
                let keys = actions.with(|actions| {
                    actions
                        .iter()
                        .copied()
                        .filter(|&kind| enabled(kind))
                        .collect::<Vec<_>>()
                });
                let at = keys.iter().position(|a| Some(*a) == selected.get()).unwrap_or(0);
                if let Some(next) = step_index(at, keys.len(), e).and_then(|i| keys.get(i)) {
                    selected.set(Some(*next));
                    focus_request.set(Some(*next));
                    true
                } else {
                    hotkey_scope(scope.get(), false) && key(e)
                }
            })
            .on_window_key(move |e| hotkey_scope(scope.get(), true) && window_key(e))
            .child(each(
                move || actions.get(),
                |a| *a,
                move |item| {
                    let action = item.key();
                    let run = run.clone();
                    let focus = FocusHandle::new();
                    let _requested = gui::watch(
                        move || focus_request.get() == Some(action),
                        move |requested, _| {
                            if *requested {
                                focus.focus();
                            }
                        },
                    );
                    let name = move || {
                        labels
                            .with(|all| all.get(&action).cloned())
                            .unwrap_or_else(|| action.label().into())
                    };
                    button("variation-actions-action", move || {
                        let label = if icons.get() { action.glyph().to_owned() } else { name() };
                        match phase(action) {
                            ActionStatus::Idle => label,
                            ActionStatus::Running => format!("{label} · Running…"),
                            ActionStatus::Done => format!("{label} · Done"),
                            ActionStatus::Error(_) => format!("{label} · Retry"),
                        }
                    })
                    .track_focus(focus)
                    .aria_label(move || Some(name()))
                    .aria_description(move || {
                        if let ActionStatus::Error(error) = phase(action) {
                            error
                        } else {
                            String::new()
                        }
                    })
                    .aria_busy(move || phase(action) == ActionStatus::Running)
                    .tab_stop(move || {
                        selected
                            .get()
                            .or_else(|| actions.with(|a| a.iter().copied().find(|&a| enabled(a))))
                            == Some(action)
                    })
                    .disabled(move || !enabled(action))
                    .background(move || (phase(action) == ActionStatus::Done).then(|| c.get().status.green.bg))
                    .on_click(move |_| {
                        selected.set(Some(action));
                        run.call(action);
                    })
                },
            ))
    })
    .into_element()
}
