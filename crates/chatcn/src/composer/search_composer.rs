//! Search composer: a search field with its scope inside it (web, academic, social or files) as a menu button at
//! its start, switchable from the keyboard, and recency at its end for the scopes that have it. The scope sets the
//! placeholder, the field's name and the line under the field.
//!
//! Keys: Alt/Option with 1 to 9 switches scope without leaving the text (said politely); `@academic ` or `@papers `
//! typed at the start turns into the scope; Enter searches and Shift+Enter adds a line; Escape stops a running
//! search. Picking a scope in the menu returns focus to the field. Built on [`prompt_input`] in its one-row form:
//! IME-safe Enter, paste, Stop in the send footprint.

use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::{
    Callback, Div, Element, Icon, Key, KeyEvent, Live, Model, Role, Signal, TextField, div, icon, text, text_bound,
};
use shadcn::dropdown_menu_radio_group;

use super::prompt_input::{
    PromptEditor, PromptInputHandle, PromptInputProps, PromptInputVariant, prompt_input, prompt_input_submit,
};
use crate::primitives::menu::{menu, menu_content, menu_radio_item, menu_shortcut, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A scope to search in.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchScope {
    /// Its id (`academic`).
    pub id: String,
    /// Its name (`Academic`).
    pub label: String,
    /// Its glyph.
    pub icon: Icon,
    /// The field's placeholder in this scope.
    pub placeholder: String,
    /// The line under the field.
    pub description: String,
    /// Whether recency applies.
    pub recency: bool,
    /// Other words that turn into it after `@` (`papers`).
    pub aliases: Vec<String>,
}

impl SearchScope {
    /// A scope `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Icon) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon,
            placeholder: String::new(),
            description: String::new(),
            recency: true,
            aliases: Vec::new(),
        }
    }

    setters!(placeholder: String, description: String, recency: bool, aliases: Vec<String>);

    fn answers(&self, word: &str) -> bool {
        let w = word.to_lowercase();
        self.id.to_lowercase() == w
            || self.label.to_lowercase() == w
            || self.aliases.iter().any(|a| a.to_lowercase() == w)
    }
}

/// A recency filter.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchRecency {
    /// Its id (`week`).
    pub id: String,
    /// Its name (`Past week`).
    pub label: String,
    /// A short name for a narrow field (`Week`).
    pub short: Option<String>,
}

impl SearchRecency {
    /// A recency `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            short: None,
        }
    }
}

/// The default scopes: web, academic, social and files (files have no recency).
#[must_use]
pub fn search_scopes() -> Vec<SearchScope> {
    vec![
        SearchScope::new("web", "Web", Icon::Globe)
            .placeholder("Search the web\u{2026}".to_owned())
            .description("Pages from across the web, with sources for every claim.".to_owned()),
        SearchScope::new("academic", "Academic", super::glyphs::graduation_cap())
            .placeholder("Search papers\u{2026}".to_owned())
            .description("Peer reviewed papers and preprints, cited by DOI.".to_owned())
            .aliases(vec!["papers".to_owned(), "scholar".to_owned()]),
        SearchScope::new("social", "Social", super::glyphs::message_circle())
            .placeholder("Search posts\u{2026}".to_owned())
            .description("Public posts, threads and forum discussions.".to_owned()),
        SearchScope::new("files", "Files", Icon::Folder)
            .placeholder("Search your files\u{2026}".to_owned())
            .description("Documents and notes in this workspace only.".to_owned())
            .recency(false),
    ]
}

/// The default recencies; the first means no filter.
#[must_use]
pub fn search_recencies() -> Vec<SearchRecency> {
    vec![
        SearchRecency::new("any", "Any time"),
        SearchRecency {
            short: Some("Day".to_owned()),
            ..SearchRecency::new("day", "Past day")
        },
        SearchRecency {
            short: Some("Week".to_owned()),
            ..SearchRecency::new("week", "Past week")
        },
        SearchRecency {
            short: Some("Month".to_owned()),
            ..SearchRecency::new("month", "Past month")
        },
        SearchRecency {
            short: Some("Year".to_owned()),
            ..SearchRecency::new("year", "Past year")
        },
    ]
}

