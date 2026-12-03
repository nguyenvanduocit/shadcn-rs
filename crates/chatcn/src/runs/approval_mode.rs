//! Approval mode: how often a browser agent stops to ask. [`approval_mode`] is Manual, Auto or Skip, each with one
//! sentence saying what the agent does without you; [`approval_grants`] lists what was allowed per site and per
//! tool, each with Revoke; [`approval_hard_blocks`] names what stays blocked in every mode, and
//! [`hard_block_notice`] is the calm moment a run reaches one: a lock, one line, and Take over.
//!
//! The modes are a `radiogroup` of `radio`s: arrow keys move and pick, Tab stops on the picked one. Skip is
//! risky: it carries a word (Unsupervised), inverts when on, and asks once inline before it turns on (Escape or
//! Cancel keeps the current mode) unless `skip_confirm`. A revoked grant folds away over 160 ms, then `on_revoke`
//! hears it and focus moves to the next Revoke. Hard blocks use plain words and a lock, never red.

use std::time::Duration;

use gui::clock;
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, Toggled, div, icon, text,
    text_bound,
};

use crate::motion;
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One approval mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApprovalModeOption {
    /// Its id, the value kept.
    pub id: String,
    /// Its name: Auto.
    pub label: String,
    /// What the agent does without you, in one sentence.
    pub description: String,
    /// A glyph at the row's end.
    pub icon: Option<Icon>,
    /// It acts without asking: a word marks it, it inverts when on, turning it on asks once.
    pub risky: bool,
    /// Listed but not pickable.
    pub disabled: bool,
}

impl ApprovalModeOption {
    setters!(icon: Option<Icon>, risky: bool, disabled: bool);

    /// Mode `id` named `label`, described by `description`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: description.into(),
            icon: None,
            risky: false,
            disabled: false,
        }
    }
}

/// Manual, Auto and Skip approvals.
#[must_use]
pub fn approval_modes() -> Vec<ApprovalModeOption> {
    vec![
        ApprovalModeOption::new(
            "manual",
            "Manual",
            "Asks before every click, form and download, and waits for you.",
        )
        .icon(Some(crate::icons::hand())),
        ApprovalModeOption::new(
            "auto",
            "Auto",
            "Reads, scrolls and navigates on its own. Asks before it submits a form, sends a message or downloads a file.",
        )
        .icon(Some(glyphs::shield_check())),
        ApprovalModeOption::new(
            "skip",
            "Skip approvals",
            "Acts on every site without asking. For trusted tasks you are watching.",
        )
        .icon(Some(glyphs::zap()))
        .risky(true),
    ]
}

/// What the mode group lists.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApprovalModeProps {
    /// The modes; [`approval_modes`] by default.
    pub modes: Vec<ApprovalModeOption>,
    /// A risky mode turns on without the inline question.
    pub skip_confirm: bool,
    /// The group's name: Approval mode.
    pub label: String,
    /// Nothing can be picked.
    pub disabled: bool,
    /// The word a risky mode carries: Unsupervised.
    pub risky_tag: String,
}

impl Default for ApprovalModeProps {
    fn default() -> Self {
        Self {
            modes: approval_modes(),
            skip_confirm: false,
            label: "Approval mode".to_owned(),
            disabled: false,
            risky_tag: "Unsupervised".to_owned(),
        }
    }
}

impl ApprovalModeProps {
    setters!(
        modes: Vec<ApprovalModeOption>,
        skip_confirm: bool,
        label: String,
        disabled: bool,
        risky_tag: String,
    );
}

/// An approval mode group being built.
#[must_use]
pub struct ApprovalMode {
    props: ApprovalModeProps,
    value: Bind<String>,
}

/// The mode group on `props`, its own mode (the first) until bound.
pub fn approval_mode(props: ApprovalModeProps) -> ApprovalMode {
    let first = props.modes.first().map(|m| m.id.clone()).unwrap_or_default();
    ApprovalMode {
        props,
        value: Bind::default_value(first),
    }
}

