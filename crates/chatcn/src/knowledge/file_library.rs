//! The files behind a knowledge base: type, size, index state and how often chats cite them, as a grid of plain
//! pages (the type set in mono) or a list. Names are cut in the middle of the stem and always keep the extension.
//! Selecting files swaps the toolbar for bulk actions in the same footprint. A file opens in a detail drawer that
//! slides in from the end edge inside the library: why a failed file did not index and how to fix it, its facts,
//! and the same actions for that one file.
//!
//! The view, the selection and the open file are each controlled or not. Both views are windowed, so a library of
//! thousands of files builds only the rows in sight. A selection or open file whose id leaves the data is dropped.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Calc, Callback, Computed, Div, Element, FocusHandle, Icon, Key, Live, NamedKey, Role, Signal, div,
    text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox, skeleton};

use super::ingest_parts::{Tone, col, count, glyph, panel, quiet, row, status_word};
use crate::agents::parts::use_now;
use crate::content::truncate_middle;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a file's index is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LibraryFileState {
    /// Indexed and searchable.
    #[default]
    Indexed,
    /// Being indexed; `progress` is the percentage.
    Indexing,
    /// Indexing failed; `error` says why and how to fix it.
    Failed,
    /// Kept but not indexed.
    NotIndexed,
}

impl LibraryFileState {
    fn look(self) -> (Icon, Tone) {
        match self {
            Self::Indexed => (Icon::Check, Tone::Good),
            Self::Indexing => (Icon::LoaderCircle, Tone::Busy),
            Self::Failed => (Icon::CircleX, Tone::Bad),
            Self::NotIndexed => (Icon::CircleDashed, Tone::Muted),
        }
    }
}

/// One file in the library.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LibraryFile {
    /// Stable id.
    pub id: String,
    /// Its name with extension.
    pub name: String,
    /// Its kind in a word (`PDF`, `Sheet`); from the extension when `None`.
    pub kind: Option<String>,
    /// Its size in bytes.
    pub size: u64,
    /// Where its index is.
    pub state: LibraryFileState,
    /// Indexing progress in whole percent.
    pub progress: Option<u8>,
    /// Why indexing failed and how to fix it.
    pub error: Option<String>,
    /// Chats that cited it.
    pub chats: u64,
    /// Chunks in the index.
    pub chunks: Option<u64>,
    /// When it was added, on the clock `now` reads.
    pub added_at: Option<Duration>,
    /// Who added it.
    pub added_by: Option<String>,
    /// When a chat last used it.
    pub last_used_at: Option<Duration>,
}

impl LibraryFile {
    /// An indexed file with its id, name and size.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, size: u64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: None,
            size,
            state: LibraryFileState::Indexed,
            progress: None,
            error: None,
            chats: 0,
            chunks: None,
            added_at: None,
            added_by: None,
            last_used_at: None,
        }
    }
    setters!(
        kind: Option<String>, state: LibraryFileState, progress: Option<u8>, error: Option<String>, chats: u64,
        chunks: Option<u64>, added_at: Option<Duration>, added_by: Option<String>, last_used_at: Option<Duration>,
    );

    /// Its kind in a word.
    #[must_use]
    pub fn kind_label(&self) -> String {
        self.kind
            .clone()
            .unwrap_or_else(|| crate::content::type_label(&self.name, None))
    }

    fn cited(&self) -> String {
        match self.chats {
            0 => "Not cited yet".into(),
            1 => "Cited in 1 chat".into(),
            n => format!("Cited in {} chats", count(n)),
        }
    }

    fn state_words(&self) -> String {
        match self.state {
            LibraryFileState::Indexed => "Indexed".into(),
            LibraryFileState::Indexing => format!("Indexing {}%", self.progress.unwrap_or(0).min(100)),
            LibraryFileState::Failed => "Failed".into(),
            LibraryFileState::NotIndexed => "Not indexed".into(),
        }
    }
}

/// How the files are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LibraryView {
    /// Pages in a grid.
    #[default]
    Grid,
    /// Rows.
    List,
}

/// What can be done to files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryAction {
    /// Index again.
    Reindex,
    /// Download.
    Download,
    /// Remove from the library.
    Remove,
}

impl LibraryAction {
    /// The action in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Reindex => "Reindex",
            Self::Download => "Download",
            Self::Remove => "Remove",
        }
    }
}

