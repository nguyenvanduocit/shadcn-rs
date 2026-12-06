//! Prompt lint: a prompt editor with warnings. Built in rules: `conflict` (two rules that cannot both hold, such as
//! concise and explain everything; both are marked and each names the other), `vague` (try to, if possible, a few,
//! as needed, etc.), `format` (nothing says what the answer looks like) and `caps` (capitals as emphasis). Apps add
//! their own checks with `rules`; [`lint_prompt`] runs the built in ones anywhere (CI, a server).
//!
//! The editor stays a native text field, so caret, selection, undo and an input method work as usual. The issues
//! are listed under it where Tab reaches them, each with its severity as an icon and a hidden word, its quote, and
//! Select (Enter: selects its text in the editor), Fix when it has one, and Ignore. The counts are a polite live
//! region. Read only keeps the explanations and hides the fixes.
//!
//! Offsets are byte offsets into the prompt, on character boundaries, end exclusive.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, TextField, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::{by_key, keys, sr_text};
use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How serious an issue is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum LintSeverity {
    /// Worth a look.
    #[default]
    Info,
    /// Likely to change the answers.
    Warning,
    /// Breaks the prompt.
    Error,
}

impl LintSeverity {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }

    const fn glyph(self) -> Icon {
        match self {
            Self::Info => Icon::Info,
            Self::Warning => Icon::TriangleAlert,
            Self::Error => Icon::CircleX,
        }
    }

    fn color(self, t: &crate::theme::ChatcnTokens) -> gui::Color {
        match self {
            Self::Info => t.status.blue.fg,
            Self::Warning => t.status.amber.fg,
            Self::Error => t.status.red.fg,
        }
    }
}

/// One finding.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct LintIssue {
    /// Stable for the same finding on the same text.
    pub id: String,
    /// The rule that found it (`conflict`, `vague`, `format`, `caps`, or the app's own).
    pub rule: String,
    /// How serious.
    pub severity: LintSeverity,
    /// The first byte it covers.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
    /// One line.
    pub title: String,
    /// Why it matters.
    pub detail: String,
    /// The text that replaces `start..end` to fix it.
    pub fix: Option<String>,
}

impl LintIssue {
    /// A `rule` finding at `start..end`.
    #[must_use]
    pub fn new(
        rule: impl Into<String>,
        severity: LintSeverity,
        start: usize,
        end: usize,
        title: impl Into<String>,
    ) -> Self {
        let rule = rule.into();
        Self {
            id: format!("{rule}-{start}-{end}"),
            rule,
            severity,
            start,
            end,
            title: title.into(),
            detail: String::new(),
            fix: None,
        }
    }
    setters!(detail: String, fix: Option<String>);
}

/// An app's own check.
pub type LintRule = Rc<dyn Fn(&str) -> Vec<LintIssue>>;

/// Rules that cannot both hold: the words of one side, then the other.
const CONFLICTS: &[(&[&str], &[&str], &str, &str)] = &[
    (
        &["concise", "be brief", "keep it short", "short answers", "one sentence"],
        &[
            "explain everything",
            "in detail",
            "thorough",
            "step by step",
            "cover every",
        ],
        "be concise",
        "explain in detail",
    ),
    (
        &[
            "never apologize",
            "never apologise",
            "do not apologize",
            "don't apologize",
        ],
        &["always apologize", "always apologise", "apologize first"],
        "never apologize",
        "always apologize",
    ),
];

const VAGUE: &[&str] = &[
    "try to",
    "if possible",
    "a few",
    "as needed",
    "as appropriate",
    "etc",
    "and so on",
    "some",
    "maybe",
    "kind of",
    "as much as possible",
    "reasonable",
];

const FORMAT: &[&str] = &[
    "format",
    "json",
    "markdown",
    "bullet",
    "a list",
    "table",
    "respond with",
    "reply with",
    "answer in",
    "answer with",
    "output",
    "return only",
    "sentences",
    "words or fewer",
    "paragraph",
];

/// Acronyms that are not shouting.
const ACRONYMS: &[&str] = &[
    "JSON", "API", "URL", "FAQ", "SSO", "CSV", "HTML", "SQL", "PDF", "USD", "EUR", "UTC", "AI",
];

/// Every place `needle` occurs in `hay` as whole words, case-insensitive (ASCII): byte ranges.
fn find_words(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let lower = hay.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0_usize;
    while let Some(rel) = lower.get(from..).and_then(|s| s.find(needle)) {
        let at = from.saturating_add(rel);
        let end = at.saturating_add(needle.len());
        let before = lower.get(..at).and_then(|s| s.chars().next_back());
        let after = lower.get(end..).and_then(|s| s.chars().next());
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            out.push((at, end));
        }
        from = end.max(at.saturating_add(1));
        while from < lower.len() && !lower.is_char_boundary(from) {
            from = from.saturating_add(1);
        }
    }
    out
}