impl ApprovalMode {
    /// The mode is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The mode is the caller's value (a closure or a value); a pick only calls `on_value_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// The mode at first, kept by the group.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears every change of mode.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl IntoElement for ApprovalMode {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let pending: Signal<Option<String>> = Signal::new(None);
            let modes = props.modes.clone();
            let focus: Vec<(String, FocusHandle)> = modes.iter().map(|m| (m.id.clone(), FocusHandle::new())).collect();
            let disabled = props.disabled;
            let skip_confirm = props.skip_confirm;
            let pick = {
                let modes = modes.clone();
                move |id: &str| {
                    let Some(m) = modes.iter().find(|m| m.id == id) else {
                        return;
                    };
                    if m.disabled || disabled {
                        return;
                    }
                    if m.risky && !skip_confirm && value.get_untracked().as_deref() != Some(id) {
                        pending.set(Some(id.to_owned()));
                    } else {
                        pending.set(None);
                        value.set(id.to_owned());
                    }
                }
            };
            let tag = props.risky_tag.clone();
            modes.iter().enumerate().fold(
                div()
                    .named("approval-mode")
                    .role(Role::RadioGroup)
                    .aria_label(props.label)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .padding(4.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().card)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .text_color(move || c.get().fg),
                |list, (at, m)| {
                    let id = m.id.clone();
                    let handle = focus.get(at).map_or_else(FocusHandle::new, |(_, f)| *f);
                    let others = focus.clone();
                    let order: Vec<String> = modes.iter().filter(|m| !m.disabled).map(|m| m.id.clone()).collect();
                    let (pick_click, pick_key) = (pick.clone(), pick.clone());
                    let risky = m.risky;
                    let checked = checked2_clone(&value, &id);
                    let checked2 = checked.clone();
                    let lit = lit_of(&value, &id, risky);
                    let lit2 = lit.clone();
                    let i = Interaction::new();
                    let row = div()
                        .named("approval-mode-option")
                        .role(Role::RadioButton)
                        .interaction(i)
                        .track_focus(handle)
                        .focusable()
                        .tab_stop(checked.clone())
                        .disabled(m.disabled || disabled)
                        .aria_checked(move || Some(if checked() { Toggled::True } else { Toggled::False }))
                        .aria_label(m.label.clone())
                        .aria_description(m.description.clone())
                        .display(Display::Flex)
                        .align_items(Align::Start)
                        .gap(12.0)
                        .padding_x(12.0)
                        .padding_y(10.0)
                        .radius(move || c.get().radius.md)
                        .cursor(Cursor::Pointer)
                        .background(move || {
                            let t = c.get();
                            if lit() {
                                Some(t.fg)
                            } else if checked2() || i.hovered() {
                                Some(t.fill)
                            } else {
                                None
                            }
                        })
                        .text_color(move || if lit2() { c.get().bg } else { c.get().fg })
                        .transition(Properties::COLORS)
                        .duration_ms(motion::FAST * 1000.0)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click({
                            let id = id.clone();
                            move |_| pick_click(&id)
                        })
                        .on_key_down({
                            let id = id.clone();
                            move |ev| {
                                let at = order.iter().position(|o| *o == id).unwrap_or(0);
                                let to = if ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowRight) {
                                    at.saturating_add(1).checked_rem(order.len()).unwrap_or(0)
                                } else if ev.is(NamedKey::ArrowUp) || ev.is(NamedKey::ArrowLeft) {
                                    at.checked_sub(1).unwrap_or(order.len().saturating_sub(1))
                                } else if ev.is(NamedKey::Space) {
                                    pick_key(&id);
                                    return true;
                                } else {
                                    return false;
                                };
                                if let Some(next) = order.get(to) {
                                    pick_key(next);
                                    if let Some((_, f)) = others.iter().find(|(k, _)| k == next) {
                                        f.focus();
                                    }
                                }
                                true
                            }
                        })
                        .child(radio_dot(c, checked2_clone(&value, &id), risky))
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(8.0)
                                        .child(text(m.label.clone()).text_size(14.0).font_weight(500))
                                        .when(m.risky, |d| d.child(risky_word(c, &tag, lit_of(&value, &id, risky)))),
                                )
                                .child(text(m.description.clone()).text_size(13.0).text_color({
                                    let lit = lit_of(&value, &id, risky);
                                    move || {
                                        if lit() {
                                            c.get().bg.opacity(0.7)
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }
                                })),
                        )
                        .when_some(m.icon, |d, g| {
                            let lit = lit_of(&value, &id, risky);
                            let on = checked2_clone(&value, &id);
                            d.child(
                                div()
                                    .aria_hidden(true)
                                    .margin_top(2.0)
                                    .icon_size(16.0)
                                    .text_color(move || {
                                        let t = c.get();
                                        if lit() {
                                            t.bg
                                        } else if on() {
                                            t.fg
                                        } else {
                                            t.fg_faint
                                        }
                                    })
                                    .child(icon(g)),
                            )
                        });
                    let ask_for = id;
                    let commit = move || {
                        if let Some(p) = pending.get_untracked() {
                            pending.set(None);
                            value.set(p);
                        }
                        handle.focus();
                    };
                    let label = m.label.clone();
                    let description = m.description.clone();
                    list.child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(row)
                            .child(show(
                                move || pending.with(|p| p.as_deref() == Some(ask_for.as_str())),
                                move || confirm(c, &label, &description, pending, handle, commit),
                            )),
                    )
                },
            )
        })
        .into_element()
    }
}

