//! Command (`ui/command`): a search box over a list of items, filtered as
//! you type, highlighted by the pointer and the arrow keys, picked with a
//! click or Enter. Combobox's list is a command list too.
//!
//! The behaviour is `primitives::command`'s (the filter, the highlight, the
//! keys, the pick, what assistive technology is told); this module draws it.
//! The list is data ([`CommandSection`]s of [`CommandItem`]s) laid out on a
//! virtual list (ADR-0014): only the rows in view and a margin around them
//! are built, so a palette of a million items opens and filters as one of
//! ten does.
//!
//! The parts nest as in Vue: [`command`](fn@crate::command) keeps the search (its own, or the
//! caller's, `search`) and the highlight (and the value picked last,
//! `model`); its [`command_input`] and [`command_list`] read them.

use std::rc::Rc;
use std::sync::Arc;

use gui::component::once;
use gui::list::{ListRow, virtual_each_in};
use gui::prelude::*;
use gui::{Bind, Callback, Div, Element, Icon, Model, Signal, Text, TextField, div, icon, provide, text, text_input};

use primitives::command::{Command, CommandList as ListModel, Flat, Row, options_of};
pub use primitives::command::{CommandItem, CommandSection};

use crate::design::TextRole;
use crate::focus::StateLook;
use crate::theme::{ColorRole, TextStep, Tone, use_theme};

/// What the rows of a list are named (`command-item`, `combobox-item`, …).
#[derive(Clone, Copy)]
pub(crate) struct Names {
    pub list: &'static str,
    pub group: &'static str,
    pub heading: &'static str,
    pub kind: ListKind,
    pub item: &'static str,
    pub separator: &'static str,
    pub empty: &'static str,
}

const COMMAND_NAMES: Names = Names {
    list: "command-list",
    group: "command-group",
    heading: "command-group-heading",
    kind: ListKind::Command,
    item: "command-item",
    separator: "command-separator",
    empty: "command-empty",
};

#[derive(Clone, Copy)]
pub(crate) enum ListKind {
    Command,
    Combobox,
}

impl Names {
    fn group_heading(self, label: &str) -> Div {
        let (theme, design) = (use_theme(), crate::use_design());
        let padding = move || match self.kind {
            ListKind::Command => design.command().heading_padding,
            ListKind::Combobox => design.command().combobox_label_padding,
        };
        div()
            .named(self.heading)
            .provide_content(theme.bind_text(move || match self.kind {
                ListKind::Command => design.command().heading_text,
                ListKind::Combobox => TextRole::step(TextStep::Xs, 400),
            }))
            .text_color(theme.bind_ink(Tone::role(ColorRole::MutedForeground)))
            .padding_x(move || padding()[0])
            .padding_y(move || padding()[1])
            .child(label.to_owned())
    }
}

/// What a list joining a command does as it is set up (a combobox reads its
/// options through it).
pub(crate) type OnList = gui::Callback<ListModel>;

/// What the parts of a command read (and a combobox's, whose list is a
/// command's): the command and its search field.
#[derive(Clone)]
pub(crate) struct CommandContext {
    pub(crate) cmd: Command,
    /// The search box (`filterState.search`).
    pub(crate) search: TextField,
    pub(crate) on_list: Option<OnList>,
}

impl CommandContext {
    /// Find the root from the place the caller created the part.
    pub(crate) fn find_at(
        part: &'static str,
        root: &'static str,
        at: &'static std::panic::Location<'static>,
    ) -> Option<Self> {
        primitives::context::use_root_at(part, root, at)
    }

    /// The highlighted value, untracked.
    #[cfg(test)]
    fn highlighted(&self) -> Option<String> {
        self.cmd.highlighted()
    }
}

/// What [`command`] is given: the value picked last (reka's `modelValue`),
/// and its search (`filterState.search`, `v-model:search`).
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct CommandProps {
    /// Binding for the selected command.
    pub value: Bind<String>,
    /// Binding for the search query.
    pub search: Bind<String>,
}

impl CommandProps {
    setters!(
        value: Bind<String>,
        search: Bind<String>,
    );
}

impl Default for CommandProps {
    /// No value of its own: shadcn-vue's `Command` passes `modelValue`
    /// `''` unless the caller binds one, so without a [`model`](CommandRoot::model)
    /// a pick is an action (heard by `on_change`) and nothing is ever read
    /// as selected.
    fn default() -> Self {
        Self {
            value: Bind::value(String::new()),
            search: Bind::default(),
        }
    }
}

