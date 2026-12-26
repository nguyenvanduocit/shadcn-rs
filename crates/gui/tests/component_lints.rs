//! The lints of ADR-0028's "What lands at K4a" (ADR-0026), over the sources
//! of `gui`, `primitives` and `shadcn` (test modules and `tests.rs` files
//! aside), parsed with `syn`:
//!
//! - **Signal types** (all three crates): no `Signal<T>` whose `T` is or
//!   holds a cell (`Cell`, `RefCell`, `OnceCell`, `UnsafeCell`, the world
//!   cells, an atomic) or a lock (`Mutex`, `RwLock`), directly, through a
//!   pointer, or through the fields of a struct or enum the crates define
//!   (resolved by name: the file's own first, else the one of that name).
//!   A change inside such a value notifies nobody.
//! - **Captured shared cells** (`primitives`, `shadcn`): no closure
//!   captures a local bound to an `Rc<Cell>` or `Rc<RefCell>` (made with
//!   `Rc::new(Cell::new(…))`, typed so, or a clone of one): state that drives
//!   the view is in a signal.
//! - **The system clock and `rand`** (`primitives`, `shadcn`): no
//!   `SystemTime::now`, `Instant::now`, `Local::now`, `Utc::now` and no path
//!   into `rand`: time comes through `gui::clock`, randomness through
//!   `gui::random`, which tests and Scenarios drive.
//! - **The clippy bans**: `primitives` and `shadcn` keep their
//!   `clippy.toml` (`std::thread::spawn`, `std::fs`, `std::process`), the
//!   two files the same, with the root's test allowances.
//!
//! Each hit must be in its list with a reason; an entry matching no hit
//! fails (stale). A signal hit is one of its `T`'s own fields that holds a
//! cell (`Signal<P>: P.list`; the cell's name where `T` is one): an entry
//! reviews that field alone, so a new field holding a cell beside it is a
//! hit of its own (K4g r3). `LINT_WHY=1` prints each hit's path down to the
//! cell. A callback's signature (`fn(A) -> B`, `dyn Fn(A) -> B`) holds none
//! of its arguments or return.
//! The existing sites are listed with the milestone that
//! removes them (ADR-0028: M15 for the signal and clock sites, each S8
//! family's port for the captured cells).
//!
//! How names are resolved (K4g r2): each module's own `use` names (`Cell
//! as Slot`, `Instant as Clock`, `time::{self as t}`, a renamed `Signal`),
//! never a sibling's or its parent's; a path through `crate`, `self`,
//! `super`, a crate's name or a module of the crate (relative to the module
//! or its root) to the definition in that module, else, for a name a glob
//! or a re-export brings in, the file's own definition or the only one of
//! that name; a path from outside the three crates is never one of theirs.
//! The capture lint follows a cell through `let`, a clone, a downgrade and
//! a move, block by block (a name bound again to something else hides it
//! until its block ends), in functions, methods and trait default methods.
//! A clock read is any of `X::now()` and `<X>::now()` for the system,
//! chrono and jiff clocks, and any `.elapsed()` (in a macro's tokens too,
//! or called as `Instant::elapsed(&at)`).
//!
//! What it deliberately does not catch, short of a compiler's name
//! resolution and type inference (ADR-0028: revisit as a compiler lint if
//! the source lint misses a real leak):
//! - a signal whose `T` is inferred (`Signal::new(Rc::new(Cell::new(0)))`
//!   with no type written), or a type reached through a glob import or a
//!   `pub use` re-export when two definitions share its name;
//! - a cell a stored closure captured (a `Div`'s membership `Join`, which
//!   captures its list's `Members`), or one behind a `dyn Trait` (a
//!   component element's boxed body): their types name none of it;
//! - a new cell deeper inside a field already listed (an entry reviews the
//!   field and everything it holds);
//! - a cell captured through a field, a function's return, a pattern other
//!   than a name, a tuple or a typed name, or a closure parameter that
//!   shadows it;
//! - a `use` inside a function body, which counts as its whole module's;
//! - a clock read through a function of another crate under another name
//!   (a `pub use` of `Instant::now` as a free function), or a macro that
//!   expands to one without naming it.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a source that cannot be read or parsed is a failed test"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use syn::visit::Visit;

/// The engine-side bookkeeping a state keeps in world cells (ADR-0034, S7;
/// ADR-0035): written only by the part's own handlers, timers and layout
/// callbacks, in the world that made it, and refused in a check. A write
/// notifies nobody; each family's S8 port moves what a view follows into
/// signals and takes its entry out (not checked here, which binding reads
/// which cell).
const WORLD_CELLS: &str = "world cells of the part's own bookkeeping (ADR-0034 S7): written by its handlers, timers and layout callbacks in its own world, refused in a check; a write notifies nobody, so the family's S8 port moves what a view follows into signals";

/// A membership handle (`gui::Members`, or `primitives::Collection`, which
/// wraps one): found once the lint resolved `Collection` by path (K4g r2),
/// as it had resolved `Members`.
const MEMBERS: &str = "a handle into a layout-written membership list (`gui::Members`, which `primitives::Collection` wraps): layout writes the list and tells its own watchers; the signal holds the handle and never changes inside it";

/// A menu level's items: a membership list, and each row's measured size.
const MENU_ITEMS: &str = "the level's items: a membership handle (`primitives::Collection`; layout writes the list and tells its own watchers) and each row's measured size, a world cell layout writes (ADR-0034 S7); the signal holds the handles and never changes inside them";

/// A navigation menu item's handles into its menu.
const NAV_ITEM: &str = "the item's handle into its menu: its flags and its menu's `Nav` are the menu's own bookkeeping in world cells (ADR-0034 S7), its links a membership handle layout writes; the signal changes only as items register, never inside a handle";

/// A canvas object's body: what the object is, with its caches.
const CANVAS_BODY: &str = "each object's body (`canvas::Placed`): a path's flattened levels, made on its first draw behind a lock the render thread reads (a cache of the path the signal holds), and a text decoration chain's `&'static` count of links let go (the style interner's sweep): neither is what a reader is told of";