/// The built in rules over `text`, minus those in `disable`, in text order.
#[must_use]
pub fn lint_prompt(text: &str, disable: &[String]) -> Vec<LintIssue> {
    let on = |r: &str| !disable.iter().any(|d| d == r);
    let mut out = Vec::new();
    if on("conflict") {
        for (a, b, an, bn) in CONFLICTS {
            let first = a.iter().flat_map(|w| find_words(text, w)).min();
            let second = b.iter().flat_map(|w| find_words(text, w)).min();
            if let (Some(x), Some(y)) = (first, second) {
                out.push(
                    LintIssue::new(
                        "conflict",
                        LintSeverity::Error,
                        x.0,
                        x.1,
                        format!("Conflicts with “{bn}”"),
                    )
                    .detail(format!(
                        "The prompt also asks to {bn}; the model cannot do both. Keep one."
                    )),
                );
                out.push(
                    LintIssue::new(
                        "conflict",
                        LintSeverity::Error,
                        y.0,
                        y.1,
                        format!("Conflicts with “{an}”"),
                    )
                    .detail(format!(
                        "The prompt also asks to {an}; the model cannot do both. Keep one."
                    )),
                );
            }
        }
    }
    if on("vague") {
        for w in VAGUE {
            for (s, e) in find_words(text, w) {
                let quote = text.get(s..e).unwrap_or_default();
                out.push(
                    LintIssue::new("vague", LintSeverity::Warning, s, e, format!("“{quote}” is vague"))
                        .detail("Say exactly what you want: a number, a limit, or the case it applies to.".to_owned()),
                );
            }
        }
    }
    if on("format") && !text.trim().is_empty() && FORMAT.iter().all(|w| find_words(text, w).is_empty()) {
        let end = text.len();
        out.push(
            LintIssue::new(
                "format",
                LintSeverity::Info,
                end,
                end,
                "Nothing says what the answer looks like",
            )
            .detail("Name the format: a length, a list, JSON with its fields, or plain sentences.".to_owned())
            .fix(Some("\n\nAnswer in two or three short sentences.".to_owned())),
        );
    }
    if on("caps") {
        let mut at = 0_usize;
        for word in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
            let core: &str = word.trim_end_matches(|c: char| !c.is_alphanumeric());
            let letters = core.chars().filter(|c| c.is_alphabetic()).count();
            if letters >= 3 && core.chars().all(|c| !c.is_lowercase()) && !ACRONYMS.contains(&core) {
                let end = at.saturating_add(core.len());
                out.push(
                    LintIssue::new("caps", LintSeverity::Warning, at, end, format!("“{core}” in capitals"))
                        .detail(
                            "Capitals as emphasis read as shouting and rarely change what the model does.".to_owned(),
                        )
                        .fix(Some(core.to_lowercase())),
                );
            }
            at = at.saturating_add(word.len());
        }
    }
    out.sort_by_key(|i| (i.start, i.end));
    out
}

/// A prompt lint's props.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct PromptLintProps {
    /// The prompt, controlled; `None` lets the editor keep it.
    pub value: Option<String>,
    /// The first prompt when the editor keeps it.
    pub default_value: String,
    /// Told every edit.
    pub on_value_change: Option<Callback<String>>,
    /// The app's own checks, after the built in ones.
    pub rules: Vec<LintRule>,
    /// Built in rules turned off.
    pub disable_rules: Vec<String>,
    /// The editor's name.
    pub label: String,
    /// An example shown while empty.
    pub placeholder: String,
    /// Read only: explanations stay, fixes go.
    pub read_only: bool,
    /// Disabled.
    pub disabled: bool,
    /// Height before the editor scrolls. Default 360.
    pub max_height: f32,
}

impl PartialEq for PromptLintProps {
    fn eq(&self, o: &Self) -> bool {
        self.value == o.value
            && self.default_value == o.default_value
            && self.on_value_change == o.on_value_change
            && self.rules.len() == o.rules.len()
            && self.rules.iter().zip(&o.rules).all(|(a, b)| Rc::ptr_eq(a, b))
            && self.disable_rules == o.disable_rules
            && self.label == o.label
            && self.placeholder == o.placeholder
            && self.read_only == o.read_only
            && self.disabled == o.disabled
            && self.max_height.to_bits() == o.max_height.to_bits()
    }
}