/// Collects search input, groups and entries for a command palette.
#[derive(Clone)]
pub struct CommandRoot {
    props: CommandProps,
    root: Div,
}

impl Fluent for CommandRoot {}
impl Styled for CommandRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl CommandRoot {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }

    /// The value picked, kept by the caller (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.props.value = self.props.value.with_model(model);
        self
    }

    /// Call `f` with each value picked (`@update:model-value`).
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.props.value = self.props.value.on_change(f);
        self
    }

    /// The search, kept by the caller (`v-model:search`): what its
    /// [`command_input`] shows and what filters the list. A field outside
    /// the command that binds the same model filters it too (a listbox's
    /// filter: a tags input's [`text`](crate::tags_input::TagsInputRoot::text)).
    #[must_use]
    pub fn search(mut self, search: impl Into<Model<String>>) -> Self {
        self.props.search = self.props.search.with_model(search);
        self
    }

    /// The search it starts with when no `search` model is given.
    #[must_use]
    pub fn default_search(mut self, search: impl Into<String>) -> Self {
        self.props.search = self.props.search.with_default(search.into());
        self
    }

    /// Call `f` with the search after each change (`@update:search`).
    #[must_use]
    pub fn on_search_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.props.search = self.props.search.on_change(f);
        self
    }
}

/// The root: `bg-popover text-popover-foreground flex h-full w-full flex-col
/// overflow-hidden rounded-md`; it keeps the search and the highlight and
/// takes the list's keys. Give it a [`command_input`] and a [`command_list`].
#[must_use]
pub fn command() -> CommandRoot {
    let (t, design) = (use_theme(), crate::use_design());
    let root = div()
        .named("command")
        .background(move || t.colors().popover)
        .text_color(move || t.colors().popover_foreground)
        .height(pct(100.0))
        .width(pct(100.0))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .overflow(Overflow::Hidden)
        .padding(move || if design.flush_menu() { 0.0 } else { 4.0 })
        .radius(move || t.corner(design.command().corner));
    CommandRoot {
        props: CommandProps::default(),
        root,
    }
}

impl IntoElement for CommandRoot {
    fn into_element(self) -> gui::Element {
        once::component(move || {
            let value = once::use_model(self.props.value);
            let typed = once::use_model(self.props.search);
            let search = TextField::new(typed.get_untracked().unwrap_or_default());
            crate::form::bind_field(search, typed);
            let cmd = Command::new(
                search,
                move || search.text(),
                Command::listbox(),
                move |item: &CommandItem| !item.null && value.with(|v| *v == item.value).unwrap_or(false),
                move |item: CommandItem| {
                    if !item.null {
                        value.set(item.value);
                    }
                    search.set_text("");
                },
            );
            provide(CommandContext {
                cmd,
                search,
                on_list: None,
            });
            self.root.on_key_down(move |ev| cmd.key(ev))
        })
        .into_element()
    }
}

/// The search field and its leading icon, focused on mount. The active design
/// supplies the field height, corner and inset and the surrounding menu frame.
#[must_use]
#[track_caller]
pub fn command_input(placeholder: &str) -> gui::ComponentElement {
    let at = std::panic::Location::caller();
    let placeholder = placeholder.to_owned();
    let t = use_theme();
    let design = crate::use_design();
    let inset = move || if design.flush_menu() { 0.0 } else { 4.0 };
    let root = div()
        .named("command-input-wrapper")
        .padding_x(inset)
        .padding_top(inset)
        .border_bottom(move || if design.flush_menu() { 1.0 } else { 0.0 })
        .border_color(move || t.colors().border);
    let group = div()
        .display(Display::Flex)
        .height(move || design.command().input_height)
        .align_items(Align::Center)
        .radius(move || design.command().corner.inset(4.0, t))
        .padding_left(move || design.spacing().inset)
        .border(move || if design.flush_menu() { 0.0 } else { 1.0 })
        .border_color(move || t.color(ColorRole::Input).opacity(0.3))
        .background(move || t.color(ColorRole::Input).opacity(0.3))
        .child(
            icon(Icon::Search)
                .size(move || design.spacing().glyph.default_size)
                .flex_shrink(0.0)
                .opacity(0.5),
        );
    once::component(move || {
        let cmd = CommandContext::find_at("command_input", "command", at);
        if let Some(c) = &cmd {
            let focus = c.search.focus;
            gui::on_mounted(move || focus.focus());
        }
        let Some(cmd) = &cmd else {
            return root.into_element();
        };
        let t = use_theme();
        let input = text_input(&cmd.search)
            .named("command-input")
            .provide_content(t.bind_text(move || design.text().field))
            .placeholder(placeholder)
            .placeholder_color(move || t.colors().muted_foreground)
            .selection_color(move || t.colors().primary.opacity(0.35))
            .display(Display::Flex)
            .flex(Flex::grow(1.0))
            .min_width(0.0)
            .padding_left(6.0)
            .with_interaction(|d, i| d.cursor_disabled(i).dim_disabled(i, 0.5));
        root.child(group.child(cmd.cmd.field(input))).into_element()
    })
}