/// Existing `Signal<T>` whose `T` holds a cell, one entry for each of
/// `T`'s own fields that does (Codex K4g r3 h3 3): `(hit, why)`.
#[rustfmt::skip]
const SIGNAL_CELLS: &[(&str, &str)] = &[
    ("gui:text/ranges.rs: Signal<Option<Rc<Attached>>>: Attached.geometry", "the laid-out text a reference points at: its one cell, `DisplayText::source_graphemes`, is filled before the geometry is made and cannot change after; new geometry goes through the signal"),
    ("primitives:menu.rs: Signal<Level>: Level.opened_at", "where the pointer was as the level opened: written as it opens, read as a press is let go, to tell the press that opened it"),
    ("primitives:menu.rs: Signal<Level>: Level.owner_is_trigger", "whether the level's owner is its trigger: written while the root is set up and read as its content is made"),
    ("primitives:menu.rs: Signal<Level>: Level.subs", "the menus opened from this one: a `gui::Registry`, whose entries are a signal of their own that tells its readers; its cells are the bookkeeping listed under `Entries`"),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.subs", "the menus nested in this one, in a `gui::Registry`: asked untracked as focus moves and as a value is set, and its own signal tells whoever tracks it"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.by_keyboard", "whether the opening under way came from a key: written by `open` and taken by the content as it takes the focus"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.list_box", "the list's box as last measured: read by the pointer handler that tells inside from outside"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.pending_reveal", "whether the highlight a key moved is still to be scrolled to: taken once by the reveal"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.scroll_down_box", "the down button's box as last measured: read by the reveal and the pointer handler"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.scroll_up_box", "the up button's box as last measured: read by the reveal and the pointer handler"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.stepping", "the timer of a held scroll button, kept to be cancelled"),
    ("primitives:select.rs: Signal<Rc<Parts>>: Parts.viewport_box", "the viewport's box as last measured: read by the reveal and the pointer handler"),
    ("primitives:splitter.rs: Signal<State>: State.double_clicks", "what a double click on each handle runs: written as the parts are set up, read by the pointer handler"),
    ("primitives:splitter.rs: Signal<State>: State.family", "the groups laid out in one another's panels, shared by them all: its members are a `gui::Registry`, which tells its own readers, and what a drag crosses is a signal"),
    ("shadcn:theme/handle.rs: Signal<Groups>: Groups.corners", "the theme's radius as one `gui` Group: its cells keep the value as last read and the nodes that wait on it, and the group wakes those as the radius changes"),
    ("shadcn:theme/handle.rs: Signal<Groups>: Groups.inks", "the scheme and palette as one `gui` Group, which reads them again when a signal they read changes and wakes the nodes whose colours follow"),
    ("shadcn:theme/handle.rs: Signal<Groups>: Groups.layers", "the shadow scale as one `gui` Group: a cache of what its computed holds, with the list of nodes it wakes"),
    ("shadcn:sidebar.rs: Signal<std::rc::Rc<PageClaim>>: PageClaim.holder", "which menu button labelled the page last: read and written by the buttons' effects and cleanups alone; its going is told by `epoch`"),
    ("shadcn:sidebar.rs: Signal<std::rc::Rc<PageClaim>>: PageClaim.issued", "the last number given to a menu button: read and written as a button is set up"),
    ("primitives:accordion.rs: Signal<State<T>>: State.triggers", MEMBERS),
    ("primitives:listbox.rs: Signal<Rc<ListParts<T>>>: ListParts.items", MEMBERS),
    ("primitives:menubar.rs: Signal<Bar>: Bar.menus", "the bar's menus, a `gui::Registry` of their handles (its entries are a signal of their own, which tells its readers as menus register); each menu's `Level` is that menu's own state in world cells and a membership handle (ADR-0034 S7), each with its own owner; the bar's signal holds the registry and never changes inside it"),
    ("primitives:navigation_menu.rs: Signal<Collection<()>>: Collection.0", MEMBERS),
    ("primitives:pin_input.rs: Signal<Collection<usize>>: Collection.0", MEMBERS),
    ("primitives:stepper.rs: Signal<Collection<(usize, Availability)>>: Collection.0", MEMBERS),
    ("primitives:tree.rs: Signal<State<N, K>>: State.laid", MEMBERS),
    ("primitives:carousel.rs: Signal<Members<(usize, NodeRef)>>: Members.0", MEMBERS),
    ("primitives:carousel.rs: Signal<Members<SlideKey>>: Members.0", MEMBERS),
    ("primitives:command.rs: Signal<Members<CommandList>>: Members.0", MEMBERS),
    ("primitives:roving.rs: Signal<State<T>>: State.items", MEMBERS),
    ("primitives:splitter.rs: Signal<State>: State.handles", MEMBERS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.order", MEMBERS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.top", MEMBERS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.items", NAV_ITEM),
    ("primitives:menu.rs: Signal<Level>: Level.items", MENU_ITEMS),
    ("primitives:menu.rs: Signal<Level>: Level.active", "the level's highlight: a `gui::reactive::Selector` handle and a `Signal<Option<NodeRef>>`, both written through (`Highlight::set`) so their readers are told; the level's signal holds the handles and never changes inside them"),
    ("gui:reactive/selector.rs: Signal<Table<K>>: Table.=", "a selector's flag map in a world cell: the signal is only the selector's Copy, scope-owned slot for it, never set and read untracked; readers are told through the per-key `Signal<bool>` flags and the value signal, which `Selector::set` writes in one batch"),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.base", "a canvas world's base cache, in a world cell (ADR-0034 S7): a cache of what the signal holds, not state a reader is told of"),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.damage_list", "a canvas world's damage list, in a world cell (ADR-0034 S7): what the next paint redraws, not state a reader is told of"),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.snapshot", "a canvas world's snapshot, in a world cell (ADR-0034 S7): a cache of what the signal holds, not state a reader is told of"),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.unshaped", "the text a canvas world has left to shape, in a world cell (ADR-0034 S7): work under way, not state a reader is told of"),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.objects", CANVAS_BODY),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.lifted", CANVAS_BODY),
    ("gui:canvas/mod.rs: Signal<WorldState>: WorldState.pages", CANVAS_BODY),
    ("gui:chunk/plot.rs: Signal<SeriesState>: SeriesState.pages", "a series' pages, each behind a lock the GPU's copy reads (`chunk/series.rs` Page): written only by the series' own append and set, which go through `Signal::update`, so every reader is told"),
    ("gui:holder.rs: Signal<Entries<T>>: Entries.gone", "a registry's removal count, in a world cell (review r18): bookkeeping, never what a reader is told of"),
    ("gui:holder.rs: Signal<Entries<T>>: Entries.queued", "a registry's queued removals, in a world cell (review r18): bookkeeping, never what a reader is told of"),
    ("gui:holder.rs: Signal<Entries<T>>: Entries.readers", "a registry's count of reads under way, in a world cell (review r18): bookkeeping, never what a reader is told of"),
    ("gui:holder.rs: Signal<Entries<T>>: Entries.slots", "each registry slot's removed mark, in a world cell (review r18): bookkeeping of removals under way, never what a reader is told of"),
    ("gui:holder.rs: Signal<Entries<T>>: Entries.visits", "a registry's work count, in a world cell (review r18, for a test's bound): never what a reader is told of"),
    ("primitives:carousel.rs: Signal<State>: State.at", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.drag", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.pending", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.present", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.prune_work", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.rest", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.scrolling", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.settled", WORLD_CELLS),
    ("primitives:carousel.rs: Signal<State>: State.wheel", WORLD_CELLS),
    ("primitives:context_menu.rs: Signal<AreaState>: AreaState.area", WORLD_CELLS),
    ("primitives:context_menu.rs: Signal<AreaState>: AreaState.by_pointer", WORLD_CELLS),
    ("primitives:context_menu.rs: Signal<AreaState>: AreaState.delay", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.grace", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.grace_timer", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.heading", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.hit", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.inside", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.open_timer", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.over", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.pointer", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.sideways", WORLD_CELLS),
    ("primitives:menu.rs: Signal<Level>: Level.veto", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.at", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.click_closed", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.escape_closed", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.moved_open", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.moved_timer", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Flags>: Flags.touched", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.boxes", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.skip_next_close", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.skip_timer", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.skipped", WORLD_CELLS),
    ("primitives:navigation_menu.rs: Signal<Nav>: Nav.timer", WORLD_CELLS),
    ("primitives:roving.rs: Signal<State<T>>: State.pending", WORLD_CELLS),
    ("primitives:roving.rs: Signal<State<T>>: State.stop", WORLD_CELLS),
    ("primitives:scroll_area.rs: Signal<State>: State.sized", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.before_collapse", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.bounds", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.content", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.handle_boxes", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.init_size", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.inside", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.last", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.partners", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.stale", WORLD_CELLS),
    ("primitives:splitter.rs: Signal<State>: State.told", WORLD_CELLS),
    ("primitives:tabs.rs: Signal<State>: State.asked", WORLD_CELLS),
];

/// Existing closures in `primitives` and `shadcn` capturing an `Rc<Cell>`
/// or `Rc<RefCell>`: `(hit, why)`. ADR-0028: they move into signals in S8,
/// family by family, and the lint is on for a family from its port.
#[rustfmt::skip]
const CAPTURED_CELLS: &[(&str, &str)] = &[
];

/// Existing reads of the system clock or `rand`: `(hit, why)`.
#[rustfmt::skip]
const CLOCKS: &[(&str, &str)] = &[];

/// A cell or a lock, by its type's name.
fn is_cell(name: &str) -> bool {
    matches!(
        name,
        "Cell"
            | "RefCell"
            | "OnceCell"
            | "UnsafeCell"
            | "WorldCell"
            | "WorldRefCell"
            | "Mutex"
            | "RwLock"
            | "OnceLock"
            | "LazyLock"
            | "LazyCell"
    ) || name.starts_with("Atomic")
}

fn is_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg")
            && a.parse_args::<TokenStream>()
                .is_ok_and(|t| t.into_iter().any(|t| matches!(t, TokenTree::Ident(i) if i == "test")))
    })
}

/// A type, as a short text: its path's idents and arguments.
fn render(t: &syn::Type) -> String {
    match t {
        syn::Type::Path(p) => p
            .path
            .segments
            .iter()
            .map(|s| match &s.arguments {
                syn::PathArguments::AngleBracketed(a) => {
                    let args: Vec<String> = a
                        .args
                        .iter()
                        .map(|g| match g {
                            syn::GenericArgument::Type(t) => render(t),
                            _ => "_".to_owned(),
                        })
                        .collect();
                    format!("{}<{}>", s.ident, args.join(", "))
                }
                _ => s.ident.to_string(),
            })
            .collect::<Vec<_>>()
            .join("::"),
        syn::Type::Reference(r) => format!("&{}", render(&r.elem)),
        syn::Type::Tuple(t) => format!("({})", t.elems.iter().map(render).collect::<Vec<_>>().join(", ")),
        syn::Type::Slice(s) => format!("[{}]", render(&s.elem)),
        syn::Type::Array(a) => format!("[{}; _]", render(&a.elem)),
        _ => "_".to_owned(),
    }
}

/// One parsed source: its crate, its path under `src`, its syntax.
struct Source {
    krate: &'static str,
    file: String,
    syntax: syn::File,
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("src")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        // The verdict tool's npm packages: 154,000 files, none of them ours.
        if path.ends_with("node_modules") {
            continue;
        }
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn sources() -> Vec<Source> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = Vec::new();
    for krate in ["gui", "primitives", "shadcn"] {
        let root = crates.join(krate).join("src");
        let mut paths = Vec::new();
        files(&root, &mut paths);
        for path in paths.into_iter().filter(|path| !path.ends_with("tests.rs")) {
            let file = path
                .strip_prefix(&root)
                .expect("under src")
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path).expect("source");
            let syntax = syn::parse_file(&text).expect("every source parses");
            all.push(Source { krate, file, syntax });
        }
    }
    all
}

/// A module: its crate (`gui`, `primitives`, `shadcn`; empty for a
/// fixture) and its path from the crate's root.
type Module = (String, Vec<String>);

/// The module a source is, from its name `crate:dir/file.rs`
/// (`gui:chunk/plot.rs`: `chunk::plot`; `lib.rs` and `mod.rs`: their
/// directory's).
fn file_module(at: &str) -> Module {
    let (krate, file) = at.split_once(':').unwrap_or(("", at));
    let file = file.strip_suffix(".rs").unwrap_or(file);
    let mut segs: Vec<String> = file.split('/').map(str::to_owned).collect();
    if segs
        .last()
        .is_some_and(|s| matches!(s.as_str(), "lib" | "main" | "mod"))
    {
        segs.pop();
    }
    (krate.to_owned(), segs)
}