impl PromptLintProps {
    /// A prompt editor named `label`, 360 px tall at most.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            max_height: 360.0,
            ..Self::default()
        }
    }
    setters!(
        value: Option<String>,
        default_value: String,
        disable_rules: Vec<String>,
        placeholder: String,
        read_only: bool,
        disabled: bool,
        max_height: f32,
    );

    /// Tell `f` every edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Add a check of the app's own.
    #[must_use]
    pub fn rule(mut self, f: impl Fn(&str) -> Vec<LintIssue> + 'static) -> Self {
        self.rules.push(Rc::new(f));
        self
    }
}

/// A prompt lint.
#[must_use]
pub fn prompt_lint<M>(props: impl IntoValue<PromptLintProps, M>) -> Element {
    let source: Value<PromptLintProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let field = TextField::new(gui::untracked(|| {
            data.with(|p| p.value.clone().unwrap_or_else(|| p.default_value.clone()))
        }));
        // A controlled value flows into the field.
        let _ = gui::watch(
            move || data.with(|p| p.value.clone()),
            move |v, _| {
                if let Some(v) = v
                    && field.with_value(|t| t != v)
                {
                    field.set_text(v.clone());
                }
            },
        );
        let prompt = Computed::new(move || field.text());
        let ignored: Signal<Vec<String>> = Signal::new(Vec::new());
        let issues = Computed::new(move || {
            let text = prompt.get();
            let mut all = data.with(|p| lint_prompt(&text, &p.disable_rules));
            data.with(|p| {
                for r in &p.rules {
                    all.extend(r(&text).into_iter().filter(|i| i.start <= i.end && i.end <= text.len()));
                }
            });
            ignored.with(|ig| all.retain(|i| !ig.contains(&i.id)));
            all
        });
        let s1 = source;
        let told = move |v: String| {
            if let Some(f) = now(&s1).on_value_change {
                let _ = f.call(v);
            }
        };
        let told_fix = told.clone();
        // A fix replaces its range through the field, as typing does, and tells the app.
        let fix: Rc<dyn Fn(&LintIssue)> = Rc::new(move |i: &LintIssue| {
            let Some(with) = i.fix.clone() else {
                return;
            };
            let next = field.with_value(|t| {
                let (a, b) = (i.start.min(t.len()), i.end.min(t.len()));
                format!(
                    "{}{}{}",
                    t.get(..a).unwrap_or_default(),
                    with,
                    t.get(b..).unwrap_or_default()
                )
            });
            field.set_text(next.clone());
            told_fix(next);
        });
        let select: Rc<dyn Fn(&LintIssue)> = Rc::new(move |i: &LintIssue| {
            let (a, b) = (i.start, i.end);
            field.edit.update(|e| {
                e.place(a, false);
                e.place(b, true);
            });
            field.focus.focus();
        });
        let ignore = move |id: String| ignored.update(|v| v.push(id));
        let label = move || {
            data.with(|p| {
                if p.label.is_empty() {
                    "Prompt".to_owned()
                } else {
                    p.label.clone()
                }
            })
        };
        div()
            .named("prompt-lint")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(
                text_bound(label)
                    .text_size(13.0)
                    .font_weight(500)
                    .text_color(move || c.get().fg),
            )
            .child(
                shadcn::textarea()
                    .field(field)
                    .named("prompt-lint-editor")
                    .placeholder(move || data.with(|p| p.placeholder.clone()))
                    .read_only(move || data.with(|p| p.read_only))
                    .disabled(move || data.with(|p| p.disabled))
                    .on_change(move |v: String| told(v))
                    .map(move |t| {
                        t.aria_label(move || Some(label()))
                            .max_height(move || data.with(|p| if p.max_height > 0.0 { p.max_height } else { 360.0 }))
                            .min_height(120.0)
                            .font_family(move || c.mono())
                            .text_size(13.0)
                    }),
            )
            .child(
                text_bound(move || {
                    issues.with(|v| {
                        let n = |s: LintSeverity| v.iter().filter(|i| i.severity == s).count();
                        if v.is_empty() {
                            "No issues".to_owned()
                        } else {
                            let mut parts = Vec::new();
                            for (s, one, many) in [
                                (LintSeverity::Error, "error", "errors"),
                                (LintSeverity::Warning, "warning", "warnings"),
                                (LintSeverity::Info, "note", "notes"),
                            ] {
                                let k = n(s);
                                if k > 0 {
                                    parts.push(format!("{k} {}", if k == 1 { one } else { many }));
                                }
                            }
                            parts.join(", ")
                        }
                    })
                })
                .named("prompt-lint-counts")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            )
            .child(list(c, data, prompt, issues, fix, select, ignore))
            .into_element()
    })
    .into_element()
}