/// What adds an item's icon, label and shortcut to its row.
type RowFn = Rc<dyn Fn(&CommandItem, Div) -> Div>;

/// A command's list (`max-h-[300px] overflow-y-auto`): `sections` filtered
/// by the search, `row` adding each item's icon, label and shortcut to its
/// row (`|item, row| row.child(…)`). Icons take `text-muted-foreground` from
/// the caller, as shadcn's `[&_svg]` rule gives them. Only the rows in view
/// are built. Hold the sections in an `Rc` the caller keeps, so a list of a
/// million items is filtered again only when the search changes, and off
/// the UI thread (`primitives::command::FILTER_AT_ONCE`).
#[track_caller]
pub fn command_list(
    sections: impl Into<Arc<Vec<CommandSection>>>,
    row: impl Fn(&CommandItem, Div) -> Div + 'static,
) -> CommandList {
    CommandList {
        at: std::panic::Location::caller(),
        sections: sections.into(),
        footer: Arc::new(Vec::new()),
        on_select: None,
        row: Rc::new(row),
        max_h: Some(288.0),
        names: COMMAND_NAMES,
        reported_as: ("command_list", "command"),
    }
}

/// A command list being built; it is an element.
#[must_use]
#[derive(Clone)]
pub struct CommandList {
    sections: Arc<Vec<CommandSection>>,
    footer: Arc<Vec<CommandSection>>,
    on_select: Option<Callback<CommandItem>>,
    row: RowFn,
    max_h: Option<f32>,
    names: Names,
    /// Where the caller's code made it (a report of a missing command names it).
    at: &'static std::panic::Location<'static>,
    /// The public part that made it and the root it needs (a combobox's
    /// items are a command list).
    reported_as: (&'static str, &'static str),
}

impl PartialEq for CommandList {
    fn eq(&self, _: &Self) -> bool {
        // The row closure is the parent's, made anew each render.
        false
    }
}

impl CommandList {
    pub(crate) fn with_sections(mut self, sections: Arc<Vec<CommandSection>>) -> Self {
        self.sections = sections;
        self
    }

    /// Run `f` with the item picked (`@select`).
    pub fn on_select(mut self, f: impl Into<Callback<CommandItem>>) -> Self {
        self.on_select = Some(f.into());
        self
    }

    /// At most `px` tall, scrolling past it (`max-h-[…]`).
    pub fn max_h_px(mut self, px: f32) -> Self {
        self.max_h = Some(px);
        self
    }

    /// As tall as its rows, never scrolling (a list with no viewport).
    pub fn unbounded(mut self) -> Self {
        self.max_h = None;
        self
    }

    /// Sections below the scrolling rows, always in view (a "Create …"
    /// group under a combobox's viewport); the keys reach their items after
    /// the list's.
    pub fn footer(mut self, sections: impl Into<Arc<Vec<CommandSection>>>) -> Self {
        self.footer = sections.into();
        self
    }

    pub(crate) fn names(mut self, names: Names) -> Self {
        self.names = names;
        self
    }
}

/// An item's row height before it is measured (`py-1.5` around a 20px line).
const ROW: f32 = 32.0;

impl IntoElement for CommandList {
    fn into_element(self) -> gui::Element {
        once::component(move || {
            let (part, root) = self.reported_as;
            let Some(ctx) = CommandContext::find_at(part, root, self.at) else {
                return gui::Element::Empty;
            };
            let on_select = self.on_select.clone();
            CommandList::mount(gui::Signal::new(self), ctx, on_select)
        })
        .named("command-list")
        .into_element()
    }
}