/// Whether mode `id` is the current one (tracked).
fn checked2_clone(value: &once::UseModel<String>, id: &str) -> impl Fn() -> bool + Clone + 'static {
    let (value, id) = (*value, id.to_owned());
    move || value.get().as_deref() == Some(id.as_str())
}

/// Whether mode `id` is current and risky (its row inverts).
fn lit_of(value: &once::UseModel<String>, id: &str, risky: bool) -> impl Fn() -> bool + Clone + 'static {
    let on = checked2_clone(value, id);
    move || risky && on()
}

/// The radio: a ring, filled by a 5 px inset when on (over 150 ms); on an inverted row its colours flip.
fn radio_dot(c: ChatcnHandle, on: impl Fn() -> bool + Clone + 'static, risky: bool) -> Div {
    let (on2, on3) = (on.clone(), on.clone());
    div()
        .named("approval-mode-radio")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .margin_top(2.0)
        .radius(999.0)
        .border(move || if on() { 5.0 } else { 1.0 })
        .border_color(move || {
            let t = c.get();
            match (on2(), risky) {
                (true, true) => t.bg,
                (true, false) => t.fg,
                _ => t.border_strong,
            }
        })
        .background(move || on3().then(|| if risky { c.get().fg } else { c.get().bg }))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
}

/// The risky word: a hairline box.
fn risky_word(c: ChatcnHandle, tag: &str, lit: impl Fn() -> bool + Clone + 'static) -> Div {
    let lit2 = lit.clone();
    div()
        .named("approval-mode-risky")
        .height(20.0)
        .padding_x(6.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || if lit() { c.get().bg.opacity(0.4) } else { c.get().border })
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || {
            if lit2() {
                c.get().bg.opacity(0.8)
            } else {
                c.get().fg_subtle
            }
        })
        .child(text(tag.to_owned()))
}