/// The names each module of a file brings in with `use`, each with the
/// path it stands for (`use std::cell::Cell as Slot`: `Slot` is
/// `std::cell::Cell`; `use std::time::{self as t}`: `t` is `std::time`), by
/// module: a module's `use` is its own, never a sibling's or its parent's
/// (a function body's `use` counts as its module's). Test modules aside.
#[derive(Default)]
struct Aliases(BTreeMap<Vec<String>, BTreeMap<String, Vec<String>>>);

impl Aliases {
    /// Those of `file`, whose own module is `root`.
    fn of(file: &syn::File, root: &[String]) -> Self {
        let mut aliases = Self::default();
        let mut v = UseVisit {
            out: &mut aliases,
            module: root.to_vec(),
        };
        v.visit_file(file);
        aliases
    }

    /// The names module `module` brings in.
    fn scope(&self, module: &[String]) -> Scope<'_> {
        Scope(self.0.get(module))
    }
}

/// The names one module brings in with `use` ([`Aliases`]).
#[derive(Clone, Copy)]
struct Scope<'a>(Option<&'a BTreeMap<String, Vec<String>>>);

impl Scope<'_> {
    /// The path `name` stands for, if a `use` brings it in.
    fn get(&self, name: &str) -> Option<&Vec<String>> {
        self.0.and_then(|m| m.get(name))
    }

    /// The last segment of what `name` stands for: `Cell` for `Slot` above,
    /// `name` itself when no `use` renames it.
    fn last<'n>(&'n self, name: &'n str) -> &'n str {
        self.get(name).and_then(|p| p.last()).map_or(name, String::as_str)
    }

    /// `segs` with its first segment put back to the path it stands for.
    fn expand(&self, segs: &[String]) -> Vec<String> {
        match segs.split_first() {
            Some((first, rest)) => match self.get(first) {
                Some(full) => full.iter().chain(rest).cloned().collect(),
                None => segs.to_vec(),
            },
            None => Vec::new(),
        }
    }
}

/// The `use` items of a file, into its [`Aliases`], by module.
struct UseVisit<'a> {
    out: &'a mut Aliases,
    module: Vec<String>,
}

impl<'a> Visit<'a> for UseVisit<'_> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        if !is_test(&m.attrs) {
            self.module.push(m.ident.to_string());
            syn::visit::visit_item_mod(self, m);
            self.module.pop();
        }
    }

    fn visit_item_use(&mut self, u: &'a syn::ItemUse) {
        fn walk(t: &syn::UseTree, prefix: &mut Vec<String>, out: &mut BTreeMap<String, Vec<String>>) {
            match t {
                syn::UseTree::Path(p) => {
                    prefix.push(p.ident.to_string());
                    walk(&p.tree, prefix, out);
                    prefix.pop();
                }
                syn::UseTree::Name(n) if n.ident != "self" => {
                    let mut full = prefix.clone();
                    full.push(n.ident.to_string());
                    out.insert(n.ident.to_string(), full);
                }
                syn::UseTree::Rename(r) if r.rename != "_" => {
                    let mut full = prefix.clone();
                    if r.ident != "self" {
                        full.push(r.ident.to_string());
                    }
                    out.insert(r.rename.to_string(), full);
                }
                syn::UseTree::Group(g) => g.items.iter().for_each(|i| walk(i, prefix, out)),
                syn::UseTree::Name(_) | syn::UseTree::Rename(_) | syn::UseTree::Glob(_) => {}
            }
        }
        if !is_test(&u.attrs) {
            let out = self.out.0.entry(self.module.clone()).or_default();
            walk(&u.tree, &mut Vec::new(), out);
        }
    }
}

/// One struct, enum or alias the sources define: the file and module it
/// is in, and the types of its fields (an alias: its type).
struct Def {
    at: String,
    module: Module,
    name: String,
    fields: Vec<(String, syn::Type)>,
}

/// The definitions of the sources, by module path and by name; each
/// file's `use` names, by module; and the modules there are.
#[derive(Default)]
struct Defs {
    all: Vec<Def>,
    by_path: BTreeMap<(Module, String), usize>,
    by_name: BTreeMap<String, Vec<usize>>,
    uses: BTreeMap<String, Aliases>,
    modules: BTreeSet<Module>,
}

/// The three crates, by the name a path starts with.
fn is_crate(name: &str) -> bool {
    matches!(name, "gui" | "primitives" | "shadcn")
}

impl Defs {
    fn of(sources: &[(String, &syn::File)]) -> Self {
        let mut defs = Self::default();
        for (at, file) in sources {
            let module = file_module(at);
            defs.modules.insert(module.clone());
            defs.uses.insert(at.clone(), Aliases::of(file, &module.1));
            let mut v = DefVisit {
                at,
                module,
                defs: &mut defs,
            };
            v.visit_file(file);
        }
        defs
    }

    /// The definition module `module` brings in as `name` with a `use`
    /// (`gui::Members`, which gui's root re-exports from its own module).
    fn imported(&self, module: &Module, name: &str) -> Option<usize> {
        self.uses
            .iter()
            .filter(|(at, _)| file_module(at).0 == module.0)
            .find_map(|(at, uses)| self.resolve(uses.scope(&module.1).get(name)?, module, at))
    }

    /// The definition `name` names, seen from `at`, when no path says
    /// which (a glob import): its own file's, else the only one of that
    /// name.
    fn find(&self, name: &str, at: &str) -> Option<usize> {
        let all = self.by_name.get(name)?;
        all.iter()
            .copied()
            .find(|i| self.all.get(*i).is_some_and(|d| d.at == at))
            .or_else(|| if all.len() == 1 { all.first().copied() } else { None })
    }

    /// The definition the path `segs` (its `use` names resolved) names,
    /// written in module `from` of file `at`: by its module path (`crate`,
    /// `self`, `super`, a crate's name, or a module of the crate, relative
    /// to `from` or to its root), else by name ([`Self::find`]). `None`
    /// for a path from outside the three crates (`accesskit::Live`): never
    /// one of theirs of the same name.
    fn resolve(&self, segs: &[String], from: &Module, at: &str) -> Option<usize> {
        let (name, dirs) = segs.split_last()?;
        let (krate, here) = from;
        let exact = |k: &str, m: Vec<String>| self.by_path.get(&((k.to_owned(), m), name.clone())).copied();
        let Some((first, rest)) = dirs.split_first() else {
            return exact(krate, here.clone()).or_else(|| self.find(name, at));
        };
        let module = match first.as_str() {
            "crate" => Some((krate.clone(), rest.to_vec())),
            "self" => Some((krate.clone(), here.iter().chain(rest).cloned().collect())),
            "super" => {
                let mut m = here.clone();
                m.pop();
                let mut rest = rest;
                while let Some((s, more)) = rest.split_first()
                    && s == "super"
                {
                    m.pop();
                    rest = more;
                }
                Some((krate.clone(), m.into_iter().chain(rest.iter().cloned()).collect()))
            }
            c if is_crate(c) => Some((c.to_owned(), rest.to_vec())),
            _ => {
                let local: Vec<String> = here.iter().chain(dirs).cloned().collect();
                if self
                    .modules
                    .contains(&(krate.clone(), here.iter().chain([first]).cloned().collect()))
                {
                    Some((krate.clone(), local))
                } else if self.modules.contains(&(krate.clone(), vec![first.clone()])) {
                    Some((krate.clone(), dirs.to_vec()))
                } else {
                    None
                }
            }
        }?;
        exact(&module.0, module.1.clone())
            .or_else(|| self.imported(&module, name))
            .or_else(|| self.find(name, at))
    }

    /// Every way `t`, written in module `from` of file `at` (its `use`
    /// names resolved), is or holds a cell: for each, the fields from
    /// `t`'s down to the cell (`Def.field`, each definition's fields seen
    /// from its own module), and the cell's name. Below `t`'s own fields
    /// each definition is walked once (`seen`), so a cell two paths reach
    /// is found by the first; each of `t`'s own fields is walked afresh
    /// (`top`), so every one that reaches a cell is found (Codex K4g r3 h3
    /// 3: an entry reviews a field, not a type).
    fn cell_paths(
        &self,
        t: &syn::Type,
        from: &Module,
        at: &str,
        seen: &mut BTreeSet<usize>,
        top: bool,
    ) -> Vec<Vec<String>> {
        let none = Aliases::default();
        let scope = self.uses.get(at).unwrap_or(&none).scope(&from.1);
        let mut paths = Vec::new();
        Paths(&mut paths).visit_type(t);
        let mut out = Vec::new();
        for segs in &paths {
            let segs = scope.expand(segs);
            let Some(n) = segs.last() else { continue };
            if is_cell(n) {
                out.push(vec![n.clone()]);
                continue;
            }
            let Some(i) = self.resolve(&segs, from, at) else {
                continue;
            };
            if !seen.insert(i) {
                continue;
            }
            let Some(def) = self.all.get(i) else { continue };
            for (field, f) in &def.fields {
                let mut own = seen.clone();
                let seen = if top { &mut own } else { &mut *seen };
                for mut path in self.cell_paths(f, &def.module, &def.at, seen, false) {
                    path.insert(0, format!("{}.{field}", def.name));
                    out.push(path);
                }
            }
        }
        out
    }
}

/// Every path a type names, each by its segments' idents (`Rc<Cell<u8>>`:
/// `Rc`, then `Cell`, then `u8`).
struct Paths<'a>(&'a mut Vec<Vec<String>>);