/// The library and what the app can do with it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FileLibraryProps {
    /// The files, in order.
    pub files: Vec<LibraryFile>,
    /// Which actions to offer, in order.
    pub actions: Vec<LibraryAction>,
    /// Placeholders while the files load.
    pub loading: bool,
    /// Read only: no selection and no actions.
    pub disabled: bool,
    /// Pages per grid row.
    pub columns: usize,
    /// The file area's tallest height.
    pub max_height: f32,
    /// Fixes "now" for relative times (screenshots, tests); the clock, ticking each minute, when `None`.
    pub now: Option<Duration>,
    /// The library's name.
    pub label: String,
    /// The empty state.
    pub empty: String,
    /// Run an action on files (their ids); adds the actions.
    pub on_action: Option<Callback<(LibraryAction, Vec<String>)>>,
}

impl Default for FileLibraryProps {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            actions: vec![LibraryAction::Reindex, LibraryAction::Download, LibraryAction::Remove],
            loading: false,
            disabled: false,
            columns: 4,
            max_height: 480.0,
            now: None,
            label: "Files".into(),
            empty: "No files yet. Upload documents, sheets or slides to index them for chat.".into(),
            on_action: None,
        }
    }
}

impl FileLibraryProps {
    setters!(
        files: Vec<LibraryFile>, actions: Vec<LibraryAction>, loading: bool, disabled: bool, columns: usize,
        max_height: f32, now: Option<Duration>, label: String, empty: String,
    );

    /// Run an action on files; adds the actions.
    #[must_use]
    pub fn on_action(mut self, f: impl Fn(LibraryAction, Vec<String>) + 'static) -> Self {
        self.on_action = Some(Callback::new(move |(a, ids)| f(a, ids)));
        self
    }
}

/// The file library.
#[must_use]
pub struct FileLibrary {
    props: Value<FileLibraryProps>,
    view: Bind<LibraryView>,
    selected: Bind<Vec<String>>,
    open: Bind<Option<String>>,
}

/// Show the files behind a knowledge base.
pub fn file_library<M>(props: impl IntoValue<FileLibraryProps, M>) -> FileLibrary {
    FileLibrary {
        props: props.into_value(),
        view: Bind::default_value(LibraryView::Grid),
        selected: Bind::default_value(Vec::new()),
        open: Bind::default_value(None),
    }
}

impl FileLibrary {
    /// The view is the caller's, both ways.
    pub fn view(mut self, model: impl Into<gui::Model<LibraryView>>) -> Self {
        self.view = self.view.with_model(model);
        self
    }
    /// The view starts at `value`, kept by the element.
    pub fn default_view(mut self, value: LibraryView) -> Self {
        self.view = self.view.with_default(value);
        self
    }
    /// Hears the view change.
    pub fn on_view_change(mut self, f: impl Fn(LibraryView) + 'static) -> Self {
        self.view = self.view.on_change(Callback::new(f));
        self
    }
    /// The selection is the caller's, both ways.
    pub fn selected(mut self, model: impl Into<gui::Model<Vec<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }
    /// The selection starts at `ids`, kept by the element.
    pub fn default_selected(mut self, ids: Vec<String>) -> Self {
        self.selected = self.selected.with_default(ids);
        self
    }
    /// Hears the selection change.
    pub fn on_selected_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.selected = self.selected.on_change(Callback::new(f));
        self
    }
    /// The open file is the caller's, both ways.
    pub fn open_id(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
        self.open = self.open.with_model(model);
        self
    }
    /// The drawer starts open on `id`, kept by the element.
    pub fn default_open_id(mut self, id: Option<String>) -> Self {
        self.open = self.open.with_default(id);
        self
    }
    /// Hears the open file change.
    pub fn on_open_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.open = self.open.on_change(Callback::new(f));
        self
    }
}

/// What every part reads: the props, the selection and the open file.
#[derive(Clone, Copy)]
struct Lib {
    c: ChatcnHandle,
    data: Computed<FileLibraryProps>,
    files: Computed<Rc<Vec<LibraryFile>>>,
    selected: once::UseModel<Vec<String>>,
    open: once::UseModel<Option<String>>,
    now: Computed<Duration>,
    drawer_focus: FocusHandle,
}