/// The inline question before a risky mode turns on; it drops in 4 px with a 200 ms fade.
fn confirm(
    c: ChatcnHandle,
    label: &str,
    description: &str,
    pending: Signal<Option<String>>,
    row: FocusHandle,
    commit: impl Fn() + 'static,
) -> Div {
    let yes = FocusHandle::new();
    gui::component::on_mounted(move || yes.focus());
    let cancel = move || {
        pending.set(None);
        row.focus();
    };
    div()
        .named("approval-mode-confirm")
        .role(Role::Group)
        .aria_label(format!("Turn on {label}?"))
        .margin_x(12.0)
        .margin_bottom(8.0)
        .padding(12.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg)
        .animation(drop_in())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) {
                cancel();
                true
            } else {
                false
            }
        })
        .child(text(format!("Turn on {label}?")).text_size(13.0).font_weight(500))
        .child(
            text(description.to_owned())
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::End)
                .gap(6.0)
                .child(
                    act(c, "approval-mode-cancel", Tone::Quiet, || false)
                        .child(text("Cancel"))
                        .on_click(move |_| cancel()),
                )
                .child(
                    act(c, "approval-mode-turn-on", Tone::Solid, || false)
                        .track_focus(yes)
                        .child(text("Turn on"))
                        .on_click(move |_| commit()),
                ),
        )
}

/// A drop of 4 px with a 200 ms fade (only the fade under reduced motion).
fn drop_in() -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::style::Calc::px(-4.0)))
    };
    gui::Animation::new(vec![Keyframe::new(0.0, from)], motion::DISCLOSE, motion::EASE_OUT)
}

/// A site or a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GrantKind {
    /// A website: its name is a domain, set in mono.
    #[default]
    Site,
    /// A tool: its label first, its name in mono.
    Tool,
}

/// How long a grant lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GrantScope {
    /// Allowed once.
    Once,
    /// This session.
    Session,
    /// Always allowed.
    #[default]
    Always,
}

impl GrantScope {
    /// Its words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Once => "Allowed once",
            Self::Session => "This session",
            Self::Always => "Always allowed",
        }
    }
}

/// One saved grant.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ApprovalGrant {
    /// Its id.
    pub id: String,
    /// A site or a tool.
    pub kind: GrantKind,
    /// The domain or the tool's name: `github.com`, `fill_form`.
    pub name: String,
    /// A tool's readable name: Fill forms.
    pub label: Option<String>,
    /// How long it lasts.
    pub scope: GrantScope,
    /// A note after the scope: "Granted last week in Triage flaky tests".
    pub detail: Option<String>,
    /// Its glyph; a globe for a site, a wrench for a tool by default.
    pub icon: Option<Icon>,
}

impl ApprovalGrant {
    setters!(label: Option<String>, scope: GrantScope, detail: Option<String>, icon: Option<Icon>);

    /// Grant `id` of `kind` for `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: GrantKind, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            ..Self::default()
        }
    }
}

/// What the grants list shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ApprovalGrantsProps {
    /// The grants.
    pub grants: Vec<ApprovalGrant>,
}

impl ApprovalGrantsProps {
    /// A list of `grants`.
    #[must_use]
    pub fn new(grants: Vec<ApprovalGrant>) -> Self {
        Self { grants }
    }
}

/// A grants list being built.
#[must_use]
pub struct ApprovalGrants {
    props: gui::value::Value<ApprovalGrantsProps>,
    on_revoke: Option<Callback<ApprovalGrant>>,
    on_revoke_all: Option<Callback<()>>,
}

/// The saved grants, sites then tools (a value, or a closure that reads them).
pub fn approval_grants<M>(props: impl IntoValue<ApprovalGrantsProps, M>) -> ApprovalGrants {
    ApprovalGrants {
        props: props.into_value(),
        on_revoke: None,
        on_revoke_all: None,
    }
}

impl ApprovalGrants {
    /// Hears a grant revoked, once its row has folded away: remove it from `grants`.
    pub fn on_revoke(mut self, f: impl Fn(ApprovalGrant) + 'static) -> Self {
        self.on_revoke = Some(Callback::new(f));
        self
    }

    /// Shows Revoke all.
    pub fn on_revoke_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_revoke_all = Some(Callback::new(move |()| f()));
        self
    }
}

/// How long a revoked row folds.
const FOLD: Duration = Duration::from_millis(160);

/// The grants' state behind their rows. `Copy`.
#[derive(Clone, Copy)]
struct Grants {
    data: Computed<ApprovalGrantsProps>,
    folding: Signal<Vec<String>>,
    want: Signal<Option<String>>,
    on_revoke: Signal<Option<Callback<ApprovalGrant>>>,
    scope: gui::Scope,
}

