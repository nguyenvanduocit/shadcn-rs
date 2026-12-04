//! API key input: a bring-your-own-key field. The key shows as its prefix and last four (`sk-ant-••••••••a9F2`)
//! unless revealed, a paste is cleaned up (`.env` names, `export`, quotes, `Bearer`, trailing whitespace), the
//! format is checked per provider on blur, paste and save, an optional live check runs after a paste, on Enter
//! and before saving, and a saved key is described (never kept) with a confirmed remove.
//!
//! The key leaves the field on no path: the input is a password input while masked (no copy, no accessibility
//! value), the shown text is the masked description, and reveal is reset whenever the key changes, by any path
//! (typing, paste or the model). A late check answer applies only while the key it checked is still the key (each check
//! carries its generation); a check shows for at least 400 ms so a fast answer never flashes a spinner.
//!
//! Keys: Enter saves (or checks with no `on_save`), ignored during IME composition; Escape in the remove
//! confirmation cancels and returns focus to Replace. After saving focus moves to Replace, after removing back to
//! the field, and the confirmation focuses Cancel first. Status changes are announced once, politely; errors pair
//! the red ring with an icon and a sentence on how to fix it.

use std::rc::Rc;
use std::time::Duration;

use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Element, FocusHandle, Icon, InputType, Key, KeyEvent, Live, Model, NamedKey, Role, Signal,
    TextField, Toggled, clock, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use crate::code::EnvironmentVariable;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How a provider's keys look: the prefixes they start with and a loose shortest length, so new key versions
/// keep passing.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct KeyFormat {
    /// The provider, for status copy (`Anthropic`).
    pub provider: String,
    /// A key starts with one of these (`sk-ant-`); empty accepts any start.
    pub prefixes: Vec<String>,
    /// Not shorter than this.
    pub min_len: usize,
    /// How to fix a miss: `Anthropic keys start with sk-ant-.`
    pub hint: String,
    /// An example for the placeholder: `sk-ant-api03-…`
    pub placeholder: String,
}

impl KeyFormat {
    /// A format for `provider` whose keys start with one of `prefixes`.
    #[must_use]
    pub fn new(provider: impl Into<String>, prefixes: &[&str], min_len: usize) -> Self {
        let provider = provider.into();
        let first = prefixes.first().copied().unwrap_or("");
        Self {
            hint: format!("{provider} keys start with {first}."),
            placeholder: format!("{first}…"),
            provider,
            prefixes: prefixes.iter().map(|p| (*p).to_owned()).collect(),
            min_len,
        }
    }

    setters!(hint: String, placeholder: String);

    /// Whether `key` looks like one of these keys: a prefix, the length, and only key characters.
    #[must_use]
    pub fn matches(&self, key: &str) -> bool {
        let starts = self.prefixes.is_empty() || self.prefixes.iter().any(|p| key.starts_with(p.as_str()));
        let chars = key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        starts && chars && key.chars().count() >= self.min_len
    }
}

/// The formats of the providers chatcn knows: Anthropic, OpenAI, Google AI, OpenRouter, Groq and xAI.
#[must_use]
pub fn api_key_formats() -> Vec<KeyFormat> {
    vec![
        KeyFormat::new("Anthropic", &["sk-ant-"], 24).placeholder("sk-ant-api03-…".to_owned()),
        KeyFormat::new("OpenAI", &["sk-proj-", "sk-svcacct-", "sk-"], 24).placeholder("sk-proj-…".to_owned()),
        KeyFormat::new("Google AI", &["AIza"], 30),
        KeyFormat::new("OpenRouter", &["sk-or-v1-"], 24),
        KeyFormat::new("Groq", &["gsk_"], 24),
        KeyFormat::new("xAI", &["xai-"], 24),
    ]
}

/// What a paste became.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CleanedKey {
    /// The key.
    pub key: String,
    /// What was dropped, said under the field (`Removed the ANTHROPIC_API_KEY= name.`).
    pub note: Option<String>,
}

/// A pasted key cleaned up: whitespace and line breaks, `export`, a `.env` name, quotes and a `Bearer` prefix
/// dropped.
#[must_use]
pub fn clean_pasted_key(pasted: &str) -> CleanedKey {
    let mut s = pasted.trim();
    let mut note = None;
    if let Some(rest) = s.strip_prefix("export ") {
        s = rest.trim_start();
    }
    if let Some((name, value)) = s.split_once('=')
        && !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        note = Some(format!("Removed the {name} name."));
        s = value.trim();
    }
    for q in ['"', '\''] {
        if s.len() >= 2 && s.starts_with(q) && s.ends_with(q) {
            s = s.get(1..s.len().saturating_sub(1)).unwrap_or(s);
        }
    }
    if let Some(rest) = s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")) {
        s = rest.trim_start();
    }
    let key: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    CleanedKey { key, note }
}

/// What may be shown of a key: its prefix and last four. Short keys give less: under 12 characters nothing,
/// under 20 no prefix.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct KeyDescription {
    /// The provider prefix (`sk-ant-`), at most two short segments.
    pub prefix: String,
    /// The last four characters.
    pub last4: String,
}