impl<'a> Visit<'a> for Paths<'_> {
    fn visit_path(&mut self, p: &'a syn::Path) {
        self.0.push(p.segments.iter().map(|s| s.ident.to_string()).collect());
        syn::visit::visit_path(self, p);
    }

    /// A callback's signature is not what a value holds: a `fn` pointer's,
    /// or a `dyn Fn(A) -> B`'s, arguments and return are the caller's
    /// (Codex K4g r3 h3 2). What a stored closure captured has no type
    /// here at all.
    fn visit_type_bare_fn(&mut self, _: &'a syn::TypeBareFn) {}

    fn visit_parenthesized_generic_arguments(&mut self, _: &'a syn::ParenthesizedGenericArguments) {}

    /// A `dyn Trait` or `impl Trait` names traits, never what holds them:
    /// its concrete type is unseen here (a trait is no definition, and a
    /// struct that shares its name is not it: `Box<dyn Mount>` is no
    /// `value::Mount`).
    fn visit_type_trait_object(&mut self, _: &'a syn::TypeTraitObject) {}

    fn visit_type_impl_trait(&mut self, _: &'a syn::TypeImplTrait) {}
}

struct DefVisit<'d> {
    at: &'d str,
    module: Module,
    defs: &'d mut Defs,
}

impl DefVisit<'_> {
    fn add(&mut self, name: &syn::Ident, fields: Vec<(String, syn::Type)>) {
        let i = self.defs.all.len();
        self.defs.all.push(Def {
            at: self.at.to_owned(),
            module: self.module.clone(),
            name: name.to_string(),
            fields,
        });
        self.defs.by_path.insert((self.module.clone(), name.to_string()), i);
        self.defs.by_name.entry(name.to_string()).or_default().push(i);
    }
}

impl<'a> Visit<'a> for DefVisit<'_> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        if !is_test(&m.attrs) {
            // A module declared here, inline or in a file of its own.
            self.module.1.push(m.ident.to_string());
            self.defs.modules.insert(self.module.clone());
            syn::visit::visit_item_mod(self, m);
            self.module.1.pop();
        }
    }

    fn visit_item_struct(&mut self, s: &'a syn::ItemStruct) {
        if !is_test(&s.attrs) {
            self.add(&s.ident, named_fields(&s.fields, ""));
        }
    }

    fn visit_item_enum(&mut self, e: &'a syn::ItemEnum) {
        if !is_test(&e.attrs) {
            let types = e
                .variants
                .iter()
                .flat_map(|v| named_fields(&v.fields, &format!("{}.", v.ident)))
                .collect();
            self.add(&e.ident, types);
        }
    }

    fn visit_item_type(&mut self, t: &'a syn::ItemType) {
        if !is_test(&t.attrs) {
            self.add(&t.ident, vec![("=".to_owned(), (*t.ty).clone())]);
        }
    }
}

/// Each field's name (its index in a tuple), after `prefix` (an enum's
/// variant), with its type.
fn named_fields(fields: &syn::Fields, prefix: &str) -> Vec<(String, syn::Type)> {
    fields
        .iter()
        .enumerate()
        .map(|(n, f)| {
            let name = f.ident.as_ref().map_or_else(|| n.to_string(), ToString::to_string);
            (format!("{prefix}{name}"), f.ty.clone())
        })
        .collect()
}

/// The `Signal<T>` types written in a file whose `T` holds a cell (a
/// `Signal` under another name a `use` gives it too).
struct SignalVisit<'d> {
    at: &'d str,
    module: Module,
    defs: &'d Defs,
    hits: BTreeSet<String>,
}

impl<'a> Visit<'a> for SignalVisit<'_> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        if !is_test(&m.attrs) {
            self.module.1.push(m.ident.to_string());
            syn::visit::visit_item_mod(self, m);
            self.module.1.pop();
        }
    }

    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        if !is_test(&f.attrs) {
            syn::visit::visit_item_fn(self, f);
        }
    }

    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        if !is_test(&i.attrs) {
            syn::visit::visit_item_impl(self, i);
        }
    }

    fn visit_path_segment(&mut self, s: &'a syn::PathSegment) {
        let none = Aliases::default();
        let scope = self.defs.uses.get(self.at).unwrap_or(&none).scope(&self.module.1);
        let ident = s.ident.to_string();
        if scope.last(&ident) == "Signal"
            && let syn::PathArguments::AngleBracketed(a) = &s.arguments
            && let Some(syn::GenericArgument::Type(t)) = a.args.first()
        {
            for path in self
                .defs
                .cell_paths(t, &self.module, self.at, &mut BTreeSet::new(), true)
            {
                let hit = format!("{}: Signal<{}>: {}", self.at, render(t), path[0]);
                if std::env::var_os("LINT_WHY").is_some() {
                    eprintln!("{hit}: {}", path.join(" > "));
                }
                self.hits.insert(hit);
            }
        }
        syn::visit::visit_path_segment(self, s);
    }
}

/// Every `Signal<T>` hit of `sources`, each `crate:file: Signal<T>: step`:
/// one for each of `T`'s own fields that holds a cell (`Def.field`), or the
/// cell itself where `T` is one.
fn signal_hits(sources: &[(String, &syn::File)]) -> BTreeSet<String> {
    let defs = Defs::of(sources);
    let mut hits = BTreeSet::new();
    for (at, file) in sources {
        let mut v = SignalVisit {
            at,
            module: file_module(at),
            defs: &defs,
            hits: BTreeSet::new(),
        };
        v.visit_file(file);
        hits.extend(v.hits);
    }
    hits
}

/// A path's segments, its `use` renames resolved (`Slot::new` with `Cell
/// as Slot`: `std::cell::Cell::new`).
fn resolved(path: &syn::Path, uses: Scope<'_>) -> Vec<String> {
    let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
    uses.expand(&segs)
}

/// Whether an expression makes an `Rc` of a cell: `Rc::new(Cell::new(…))`,
/// `Rc::new(RefCell::new(…))` (paths qualified or not, renamed or not).
fn makes_shared_cell(e: &syn::Expr, uses: Scope<'_>) -> bool {
    let syn::Expr::Call(call) = e else { return false };
    let syn::Expr::Path(f) = &*call.func else { return false };
    let segs = resolved(&f.path, uses);
    let is_rc_new = segs.ends_with(&["Rc".to_owned(), "new".to_owned()]);
    is_rc_new
        && call.args.first().is_some_and(|a| {
            let syn::Expr::Call(inner) = a else { return false };
            let syn::Expr::Path(g) = &*inner.func else { return false };
            resolved(&g.path, uses).iter().rev().nth(1).is_some_and(|s| is_cell(s))
        })
}

/// Whether a type written is `Rc<…cell…>` (or `Weak`): the last segment of
/// each path, renames resolved (`std::rc::Rc<std::cell::Cell<u8>>`,
/// `Rc<Slot<u8>>` with `Cell as Slot`).
fn is_shared_cell_type(t: &syn::Type, uses: Scope<'_>) -> bool {
    let last = |p: &syn::TypePath| {
        p.path
            .segments
            .last()
            .map(|s| uses.last(&s.ident.to_string()).to_owned())
    };
    let syn::Type::Path(p) = t else { return false };
    let Some(outer) = p.path.segments.last() else {
        return false;
    };
    matches!(last(p).as_deref(), Some("Rc" | "Weak"))
        && match &outer.arguments {
            syn::PathArguments::AngleBracketed(a) => a.args.iter().any(|g| match g {
                syn::GenericArgument::Type(syn::Type::Path(inner)) => last(inner).is_some_and(|n| is_cell(&n)),
                _ => false,
            }),
            _ => false,
        }
}

/// The idents an expression names as a single-segment path.
struct Idents<'a>(&'a mut BTreeSet<String>);

impl<'a> Visit<'a> for Idents<'_> {
    fn visit_expr_path(&mut self, p: &'a syn::ExprPath) {
        if let Some(i) = p.path.get_ident() {
            self.0.insert(i.to_string());
        }
        syn::visit::visit_expr_path(self, p);
    }

    fn visit_macro(&mut self, m: &'a syn::Macro) {
        fn walk(t: TokenStream, out: &mut BTreeSet<String>) {
            for t in t {
                match t {
                    TokenTree::Ident(i) => {
                        out.insert(i.to_string());
                    }
                    TokenTree::Group(g) => walk(g.stream(), out),
                    _ => {}
                }
            }
        }
        walk(m.tokens.clone(), self.0);
    }
}

/// The closures of one function body that name a local holding an
/// `Rc<Cell>` or `Rc<RefCell>` (or a `Weak` of one), block by block: a
/// `let` that binds the name again to something else hides it until its
/// block ends.
struct CaptureVisit<'d> {
    at: &'d str,
    uses: Scope<'d>,
    function: String,
    shared: BTreeSet<String>,
    hits: BTreeSet<String>,
}