impl Grants {
    fn revoke(self, id: &str) {
        if !self.data.with_untracked(|p| p.grants.iter().any(|g| g.id == id)) {
            return;
        }
        if self.folding.with_untracked(|f| f.iter().any(|k| k == id)) {
            return;
        }
        // Focus goes to the next Revoke, else the one before.
        let order: Vec<String> = self.data.with_untracked(|p| {
            let mut v: Vec<&ApprovalGrant> = p.grants.iter().filter(|g| g.kind == GrantKind::Site).collect();
            v.extend(p.grants.iter().filter(|g| g.kind == GrantKind::Tool));
            v.into_iter().map(|g| g.id.clone()).collect()
        });
        let at = order.iter().position(|k| k == id).unwrap_or(0);
        let next = order
            .get(at.saturating_add(1))
            .or_else(|| at.checked_sub(1).and_then(|p| order.get(p)));
        self.want.set(next.cloned());
        // Revoked once: the row stays folded, and is not revoked again, until the app drops the grant.
        self.folding.update(|f| f.push(id.to_owned()));
        let key = id.to_owned();
        let done = move || {
            // A grant withdrawn while its row folded is not revoked; one changed is revoked as it is now.
            let Some(now) = self
                .data
                .with_untracked(|p| p.grants.iter().find(|g| g.id == key).cloned())
            else {
                return;
            };
            if let Some(f) = self.on_revoke.get_untracked() {
                let _ = f.call(now);
            }
        };
        if motion::reduced() || !self.scope.is_alive() {
            done();
        } else {
            let _ = self.scope.run(|| clock::after(FOLD, done));
        }
    }
}

impl IntoElement for ApprovalGrants {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_revoke,
            on_revoke_all,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let g = Grants {
                data,
                folding: Signal::new(Vec::new()),
                want: Signal::new(None),
                on_revoke: Signal::new(on_revoke),
                scope: gui::Scope::new(),
            };
            // A revoked id is forgotten only once the app drops its grant.
            let _forget = gui::watch(
                move || data.with(|p| p.grants.iter().map(|x| x.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    if g.folding.with_untracked(|f| f.iter().any(|k| !ids.contains(k))) {
                        g.folding.update(|f| f.retain(|k| ids.contains(k)));
                    }
                },
            );
            let all = on_revoke_all;
            let group = move |kind: GrantKind, title: &'static str, first: bool| {
                let all = all.clone();
                let items =
                    move || data.with(|p| p.grants.iter().filter(|x| x.kind == kind).cloned().collect::<Vec<_>>());
                let count = move || data.with(|p| p.grants.iter().filter(|x| x.kind == kind).count());
                show(
                    move || count() > 0,
                    move || {
                        let all = all.clone();
                        div()
                            .named("approval-grants-group")
                            .role(Role::Group)
                            .aria_label(title)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .height(28.0)
                                    .padding_x(4.0)
                                    .child(
                                        text_bound(move || format!("{title}  {}", count()))
                                            .role(Role::Heading)
                                            .text_size(12.0)
                                            .font_weight(500)
                                            .text_color(move || c.get().fg_subtle),
                                    )
                                    .child(div().flex_grow(1.0))
                                    .when(first && all.is_some(), |d| {
                                        let all = all.clone();
                                        d.child(
                                            act(c, "approval-grants-revoke-all", Tone::Quiet, || false)
                                                .height(24.0)
                                                .text_size(12.0)
                                                .child(text("Revoke all"))
                                                .on_click(move |_| {
                                                    if let Some(f) = &all {
                                                        let _ = f.call(());
                                                    }
                                                }),
                                        )
                                    }),
                            )
                            .child(each(
                                items,
                                |x: &ApprovalGrant| x.id.clone(),
                                move |row| once::component(move || grant_row(c, g, row)).into_element(),
                            ))
                    },
                )
            };
            let empty = move || data.with(|p| p.grants.is_empty());
            div()
                .named("approval-grants")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .text_color(move || c.get().fg)
                .child(show(empty, move || {
                    div()
                        .named("approval-grants-empty")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .padding_x(4.0)
                        .max_width(400.0)
                        .child(text("No saved permissions").text_size(14.0).font_weight(500))
                        .child(
                            text(
                                "When you choose Always allow, the site or tool shows up here so you can take it back.",
                            )
                            .text_size(13.0)
                            .line_height(LineHeight::Px(20.0))
                            .text_color(move || c.get().fg_muted),
                        )
                }))
                .child(group(GrantKind::Site, "Sites", true))
                .child(group(GrantKind::Tool, "Tools", false))
        })
        .into_element()
    }
}