impl KeyDescription {
    /// The masked key as shown: `sk-ant-••••••••a9F2`, the code view's mask between.
    #[must_use]
    pub fn masked(&self) -> String {
        // The environment view's mask, so the kit masks secrets one way.
        let shown = EnvironmentVariable::new("API_KEY", Some(&format!("{}{}", "x".repeat(8), self.last4)))
            .secret(Some(true))
            .shown(false, !self.last4.is_empty());
        format!("{}{shown}", self.prefix)
    }
}

/// The prefix and last four of `key`.
#[must_use]
pub fn describe_key(key: &str) -> KeyDescription {
    let n = key.chars().count();
    if n < 12 {
        return KeyDescription::default();
    }
    let last4: String = key.chars().skip(n.saturating_sub(4)).collect();
    let mut prefix = String::new();
    if n >= 20 {
        let mut segments = 0_u8;
        let mut seg = String::new();
        for ch in key.chars() {
            if ch == '-' || ch == '_' {
                if seg.is_empty() || seg.len() > 5 || !seg.chars().all(|c| c.is_ascii_lowercase()) {
                    break;
                }
                prefix.push_str(&seg);
                prefix.push(ch);
                seg.clear();
                segments = segments.saturating_add(1);
                if segments == 2 {
                    break;
                }
            } else {
                seg.push(ch);
                if seg.len() > 5 {
                    break;
                }
            }
        }
    }
    KeyDescription { prefix, last4 }
}

/// A stored key, described: never the key itself.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ApiKeySaved {
    /// Its prefix.
    pub prefix: String,
    /// Its last four.
    pub last4: String,
    /// When it was added, as said (`3 days ago`).
    pub added_at: Option<String>,
    /// When it was last used, as said (`2 h ago`).
    pub last_used_at: Option<String>,
    /// Who added it.
    pub added_by: Option<String>,
}

impl ApiKeySaved {
    /// The description of `key`.
    #[must_use]
    pub fn of(key: &str) -> Self {
        let d = describe_key(key);
        Self {
            prefix: d.prefix,
            last4: d.last4,
            ..Self::default()
        }
    }

    setters!(added_at: Option<String>, last_used_at: Option<String>, added_by: Option<String>);

    fn description(&self) -> KeyDescription {
        KeyDescription {
            prefix: self.prefix.clone(),
            last4: self.last4.clone(),
        }
    }
}

/// A frozen validation display, for checks you run yourself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApiKeyStatus {
    /// Checking.
    Validating,
    /// The key works.
    Valid,
    /// The key is wrong.
    Invalid,
    /// The check itself failed.
    Error,
}

/// A check's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApiKeyValidation {
    /// The provider took the key.
    pub valid: bool,
    /// What to say (`3 models available.`).
    pub message: Option<String>,
}

impl ApiKeyValidation {
    /// The key works.
    #[must_use]
    pub fn valid(message: Option<String>) -> Self {
        Self { valid: true, message }
    }

    /// The provider rejected it.
    #[must_use]
    pub fn invalid(message: Option<String>) -> Self {
        Self { valid: false, message }
    }
}

/// What the field shows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Check {
    Idle,
    Validating { generation: u64, started: Duration },
    Valid(Option<String>),
    Format,
    Rejected(Option<String>),
    Error(Option<String>),
    Saving { generation: u64 },
    SaveFailed(String),
}

/// One live check of a key, handed to `on_validate`: answer it once, now or later. An answer for a key that has
/// changed since is dropped.
#[derive(Clone, Copy)]
pub struct ApiKeyCheck {
    generation: u64,
    live: Signal<u64>,
    answered: Signal<CheckAnswer>,
}

/// The latest check's answer, by generation: the validation, or the failure's message.
type CheckAnswer = Option<(u64, Result<ApiKeyValidation, Option<String>>)>;

impl ApiKeyCheck {
    /// Whether the key it checks is still the key (the abort signal of the web version).
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.live.is_alive() && self.live.get_untracked() == self.generation
    }

    /// The provider's answer.
    pub fn answer(&self, v: ApiKeyValidation) {
        if self.is_current() {
            self.answered.set(Some((self.generation, Ok(v))));
        }
    }

    /// The check itself failed (the provider could not be reached); `message` says more.
    pub fn fail(&self, message: Option<String>) {
        if self.is_current() {
            self.answered.set(Some((self.generation, Err(message))));
        }
    }
}

/// One save of a key, handed to `on_save`: answer it once, now or later.
#[derive(Clone, Copy)]
pub struct ApiKeySave {
    generation: u64,
    live: Signal<u64>,
    done: Signal<Option<(u64, Result<ApiKeySaved, String>)>>,
}