impl CommandList {
    /// Mount the virtual viewport with the command that owns its search and highlight.
    pub(crate) fn mount(
        props: gui::Signal<Self>,
        ctx: CommandContext,
        on_select: Option<Callback<CommandItem>>,
    ) -> gui::Element {
        let cmd = ctx.cmd;
        let model = cmd.list_setup(
            move || props.with(|p| (Arc::clone(&p.sections), Arc::clone(&p.footer))),
            ROW,
            on_select,
        );
        if let Some(f) = &ctx.on_list {
            f.call(model.clone());
        }
        let flat = model.flat;
        let state = model.state;
        let (max_h, names, draw) = props.with_untracked(|p| (p.max_h, p.names, Rc::clone(&p.row)));
        state.fit_rows(Some(max_h.unwrap_or(f32::INFINITY)));
        gui::watch(
            move || props.with(|p| p.max_h),
            move |height, _| state.fit_rows(Some(height.unwrap_or(f32::INFINITY))),
        );
        let on = gui::Computed::new(move || {
            let f = flat.get();
            let data = f.rows();
            cmd.highlighted_in(data)
                .and_then(|i| data.item(i).map(|n| n.value.clone()))
        });
        let look = Rows {
            cmd,
            list: model.clone(),
            on,
            footer: false,
            row: draw,
            names,
        };
        let viewport_look = look.clone();
        let view = move |row: ListRow| viewport_look.build_virtual(flat, row);
        let body = virtual_each_in(
            &state,
            model.clone(),
            move |i| flat.with(|f| f.rows().key(usize::try_from(i).unwrap_or(usize::MAX))),
            view,
            |viewport| viewport.overflow_x(Overflow::Hidden),
        )
        .named(names.list)
        .width(pct(100.0));
        let body = cmd.list_node(body, &model);
        // The footer's rows (a combobox's "Create …"): few, built again
        // as the search or the highlight changes them.
        let tail_look = Rows { footer: true, ..look };
        let tail = gui::component::dynamic_view(
            move || {
                (
                    flat.with(|f| f.rows().tail.clone()),
                    props.with(|p| Arc::clone(&p.footer)),
                )
            },
            move |(tail, _): &(Vec<Row>, Arc<Vec<CommandSection>>)| {
                let footer = props.with_untracked(|p| Arc::clone(&p.footer));
                let places = options_of(tail);
                let rows: Vec<gui::Element> = tail
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        tail_look
                            .build(&footer, r, places.get(i).copied().flatten())
                            .into_element()
                    })
                    .collect();
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .children(rows)
                    .into_element()
            },
        );
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(body)
            .child(tail)
            .into_element()
    }
}

/// What building a row reads.
#[derive(Clone)]
struct Rows {
    cmd: Command,
    list: ListModel,
    on: gui::Computed<Option<String>>,
    footer: bool,
    row: RowFn,
    names: Names,
}

impl Rows {
    fn build_virtual(&self, flat: Signal<Flat>, row: ListRow) -> Element {
        let index = move || usize::try_from(row.index()).unwrap_or(usize::MAX);
        let data = flat.get_untracked();
        let data = data.rows();
        let Some(record) = usize::try_from(row.index_untracked())
            .ok()
            .and_then(|i| data.rows.get(i))
        else {
            return Element::Empty;
        };
        match *record {
            Row::Item { .. } => {
                let look = self.clone();
                // Only a change to the item itself rebuilds its body. Its group,
                // padding and set position can all change while the body is kept.
                let item = gui::component::dynamic_view(
                    move || {
                        flat.with(|f| {
                            let data = f.rows();
                            data.item_position(index())
                                .and_then(|rank| rank.checked_sub(1))
                                .and_then(|i| data.item(i))
                                .cloned()
                        })
                    },
                    move |item| {
                        let Some(item) = item else {
                            return Element::Empty;
                        };
                        let set =
                            move || flat.with(|f| f.rows().item_position(index()).map(|p| (p, f.rows().item_count())));
                        (look.row)(item, look.item_row(item, None, row.key(), set)).into_element()
                    },
                );
                group_part(self.names, Placement::Window { flat, row })
                    .child(item)
                    .into_element()
            }
            Row::Empty { .. } => {
                let name = self.names.empty;
                gui::component::dynamic_view(
                    move || {
                        flat.with(|f| match f.rows().rows.get(index()) {
                            Some(Row::Empty { section }) => match f.rows().sections().get(*section) {
                                Some(CommandSection::Empty(message)) => message.clone(),
                                _ => String::new(),
                            },
                            _ => String::new(),
                        })
                    },
                    move |message| empty_row(name, message),
                )
                .into_element()
            }
            Row::Heading { .. } | Row::Separator { .. } => self.build(data.sections(), record, None).into_element(),
        }
    }