/// What a search sends.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchSubmit {
    /// The query.
    pub query: String,
    /// The scope's id.
    pub scope: String,
    /// The recency's id; none for a scope without recency.
    pub recency: Option<String>,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchComposerLabels {
    /// Before the scope in the menu button's and the field's names (`Search in`).
    pub search_in: String,
    /// The recency button's name.
    pub recency: String,
    /// Said when the scope changes from the keyboard (`Searching`).
    pub switched: String,
    /// After the shortcut range in the footnote.
    pub scope: String,
}

impl Default for SearchComposerLabels {
    fn default() -> Self {
        Self {
            search_in: "Search in".to_owned(),
            recency: "Recency".to_owned(),
            switched: "Searching".to_owned(),
            scope: "Scope".to_owned(),
        }
    }
}

/// What the search composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct SearchComposerProps {
    /// The composer: status, disabled, `on_stop` and the rest (its placeholder follows the scope).
    pub input: PromptInputProps,
    /// The scopes, in order (Alt 1 is the first).
    pub scopes: Vec<SearchScope>,
    /// The recencies; the first means no filter.
    pub recencies: Vec<SearchRecency>,
    /// Drop the scope line under the field.
    pub hide_footnote: bool,
    /// Every string.
    pub labels: SearchComposerLabels,
    /// Called with the query, scope and recency.
    pub on_submit: Option<Callback<SearchSubmit>>,
}

impl Default for SearchComposerProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default(),
            scopes: search_scopes(),
            recencies: search_recencies(),
            hide_footnote: false,
            labels: SearchComposerLabels::default(),
            on_submit: None,
        }
    }
}

impl SearchComposerProps {
    setters!(
        input: PromptInputProps,
        scopes: Vec<SearchScope>,
        recencies: Vec<SearchRecency>,
        hide_footnote: bool,
        labels: SearchComposerLabels,
    );

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(SearchSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }
}

/// A search composer being built.
#[must_use]
pub struct SearchComposer {
    props: SearchComposerProps,
    scope: Option<Model<String>>,
    default_scope: Option<String>,
    on_scope_change: Option<Callback<String>>,
    recency: Option<Model<String>>,
    default_recency: Option<String>,
    on_recency_change: Option<Callback<String>>,
    text: Option<Model<String>>,
    default_text: String,
}

/// A search field with its scope inside it.
pub fn search_composer(props: SearchComposerProps) -> SearchComposer {
    SearchComposer {
        props,
        scope: None,
        default_scope: None,
        on_scope_change: None,
        recency: None,
        default_recency: None,
        on_recency_change: None,
        text: None,
        default_text: String::new(),
    }
}

impl SearchComposer {
    /// The scope (an id) is the caller's, both ways.
    pub fn scope(mut self, scope: impl Into<Model<String>>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    /// The scope starts as `id`; the first scope by default.
    pub fn default_scope(mut self, id: impl Into<String>) -> Self {
        self.default_scope = Some(id.into());
        self
    }

    /// Hears the scope change.
    pub fn on_scope_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.on_scope_change = Some(f.into());
        self
    }

    /// The recency (an id) is the caller's, both ways.
    pub fn recency(mut self, recency: impl Into<Model<String>>) -> Self {
        self.recency = Some(recency.into());
        self
    }

    /// The recency starts as `id`; the first by default.
    pub fn default_recency(mut self, id: impl Into<String>) -> Self {
        self.default_recency = Some(id.into());
        self
    }

    /// Hears the recency change.
    pub fn on_recency_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.on_recency_change = Some(f.into());
        self
    }

    /// The query is the caller's, both ways.
    pub fn model(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The query starts as `text`.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = text.into();
        self
    }
}

/// A model given or made here, with its change handler.
fn model_of(given: Option<Model<String>>, first: String, on_change: Option<Callback<String>>) -> Model<String> {
    let m = given.unwrap_or_else(|| Model::local(first));
    match on_change {
        Some(f) => m.on_change(f),
        None => m,
    }
}

/// What the parts share.
#[derive(Clone)]
struct Search {
    c: ChatcnHandle,
    props: Rc<SearchComposerProps>,
    scope: Model<String>,
    recency: Model<String>,
    said: Signal<String>,
    field: TextField,
}

impl Search {
    fn current(&self) -> Option<SearchScope> {
        let id = self.scope.get();
        self.props
            .scopes
            .iter()
            .find(|s| s.id == id)
            .or_else(|| self.props.scopes.first())
            .cloned()
    }

    fn current_untracked(&self) -> Option<SearchScope> {
        gui::untracked(|| self.current())
    }