impl ApiKeySave {
    /// Whether the key being saved is still the key.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.live.is_alive() && self.live.get_untracked() == self.generation
    }

    /// Stored: the field clears and describes it as `saved`.
    pub fn saved(&self, saved: ApiKeySaved) {
        if self.is_current() {
            self.done.set(Some((self.generation, Ok(saved))));
        }
    }

    /// Not stored: `message` says why.
    pub fn fail(&self, message: impl Into<String>) {
        if self.is_current() {
            self.done.set(Some((self.generation, Err(message.into()))));
        }
    }
}

/// An API key field being built.
#[must_use = "a field does nothing until it is placed"]
pub struct ApiKeyInput {
    label: Value<String>,
    description: Value<Option<String>>,
    format: Value<Option<KeyFormat>>,
    provider: Value<String>,
    placeholder: Value<String>,
    default_value: String,
    on_value_change: Option<Callback<String>>,
    on_validate: Option<Rc<dyn Fn(String, ApiKeyCheck)>>,
    validate_on_paste: bool,
    on_save: Option<Rc<dyn Fn(String, ApiKeySave)>>,
    saved: Bind<Option<ApiKeySaved>>,
    on_remove: Option<Callback<()>>,
    status: Value<Option<(ApiKeyStatus, Option<String>)>>,
    default_confirming_remove: bool,
    disabled: Value<bool>,
    logo: Option<Rc<dyn Fn() -> Element>>,
    action: Option<Rc<dyn Fn() -> Element>>,
}

/// A key field labelled `label` ("API key" when empty).
pub fn api_key_input<M>(label: impl IntoValue<String, M>) -> ApiKeyInput {
    ApiKeyInput {
        label: label.into_value(),
        description: Value::Fixed(None),
        format: Value::Fixed(None),
        provider: Value::Fixed(String::new()),
        placeholder: Value::Fixed(String::new()),
        default_value: String::new(),
        on_value_change: None,
        on_validate: None,
        validate_on_paste: true,
        on_save: None,
        saved: Bind::default_value(None),
        on_remove: None,
        status: Value::Fixed(None),
        default_confirming_remove: false,
        disabled: Value::Fixed(false),
        logo: None,
        action: None,
    }
}

impl ApiKeyInput {
    /// Quiet words under the label.
    pub fn description<M>(mut self, v: impl IntoValue<Option<String>, M>) -> Self {
        self.description = v.into_value();
        self
    }

    /// The provider's key format, checked on blur, paste and save.
    pub fn format<M>(mut self, v: impl IntoValue<Option<KeyFormat>, M>) -> Self {
        self.format = v.into_value();
        self
    }

    /// The provider's name for status copy, when there is no format (`Checking with Anthropic`).
    pub fn provider<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.provider = v.into_value();
        self
    }

    /// An example key (the format's placeholder by default).
    pub fn placeholder<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.placeholder = v.into_value();
        self
    }

    /// A key at mount, kept in the field only.
    pub fn default_value(mut self, key: impl Into<String>) -> Self {
        self.default_value = key.into();
        self
    }

    /// Hears every edit. Keep the key in memory; never log it.
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// A live check: after a paste, on Enter and before saving. Answer through the [`ApiKeyCheck`].
    pub fn on_validate(mut self, f: impl Fn(String, ApiKeyCheck) + 'static) -> Self {
        self.on_validate = Some(Rc::new(f));
        self
    }

    /// Check after a paste (on by default).
    pub fn validate_on_paste(mut self, on: bool) -> Self {
        self.validate_on_paste = on;
        self
    }

    /// Shows Save key; answer through the [`ApiKeySave`].
    pub fn on_save(mut self, f: impl Fn(String, ApiKeySave) + 'static) -> Self {
        self.on_save = Some(Rc::new(f));
        self
    }

    /// The stored key is the caller's, both ways.
    pub fn saved(mut self, saved: impl Into<Model<Option<ApiKeySaved>>>) -> Self {
        self.saved = self.saved.with_model(saved);
        self
    }

    /// A stored key at mount, kept by the field.
    pub fn default_saved(mut self, saved: Option<ApiKeySaved>) -> Self {
        self.saved = self.saved.with_default(saved);
        self
    }

    /// Shows Remove, behind a confirmation.
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Callback::new(move |()| f()));
        self
    }

    /// Freeze the validation display: a status and what it says.
    pub fn status<M>(mut self, v: impl IntoValue<Option<(ApiKeyStatus, Option<String>)>, M>) -> Self {
        self.status = v.into_value();
        self
    }

    /// Open the remove confirmation at mount.
    pub fn default_confirming_remove(mut self, on: bool) -> Self {
        self.default_confirming_remove = on;
        self
    }

    /// Nothing can be changed.
    pub fn disabled<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }

    /// Your provider mark, 16 px, before the label.
    pub fn logo<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.logo = Some(Rc::new(move || f().into_element()));
        self
    }

    /// The end of the label row (a Create a key link).
    pub fn action<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.action = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// Which view the field is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum View {
    Edit,
    Saved,
    Confirm,
}

/// The instance's state, shared by its parts.
#[derive(Clone, Copy)]
struct St {
    c: ChatcnHandle,
    field: TextField,
    check: Signal<Check>,
    generation: Signal<u64>,
    revealed: Signal<bool>,
    note: Signal<Option<String>>,
    confirming: Signal<bool>,
    replacing: Signal<bool>,
    focus_replace: Signal<bool>,
    saved: UseModel<Option<ApiKeySaved>>,
}