    /// One row: a group's part (its padding spread over the rows), a
    /// separator or the empty state.
    fn build(&self, sections: &[CommandSection], r: &Row, set: Option<(usize, usize)>) -> Div {
        let th = use_theme();
        let names = self.names;
        match *r {
            Row::Heading { section, .. } => {
                let heading = sections
                    .get(section)
                    .and_then(CommandSection::heading)
                    .unwrap_or_default();
                group_part(names, Placement::Fixed(true, true, false)).child(names.group_heading(heading))
            }
            Row::Item {
                key,
                section,
                item,
                first,
                last,
                ..
            } => {
                let Some(it) = sections.get(section).and_then(|s| s.items().get(item)) else {
                    return div();
                };
                let grouped = matches!(sections.get(section), Some(CommandSection::Group { .. }));
                let heading = sections.get(section).and_then(CommandSection::heading);
                group_part(names, Placement::Fixed(grouped, first, last))
                    .child((self.row)(it, self.item_row(it, heading, key, move || set)))
            }
            Row::Separator { .. } => match names.kind {
                ListKind::Command => command_separator(),
                ListKind::Combobox => div()
                    .background(th.bind_ink(Tone::role(ColorRole::Border)))
                    .margin_x(-4.0)
                    .height(1.0),
            }
            .named(names.separator)
            .role(gui::Role::Splitter)
            .aria_hidden(true),
            Row::Empty { section } => {
                let message = match sections.get(section) {
                    Some(CommandSection::Empty(m)) => m.as_str(),
                    _ => "",
                };
                empty_row(names.empty, message)
            }
        }
    }

    /// An item's row: the accent while highlighted, dimmed while disabled.
    fn item_row(
        &self,
        item: &CommandItem,
        group: Option<&str>,
        key: gui::ElementKey,
        set: impl Fn() -> Option<(usize, usize)> + Clone + 'static,
    ) -> Div {
        let d = self.item_look(item);
        self.cmd.option(d, &self.list, item, group, (self.footer, key), set)
    }

    fn item_look(&self, item: &CommandItem) -> Div {
        let highlighted = self.on;
        let value = item.value.clone();
        let lit = gui::Computed::new(move || highlighted.with(|on| on.as_ref() == Some(&value)));
        let th = use_theme();
        command_item_row(self.names.kind)
            .named(self.names.item)
            .when(item.disabled, |d| d.opacity(0.5))
            .when(!item.disabled, |d| {
                d.background(move || lit.get().then(|| th.color(ColorRole::Accent)))
                    .text_color(move || lit.get().then(|| th.color(ColorRole::AccentForeground)))
            })
    }
}

enum Placement {
    Fixed(bool, bool, bool),
    Window { flat: Signal<Flat>, row: ListRow },
}

impl Placement {
    fn get(&self) -> (bool, bool, bool) {
        match *self {
            Self::Fixed(grouped, first, last) => (grouped, first, last),
            Self::Window { flat, row } => flat.with(|f| {
                let data = f.rows();
                let index = usize::try_from(row.index()).unwrap_or(usize::MAX);
                let Some(Row::Item {
                    section, first, last, ..
                }) = data.rows.get(index)
                else {
                    return (false, false, false);
                };
                (
                    matches!(data.sections().get(*section), Some(CommandSection::Group { .. })),
                    *first,
                    *last,
                )
            }),
        }
    }
}

fn group_part(names: Names, placement: Placement) -> Div {
    let (theme, design) = (use_theme(), crate::use_design());
    div()
        .named(names.group)
        .role(gui::Role::GenericContainer)
        .text_color(theme.bind_ink(Tone::role(ColorRole::Foreground)))
        .overflow(Overflow::Hidden)
        .padding(move || {
            let (grouped, first, last) = placement.get();
            let inset = match (names.kind, grouped) {
                (ListKind::Command, true) => design.menu_panel_padding(),
                _ if design.flush_menu() => 0.0,
                _ => 4.0,
            };
            let horizontal = if grouped { inset } else { 0.0 };
            gui::style::Edges {
                left: horizontal,
                right: horizontal,
                top: if first { inset } else { 0.0 },
                bottom: if last { inset } else { 0.0 },
            }
        })
}