    /// Switch to `scope` from the keyboard, saying so.
    fn switch(&self, scope: &SearchScope) {
        self.scope.set(scope.id.clone());
        self.said.set(format!("{} {}", self.props.labels.switched, scope.label));
    }

    /// Alt/Option with a digit: the scope at that place.
    fn key(&self, _: &PromptInputHandle, ev: &KeyEvent) -> bool {
        if !ev.modifiers.alt || ev.modifiers.primary() {
            return false;
        }
        let Key::Character(ch) = &ev.key else {
            return false;
        };
        // Option with a digit types these on a US Mac layout.
        const MAC: [char; 9] = [
            '\u{a1}', '\u{2122}', '\u{a3}', '\u{a2}', '\u{221e}', '\u{a7}', '\u{b6}', '\u{2022}', '\u{aa}',
        ];
        let Some(c) = ch.chars().next() else {
            return false;
        };
        let digit = c
            .to_digit(10)
            .and_then(|d| usize::try_from(d).ok())
            .or_else(|| MAC.iter().position(|m| *m == c).map(|p| p.saturating_add(1)));
        let Some(scope) = digit
            .and_then(|d| d.checked_sub(1))
            .and_then(|i| self.props.scopes.get(i))
        else {
            return false;
        };
        self.switch(&scope.clone());
        true
    }
}