impl IntoElement for ApiKeyInput {
    #[expect(clippy::too_many_lines, reason = "one field's wiring, read top to bottom")]
    fn into_element(self) -> Element {
        let me = Rc::new(self);
        once::component(move || {
            let c = use_chatcn();
            let st = St {
                c,
                field: TextField::new(me.default_value.clone()),
                check: Signal::new(Check::Idle),
                generation: Signal::new(0),
                revealed: Signal::new(false),
                note: Signal::new(None),
                confirming: Signal::new(me.default_confirming_remove),
                replacing: Signal::new(false),
                focus_replace: Signal::new(false),
                saved: once::use_model(me.saved.clone()),
            };
            let answered = Signal::new(None::<(u64, Result<ApiKeyValidation, Option<String>>)>);
            let saving = Signal::new(None::<(u64, Result<ApiKeySaved, String>)>);
            let then_save = Signal::new(false);
            // Every change of the key starts a new generation: older checks and saves are dropped, the note and
            // the status go, and reveal is reset whatever the source (typing, paste, the model): a revealed key
            // never carries its reveal over to another key.
            let on_change = me.on_value_change.clone();
            let _ = gui::watch(
                move || st.field.text(),
                move |now: &String, _| {
                    st.generation.update(|g| *g = g.saturating_add(1));
                    st.check.set(Check::Idle);
                    then_save.set(false);
                    st.revealed.set(false);
                    crate::conversation::parts::call(on_change.as_ref(), now.clone());
                },
            );
            let fmt = {
                let me = me.clone();
                move || crate::read(&me.format)
            };
            let fmt = Rc::new(fmt);
            let provider = {
                let (me, fmt) = (me.clone(), fmt.clone());
                Rc::new(move || {
                    let p = crate::read(&me.provider);
                    if p.is_empty() {
                        fmt().map_or_else(|| "the provider".to_owned(), |f| f.provider)
                    } else {
                        p
                    }
                })
            };
            let key = move || st.field.with_value(str::to_owned);
            let format_ok = { move |k: &str| fmt().is_none_or(|f| f.matches(k)) };
            let format_ok = Rc::new(format_ok);
            let do_save = {
                let me = me.clone();
                move |k: String| {
                    let Some(save) = me.on_save.clone() else {
                        return;
                    };
                    let generation = st.generation.get_untracked();
                    st.check.set(Check::Saving { generation });
                    save(
                        k,
                        ApiKeySave {
                            generation,
                            live: st.generation,
                            done: saving,
                        },
                    );
                }
            };
            let do_save = Rc::new(do_save);
            // A check: format first, then the live check when there is one.
            let start_check = {
                let (me, format_ok) = (me.clone(), format_ok.clone());
                Rc::new(move |save_after: bool| {
                    let k = gui::untrack(key);
                    if k.is_empty() {
                        return;
                    }
                    if !format_ok(&k) {
                        st.check.set(Check::Format);
                        return;
                    }
                    let Some(validate) = me.on_validate.clone() else {
                        st.check.set(Check::Idle);
                        return;
                    };
                    let generation = st.generation.get_untracked();
                    then_save.set(save_after);
                    st.check.set(Check::Validating {
                        generation,
                        started: clock::current_time(),
                    });
                    validate(
                        k,
                        ApiKeyCheck {
                            generation,
                            live: st.generation,
                            answered,
                        },
                    );
                })
            };
            // An answer shows once the check has shown 400 ms, and only for the key it checked.
            let ds = do_save.clone();
            let _ = gui::watch(
                move || answered.get(),
                move |a: &Option<(u64, Result<ApiKeyValidation, Option<String>>)>, _| {
                    let Some((generation, answer)) = a.clone() else {
                        return;
                    };
                    let Check::Validating { generation: g, started } = st.check.get_untracked() else {
                        return;
                    };
                    if g != generation || st.generation.get_untracked() != generation {
                        return;
                    }
                    let shown = clock::current_time().saturating_sub(started);
                    let wait = Duration::from_millis(400).saturating_sub(shown);
                    let ds = ds.clone();
                    let apply = move || {
                        if !st.generation.is_alive() || st.generation.get_untracked() != generation {
                            return;
                        }
                        match &answer {
                            Ok(v) if v.valid => {
                                st.check.set(Check::Valid(v.message.clone()));
                                if then_save.get_untracked() {
                                    then_save.set(false);
                                    ds(st.field.text());
                                }
                            }
                            Ok(v) => st.check.set(Check::Rejected(v.message.clone())),
                            Err(m) => st.check.set(Check::Error(m.clone())),
                        }
                    };
                    if wait.is_zero() {
                        apply();
                    } else {
                        let _ = clock::after(wait, apply);
                    }
                },
            );
            let _ = gui::watch(
                move || saving.get(),
                move |d: &Option<(u64, Result<ApiKeySaved, String>)>, _| {
                    let Some((generation, done)) = d.clone() else {
                        return;
                    };
                    if st.generation.get_untracked() != generation {
                        return;
                    }
                    match done {
                        Ok(saved) => {
                            st.revealed.set(false);
                            st.note.set(None);
                            st.replacing.set(false);
                            st.focus_replace.set(true);
                            st.saved.set(Some(saved));
                            st.field.set_text("");
                        }
                        Err(m) => st.check.set(Check::SaveFailed(m)),
                    }
                },
            );
            let disabled = {
                let me = me.clone();
                move || crate::read(&me.disabled)
            };
            let disabled = Rc::new(disabled);
            let submit = {
                let (me, start_check, disabled) = (me.clone(), start_check.clone(), disabled.clone());
                Rc::new(move || {
                    // One gate for every way in: not while disabled, composing, saving or empty.
                    let busy = matches!(
                        st.check.get_untracked(),
                        Check::Saving { .. } | Check::Validating { .. }
                    );
                    let composing = st.field.edit.with_untracked(|e| e.preedit().is_some());
                    if gui::untrack(|| disabled()) || composing || busy || gui::untrack(key).is_empty() {
                        return;
                    }
                    if me.on_save.is_some() {
                        let k = gui::untrack(key);
                        if !format_ok(&k) {
                            st.check.set(Check::Format);
                        } else if me.on_validate.is_some() {
                            start_check(true);
                        } else {
                            do_save(k);
                        }
                    } else {
                        start_check(false);
                    }
                })
            };
            let paste_check = {
                let (me, start_check) = (me.clone(), start_check.clone());
                Rc::new(move || {
                    if me.validate_on_paste {
                        start_check(false);
                    } else if !gui::untrack(|| format_ok_paste(&me, &key())) {
                        st.check.set(Check::Format);
                    }
                })
            };
            let me_blur = me.clone();
            let _ = gui::watch(
                move || st.field.focus.is_focused(),
                move |on: &bool, _| {
                    // The format is checked on blur; the live check is not.
                    let k = st.field.text();
                    if !*on
                        && !k.is_empty()
                        && matches!(st.check.get_untracked(), Check::Idle)
                        && !gui::untrack(|| format_ok_paste(&me_blur, &k))
                    {
                        st.check.set(Check::Format);
                    }
                },
            );
            let view = move || {
                if st.saved.get().flatten().is_some() && !st.replacing.get() {
                    if st.confirming.get() {
                        View::Confirm
                    } else {
                        View::Saved
                    }
                } else {
                    View::Edit
                }
            };
            let (p1, p2) = (provider.clone(), provider);
            let me2 = me.clone();
            let body = dynamic_view(view, move |v: &View| match v {
                View::Edit => edit_view(
                    st,
                    &me2,
                    p1.clone(),
                    submit.clone(),
                    paste_check.clone(),
                    disabled.clone(),
                ),
                View::Saved => saved_view(st, &me2, disabled.clone()),
                View::Confirm => confirm_view(st, &me2, p2.clone()),
            });
            let me3 = me.clone();
            let label = move || {
                let l = crate::read(&me3.label);
                if l.is_empty() { "API key".to_owned() } else { l }
            };
            let me4 = me.clone();
            let has_description = move || crate::read(&me4.description).is_some();
            let me5 = me.clone();
            div()
                .named("api-key-input")
                .role(Role::Group)
                .aria_label({
                    let label = label.clone();
                    move || Some(label())
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .width(pct(100.0))
                .max_width(480.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .when_some(me.logo.clone(), |d, logo| {
                            d.child(div().size(16.0).flex_shrink(0.0).aria_hidden(true).child(logo()))
                        })
                        .child(
                            text_bound(label)
                                .named("api-key-input-label")
                                .text_size(14.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(div().flex_grow(1.0))
                        .when_some(me.action.clone(), |d, action| d.child(action())),
                )
                .child(show(has_description, move || {
                    let me5 = me5.clone();
                    text_bound(move || crate::read(&me5.description).unwrap_or_default())
                        .named("api-key-input-description")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                }))
                .child(body)
        })
        .into_element()
    }
}

/// The format check a paste runs when the live check is off.
fn format_ok_paste(me: &ApiKeyInput, key: &str) -> bool {
    crate::read(&me.format).is_none_or(|f| f.matches(key))
}

/// What the status line says, its tone and glyph, from the check or the frozen status.
fn status_words(me: &ApiKeyInput, check: &Check, provider: &str) -> Option<(Tone, String)> {
    if let Some((status, message)) = crate::read(&me.status) {
        let m = message.unwrap_or_default();
        return Some(match status {
            ApiKeyStatus::Validating => (Tone::Busy, format!("Checking with {provider}")),
            ApiKeyStatus::Valid => (Tone::Good, join("Key works.", &m)),
            ApiKeyStatus::Invalid => (
                Tone::Bad,
                if m.is_empty() {
                    format!("{provider} rejected this key.")
                } else {
                    m
                },
            ),
            ApiKeyStatus::Error => (Tone::Bad, if m.is_empty() { cant_reach(provider) } else { m }),
        });
    }
    match check {
        Check::Idle => None,
        Check::Validating { .. } => Some((Tone::Busy, format!("Checking with {provider}"))),
        Check::Saving { .. } => Some((Tone::Busy, "Saving".to_owned())),
        Check::Valid(m) => Some((Tone::Good, join("Key works.", m.as_deref().unwrap_or("")))),
        Check::Format => {
            let hint = crate::read(&me.format).map(|f| f.hint).unwrap_or_default();
            Some((
                Tone::Bad,
                join(&format!("This doesn't look like {} key.", article(provider)), &hint),
            ))
        }
        Check::Rejected(m) => Some((
            Tone::Bad,
            m.clone()
                .unwrap_or_else(|| format!("{provider} rejected this key. Create a new one and paste it here.")),
        )),
        Check::Error(m) => Some((Tone::Bad, m.clone().unwrap_or_else(|| cant_reach(provider)))),
        Check::SaveFailed(m) => Some((Tone::Bad, m.clone())),
    }
}

fn cant_reach(provider: &str) -> String {
    format!("Couldn't reach {provider} to check the key. Check your connection and try again.")
}

fn join(a: &str, b: &str) -> String {
    if b.is_empty() { a.to_owned() } else { format!("{a} {b}") }
}

/// `an Anthropic`, `a Groq`.
fn article(provider: &str) -> String {
    let vowel = provider.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c));
    if vowel {
        format!("an {provider}")
    } else {
        format!("a {provider}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Busy,
    Good,
    Bad,
}

/// The field, its reveal toggle, Save key, and the status line.
fn edit_view(
    st: St,
    me: &Rc<ApiKeyInput>,
    provider: Rc<dyn Fn() -> String>,
    submit: Rc<dyn Fn()>,
    paste_check: Rc<dyn Fn()>,
    disabled: Rc<dyn Fn() -> bool>,
) -> Element {
    let c = st.c;
    let me = me.clone();
    let focus = st.field.focus;
    // Back to the field after a remove or a Replace.
    if st.saved.get_untracked().flatten().is_none() || st.replacing.get_untracked() {
        let _ = clock::after(Duration::ZERO, move || {
            if st.replacing.is_alive() && st.replacing.get_untracked() {
                focus.focus();
            }
        });
    }
    let status = {
        let (me, provider) = (me.clone(), provider.clone());
        Rc::new(move || st.check.with(|ch| status_words(&me, ch, &provider())))
    };
    let tone = {
        let status = status.clone();
        move || status().map(|(t, _)| t)
    };
    let tone = Rc::new(tone);
    let masked_now = move || !st.revealed.get() && !st.field.focus.is_focused() && !st.field.text().is_empty();
    let me_ph = me.clone();
    let placeholder = move || {
        let p = crate::read(&me_ph.placeholder);
        if p.is_empty() {
            crate::read(&me_ph.format).map(|f| f.placeholder).unwrap_or_default()
        } else {
            p
        }
    };
    let (d1, d2, d3) = (disabled.clone(), disabled.clone(), disabled.clone());
    let s_key = submit.clone();
    let (t1, t2) = (tone.clone(), tone.clone());
    let ending = move || {
        let d = describe_key(&st.field.text());
        if d.last4.is_empty() {
            None
        } else {
            Some(format!("Key ending in {}", d.last4))
        }
    };
    let field = input()
        .named("api-key-input-field")
        .field(st.field)
        .placeholder(placeholder)
        .disabled(move || d1())
        .input_type(move || {
            if st.revealed.get() {
                InputType::Text
            } else {
                InputType::Password
            }
        })
        .font_family(move || c.mono())
        .border_color(move || {
            if t1() == Some(Tone::Bad) {
                c.get().status.red.fg
            } else {
                c.get().border
            }
        })
        .map(move |t| {
            let submit = s_key.clone();
            let paste = paste_check.clone();
            let t2 = t2.clone();
            t.aria_invalid(move || t2() == Some(Tone::Bad))
                .aria_description(move || ending().unwrap_or_default())
                .direction(gui::Direction::Ltr)
                .text_color(move || {
                    if masked_now() {
                        gui::Color::TRANSPARENT
                    } else {
                        c.get().fg
                    }
                })
                .padding_right(40.0)
                .on_key_down(move |ev: &KeyEvent| match &ev.key {
                    Key::Named(NamedKey::Enter) => {
                        submit();
                        true
                    }
                    Key::Character(ch) if ev.modifiers.primary() && ch.eq_ignore_ascii_case("v") => {
                        let Some(text) = gui::clipboard::paste() else {
                            return false;
                        };
                        let cleaned = clean_pasted_key(&text);
                        st.revealed.set(false);
                        st.field.set_text(cleaned.key);
                        st.note.set(cleaned.note);
                        paste();
                        true
                    }
                    _ => false,
                })
        });
    // The masked description over the field while it is masked and not focused: what a screen shows.
    let overlay = div()
        .named("api-key-input-masked")
        .aria_hidden(true)
        .pass_through()
        .position(Position::Absolute)
        .left(13.0)
        .top(0.0)
        .bottom(0.0)
        .display(move || if masked_now() { Display::Flex } else { Display::None })
        .align_items(Align::Center)
        .font_family(move || c.mono())
        .text_size(14.0)
        .text_color(move || c.get().fg)
        .child(text_bound(move || describe_key(&st.field.text()).masked()));
    let ri = Interaction::new();
    let reveal = div()
        .named("api-key-input-reveal")
        .interaction(ri)
        .role(Role::Button)
        .focusable()
        .aria_label("Show key")
        .aria_pressed(move || {
            Some(if st.revealed.get() {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .unavailable(move || d2())
        .position(Position::Absolute)
        .right(6.0)
        .top(6.0)
        .size(24.0)
        .hit_slop(10.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if ri.hovered() { c.get().fg } else { c.get().fg_subtle })
        .background(move || ri.hovered().then(|| c.get().fill_hover))
        .ring(move || ri.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if !d3() {
                st.revealed.update(|r| *r = !*r);
            }
        })
        .child(dynamic_view(
            move || st.revealed.get(),
            |on: &bool| icon(if *on { Icon::EyeOff } else { Icon::Eye }).aria_hidden(true),
        ));
    let has_save = me.on_save.is_some();
    let d4 = disabled;
    let saving = move || matches!(st.check.get(), Check::Saving { .. });
    let replacing_back = move || st.replacing.get() && st.saved.get().flatten().is_some();
    let s2 = submit;
    let status2 = status.clone();
    let tone3 = tone.clone();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .child(
                    div()
                        .position(Position::Relative)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(field)
                        .child(overlay)
                        .child(reveal),
                )
                .when(has_save, move |d| {
                    d.child(
                        button(ButtonVariant::Default, ButtonSize::Default)
                            .named("api-key-input-save")
                            .disabled(move || d4() || saving() || st.field.text().is_empty())
                            .child(text_bound(move || {
                                if saving() { "Saving" } else { "Save key" }.to_owned()
                            }))
                            .on_click(move |_| s2()),
                    )
                })
                .child(show(replacing_back, move || {
                    button(ButtonVariant::Ghost, ButtonSize::Default)
                        .named("api-key-input-cancel-replace")
                        .child("Cancel")
                        .on_click(move |_| {
                            st.field.set_text("");
                            st.replacing.set(false);
                            st.focus_replace.set(true);
                        })
                })),
        )
        .child(show(
            move || st.note.with(Option::is_some),
            move || {
                text_bound(move || st.note.get().unwrap_or_default())
                    .named("api-key-input-note")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(
            div()
                .named("api-key-input-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(6.0)
                .min_height(18.0)
                .text_size(13.0)
                .icon_size(14.0)
                .text_color(move || match tone3() {
                    Some(Tone::Good) => c.get().status.green.fg,
                    Some(Tone::Bad) => c.get().status.red.fg,
                    _ => c.get().fg_muted,
                })
                .child(dynamic_view(
                    move || tone(),
                    move |t: &Option<Tone>| match t {
                        Some(Tone::Busy) => div().child(shadcn::spinner().size(14.0)).into_element(),
                        Some(Tone::Good) => {
                            let a = (!motion::reduced()).then(|| motion::swap_in(0.9));
                            let d = div()
                                .named("api-key-input-works")
                                .child(icon(Icon::CircleCheck).aria_hidden(true));
                            match a {
                                Some(a) => d.animation(a).into_element(),
                                None => d.into_element(),
                            }
                        }
                        Some(Tone::Bad) => div().child(icon(Icon::CircleAlert).aria_hidden(true)).into_element(),
                        None => div().into_element(),
                    },
                ))
                .child(text_bound(move || status2().map(|(_, w)| w).unwrap_or_default())),
        )
        .into_element()
}

/// The stored key, described, with Replace and Remove.
fn saved_view(st: St, me: &Rc<ApiKeyInput>, disabled: Rc<dyn Fn() -> bool>) -> Element {
    let c = st.c;
    let replace = FocusHandle::new();
    if st.focus_replace.get_untracked() {
        let _ = clock::after(Duration::ZERO, move || {
            if st.focus_replace.is_alive() {
                st.focus_replace.set(false);
                replace.focus();
            }
        });
    }
    let saved = move || st.saved.get().flatten().unwrap_or_default();
    let meta = move || {
        let s = saved();
        let mut parts = Vec::new();
        if let Some(a) = s.added_at {
            parts.push(match s.added_by {
                Some(by) => format!("Added {a} by {by}"),
                None => format!("Added {a}"),
            });
        }
        if let Some(u) = s.last_used_at {
            parts.push(format!("Last used {u}"));
        }
        parts.join(" \u{b7} ")
    };
    let d1 = disabled.clone();
    let removable = me.on_remove.is_some();
    div()
        .named("api-key-input-saved")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            div()
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .icon_size(14.0)
                        .child(
                            icon(Icon::CircleCheck)
                                .aria_hidden(true)
                                .text_color(move || c.get().status.green.fg),
                        )
                        .child(
                            text_bound(move || saved().description().masked())
                                .named("api-key-input-saved-key")
                                .aria_label(move || Some(format!("Saved key ending in {}", saved().last4)))
                                .direction(gui::Direction::Ltr)
                                .font_family(move || c.mono())
                                .text_size(14.0),
                        ),
                )
                .child(
                    text_bound(meta)
                        .named("api-key-input-meta")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("api-key-input-replace")
                .track_focus(replace)
                .disabled(move || d1())
                .child("Replace")
                .on_click(move |_| {
                    st.field.set_text("");
                    st.replacing.set(true);
                }),
        )
        .when(removable, move |d| {
            d.child(
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .named("api-key-input-remove")
                    .disabled(move || disabled())
                    .child("Remove")
                    .on_click(move |_| st.confirming.set(true)),
            )
        })
        .into_element()
}

/// Remove this key? Cancel focused first; Escape cancels.
fn confirm_view(st: St, me: &Rc<ApiKeyInput>, provider: Rc<dyn Fn() -> String>) -> Element {
    let c = st.c;
    let cancel_focus = FocusHandle::new();
    let _ = clock::after(Duration::ZERO, move || cancel_focus.focus());
    let cancel = move || {
        st.confirming.set(false);
        st.focus_replace.set(true);
    };
    let remove = me.on_remove.clone();
    div()
        .named("api-key-input-confirm")
        .role(Role::AlertDialog)
        .aria_label("Remove this key?")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().status.red.border)
        .background(move || c.get().status.red.bg)
        .on_key_down(move |ev: &KeyEvent| {
            if ev.key == Key::Named(NamedKey::Escape) {
                cancel();
                true
            } else {
                false
            }
        })
        .child(gui::text("Remove this key?").font_weight(500).text_size(14.0))
        .child(
            text_bound(move || format!("Requests to {} stop working until you add a new one.", provider()))
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::End)
                .gap(8.0)
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("api-key-input-confirm-cancel")
                        .track_focus(cancel_focus)
                        .child("Cancel")
                        .on_click(move |_| cancel()),
                )
                .child(
                    button(ButtonVariant::Destructive, ButtonSize::Sm)
                        .named("api-key-input-confirm-remove")
                        .child("Remove key")
                        .on_click(move |_| {
                            st.confirming.set(false);
                            st.replacing.set(false);
                            st.revealed.set(false);
                            st.saved.set(None);
                            crate::conversation::parts::call(remove.as_ref(), ());
                            let f = st.field.focus;
                            let _ = clock::after(Duration::ZERO, move || f.focus());
                        }),
                ),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastes_are_cleaned_to_the_key() {
        let k = "sk-ant-api03-abcdefghijklmnopa9F2";
        assert_eq!(clean_pasted_key(&format!("{k}\n")).key, k);
        let env = clean_pasted_key(&format!("ANTHROPIC_API_KEY={k}"));
        assert_eq!(env.key, k);
        assert_eq!(env.note.as_deref(), Some("Removed the ANTHROPIC_API_KEY name."));
        assert_eq!(clean_pasted_key(&format!("export OPENAI_API_KEY=\"{k}\"")).key, k);
        assert_eq!(clean_pasted_key(&format!("Bearer {k}")).key, k);
        assert_eq!(clean_pasted_key(&format!("'{k}'")).key, k);
    }

    #[test]
    fn a_key_is_described_by_its_prefix_and_last_four_only() {
        let d = describe_key("sk-ant-api03-abcdefghijklmnopa9F2");
        assert_eq!((d.prefix.as_str(), d.last4.as_str()), ("sk-ant-", "a9F2"));
        assert_eq!(d.masked(), "sk-ant-••••••••a9F2");
        assert_eq!(describe_key("sk-proj-abcdefghijklmnopqry0Ue").prefix, "sk-proj-");
        assert_eq!(describe_key("gsk_abcdefghijklmnopqrstuvwx").prefix, "gsk_");
        // Too short to show anything but the mask.
        assert_eq!(describe_key("short-key").masked(), "••••••••");
        assert_eq!(describe_key("sk-0123456789ab").prefix, "");
    }

    #[test]
    fn formats_check_prefix_length_and_characters() {
        let anthropic = KeyFormat::new("Anthropic", &["sk-ant-"], 24);
        assert_eq!(
            api_key_formats().first().map(|f| f.prefixes.clone()),
            Some(anthropic.prefixes.clone())
        );
        assert!(anthropic.matches("sk-ant-api03-abcdefghijklmnopa9F2"));
        assert!(!anthropic.matches("sk-proj-abcdefghijklmnopqry0Ue"));
        assert!(!anthropic.matches("sk-ant-api03 abcdefghijklmnopa9F2"));
        assert!(!anthropic.matches("sk-ant-short"));
        assert_eq!(anthropic.hint, "Anthropic keys start with sk-ant-.");
    }
}