fn empty_row(name: &'static str, message: &str) -> Div {
    command_empty_box(message).named(name).role(gui::Role::GenericContainer)
}

pub(crate) fn command_empty_box(message: &str) -> Div {
    let (theme, design) = (use_theme(), crate::use_design());
    div()
        .padding_y(24.0)
        .text_align(TextAlign::Center)
        .provide_content(theme.bind_text(move || design.text().body))
        .child(message.to_owned())
}

/// The look of an item: `relative flex cursor-default items-center gap-2
/// rounded-sm px-2 py-1.5 text-sm select-none`.
fn command_item_row(kind: ListKind) -> Div {
    let (theme, design) = (use_theme(), crate::use_design());
    let text = theme.bind_text(move || design.text().list_item);
    let in_dialog =
        matches!(kind, ListKind::Command) && gui::use_context::<crate::dialog::DialogContent>().is_some_and(|c| c.0);
    div()
        .position(Position::Relative)
        .display(Display::Flex)
        .cursor(Cursor::Default)
        .align_items(Align::Center)
        .gap(8.0)
        .radius(move || {
            let parts = design.command();
            theme.corner(if in_dialog { parts.item_in_dialog } else { parts.item })
        })
        .padding_x(move || design.command().item_padding[0])
        .padding_y(move || design.command().item_padding[1])
        .provide_content(move || {
            let mut content = text();
            content.icon_size = Some(design.spacing().glyph.default_size);
            content
        })
}

/// The one-pixel divider between command groups.
#[must_use]
pub fn command_separator() -> Div {
    let th = use_theme();
    let design = crate::use_design();
    div()
        .named("command-separator")
        .background(move || th.ink(design.menu().separator))
        .margin(move || {
            let [x, y] = design.command().separator_margin;
            gui::style::Edges {
                left: gui::px(x),
                right: gui::px(x),
                top: gui::px(y),
                bottom: gui::px(y),
            }
        })
        .height(1.0)
}

/// `text-muted-foreground ml-auto text-xs tracking-widest`.
#[must_use]
pub fn command_shortcut(keys: &str) -> Text {
    let th = use_theme();
    text(keys)
        .named("command-shortcut")
        .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .margin_left(Length::Auto)
        .text_size(12.0)
        .line_height(16.0)
        .tracking(0.1)
}

#[cfg(test)]
mod tests {
    #[expect(clippy::disallowed_types, reason = "RefCell is used only for test-local state")]
    use std::cell::RefCell;

    use super::*;
    use gui::{KeyEvent, Modifiers, NamedKey, Scenario, Signal, text};

    const ITEMS: usize = 10_000;