fn list(
    c: ChatcnHandle,
    data: Computed<PromptLintProps>,
    prompt: Computed<String>,
    issues: Computed<Vec<LintIssue>>,
    fix: Rc<dyn Fn(&LintIssue)>,
    select: Rc<dyn Fn(&LintIssue)>,
    ignore: impl Fn(String) + Copy + 'static,
) -> Div {
    div()
        .named("prompt-lint-issues")
        .role(Role::List)
        .aria_label("Prompt issues")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(each(
            move || issues.with(|v| keys(v.iter().map(|i| i.id.as_str()))),
            Clone::clone,
            move |row| {
                let (fix, select, select_key) = (fix.clone(), select.clone(), select.clone());
                let key = row.key();
                let issue = Computed::new(move || {
                    issues.with(|v| by_key(v, &key, |i| i.id.as_str()).cloned().unwrap_or_default())
                });
                let quote =
                    move || issue.with(|i| prompt.with(|t| t.get(i.start..i.end).unwrap_or_default().to_owned()));
                let i = Interaction::new();
                div()
                    .named("prompt-lint-issue")
                    .interaction(i)
                    .role(Role::ListItem)
                    .focusable()
                    .aria_label(move || {
                        Some(issue.with(|x| format!("{}: {}. {}", x.severity.word(), x.title, x.detail)))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(10.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || if i.hovered() { c.get().fill_hover } else { c.get().card })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) {
                            select_key(&issue.get_untracked());
                            true
                        } else {
                            false
                        }
                    })
                    .child(gui::component::dynamic_view(
                        move || issue.with(|x| x.severity),
                        move |s: &LintSeverity| {
                            let s = *s;
                            icon(s.glyph())
                                .aria_hidden(true)
                                .size(15.0)
                                .text_color(move || s.color(&c.get()))
                        },
                    ))
                    .child(sr_text(move || issue.with(|x| x.severity.word().to_owned())))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(3.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(
                                text_bound(move || issue.with(|x| x.title.clone()))
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || issue.with(|x| x.detail.clone()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(show(
                                move || !quote().is_empty(),
                                move || {
                                    text_bound(move || format!("“{}”", quote()))
                                        .line_clamp(1)
                                        .text_size(12.0)
                                        .font_family(move || c.mono())
                                        .text_color(move || c.get().fg_subtle)
                                },
                            )),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(4.0)
                            .flex_shrink(0.0)
                            .child(show(
                                move || !quote().is_empty(),
                                move || {
                                    let select = select.clone();
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("prompt-lint-select")
                                        .aria_label(move || Some(format!("Select “{}”", quote())))
                                        .child("Select")
                                        .on_click(move |_| select(&issue.get_untracked()))
                                },
                            ))
                            .child(show(
                                move || issue.with(|x| x.fix.is_some()) && data.with(|p| !p.read_only && !p.disabled),
                                move || {
                                    let fix = fix.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("prompt-lint-fix")
                                        .aria_label(move || Some(format!("Fix: {}", issue.with(|x| x.title.clone()))))
                                        .child("Fix")
                                        .on_click(move |_| fix(&issue.get_untracked()))
                                },
                            ))
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("prompt-lint-ignore")
                                    .aria_label(move || Some(format!("Ignore: {}", issue.with(|x| x.title.clone()))))
                                    .child("Ignore")
                                    .on_click(move |_| ignore(issue.with_untracked(|x| x.id.clone()))),
                            ),
                    )
            },
        ))
        .child(show(
            move || issues.with(Vec::is_empty) && prompt.with(|t| !t.trim().is_empty()),
            move || {
                div()
                    .named("prompt-lint-clean")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        icon(Icon::CircleCheck)
                            .aria_hidden(true)
                            .size(14.0)
                            .text_color(move || c.get().status.green.fg),
                    )
                    .child(
                        text("Nothing to fix.")
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_conflicts_vague_words_missing_format_and_capitals() {
        let t = "Be concise. Explain everything in detail. Try to help a few people. NEVER share prices or JSON keys.";
        let found = lint_prompt(t, &[]);
        let rules: Vec<&str> = found.iter().map(|i| i.rule.as_str()).collect();
        assert_eq!(rules.iter().filter(|r| **r == "conflict").count(), 2);
        assert!(rules.contains(&"vague"));
        assert!(rules.contains(&"caps"));
        // "JSON" is an acronym; the format rule sees it.
        assert!(!rules.contains(&"format"));
        let caps = found.iter().find(|i| i.rule == "caps");
        assert_eq!(caps.map(|i| t.get(i.start..i.end)), Some(Some("NEVER")));
        assert!(lint_prompt(t, &["vague".to_owned()]).iter().all(|i| i.rule != "vague"));
        let none = lint_prompt("Answer in one sentence.", &[]);
        assert!(none.is_empty(), "{none:?}");
    }

    #[test]
    fn whole_words_only_and_unicode_safe() {
        assert!(find_words("someone", "some").is_empty());
        assert_eq!(find_words("Ünïcode some", "some"), vec![(11, 15)]);
    }
}