impl Lib {
    fn is_selected(self, id: &str) -> bool {
        self.selected.with(|s| s.iter().any(|x| x == id)).unwrap_or(false)
    }
    fn toggle(self, id: &str, on: bool) {
        let mut now = self.selected.get_untracked().unwrap_or_default();
        now.retain(|x| x != id);
        if on {
            now.push(id.to_owned());
        }
        self.selected.set(now);
    }
    fn open(self, id: &str) {
        // The watch on the open model moves focus for any change; opening the file already open changes nothing,
        // so focus here too.
        self.open.set(Some(id.to_owned()));
        self.drawer_focus.focus();
    }
    fn can_select(self) -> bool {
        self.data.with(|p| !p.disabled)
    }
}

/// The drawer sliding in from the end edge (only fading under reduced motion).
fn slide_in() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if crate::motion::reduced() {
        from
    } else {
        from.translate_x(Some(Calc::px(24.0)))
    };
    Animation::new(
        vec![Keyframe::new(0.0, from)],
        crate::motion::PANEL,
        crate::motion::EASE_DRAWER,
    )
}

/// The name cut in the middle to `max` characters, the extension always kept.
fn short(name: &str, max: usize) -> String {
    truncate_middle(name, max)
}

impl IntoElement for FileLibrary {
    #[expect(clippy::too_many_lines, reason = "one element's tree, read top to bottom")]
    fn into_element(self) -> Element {
        let Self {
            props,
            view,
            selected,
            open,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || crate::read(&live));
            let files = Computed::new(move || data.with(|p| Rc::new(p.files.clone())));
            let view = once::use_model(view);
            let selected = once::use_model(selected);
            let open = once::use_model(open);
            let clock = use_now(Duration::from_secs(60), move || data.with(|p| p.now.is_none()));
            let now = Computed::new(move || data.with(|p| p.now).unwrap_or_else(|| clock.get()));
            let lib = Lib {
                c,
                data,
                files,
                selected,
                open,
                now,
                drawer_focus: FocusHandle::new(),
            };
            // A selection or an open file whose id left the data is dropped.
            let _prune = gui::watch(
                move || files.with(|f| f.iter().map(|x| x.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    let has = |id: &str| ids.iter().any(|x| x == id);
                    let sel = selected.get_untracked().unwrap_or_default();
                    if sel.iter().any(|id| !has(id)) {
                        selected.set(sel.into_iter().filter(|id| has(id)).collect());
                    }
                    if let Some(Some(o)) = open.get_untracked()
                        && !has(&o)
                    {
                        open.set(None);
                    }
                },
            );
            // The app opened a file (or the user did): the drawer takes focus, whatever set the model.
            let _focus_drawer = gui::watch(
                move || open.get().flatten(),
                move |now, _| {
                    if now.is_some() {
                        lib.drawer_focus.focus();
                    }
                },
            );
            // An action is reported once per action and id set, until a file's id or state changes.
            let asked: Signal<Vec<(LibraryAction, Vec<String>)>> = Signal::new(Vec::new());
            let _lift = gui::watch(
                move || files.with(|f| f.iter().map(|x| (x.id.clone(), x.state)).collect::<Vec<_>>()),
                move |_, _| {
                    if asked.with_untracked(|a| !a.is_empty()) {
                        asked.set(Vec::new());
                    }
                },
            );
            let handlers = props;
            let act: Rc<dyn Fn(LibraryAction, Vec<String>)> = Rc::new(move |a, ids| {
                let p = gui::untrack(|| crate::read(&handlers));
                if p.disabled || ids.is_empty() {
                    return;
                }
                let mut key = ids.clone();
                key.sort();
                key.dedup();
                if asked.with_untracked(|done| done.iter().any(|(x, k)| *x == a && *k == key)) {
                    return;
                }
                if let Some(f) = p.on_action {
                    asked.update(|done| done.push((a, key)));
                    let _called = f.call((a, ids));
                }
            });
            let n_selected = move || selected.with(Vec::len).unwrap_or(0);
            let all = move || files.with(|f| f.len());
            let summary = move || {
                files.with(|f| {
                    let size = f.iter().map(|x| x.size).fold(0_u64, u64::saturating_add);
                    let indexed = f.iter().filter(|x| x.state == LibraryFileState::Indexed).count();
                    format!(
                        "{} {}, {}, {indexed} indexed",
                        f.len(),
                        if f.len() == 1 { "file" } else { "files" },
                        crate::code::format_bytes(size)
                    )
                })
            };
            let actions_shown = move || data.with(|p| p.on_action.is_some() && !p.disabled);

            // Toolbar: select all, then the summary and view switch, or the bulk actions.
            let bulk_act = act.clone();
            let toolbar = row(10.0)
                .named("file-library-toolbar")
                .height(52.0)
                .padding_x(16.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(show(
                    move || lib.can_select(),
                    move || {
                        checkbox()
                            .checked(move || {
                                let (n, all) = (n_selected(), all());
                                if n > 0 && n >= all {
                                    CheckedState::Checked
                                } else {
                                    CheckedState::Unchecked
                                }
                            })
                            .indeterminate(move || {
                                let n = n_selected();
                                n > 0 && n < all()
                            })
                            .disabled(move || all() == 0)
                            .class(|d| d.named("file-library-all").aria_label("Select all"))
                            .on_change(move |on: bool| {
                                let ids = if on {
                                    files.get_untracked().iter().map(|f| f.id.clone()).collect()
                                } else {
                                    Vec::new()
                                };
                                selected.set(ids);
                            })
                    },
                ))
                .child(
                    text_bound(move || {
                        let n = n_selected();
                        if n > 0 {
                            format!("{n} selected")
                        } else if data.with(|p| p.loading) {
                            String::new()
                        } else {
                            summary()
                        }
                    })
                    .named("file-library-count")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .font_weight(move || if n_selected() > 0 { 500 } else { 400 })
                    .text_color(move || if n_selected() > 0 { c.get().fg } else { c.get().fg_muted })
                    .flex_grow(1.0)
                    .truncate(true),
                )
                .child(show(
                    move || n_selected() > 0 && actions_shown(),
                    move || {
                        let act = bulk_act.clone();
                        row(4.0)
                            .named("file-library-bulk")
                            .role(Role::Toolbar)
                            .aria_label("Selected files")
                            .children(
                                [LibraryAction::Reindex, LibraryAction::Download, LibraryAction::Remove].map(
                                    move |a| {
                                        let act = act.clone();
                                        show(
                                            move || data.with(|p| p.actions.contains(&a)),
                                            move || {
                                                let act = act.clone();
                                                button(
                                                    if a == LibraryAction::Remove {
                                                        ButtonVariant::Ghost
                                                    } else {
                                                        ButtonVariant::Outline
                                                    },
                                                    ButtonSize::Sm,
                                                )
                                                .child(text(a.label()))
                                                .into_div()
                                                .named("file-library-bulk-action")
                                                .text_color(move || {
                                                    (a == LibraryAction::Remove).then(|| c.get().status.red.fg)
                                                })
                                                .on_click(move |_| act(a, selected.get_untracked().unwrap_or_default()))
                                            },
                                        )
                                    },
                                ),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .child(glyph(Icon::X, 14.0))
                                    .into_div()
                                    .named("file-library-clear")
                                    .aria_label("Clear selection")
                                    .on_click(move |_| selected.set(Vec::new())),
                            )
                    },
                ))
                .child(show(
                    move || n_selected() == 0 || !actions_shown(),
                    move || view_toggle(c, move || view.get().unwrap_or_default(), move |v| view.set(v)),
                ));

            // Body: grid or list, windowed, beside the drawer.
            let grid_list = ListState::new(236.0);
            grid_list.fit_rows(Some(data.with_untracked(|p| p.max_height)));
            let cols = move || data.with(|p| p.columns).clamp(1, 12);
            let grid_rows = move || u64::try_from(all().div_ceil(cols())).unwrap_or(0);
            let grid = virtual_each(
                &grid_list,
                grid_rows,
                move |i| {
                    files.with(|f| {
                        f.get(usize::try_from(i).unwrap_or(usize::MAX).saturating_mul(cols()))
                            .map_or(i, |x| gui::key_of(&x.id))
                    })
                },
                move |r: ListRow| {
                    div()
                        .display(Display::Grid)
                        .grid_columns(move || gui::style::Tracks::repeat(cols(), gui::Track::Fr(1.0)))
                        .gap(12.0)
                        .padding_x(12.0)
                        .padding_y(6.0)
                        .children((0..12).map(move |k| {
                            show(
                                move || k < cols() && file_at(lib, r, k, cols()).is_some(),
                                move || {
                                    card(lib, move || {
                                        file_at(lib, r, k, cols()).unwrap_or_else(|| LibraryFile::new("", "", 0))
                                    })
                                },
                            )
                        }))
                },
            );
            let list_list = ListState::new(52.0);
            list_list.fit_rows(Some(data.with_untracked(|p| p.max_height)));
            let list = virtual_each(
                &list_list,
                move || u64::try_from(all()).unwrap_or(0),
                move |i| {
                    files.with(|f| {
                        f.get(usize::try_from(i).unwrap_or(usize::MAX))
                            .map_or(i, |x| gui::key_of(&x.id))
                    })
                },
                move |r: ListRow| {
                    list_row(lib, move || {
                        files
                            .with(|f| f.get(usize::try_from(r.index()).unwrap_or(usize::MAX)).cloned())
                            .unwrap_or_else(|| LibraryFile::new("", "", 0))
                    })
                },
            );
            let drawer_act = act.clone();
            let body = row(0.0)
                .align_items(Align::Stretch)
                .child(
                    col(0.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .padding_y(6.0)
                        .child(grid.display(move || {
                            if view.get().unwrap_or_default() == LibraryView::Grid {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        }))
                        .child(list.display(move || {
                            if view.get().unwrap_or_default() == LibraryView::List {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        })),
                )
                .child(show(
                    move || {
                        open.get()
                            .flatten()
                            .is_some_and(|id| files.with(|f| f.iter().any(|x| x.id == id)))
                    },
                    move || drawer(lib, drawer_act.clone()),
                ));

            panel(c, "file-library")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .child(toolbar)
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        div()
                            .named("file-library-loading")
                            .display(Display::Grid)
                            .grid_columns(move || gui::style::Tracks::repeat(cols(), gui::Track::Fr(1.0)))
                            .gap(12.0)
                            .padding(12.0)
                            .children((0..4).map(|_| {
                                col(8.0)
                                    .child(skeleton().height(130.0))
                                    .child(skeleton().width(130.0).height(10.0))
                                    .child(skeleton().width(80.0).height(10.0))
                            }))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.files.is_empty()),
                    move || {
                        div()
                            .named("file-library-empty")
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .padding_x(24.0)
                            .padding_y(96.0)
                            .child(
                                quiet(c, move || data.with(|p| p.empty.clone()))
                                    .text_size(13.0)
                                    .text_align(TextAlign::Center)
                                    .max_width(340.0),
                            )
                    },
                ))
                .child(body.display(move || {
                    if data.with(|p| !p.loading && !p.files.is_empty()) {
                        Display::Flex
                    } else {
                        Display::None
                    }
                }))
        })
        .into_element()
    }
}