impl IntoElement for SearchComposer {
    fn into_element(self) -> Element {
        let Self {
            props,
            scope,
            default_scope,
            on_scope_change,
            recency,
            default_recency,
            on_recency_change,
            text,
            default_text,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let first_scope = default_scope
                .clone()
                .or_else(|| props.scopes.first().map(|s| s.id.clone()))
                .unwrap_or_default();
            let first_recency = default_recency
                .clone()
                .or_else(|| props.recencies.first().map(|r| r.id.clone()))
                .unwrap_or_default();
            let draft = text.clone().unwrap_or_else(|| Model::local(default_text.clone()));
            let field = TextField::new(draft.get_untracked());
            let s = Search {
                c,
                props: Rc::new(props.clone()),
                scope: model_of(scope.clone(), first_scope, on_scope_change.clone()),
                recency: model_of(recency.clone(), first_recency, on_recency_change.clone()),
                said: Signal::new(String::new()),
                field,
            };
            // `@word ` at the start turns into the scope.
            let token = s.clone();
            let _token = gui::watch(
                move || field.text(),
                move |t, _| {
                    let Some(rest) = t.strip_prefix('@') else {
                        return;
                    };
                    let Some((word, after)) = rest.split_once(' ') else {
                        return;
                    };
                    if let Some(found) = token.props.scopes.iter().find(|sc| sc.answers(word)).cloned() {
                        let after = after.to_owned();
                        token.switch(&found);
                        field.set_text(after);
                    }
                },
            );
            let (place_s, name_s, keys_s, submit_s, tools_s, actions_s) =
                (s.clone(), s.clone(), s.clone(), s.clone(), s.clone(), s.clone());
            let on_submit = props.on_submit.clone();
            let input = props
                .input
                .clone()
                .variant(PromptInputVariant::Minimal)
                .placeholder(move || place_s.current().map(|sc| sc.placeholder).unwrap_or_default())
                .on_submit(move |p| {
                    let sc = submit_s.current_untracked();
                    let recency = sc
                        .as_ref()
                        .filter(|sc| sc.recency)
                        .map(|_| gui::untracked(|| submit_s.recency.get()));
                    if let Some(f) = &on_submit {
                        let _ = f.call(SearchSubmit {
                            query: p.text,
                            scope: sc.map(|s| s.id).unwrap_or_default(),
                            recency,
                        });
                    }
                });
            let editor = PromptEditor::default()
                .field(field)
                .keys(move |h, ev| keys_s.key(h, ev))
                .area(move |_, area| {
                    let n = name_s.clone();
                    area.aria_label(move || {
                        Some(format!(
                            "{} {}",
                            n.props.labels.search_in,
                            n.current().map(|sc| sc.label).unwrap_or_default()
                        ))
                    })
                });
            let composer = prompt_input(input)
                .model(draft)
                .editor(editor)
                .tools(move || scope_menu(tools_s.clone()))
                .actions(move || {
                    let a = actions_s.clone();
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(gui::component::show(
                            {
                                let a = a.clone();
                                move || a.current().is_some_and(|sc| sc.recency)
                            },
                            move || recency_menu(a.clone()),
                        ))
                        .child(prompt_input_submit())
                });
            let said = s.said;
            div()
                .named("search-composer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .width(pct(100.0))
                .child(
                    div()
                        .named("search-composer-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(said.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(composer)
                .when(!props.hide_footnote, |d| d.child(footnote(s.clone())))
        })
        .into_element()
    }
}

/// The scope's menu button and its radio items, with their shortcuts.
fn scope_menu(s: Search) -> Element {
    let c = s.c;
    let (name_s, glyph_s, label_s) = (s.clone(), s.clone(), s.clone());
    let i = Interaction::new();
    let trigger = div()
        .named("search-composer-scope")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || {
            Some(format!(
                "{}: {}",
                name_s.props.labels.search_in,
                name_s.current().map(|sc| sc.label).unwrap_or_default()
            ))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(32.0)
        .padding_x(10.0)
        .radius(16.0)
        .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .icon_size(14.0)
        .text_size(13.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .child(gui::component::dynamic_view(
            move || glyph_s.current().map_or(Icon::Globe, |sc| sc.icon),
            |g| div().text_color(move || use_chatcn().get().fg_muted).child(icon(*g)),
        ))
        .child(text_bound(move || {
            label_s.current().map(|sc| sc.label).unwrap_or_default()
        }))
        .child(
            div()
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::ChevronDown)),
        );
    let items: Vec<_> = s
        .props
        .scopes
        .iter()
        .enumerate()
        .map(|(n, sc)| {
            menu_radio_item(&sc.label, &sc.id, false)
                .child(icon(sc.icon))
                .child(sc.label.clone())
                .child(menu_shortcut(&format!("\u{2325}{}", n.saturating_add(1))))
        })
        .collect();
    let field = s.field;
    menu()
        .child(menu_trigger(trigger))
        .child(
            menu_content().child(
                dropdown_menu_radio_group()
                    .model(s.scope)
                    .on_change(move |_: String| field.focus.focus())
                    .children(items),
            ),
        )
        .into_element()
}

/// The recency's menu button.
fn recency_menu(s: Search) -> Element {
    let c = s.c;
    let (label_s, name_s) = (s.clone(), s.clone());
    let words = move || {
        let id = label_s.recency.get();
        label_s
            .props
            .recencies
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.label.clone())
            .unwrap_or_default()
    };
    let first = s.props.recencies.first().map(|r| r.id.clone());
    let filtered = {
        let s = s.clone();
        move || Some(s.recency.get()) != first
    };
    let i = Interaction::new();
    let w2 = words.clone();
    let trigger = div()
        .named("search-composer-recency")
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(move || Some(format!("{}: {}", name_s.props.labels.recency, w2())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(32.0)
        .padding_x(8.0)
        .radius(16.0)
        .icon_size(14.0)
        .text_size(13.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_color(move || if filtered() { c.get().fg } else { c.get().fg_muted })
        .child(icon(Icon::Clock))
        .child(text_bound(words));
    let items: Vec<_> = s
        .props
        .recencies
        .iter()
        .map(|r| menu_radio_item(&r.label, &r.id, false).child(r.label.clone()))
        .collect();
    let field = s.field;
    menu()
        .child(menu_trigger(trigger))
        .child(
            menu_content().child(
                dropdown_menu_radio_group()
                    .model(s.recency)
                    .on_change(move |_: String| field.focus.focus())
                    .children(items),
            ),
        )
        .into_element()
}

/// The scope's line under the field and the shortcut range.
fn footnote(s: Search) -> Div {
    let c = s.c;
    let n = s.props.scopes.len();
    let d = s.clone();
    let kbd = move |k: String| {
        div()
            .padding_x(4.0)
            .radius(4.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().fill)
            .child(text(k))
    };
    div()
        .named("search-composer-footnote")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(10.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(
            text_bound(move || d.current().map(|sc| sc.description).unwrap_or_default())
                .named("search-composer-description")
                .flex_grow(1.0)
                .min_width(0.0)
                .truncate(true)
                .nowrap(true),
        )
        .when(n > 1, |d| {
            d.child(
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(kbd("\u{2325}1".to_owned()))
                    .child(text("to"))
                    .child(kbd(format!("\u{2325}{}", n.min(9))))
                    .child(text(s.props.labels.scope.clone())),
            )
        })
}