/// One grant: glyph, name, scope and note; Revoke. It folds away when revoked.
fn grant_row(c: ChatcnHandle, g: Grants, row: gui::component::Row<ApprovalGrant, String>) -> Div {
    let id = row.key();
    let key = Signal::new(id);
    let grant = move || row.with_item(Clone::clone);
    let folding = move || key.with_untracked(|k| g.folding.with(|f| f.contains(k)));
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| g.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            g.want.set(None);
        }
    });
    let mono = move || c.mono();
    let (f2, f3) = (folding, folding);
    div()
        .named("approval-grant")
        .role(Role::ListItem)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(4.0)
        .min_height(move || if f2() && !motion::reduced() { 0.0 } else { 44.0 })
        .max_height(move || {
            if f3() && !motion::reduced() {
                Length::Px(0.0)
            } else {
                Length::Auto
            }
        })
        .overflow(Overflow::Hidden)
        .opacity(move || if folding() { 0.0 } else { 1.0 })
        .inert(folding)
        .transition(Properties::OPACITY)
        .duration_ms(160.0)
        .ease(motion::EASE_OUT)
        .child(
            div()
                .aria_hidden(true)
                .align_self(Align::Start)
                .margin_top(4.0)
                .icon_size(14.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::component::dynamic_view(
                    move || {
                        let x = grant();
                        x.icon.unwrap_or(match x.kind {
                            GrantKind::Site => Icon::Globe,
                            GrantKind::Tool => crate::icons::wrench(),
                        })
                    },
                    |i: &Icon| icon(*i),
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(show(
                            move || grant().label.is_some(),
                            move || {
                                text_bound(move || grant().label.unwrap_or_default())
                                    .text_size(14.0)
                                    .font_weight(500)
                                    .nowrap(true)
                            },
                        ))
                        .child(
                            text_bound(move || grant().name)
                                .named("approval-grant-name")
                                .font_family(mono)
                                .text_size(move || if grant().kind == GrantKind::Site { 14.0 } else { 12.0 })
                                .text_color(move || {
                                    if grant().kind == GrantKind::Site {
                                        c.get().fg
                                    } else {
                                        c.get().fg_subtle
                                    }
                                })
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .text_size(12.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || grant().scope.label().to_owned())
                                .named("approval-grant-scope")
                                .font_weight(move || if grant().scope == GrantScope::Always { 500 } else { 400 })
                                .text_color(move || {
                                    if grant().scope == GrantScope::Always {
                                        c.get().fg
                                    } else {
                                        c.get().fg_subtle
                                    }
                                })
                                .nowrap(true),
                        )
                        .child(show(
                            move || grant().detail.is_some(),
                            move || {
                                text_bound(move || format!(" \u{b7} {}", grant().detail.unwrap_or_default()))
                                    .nowrap(true)
                                    .truncate(true)
                                    .min_width(0.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                ),
        )
        .child(
            act(c, "approval-grant-revoke", Tone::Quiet, || false)
                .track_focus(focus)
                .height(24.0)
                .text_size(12.0)
                .aria_label(move || Some(format!("Revoke {}", grant().name)))
                .child(text("Revoke"))
                .on_click(move |_| key.with_untracked(|k| g.revoke(k))),
        )
}

/// The actions blocked in every mode, by default.
#[must_use]
pub fn default_hard_blocks() -> Vec<String> {
    [
        "Purchases and payments",
        "Creating accounts",
        "Deleting data permanently",
        "Changing passwords and security settings",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// What stays blocked in every mode: a lock, one sentence and the list in two columns. `items` defaults to
/// [`default_hard_blocks`] when empty.
#[must_use]
pub fn approval_hard_blocks(items: Vec<String>) -> Div {
    let c = use_chatcn();
    let items = if items.is_empty() { default_hard_blocks() } else { items };
    let list = items.into_iter().fold(
        div()
            .role(Role::List)
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .column_gap(16.0)
            .row_gap(6.0)
            .padding_top(6.0),
        move |l, item| {
            l.child(
                div()
                    .named("approval-hard-block")
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(4.0)
                            .radius(999.0)
                            .background(move || c.get().fg_faint),
                    )
                    .child(text(item)),
            )
        },
    );
    div()
        .named("approval-hard-blocks")
        .role(Role::Note)
        .aria_label("Always blocked")
        .display(Display::Flex)
        .gap(12.0)
        .padding(16.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .text_color(move || c.get().fg)
        .child(lock(c))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .flex_grow(1.0)
                .child(text("Always blocked").text_size(14.0).font_weight(500))
                .child(
                    text("These stay blocked in every mode. The agent stops and hands them to you.")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(list),
        )
}

fn lock(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .icon_size(16.0)
        .margin_top(2.0)
        .text_color(move || c.get().fg_muted)
        .child(icon(glyphs::lock()))
}

/// The moment a run reaches a blocked action.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct HardBlockNoticeProps {
    /// What the agent was about to do: Place order.
    pub action: String,
    /// Where, set in mono.
    pub target: Option<String>,
    /// The sentence under it; a default says it is blocked in every mode.
    pub description: Option<String>,
    /// Shows Take over.
    pub on_take_over: Option<Callback<()>>,
}

impl HardBlockNoticeProps {
    setters!(target: Option<String>, description: Option<String>);

    /// The agent reached `action`.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            ..Self::default()
        }
    }

    /// Shows Take over, which calls `f`.
    #[must_use]
    pub fn on_take_over(mut self, f: impl Fn() + 'static) -> Self {
        self.on_take_over = Some(Callback::new(move |()| f()));
        self
    }
}

/// A calm inline notice for a blocked action: a lock, one line and Take over. It reads as a handoff, never red.
#[must_use]
pub fn hard_block_notice(props: HardBlockNoticeProps) -> Div {
    let c = use_chatcn();
    let HardBlockNoticeProps {
        action,
        target,
        description,
        on_take_over,
    } = props;
    let line = description.unwrap_or_else(|| {
        "Blocked in every approval mode. Finish this step yourself and the agent will carry on.".to_owned()
    });
    div()
        .named("hard-block-notice")
        .role(Role::Note)
        .aria_label(format!("{action} is blocked"))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding(12.0)
        .padding_left(16.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .text_color(move || c.get().fg)
        .child(div().align_self(Align::Start).child(lock(c)))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(text(action).text_size(14.0).font_weight(500).nowrap(true))
                        .when_some(target, |d, t| {
                            d.child(
                                text(t)
                                    .named("hard-block-target")
                                    .text_size(12.0)
                                    .font_family(move || c.mono())
                                    .nowrap(true)
                                    .truncate(true)
                                    .min_width(0.0)
                                    .text_color(move || c.get().fg_subtle),
                            )
                        }),
                )
                .child(text(line).text_size(13.0).text_color(move || c.get().fg_muted)),
        )
        .when_some(on_take_over, |d, f| {
            d.child(
                act(c, "hard-block-take-over", Tone::Outline, || false)
                    .child(icon(crate::icons::hand()))
                    .child(text("Take over"))
                    .on_click(move |_| {
                        let _ = f.call(());
                    }),
            )
        })
}