impl CaptureVisit<'_> {
    /// Whether `e` hands on a tracked local: `Rc::clone(&x)`, `x.clone()`,
    /// `Rc::downgrade(&x)`, or `x` itself (a move).
    fn clones_shared(&self, e: &syn::Expr) -> bool {
        let named = |e: &syn::Expr| {
            let mut ids = BTreeSet::new();
            Idents(&mut ids).visit_expr(e);
            ids.iter().any(|i| self.shared.contains(i))
        };
        match e {
            syn::Expr::Call(c) => {
                matches!(&*c.func, syn::Expr::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "clone" || s.ident == "downgrade"))
                    && c.args.iter().any(named)
            }
            syn::Expr::MethodCall(m) => m.method == "clone" && named(&m.receiver),
            syn::Expr::Path(p) => p.path.get_ident().is_some_and(|i| self.shared.contains(&i.to_string())),
            _ => false,
        }
    }

    fn bind(&mut self, pat: &syn::Pat, init: Option<&syn::Expr>) {
        match pat {
            syn::Pat::Ident(i) => {
                let name = i.ident.to_string();
                if init.is_some_and(|e| makes_shared_cell(e, self.uses) || self.clones_shared(e)) {
                    self.shared.insert(name);
                } else {
                    // Bound again to something else: the one before is hidden.
                    self.shared.remove(&name);
                }
            }
            syn::Pat::Type(t) => {
                if is_shared_cell_type(&t.ty, self.uses)
                    && let syn::Pat::Ident(i) = &*t.pat
                {
                    self.shared.insert(i.ident.to_string());
                } else {
                    self.bind(&t.pat, init);
                }
            }
            syn::Pat::Tuple(t) => {
                // `let (a, b) = (Rc::clone(&x), y)`: element by element.
                if let Some(syn::Expr::Tuple(es)) = init {
                    for (p, e) in t.elems.iter().zip(es.elems.iter()) {
                        self.bind(p, Some(e));
                    }
                }
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for CaptureVisit<'_> {
    fn visit_local(&mut self, l: &'a syn::Local) {
        syn::visit::visit_local(self, l);
        self.bind(&l.pat, l.init.as_ref().map(|i| &*i.expr));
    }

    /// A block's bindings end with it.
    fn visit_block(&mut self, b: &'a syn::Block) {
        let outer = self.shared.clone();
        syn::visit::visit_block(self, b);
        self.shared = outer;
    }

    fn visit_expr_closure(&mut self, c: &'a syn::ExprClosure) {
        let mut ids = BTreeSet::new();
        Idents(&mut ids).visit_expr(&c.body);
        for name in ids.intersection(&self.shared) {
            self.hits
                .insert(format!("{}: {} captures {name}", self.at, self.function));
        }
        syn::visit::visit_expr_closure(self, c);
    }

    fn visit_item(&mut self, _: &'a syn::Item) {
        // A nested item is a function of its own (`FnVisit`).
    }
}

/// Every function of a file, each body walked by [`CaptureVisit`].
struct FnVisit<'d> {
    at: &'d str,
    uses: &'d Aliases,
    module: Vec<String>,
    hits: BTreeSet<String>,
    owner: Option<String>,
}

impl FnVisit<'_> {
    fn body(&mut self, name: &syn::Ident, block: &syn::Block) {
        let function = match &self.owner {
            Some(o) => format!("{o}::{name}"),
            None => name.to_string(),
        };
        let mut v = CaptureVisit {
            at: self.at,
            uses: self.uses.scope(&self.module),
            function,
            shared: BTreeSet::new(),
            hits: BTreeSet::new(),
        };
        v.visit_block(block);
        self.hits.extend(v.hits);
    }
}

impl<'a> Visit<'a> for FnVisit<'_> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        if !is_test(&m.attrs) {
            self.module.push(m.ident.to_string());
            syn::visit::visit_item_mod(self, m);
            self.module.pop();
        }
    }

    fn visit_item_trait(&mut self, t: &'a syn::ItemTrait) {
        if is_test(&t.attrs) {
            return;
        }
        let before = self.owner.replace(t.ident.to_string());
        syn::visit::visit_item_trait(self, t);
        self.owner = before;
    }

    /// A trait's default method.
    fn visit_trait_item_fn(&mut self, f: &'a syn::TraitItemFn) {
        if !is_test(&f.attrs)
            && let Some(block) = &f.default
        {
            self.body(&f.sig.ident, block);
        }
    }

    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        if !is_test(&f.attrs) {
            self.body(&f.sig.ident, &f.block);
            syn::visit::visit_item_fn(self, f);
        }
    }

    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        if is_test(&i.attrs) {
            return;
        }
        let before = self.owner.take();
        self.owner = Some(render(&i.self_ty));
        syn::visit::visit_item_impl(self, i);
        self.owner = before;
    }

    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) {
        if !is_test(&f.attrs) {
            self.body(&f.sig.ident, &f.block);
        }
    }
}

fn capture_hits(sources: &[(String, &syn::File)]) -> BTreeSet<String> {
    let mut hits = BTreeSet::new();
    for (at, file) in sources {
        let module = file_module(at).1;
        let uses = Aliases::of(file, &module);
        let mut v = FnVisit {
            at,
            uses: &uses,
            module,
            hits: BTreeSet::new(),
            owner: None,
        };
        v.visit_file(file);
        hits.extend(v.hits);
    }
    hits
}

/// Reads of the system clock and paths into `rand`.
struct ClockVisit<'d> {
    at: &'d str,
    uses: &'d Aliases,
    module: Vec<String>,
    hits: BTreeSet<String>,
    /// What the walk looks for: the clock, or the engine's gate.
    lint: Lint,
}

/// The two path lints one walk serves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lint {
    /// The system clock or rand.
    Clock,
    /// The engine's gate into user code (ADR-0036, D045): its kinds, its
    /// rules, what it keeps and the owners it asks are the engine's; a
    /// component names none of them, whatever it registers.
    Gate,
}

/// The gate's names, each under `gui::engine` (or `gui::reactive` for an
/// owner): a path naming one, written in full or through a `use`, is a hit.
const GATE_NAMES: &[&str] = &[
    "Site",
    "HeldAs",
    "Hold",
    "Stored",
    "Kept",
    "reach",
    "call_out",
    "call_out_of",
    "hold",
    "ruled",
    "stored_kinds",
    "GateFault",
    "inject",
    "held_asks",
    "OwnerId",
];

impl ClockVisit<'_> {
    /// A path, its first segment's `use` rename resolved in its own module
    /// (`Clock::now` with `Instant as Clock`: `std::time::Instant::now`).
    fn path(&mut self, segs: &[String]) {
        let segs = self.uses.scope(&self.module).expand(segs);
        self.full_path(&segs);
    }

    fn full_path(&mut self, segs: &[String]) {
        if self.lint == Lint::Gate {
            for w in segs.windows(2) {
                // `use gui::engine::*` too: every gate name in reach, unseen.
                if matches!(w[0].as_str(), "engine" | "reactive")
                    && (w[1] == "*" || GATE_NAMES.contains(&w[1].as_str()))
                {
                    self.hits.insert(format!("{}: {}::{}", self.at, w[0], w[1]));
                }
            }
            return;
        }
        if segs.first().is_some_and(|s| s == "rand") {
            self.hits.insert(format!("{}: rand", self.at));
        }
        for w in segs.windows(2) {
            if w[1] == "now"
                && matches!(
                    w[0].as_str(),
                    "SystemTime" | "Instant" | "Local" | "Utc" | "Timestamp" | "Zoned"
                )
            {
                self.hits.insert(format!("{}: {}::now", self.at, w[0]));
            }
            // `Instant::elapsed(&at)`: the method called as a path.
            if w[1] == "elapsed" && matches!(w[0].as_str(), "SystemTime" | "Instant") {
                self.hits.insert(format!("{}: elapsed", self.at));
            }
        }
    }
}

/// Whether `tokens` (a macro's, at any depth) call `.elapsed()`.
fn calls_elapsed(tokens: TokenStream) -> bool {
    let all: Vec<TokenTree> = tokens.into_iter().collect();
    all.windows(3).any(|w| {
        matches!(&w[0], TokenTree::Punct(p) if p.as_char() == '.')
            && matches!(&w[1], TokenTree::Ident(i) if i == "elapsed")
            && matches!(&w[2], TokenTree::Group(g) if g.delimiter() == proc_macro2::Delimiter::Parenthesis && g.stream().is_empty())
    }) || all.iter().any(|t| matches!(t, TokenTree::Group(g) if calls_elapsed(g.stream())))
}