    #[test]
    fn command_group_follows_the_preset_panel_inset() {
        use crate::design::{LUMA, LYRA, VEGA};
        use gui::inspect::OUTSIDE;

        let mut scene = Scenario::measuring(
            || {
                command()
                    .child(command_list(
                        vec![CommandSection::group(
                            Some("Suggestions"),
                            [CommandItem::new("Calendar")],
                        )],
                        |item, row| row.child(item.value.clone()),
                    ))
                    .into_element()
            },
            300,
            200,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let heading = |s: &Scenario| {
            let nodes = &s.last().walk().cloned().collect::<Vec<_>>();
            let group = nodes.iter().find(|n| n.name == Some("command-group")).unwrap();
            let heading = nodes.iter().find(|n| n.name == Some("command-group-heading")).unwrap();
            let group = group.bounds(OUTSIDE);
            let bounds = heading.bounds(OUTSIDE);
            (heading.id, bounds.x - group.x, bounds.y - group.y)
        };
        let (id, _, _) = heading(&scene);
        let counts = gui::component::stats();
        for (preset, inset) in [(VEGA, 4.0), (LUMA, 6.0), (LYRA, 0.0)] {
            scene.act(preset.name, || crate::use_design().set(preset.clone()));
            scene.settle().unwrap();
            assert_eq!(heading(&scene), (id, inset, inset), "{}", preset.name);
            assert_eq!(gui::component::stats(), counts);
        }
    }

    #[test]
    fn command_row_uses_each_presets_insets_without_remounting() {
        use crate::design::{LYRA, MAIA, NOVA, VEGA};
        use gui::inspect::OUTSIDE;

        let mut scene = Scenario::measuring(
            || {
                div()
                    .child(command_item_row(ListKind::Command).named("row").child("Item"))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let id = scene.last().walk().find(|n| n.name == Some("row")).unwrap().id;
        let counts = gui::component::stats();
        for (preset, x, y) in [(MAIA, 12.0, 8.0), (NOVA, 8.0, 6.0), (LYRA, 8.0, 8.0), (VEGA, 8.0, 6.0)] {
            scene.act(preset.name, || crate::use_design().set(preset.clone()));
            scene.settle().unwrap();
            let row = scene.last().walk().find(|n| n.name == Some("row")).unwrap();
            let bounds = row.bounds(OUTSIDE);
            let content = row.content_box(OUTSIDE);
            assert_eq!((row.id, content.x - bounds.x, content.y - bounds.y), (id, x, y));
            assert_eq!(gui::component::stats(), counts);
        }
    }

    gui::engine_local! {
        /// The context the probe found (the live frame's: a cold frame's is put back).
        #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
        [Fork] static FOUND: RefCell<Option<Rc<CommandContext>>> = RefCell::new(None);
    }

    /// A part inside the command that hands its context to the test.
    fn probe() -> gui::ComponentElement {
        once::component(|| {
            FOUND.set(CommandContext::find_at("probe", "command", std::panic::Location::caller()).map(Rc::new));
            div()
        })
    }

    fn palette(search: Signal<String>, picked: Signal<String>) -> gui::Element {
        let sections = vec![
            CommandSection::group(
                Some("Letters"),
                [CommandItem::new("alpha"), CommandItem::new("beta").disabled(true)],
            ),
            CommandSection::Separator,
            CommandSection::group(
                Some("Numbers"),
                (0..ITEMS).map(|i| CommandItem::new(format!("number {i}"))),
            ),
            CommandSection::empty("No results found."),
        ];
        command()
            .search(search)
            .width(400.0)
            .child(probe())
            .child(
                command_list(sections, |item, row| row.child(text(item.value.clone())))
                    .on_select(move |item: CommandItem| picked.set(item.value)),
            )
            .into_element()
    }

    /// The items' rows built.
    fn built(s: &Scenario) -> Vec<String> {
        s.last()
            .walk()
            .filter_map(|n| match &n.content {
                gui::layout::Content::Text { content, .. } => Some(content.to_string()),
                _ => None,
            })
            .filter(|t| t == "alpha" || t == "beta" || t.starts_with("number "))
            .collect()
    }

    fn press(s: &mut Scenario, cmd: &CommandContext, key: NamedKey) {
        let ev = KeyEvent::for_test(gui::Key::Named(key), None, Modifiers::default());
        s.act("key", || {
            cmd.cmd.key(&ev);
        });
        s.settle().unwrap();
    }

    fn mount() -> (Scenario, CommandContext, Signal<String>, Signal<String>) {
        let search = Signal::new(String::new());
        let picked = Signal::new(String::new());
        let mut s = Scenario::measuring(move || palette(search, picked), 400, 500, 1.0).unwrap();
        s.settle().unwrap();
        let cmd = FOUND
            .with(|f| f.borrow().as_deref().cloned())
            .expect("the command provides its context");
        (s, cmd, search, picked)
    }

    #[test]
    fn frame_review_panel_inset_wakes_zero_command_rows() {
        for count in [2, 12] {
            let mut s = Scenario::measuring(
                move || {
                    let group =
                        CommandSection::group(Some("Items"), (0..count).map(|i| CommandItem::new(format!("row {i}"))));
                    command()
                        .child(command_list(vec![group], |item, row| row.child(item.value.clone())).max_h_px(800.0))
                        .into_element()
                },
                400,
                800,
                1.0,
            )
            .unwrap();
            s.settle().unwrap();
            s.act("flush", || {
                crate::use_design().update(|d| d.parts.menu.frame = crate::design::MenuFrame::Flush)
            });
            s.settle().unwrap();
            assert_eq!(
                s.last().walk().filter(|n| n.name == Some("command-item")).count(),
                count
            );
            s.act("panel inset only", || {
                crate::use_design().update(|d| d.density.menu.content += 1.0)
            });
            assert_eq!(s.frame("panel inset").unwrap().bindings, 0, "{count} items");
        }
    }

    #[test]
    fn frame_review_remaining_menu_row_updates_after_first_consumer_unmounts() {
        use crate::dropdown_menu::{MenuItem, menu_row_base};
        use gui::inspect::OUTSIDE;
        let first = Signal::new(true);
        let padding = Signal::new(8.0);
        let mut scene = Scenario::measuring(
            move || {
                crate::with_design(
                    move |d| d.density.menu.item[0] = padding.get(),
                    move || {
                        div()
                            .child(gui::component::show(
                                move || first.get(),
                                || menu_row_base(use_theme(), MenuItem::default()).named("first-row"),
                            ))
                            .child(menu_row_base(use_theme(), MenuItem::default()).named("remaining-row"))
                    },
                )
                .into_element()
            },
            320,
            200,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let remaining = |s: &Scenario| {
            let n = s.last().walk().find(|n| n.name == Some("remaining-row")).unwrap();
            (n.id, n.content_box(OUTSIDE).x - n.bounds(OUTSIDE).x)
        };
        let (id, inset) = remaining(&scene);
        assert_eq!(inset, 8.0);
        scene.act("unmount first row", || first.set(false));
        scene.settle().unwrap();
        assert!(!scene.last().walk().any(|n| n.name == Some("first-row")));
        scene.act("unrelated density and corners", || {
            crate::use_design().update(|d| {
                d.parts.field_layout.group_gap += 1.0;
                d.corners.modal = crate::design::Corner::None;
            })
        });
        assert_eq!(scene.frame("unrelated").unwrap().bindings, 0);
        scene.act("change row inset", || padding.set(12.0));
        scene.settle().unwrap();
        assert_eq!(remaining(&scene), (id, 12.0));
    }

    #[test]
    fn the_keys_walk_the_data_and_bring_rows_never_built_into_view() {
        let (mut s, cmd, _, picked) = mount();
        // Ten thousand items, a few dozen rows built.
        assert!(built(&s).len() < 60, "{} rows built", built(&s).len());
        assert_eq!(cmd.highlighted().as_deref(), Some("alpha"));
        // Down skips the disabled item.
        press(&mut s, &cmd, NamedKey::ArrowDown);
        assert_eq!(cmd.highlighted().as_deref(), Some("number 0"));
        // End reaches the last item, far outside what was built.
        assert!(!built(&s).contains(&format!("number {}", ITEMS - 1)));
        press(&mut s, &cmd, NamedKey::End);
        assert_eq!(cmd.highlighted(), Some(format!("number {}", ITEMS - 1)));
        assert!(built(&s).contains(&format!("number {}", ITEMS - 1)));
        assert!(built(&s).len() < 60);
        press(&mut s, &cmd, NamedKey::ArrowUp);
        assert_eq!(cmd.highlighted(), Some(format!("number {}", ITEMS - 2)));
        press(&mut s, &cmd, NamedKey::Home);
        assert_eq!(cmd.highlighted().as_deref(), Some("alpha"));
        assert!(built(&s).contains(&String::from("alpha")));
        press(&mut s, &cmd, NamedKey::End);
        press(&mut s, &cmd, NamedKey::Enter);
        assert_eq!(picked.get(), format!("number {}", ITEMS - 1));
    }

    #[test]
    fn without_a_model_a_pick_selects_nothing() {
        // shadcn-vue's Command passes modelValue '': a pick is an action.
        let (mut s, cmd, _, picked) = mount();
        press(&mut s, &cmd, NamedKey::Enter);
        assert_eq!(picked.get(), "alpha");
        let mut ts = gui::text::TextSystem::new();
        let update = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "w", &mut ts);
        let selected = update
            .nodes
            .iter()
            .filter(|(_, n)| n.is_selected() == Some(true))
            .count();
        assert_eq!(selected, 0, "no item is read as selected");
    }

    #[test]
    fn a_search_filters_the_data_and_highlights_its_first_item() {
        let (mut s, cmd, search, _) = mount();
        s.act("search", || search.set("number 99".to_owned()));
        s.settle().unwrap();
        assert_eq!(cmd.highlighted().as_deref(), Some("number 99"));
        // 99, 990..=999, 9900..=9999: 111 items, the first few built.
        press(&mut s, &cmd, NamedKey::End);
        assert_eq!(cmd.highlighted().as_deref(), Some("number 9999"));
        assert!(built(&s).contains(&String::from("number 9999")));
        s.act("nothing", || search.set("zzz".to_owned()));
        s.settle().unwrap();
        assert_eq!(cmd.highlighted(), None);
        assert!(s.last().walk().any(|n| matches!(&n.content,
            gui::layout::Content::Text { content, .. } if &**content == "No results found.")));
    }
}