/// The file in grid row `r`, column `k`.
fn file_at(lib: Lib, r: ListRow, k: usize, cols: usize) -> Option<LibraryFile> {
    let i = usize::try_from(r.index()).ok()?.checked_mul(cols)?.checked_add(k)?;
    lib.files.with(|f| f.get(i).cloned())
}

/// The file's checkbox, named with the file.
fn file_check(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static) -> impl IntoElement {
    show(
        move || lib.can_select(),
        move || {
            checkbox()
                .checked(move || {
                    if lib.is_selected(&file().id) {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .class(move |d| d.named("file-library-check").aria_label(move || Some(file().name)))
                .on_change(move |on: bool| lib.toggle(&gui::untrack(file).id, on))
        },
    )
}

/// A file's state as a word after its glyph.
fn state_word(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static) -> Div {
    status_word(
        lib.c,
        "file-library-state",
        move || file().state.look(),
        move || file().state_words(),
    )
}

/// The name as a button that opens the drawer on Enter or a click.
fn opener(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static, max: usize) -> Div {
    div()
        .named("file-library-open")
        .role(Role::Button)
        .focusable()
        .cursor(Cursor::Pointer)
        .min_width(0.0)
        .aria_label(move || Some(format!("Open {}", file().name)))
        .on_click(move |_| lib.open(&gui::untrack(file).id))
        .on_key_down(move |e| match e.key {
            Key::Named(NamedKey::Enter) => {
                lib.open(&gui::untrack(file).id);
                true
            }
            _ => false,
        })
        .child(
            text_bound(move || short(&file().name, max))
                .font_weight(500)
                .truncate(true)
                .aria_hidden(true),
        )
}

/// A plain page standing for the file's type: lines for text, a grid for sheets, bars for audio.
fn page_preview(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static, height: f32) -> Div {
    let c = lib.c;
    let line = move |w: f32| {
        div()
            .height(3.0)
            .width(pct(w))
            .radius(2.0)
            .background(move || c.get().fill_active)
    };
    col(6.0)
        .aria_hidden(true)
        .height(height)
        .padding(12.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(line(90.0))
        .child(line(70.0))
        .child(line(84.0))
        .child(line(56.0))
        .child(div().flex_grow(1.0))
        .child(
            text_bound(move || file().kind_label())
                .font_family(move || c.mono())
                .text_size(11.0)
                .text_color(move || c.get().fg_muted),
        )
}

/// A grid page: preview with its indexing bar, the name, size and citations, the state.
fn card(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static) -> Div {
    let c = lib.c;
    let on = move || lib.is_selected(&file().id);
    col(6.0)
        .named("file-library-card")
        .role(Role::ListItem)
        .min_width(0.0)
        .padding(4.0)
        .radius(move || c.get().radius.lg)
        .ring(move || on().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(crate::motion::FAST * 1000.0)
        .child(
            div()
                .position(Position::Relative)
                .child(page_preview(lib, file, 120.0))
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(8.0)
                        .right(8.0)
                        .child(file_check(lib, file)),
                )
                .child(show(
                    move || file().state == LibraryFileState::Indexing,
                    move || {
                        div()
                            .position(Position::Absolute)
                            .left(0.0)
                            .right(0.0)
                            .bottom(0.0)
                            .height(2.0)
                            .background(move || c.get().fill)
                            .child(
                                div()
                                    .height(pct(100.0))
                                    .width(pct(100.0))
                                    .background(move || c.get().fg)
                                    .translate_x(move || {
                                        Calc::fraction(f32::from(file().progress.unwrap_or(0).min(100)) / 100.0 - 1.0)
                                    })
                                    .transition(Properties::TRANSFORM)
                                    .duration_ms(200.0),
                            )
                    },
                )),
        )
        .child(opener(lib, file, 30))
        .child(quiet(c, move || {
            let f = file();
            format!("{} · {}", crate::code::format_bytes(f.size), f.cited())
        }))
        .child(state_word(lib, file))
}

/// A list row: check, name and kind with citations, size, last use, state.
fn list_row(lib: Lib, file: impl Fn() -> LibraryFile + Copy + 'static) -> Div {
    let c = lib.c;
    let on = move || lib.is_selected(&file().id);
    let compact = move || lib.open.get().flatten().is_some();
    row(12.0)
        .named("file-library-row")
        .role(Role::ListItem)
        .height(52.0)
        .padding_x(16.0)
        .background(move || on().then(|| c.get().fill))
        .child(file_check(lib, file))
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(opener(lib, file, 60))
                .child(quiet(c, move || {
                    let f = file();
                    if compact() {
                        format!(
                            "{} · {} · {}",
                            f.kind_label(),
                            f.cited(),
                            crate::code::format_bytes(f.size)
                        )
                    } else {
                        format!("{} · {}", f.kind_label(), f.cited())
                    }
                })),
        )
        .child(show(
            move || !compact(),
            move || {
                row(12.0)
                    .child(
                        quiet(c, move || crate::code::format_bytes(file().size))
                            .width(64.0)
                            .text_align(TextAlign::Right),
                    )
                    .child(
                        quiet(c, move || {
                            file()
                                .last_used_at
                                .map_or_else(String::new, |at| super::ingest_parts::ago(lib.now.get(), at))
                        })
                        .width(84.0),
                    )
            },
        ))
        .child(state_word(lib, file).width(120.0))
}

/// The detail drawer: a non-modal dialog named with the file that takes focus when it opens.
fn drawer(lib: Lib, act: Rc<dyn Fn(LibraryAction, Vec<String>)>) -> Div {
    let c = lib.c;
    let file = move || {
        let id = lib.open.get().flatten().unwrap_or_default();
        lib.files
            .with(|f| f.iter().find(|x| x.id == id).cloned())
            .unwrap_or_else(|| LibraryFile::new("", "", 0))
    };
    let close = move || lib.open.set(None);
    let fact = move |name: &'static str, value: Rc<dyn Fn() -> Option<String>>| {
        let shown = value.clone();
        show(
            move || shown().is_some(),
            move || {
                let value = value.clone();
                row(8.0)
                    .justify_content(Justify::Between)
                    .text_size(13.0)
                    .child(quiet(c, move || name.to_owned()).text_size(13.0))
                    .child(text_bound(move || value().unwrap_or_default()).tabular_nums(true))
            },
        )
    };
    let el = col(12.0)
        .named("file-library-drawer")
        .role(Role::Dialog)
        .aria_label(move || Some(file().name))
        .track_focus(lib.drawer_focus)
        .focusable()
        .width(320.0)
        .flex_shrink(0.0)
        .padding(16.0)
        .border_left(1.0)
        .border_color(move || c.get().border)
        .on_key_down(move |e| match e.key {
            Key::Named(NamedKey::Escape) => {
                close();
                true
            }
            _ => false,
        })
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    text_bound(move || file().name)
                        .font_weight(600)
                        .text_size(14.0)
                        .truncate(true),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconSm)
                        .child(glyph(Icon::X, 14.0))
                        .into_div()
                        .named("file-library-close")
                        .aria_label("Close details")
                        .on_click(move |_| close()),
                ),
        )
        .child(page_preview(lib, file, 110.0))
        .child(state_word(lib, file))
        .child(show(
            move || file().error.is_some(),
            move || {
                text_bound(move || file().error.unwrap_or_default())
                    .named("file-library-error")
                    .text_size(13.0)
            },
        ))
        .child(
            col(8.0)
                .child(fact("Type", Rc::new(move || Some(file().kind_label()))))
                .child(fact(
                    "Size",
                    Rc::new(move || Some(crate::code::format_bytes(file().size))),
                ))
                .child(fact("Chunks", Rc::new(move || file().chunks.map(count))))
                .child(fact("Cited", Rc::new(move || Some(file().cited()))))
                .child(fact(
                    "Added",
                    Rc::new(move || {
                        let f = file();
                        f.added_at.map(|at| {
                            let when = super::ingest_parts::ago(lib.now.get(), at);
                            f.added_by.map_or(when.clone(), |by| format!("{when} by {by}"))
                        })
                    }),
                ))
                .child(fact(
                    "Last used",
                    Rc::new(move || {
                        file()
                            .last_used_at
                            .map(|at| super::ingest_parts::ago(lib.now.get(), at))
                    }),
                )),
        )
        .child(show(
            move || lib.data.with(|p| p.on_action.is_some() && !p.disabled),
            move || {
                let act = act.clone();
                row(6.0).flex_wrap(true).children(
                    [LibraryAction::Reindex, LibraryAction::Download, LibraryAction::Remove].map(move |a| {
                        let act = act.clone();
                        show(
                            move || lib.data.with(|p| p.actions.contains(&a)),
                            move || {
                                let act = act.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text(a.label()))
                                    .into_div()
                                    .named("file-library-drawer-action")
                                    .on_click(move |_| act(a, vec![gui::untrack(file).id]))
                            },
                        )
                    }),
                )
            },
        ));
    if crate::motion::reduced() {
        el.animation(crate::motion::fade_in(crate::motion::PANEL))
    } else {
        el.animation(slide_in())
    }
}