impl<'a> Visit<'a> for ClockVisit<'_> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        if !is_test(&m.attrs) {
            self.module.push(m.ident.to_string());
            syn::visit::visit_item_mod(self, m);
            self.module.pop();
        }
    }

    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        if !is_test(&f.attrs) {
            syn::visit::visit_item_fn(self, f);
        }
    }

    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        if !is_test(&i.attrs) {
            syn::visit::visit_item_impl(self, i);
        }
    }

    fn visit_path(&mut self, p: &'a syn::Path) {
        let segs: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        self.path(&segs);
        syn::visit::visit_path(self, p);
    }

    /// `<Instant>::now()`: the qualified self's path, then the rest.
    fn visit_expr_path(&mut self, e: &'a syn::ExprPath) {
        if let Some(q) = &e.qself
            && q.position == 0
            && let syn::Type::Path(t) = &*q.ty
        {
            let segs: Vec<String> = t
                .path
                .segments
                .iter()
                .chain(&e.path.segments)
                .map(|s| s.ident.to_string())
                .collect();
            self.path(&segs);
        }
        syn::visit::visit_expr_path(self, e);
    }

    /// `x.elapsed()`, whatever `x` is (`UNIX_EPOCH`, a kept `Instant` or
    /// `SystemTime`): the system clock read, its type unseen by a lint
    /// that reads names; the standard library has no other `elapsed`.
    fn visit_expr_method_call(&mut self, m: &'a syn::ExprMethodCall) {
        if self.lint == Lint::Clock && m.method == "elapsed" && m.args.is_empty() {
            self.hits.insert(format!("{}: elapsed", self.at));
        }
        syn::visit::visit_expr_method_call(self, m);
    }

    fn visit_use_tree(&mut self, t: &'a syn::UseTree) {
        fn walk(t: &syn::UseTree, prefix: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
            match t {
                syn::UseTree::Path(p) => {
                    prefix.push(p.ident.to_string());
                    walk(&p.tree, prefix, out);
                    prefix.pop();
                }
                syn::UseTree::Name(n) => {
                    let mut full = prefix.clone();
                    full.push(n.ident.to_string());
                    out.push(full);
                }
                syn::UseTree::Rename(r) => {
                    let mut full = prefix.clone();
                    full.push(r.ident.to_string());
                    out.push(full);
                }
                syn::UseTree::Glob(_) => {
                    let mut full = prefix.clone();
                    full.push("*".to_owned());
                    out.push(full);
                }
                syn::UseTree::Group(g) => g.items.iter().for_each(|i| walk(i, prefix, out)),
            }
        }
        let mut all = Vec::new();
        walk(t, &mut Vec::new(), &mut all);
        // A `use` path is written in full: no rename to resolve.
        for p in all {
            self.full_path(&p);
        }
    }

    fn visit_macro(&mut self, m: &'a syn::Macro) {
        // Paths inside a macro's tokens (`format!("{:?}", Instant::now())`).
        let mut flat = Vec::new();
        fn walk(t: TokenStream, out: &mut Vec<String>) {
            for t in t {
                match t {
                    TokenTree::Ident(i) => out.push(i.to_string()),
                    TokenTree::Group(g) => walk(g.stream(), out),
                    TokenTree::Punct(p) if p.as_char() == ':' => {}
                    TokenTree::Punct(_) | TokenTree::Literal(_) => out.push(String::new()),
                }
            }
        }
        walk(m.tokens.clone(), &mut flat);
        // Each renamed ident put back to what it stands for.
        let scope = self.uses.scope(&self.module);
        let expanded: Vec<String> = flat
            .iter()
            .flat_map(|t| scope.get(t).cloned().unwrap_or_else(|| vec![t.clone()]))
            .collect();
        self.full_path(&expanded);
        if self.lint == Lint::Clock && calls_elapsed(m.tokens.clone()) {
            self.hits.insert(format!("{}: elapsed", self.at));
        }
        syn::visit::visit_macro(self, m);
    }
}

fn clock_hits(sources: &[(String, &syn::File)]) -> BTreeSet<String> {
    path_hits(sources, Lint::Clock)
}

/// Where a component names the engine's gate ([`Lint::Gate`]).
fn gate_hits(sources: &[(String, &syn::File)]) -> BTreeSet<String> {
    path_hits(sources, Lint::Gate)
}

fn path_hits(sources: &[(String, &syn::File)], lint: Lint) -> BTreeSet<String> {
    let mut hits = BTreeSet::new();
    for (at, file) in sources {
        let module = file_module(at).1;
        let uses = Aliases::of(file, &module);
        let mut v = ClockVisit {
            at,
            uses: &uses,
            module,
            hits: BTreeSet::new(),
            lint,
        };
        v.visit_file(file);
        hits.extend(v.hits);
    }
    hits
}

/// The sources of `crates`, named `crate:file`.
fn named<'s>(all: &'s [Source], crates: &[&str]) -> Vec<(String, &'s syn::File)> {
    all.iter()
        .filter(|s| crates.contains(&s.krate))
        .map(|s| (format!("{}:{}", s.krate, s.file), &s.syntax))
        .collect()
}

/// Fails on a hit not listed, or a listed entry that matches nothing.
fn check(what: &str, hits: &BTreeSet<String>, listed: &[(&str, &str)]) {
    let unsaid: Vec<_> = hits.iter().filter(|h| !listed.iter().any(|(a, _)| a == h)).collect();
    let stale: Vec<_> = listed.iter().filter(|(a, _)| !hits.contains(*a)).collect();
    assert!(
        unsaid.is_empty(),
        "{what}: hits not listed:\n{}",
        unsaid
            .iter()
            .map(|h| format!("    (\"{h}\", \"\"),"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(stale.is_empty(), "{what}: entries that match nothing: {stale:#?}");
}

#[test]
fn no_signal_holds_a_cell() {
    let all = sources();
    check(
        "a Signal<T> whose T holds a cell",
        &signal_hits(&named(&all, &["gui", "primitives", "shadcn"])),
        SIGNAL_CELLS,
    );
}

#[test]
fn no_component_closure_captures_a_shared_cell() {
    let all = sources();
    check(
        "a closure capturing an Rc<Cell> or Rc<RefCell>",
        &capture_hits(&named(&all, &["primitives", "shadcn"])),
        CAPTURED_CELLS,
    );
}

#[test]
fn no_component_reads_the_system_clock_or_rand() {
    let all = sources();
    check(
        "the system clock or rand",
        &clock_hits(&named(&all, &["primitives", "shadcn"])),
        CLOCKS,
    );
}

/// D045: a component never names the engine's gate. What it registers
/// (a handler, a hook, an effect) is kept with its owner by the engine;
/// no author-facing call takes a site, a rule or an owner.
#[test]
fn no_component_names_the_gate() {
    let all = sources();
    check(
        "the engine's gate",
        &gate_hits(&named(&all, &["primitives", "shadcn"])),
        &[],
    );
}

/// The gate lint finds each spelling (a full path, a `use`, a rename, a
/// glob, inside a macro); the same shapes on the engine's other items
/// and on a component's own `reach` are none (the revert proof).
#[test]
fn the_gate_lint_finds_every_spelling() {
    let bad = [
        "fn a() { let _ = gui::engine::call_out(gui::engine::Site::Click, || ()); }",
        "use gui::engine::Site; fn a() -> Site { Site::Timer }",
        "use gui::engine::{HeldAs as Rule}; fn a(r: Rule) {}",
        "use gui::engine::*; fn a() {}",
        "fn a() { println!(\"{:?}\", gui::engine::Site::Click); }",
        "use gui::engine; fn a() { let _ = engine::stored_kinds(); }",
        "fn a(o: gui::reactive::OwnerId) {}",
    ];
    for case in bad {
        let parsed = fixture(case);
        assert!(!gate_hits(&[("x".to_owned(), &parsed)]).is_empty(), "not found: {case}");
    }
    let good = [
        "use gui::engine::{WorldCell, WorldRefCell}; fn a() {}",
        "fn a() { let id = gui::engine::unique_id(&NEXT); }",
        "struct P; impl P { fn reach(self) {} } fn a(p: P) { p.reach(); }",
        "enum Site { Home } fn a() -> Site { Site::Home }",
    ];
    for case in good {
        let parsed = fixture(case);
        assert!(gate_hits(&[("x".to_owned(), &parsed)]).is_empty(), "a hit on: {case}");
    }
}

/// What clippy bans in `primitives` and `shadcn` (ADR-0028), kept: both
/// files have every ban and the root's test allowances, and are the same.
#[test]
fn disallowed_types_and_component_bans_are_kept() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |p: PathBuf| std::fs::read_to_string(&p).expect("a clippy.toml");
    let primitives = read(crates.join("primitives/clippy.toml"));
    let shadcn = read(crates.join("shadcn/clippy.toml"));
    let gui = read(crates.join("gui/clippy.toml"));
    assert_eq!(primitives, shadcn, "primitives' and shadcn's clippy.toml differ");
    let root = read(crates.join("../clippy.toml"));
    for line in root.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        assert!(primitives.contains(line), "the root's `{line}` is missing");
    }
    for banned in [
        "\"std::thread_local\"",
        "\"std::cell::RefCell\"",
        "\"std::thread::spawn\"",
        "\"std::thread::Builder::spawn\"",
        "\"std::fs::read\"",
        "\"std::fs::read_to_string\"",
        "\"std::fs::write\"",
        "\"std::fs::File\"",
        "\"std::fs::OpenOptions\"",
        "\"std::fs::DirBuilder\"",
        "\"std::fs::canonicalize\"",
        "\"std::fs::read_link\"",
        "\"std::fs::hard_link\"",
        "\"std::fs::soft_link\"",
        "\"std::fs::set_permissions\"",
        "\"std::fs::symlink_metadata\"",
        "\"std::fs::exists\"",
        "\"std::os::unix::fs::symlink\"",
        "\"std::path::Path::exists\"",
        "\"std::path::Path::metadata\"",
        "\"std::path::Path::read_dir\"",
        "\"std::process::Command\"",
        "\"std::process::Command::new\"",
        "\"std::net::TcpStream::connect\"",
        "\"std::net::UdpSocket::bind\"",
        "\"std::net::TcpListener::bind\"",
        "\"std::env::set_var\"",
        "\"std::env::remove_var\"",
    ] {
        assert!(primitives.contains(banned), "{banned} is not banned");
    }
    for config in [&gui, &primitives, &shadcn] {
        for banned in [
            "\"std::collections::HashMap\"",
            "\"std::collections::HashSet\"",
            "\"std::collections::hash_map::RandomState\"",
            "\"std::hash::RandomState\"",
            "\"foldhash::HashMap\"",
            "\"foldhash::HashSet\"",
            "\"foldhash::fast::RandomState\"",
            "\"foldhash::quality::RandomState\"",
            "\"foldhash::fast::SeedableRandomState\"",
            "\"foldhash::quality::SeedableRandomState\"",
            "\"foldhash::SharedSeed::global_random\"",
        ] {
            assert!(
                config.contains(banned),
                "{banned} is missing from a D280 clippy configuration"
            );
        }
    }
}

fn fixture(src: &str) -> syn::File {
    syn::parse_file(src).expect("the fixture parses")
}

fn suppresses_disallowed_types(meta: &syn::Meta) -> bool {
    let syn::Meta::List(list) = meta else {
        return false;
    };
    let args = || {
        list.parse_args_with(syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated)
            .expect("lint attribute arguments")
    };
    if list.path.is_ident("cfg_attr") {
        return args().iter().skip(1).any(suppresses_disallowed_types);
    }
    if list.path.is_ident("allow") || list.path.is_ident("expect") {
        return args().iter().any(|arg| {
            let mut path = arg.path().segments.iter().map(|segment| &segment.ident);
            path.next().is_some_and(|ident| ident == "clippy")
                && path.next().is_some_and(|ident| ident == "disallowed_types")
                && path.next().is_none()
        });
    }
    false
}

fn broad_type_suppressions(file: &syn::File) -> Vec<String> {
    fn suppressed(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().any(|attr| suppresses_disallowed_types(&attr.meta))
    }

    #[derive(Default)]
    struct Modules(Vec<String>);

    impl<'ast> Visit<'ast> for Modules {
        fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
            if suppressed(&module.attrs) {
                self.0.push(format!("module `{}`", module.ident));
            }
            syn::visit::visit_item_mod(self, module);
        }
    }

    let mut hits = Modules::default();
    if suppressed(&file.attrs) {
        hits.0.push("file or crate".to_owned());
    }
    hits.visit_file(file);
    hits.0
}

#[test]
fn disallowed_types_exceptions_stay_local() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut hits = Vec::new();
    for krate in ["gui", "primitives", "shadcn"] {
        let root = crates.join(krate);
        let mut paths = Vec::new();
        files(&root, &mut paths);
        for path in paths {
            let source = std::fs::read_to_string(&path).expect("source");
            if source.contains("disallowed_types") {
                hits.extend(
                    broad_type_suppressions(&fixture(&source))
                        .into_iter()
                        .map(|scope| format!("{}: {scope}", path.display())),
                );
            }
        }
    }
    assert!(
        hits.is_empty(),
        "narrow disallowed_types exceptions to the item that uses the type:\n{}",
        hits.join("\n")
    );
}

#[test]
fn disallowed_types_scope_guard_catches_broad_forms() {
    let examples = fixture(
        r#"
        #![expect(clippy::disallowed_types, reason = "file")]
        #[allow(clippy::disallowed_types)] mod external;
        mod inline {
            #![cfg_attr(test, expect(clippy::disallowed_types, reason = "test module"))]
        }
        #[expect(clippy::disallowed_types, reason = "specific item")]
        fn local() {}
    "#,
    );
    assert_eq!(
        broad_type_suppressions(&examples),
        ["file or crate", "module `external`", "module `inline`"]
    );
}

/// The signal lint finds a cell held directly, through a pointer, and
/// through a struct's field; a plain value and a struct of plain values
/// are none. (The revert proof: the second fixture is the first with each
/// cell taken out.)
#[test]
fn the_signal_lint_finds_a_cell_and_passes_plain_values() {
    let bad = fixture(
        r"
        struct Held { n: std::cell::Cell<u8> }
        struct Outer { inner: Held }
        struct S {
            a: Signal<Cell<u8>>,
            b: Signal<Rc<RefCell<Vec<u8>>>>,
            c: Signal<Outer>,
            d: Signal<Arc<Mutex<u8>>>,
            e: Signal<Option<AtomicU64>>,
        }
        #[cfg(test)] struct T { t: Signal<Cell<u8>> }
    ",
    );
    let hits = signal_hits(&[("x".to_owned(), &bad)]);
    assert_eq!(
        hits.into_iter().collect::<Vec<_>>(),
        [
            "x: Signal<Arc<Mutex<u8>>>: Mutex",
            "x: Signal<Cell<u8>>: Cell",
            "x: Signal<Option<AtomicU64>>: AtomicU64",
            "x: Signal<Outer>: Outer.inner",
            "x: Signal<Rc<RefCell<Vec<u8>>>>: RefCell",
        ]
    );
    let good = fixture(
        r"
        struct Held { n: u8 }
        struct Outer { inner: Held }
        struct S {
            a: Signal<u8>,
            b: Signal<Rc<Vec<u8>>>,
            c: Signal<Outer>,
            d: Signal<Arc<u8>>,
            e: Signal<Option<u64>>,
        }
    ",
    );
    assert!(signal_hits(&[("x".to_owned(), &good)]).is_empty());
}

/// The capture lint finds a closure naming a local `Rc<Cell>` (made, typed,
/// cloned, cloned in a tuple, named in a macro); one capturing a signal or
/// a plain `Rc` is none.
#[test]
fn the_capture_lint_finds_a_shared_cell_and_passes_signals() {
    let bad = fixture(
        r#"
        fn a() {
            let n = Rc::new(Cell::new(0));
            let m: Rc<RefCell<Vec<u8>>> = Rc::default();
            let k = Rc::clone(&n);
            let (j, _x) = (m.clone(), 1);
            on_click(move |_| n.set(1));
            on_click(move |_| m.borrow_mut().push(1));
            on_click(move |_| k.get());
            on_click(move |_| println!("{}", j.borrow().len()));
        }
        impl W { fn b(&self) { let c = Rc::new(std::cell::RefCell::new(0)); run(move || c.take()); } }
    "#,
    );
    assert_eq!(
        capture_hits(&[("x".to_owned(), &bad)]).into_iter().collect::<Vec<_>>(),
        [
            "x: W::b captures c",
            "x: a captures j",
            "x: a captures k",
            "x: a captures m",
            "x: a captures n",
        ]
    );
    let good = fixture(
        r"
        fn a() {
            let n = Signal::new(0);
            let m = Rc::new(vec![1]);
            let k = Rc::clone(&m);
            on_click(move |_| n.set(1));
            on_click(move |_| k.len());
        }
    ",
    );
    assert!(capture_hits(&[("x".to_owned(), &good)]).is_empty());
}

/// A cell under a `use` rename, a fully qualified `Rc<Cell>` typed local
/// and a clock under a `use` rename are each a hit (Codex K4g r1 7).
#[test]
fn codex_lint_forms() {
    let parsed = fixture(
        "use std::cell::Cell as Slot; use std::time::Instant as Clock; struct Model { a: Signal<Slot<u32>> } fn f() { let n: std::rc::Rc<std::cell::Cell<u32>> = Default::default(); run(move || n.set(1)); let _ = Clock::now(); }",
    );
    let src = [("x".to_owned(), &parsed)];
    assert_eq!(
        (
            signal_hits(&src).len(),
            capture_hits(&src).len(),
            clock_hits(&src).len()
        ),
        (1, 1, 1)
    );
}

/// The other spellings of a clock read (Opus K4g r1 3): a qualified-self
/// path, the epoch's elapsed time (imported, or through `SystemTime`), and
/// a renamed `SystemTime` or `Instant` in a group; each one is a hit.
#[test]
fn the_clock_lint_finds_every_spelling() {
    let cases = [
        "fn a() { let t = <std::time::Instant>::now(); }",
        "fn a() { let t = <Instant>::now(); }",
        "use std::time::UNIX_EPOCH; fn a() { let t = UNIX_EPOCH.elapsed(); }",
        "fn a() { let t = std::time::SystemTime::UNIX_EPOCH.elapsed(); }",
        "fn a() { let t = std::time::UNIX_EPOCH.elapsed(); }",
        "use std::time::{Duration, SystemTime as Wall}; fn a() { let t = Wall::now(); }",
        "use std::time::{self as t}; fn a() { let n = t::Instant::now(); }",
    ];
    for case in cases {
        let parsed = fixture(case);
        assert!(
            !clock_hits(&[("x".to_owned(), &parsed)]).is_empty(),
            "not found: {case}"
        );
    }
    // The revert proof: the same shapes on what is not the clock.
    let good = [
        "fn a() { let t = <Thing>::now(); }",
        "fn a(d: std::time::Duration) -> f32 { d.as_secs_f32() }",
        "use gui::clock::current_time as now; fn a() { let t = now(); }",
    ];
    for case in good {
        let parsed = fixture(case);
        assert!(clock_hits(&[("x".to_owned(), &parsed)]).is_empty(), "a hit on: {case}");
    }
}

/// The signal and capture lints through a rename and a qualified path
/// A module's `use` is its own: a sibling importing another type under
/// the same name hides nothing (Codex K4g r2, kept 7 and fresh 4).
#[test]
fn codex_7_sibling_import() {
    for src in [
        "mod first { use std::time::Instant as Clock; fn f() { let _ = Clock::now(); } } mod second { use std::time::Duration as Clock; }",
        "mod second { use std::time::Duration as Clock; } mod first { use std::time::Instant as Clock; fn f() { let _ = Clock::now(); } }",
    ] {
        let ast = fixture(src);
        assert_eq!(clock_hits(&[("x".into(), &ast)]).len(), 1, "{src}");
    }
}

#[test]
fn sibling_import_hides_clock() {
    let ast = fixture(
        "mod first { use std::time::Instant as Clock; fn f() { let _ = Clock::now(); } } mod second { use std::time::Duration as Clock; }",
    );
    assert_eq!(clock_hits(&[("x".into(), &ast)]).len(), 1);
}