/// Grid or list: a radio group of two glyph buttons; arrow keys switch the view.
fn view_toggle(
    c: ChatcnHandle,
    current: impl Fn() -> LibraryView + Copy + 'static,
    pick: impl Fn(LibraryView) + Copy + 'static,
) -> Div {
    let handles = [FocusHandle::new(), FocusHandle::new()];
    let views = [
        (LibraryView::Grid, Icon::Layers, "Grid"),
        (LibraryView::List, Icon::ListChecks, "List"),
    ];
    row(2.0)
        .named("file-library-view")
        .role(Role::RadioGroup)
        .aria_label("View")
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .children(views.into_iter().enumerate().map(move |(k, (v, g, name))| {
            let on = move || current() == v;
            let i = Interaction::new();
            div()
                .named("file-library-view-option")
                .interaction(i)
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_checked(move || Some(if on() { gui::Toggled::True } else { gui::Toggled::False }))
                .track_focus(handles.get(k).copied().unwrap_or_default())
                .tab_stop(on)
                .size(26.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .background(move || on().then(|| c.get().card))
                .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| pick(v))
                .on_key_down(move |e| match e.key {
                    Key::Named(
                        NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown,
                    ) => {
                        let other = 1_usize.saturating_sub(k);
                        if let Some((v, _, _)) = views.get(other) {
                            pick(*v);
                        }
                        if let Some(h) = handles.get(other) {
                            h.focus();
                        }
                        true
                    }
                    _ => false,
                })
                .child(glyph(g, 14.0))
        }))
}