/// A path relative to the module (`model::State`, `mod model;` declared)
/// is the crate's own (Codex K4g r2 5).
#[test]
fn relative_module_hides_signal_cell() {
    let def = fixture("pub struct State { pub cell: std::cell::Cell<u32> }");
    let root = fixture("mod model; struct View { state: gui::Signal<model::State> }");
    assert_eq!(
        signal_hits(&[("model.rs".into(), &def), ("lib.rs".into(), &root)]).len(),
        1
    );
}

/// Codex K4g r3 h3 3: an entry names the field path it reviewed, so a new
/// cell beside a listed one, in the same signal's type, is a hit of its
/// own and fails until it is listed with its own reason.
#[test]
fn a_new_cell_beside_a_listed_one_is_a_hit_of_its_own() {
    let base = fixture("struct FieldGroup<P> { list: WorldCell<P> } struct Model<P> { p: Signal<FieldGroup<P>> }");
    let extra = fixture(
        "struct FieldGroup<P> { list: WorldCell<P>, unrelated: Rc<std::cell::Cell<bool>> } \
         struct Model<P> { p: Signal<FieldGroup<P>> }",
    );
    let hits = |f: &syn::File| signal_hits(&[("shadcn:part.rs".into(), f)]);
    let (base, extra) = (hits(&base), hits(&extra));
    assert_eq!(base.len(), 1, "{base:?}");
    assert!(base.is_subset(&extra), "{base:?} {extra:?}");
    assert_eq!(extra.len(), 2, "the unrelated cell is a hit of its own: {extra:?}");
}

/// Codex K4g r3 optional: a callback's signature is not what a value holds
/// (a `fn` pointer, a `dyn Fn` returning or taking a cell holds none), and
/// a clock read through `Instant::elapsed(&at)` or `.elapsed()` in a macro.
#[test]
fn the_lints_see_the_r3_spellings() {
    for src in [
        "struct Props { row: fn() -> std::cell::Cell<u8> } struct Model { props: Signal<Props> }",
        "struct Props { row: Rc<dyn Fn(&std::cell::Cell<u8>) -> u8> } struct Model { props: Signal<Props> }",
    ] {
        assert!(signal_hits(&[("x".into(), &fixture(src))]).is_empty(), "{src}");
    }
    for src in [
        "fn a(at: std::time::Instant) -> f32 { std::time::Instant::elapsed(&at).as_secs_f32() }",
        r#"fn a(at: std::time::Instant) { println!("{:?}", at.elapsed()); }"#,
    ] {
        assert_eq!(clock_hits(&[("x".into(), &fixture(src))]).len(), 1, "{src}");
    }
}

/// The forms Opus K4g r2 listed, each a hit, with its revert proof.
#[test]
fn the_lints_see_the_r2_spellings() {
    // jiff's clocks, and `.elapsed()` on a kept `Instant`.
    for src in [
        "fn a() { let t = jiff::Timestamp::now(); }",
        "use jiff::Zoned; fn a() { let t = Zoned::now(); }",
        "fn a(at: std::time::Instant) -> f32 { at.elapsed().as_secs_f32() }",
        // A renamed clock inside a macro (kept Opus K4g r2 nit 1).
        r#"use std::time::Instant as C; fn a() { println!("{:?}", C::now()); }"#,
    ] {
        assert_eq!(clock_hits(&[("x".into(), &fixture(src))]).len(), 1, "{src}");
    }
    assert!(
        clock_hits(&[(
            "x".into(),
            &fixture("fn a(at: Instant) -> f32 { gui::clock::seconds(at) }")
        )])
        .is_empty()
    );
    // `use crate::tabs::State` names tabs' `State`, of several.
    let tabs = fixture("pub struct State { n: std::cell::Cell<u8> }");
    let other = fixture("pub struct State { n: u8 }");
    let user = fixture("use crate::tabs::State; struct V { s: Signal<State> }");
    let plain = fixture("use crate::other::State; struct V { s: Signal<State> }");
    let src = |user: &syn::File| -> usize {
        signal_hits(&[
            ("p:tabs.rs".into(), &tabs),
            ("p:other.rs".into(), &other),
            ("p:user.rs".into(), user),
        ])
        .iter()
        .filter(|h| h.starts_with("p:user.rs"))
        .count()
    };
    assert_eq!(src(&user), 1, "tabs' State holds a cell");
    assert_eq!(src(&plain), 0, "the other State does not");
    // A crate's re-export names the module it is from, though another module
    // has a type of the name.
    let user = fixture("use gui::State; struct V { s: Signal<State> }");
    let from = |root: &str| {
        signal_hits(&[
            ("gui:lib.rs".into(), &fixture(root)),
            ("gui:tabs.rs".into(), &tabs),
            ("gui:other.rs".into(), &other),
            ("primitives:user.rs".into(), &user),
        ])
        .len()
    };
    assert_eq!(from("pub mod tabs; mod other; pub use tabs::State;"), 1);
    assert_eq!(from("mod tabs; pub mod other; pub use other::State;"), 0);
    // A renamed `Signal`; a once-cell or lazy value.
    for src in [
        "use gui::Signal as S; struct V { s: S<std::cell::Cell<u8>> }",
        "struct V { s: Signal<std::sync::OnceLock<u8>> }",
        "struct V { s: Signal<std::sync::LazyLock<u8>> }",
        "struct V { s: Signal<std::cell::LazyCell<u8>> }",
    ] {
        assert_eq!(signal_hits(&[("x".into(), &fixture(src))]).len(), 1, "{src}");
    }
    // A cell reached through a downgrade or a plain move; a closure in a
    // trait's default method.
    for src in [
        "fn a() { let n = Rc::new(Cell::new(0)); let w = Rc::downgrade(&n); run(move || w.upgrade()); }",
        "fn a() { let n = Rc::new(Cell::new(0)); let m = n; run(move || m.set(1)); }",
        "trait T { fn a(&self) { let n = Rc::new(Cell::new(0)); run(move || n.set(1)); } }",
    ] {
        assert_eq!(capture_hits(&[("x".into(), &fixture(src))]).len(), 1, "{src}");
    }
    // Shadowed: the closure names a plain `n`.
    let shadowed = fixture("fn a() { let n = Rc::new(Cell::new(0)); let n = 3; run(move || n + 1); }");
    assert!(capture_hits(&[("x".into(), &shadowed)]).is_empty());
    let inner =
        fixture("fn a() { let n = Rc::new(Cell::new(0)); { let n = 3; run(move || n + 1); } run(move || n.set(1)); }");
    assert_eq!(
        capture_hits(&[("x".into(), &inner)]).len(),
        1,
        "the outer one, after the block"
    );
}

/// (Codex K4g r1 7): `Signal<Slot<u8>>` with `Cell as Slot`, and an
/// `std::sync::Arc<std::sync::Mutex<u8>>` signal; a plain type renamed is
/// none.
#[test]
fn the_type_walk_resolves_renames_and_qualified_paths() {
    let bad = fixture(
        r"
        use std::cell::{Cell as Slot, RefCell};
        use std::sync::atomic::AtomicU32 as Counter;
        struct S {
            a: Signal<Slot<u8>>,
            b: Signal<std::sync::Arc<std::sync::Mutex<u8>>>,
            c: Signal<Option<Counter>>,
        }
        fn f() {
            let q: std::rc::Rc<std::cell::RefCell<u8>> = Default::default();
            let r: Rc<Slot<u8>> = Default::default();
            run(move || q.take());
            run(move || r.get());
        }
    ",
    );
    let src = [("x".to_owned(), &bad)];
    assert_eq!(signal_hits(&src).len(), 3, "{:?}", signal_hits(&src));
    assert_eq!(capture_hits(&src).len(), 2, "{:?}", capture_hits(&src));
    let good = fixture(
        r"
        use std::vec::Vec as Slot;
        struct S { a: Signal<Slot<u8>>, b: Signal<std::sync::Arc<u8>> }
        fn f() { let q: std::rc::Rc<Vec<u8>> = Default::default(); run(move || q.len()); }
    ",
    );
    let src = [("x".to_owned(), &good)];
    assert!(signal_hits(&src).is_empty() && capture_hits(&src).is_empty());
}

/// The clock lint finds `Instant::now`, `SystemTime::now` (qualified, used,
/// in a macro) and `rand`; `gui::clock` is none.
#[test]
fn the_clock_lint_finds_the_system_clock_and_passes_gui_clock() {
    let bad = fixture(
        r#"
        use std::time::Instant;
        use rand::Rng;
        fn a() { let t = Instant::now(); }
        fn b() { let t = std::time::SystemTime::now(); }
        fn c() { println!("{:?}", chrono::Local::now()); }
    "#,
    );
    assert_eq!(
        clock_hits(&[("x".to_owned(), &bad)]).into_iter().collect::<Vec<_>>(),
        ["x: Instant::now", "x: Local::now", "x: SystemTime::now", "x: rand"]
    );
    let good = fixture(
        r"
        use std::time::Instant;
        fn a() { let t = gui::clock::current_time(); let w = gui::clock::wall_time(); }
        fn b(at: Instant) -> f32 { gui::clock::seconds(at) }
        fn c() -> u64 { gui::random::next_u64() }
    ",
    );
    assert!(clock_hits(&[("x".to_owned(), &good)]).is_empty());
}
