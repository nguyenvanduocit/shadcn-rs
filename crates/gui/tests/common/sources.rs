//! The library sources of `gui`, `primitives` and `shadcn`, parsed with
//! `syn`: shared by the lints that read the three crates by type, not by
//! text (`cell_fields.rs`; `kept_closures.rs` may take it too). Each file
//! comes with its name (`crate:path/in/src.rs`); files only a test build
//! compiles are left out, and [`is_test`] tells an item under
//! `#[cfg(test)]`.

#![allow(dead_code, reason = "each lint that includes it uses what it needs")]
#![expect(
    clippy::panic,
    reason = "a source the lints cannot read or parse fails the lint, naming the file"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use syn::visit::Visit;
use syn::{Meta, Token, punctuated::Punctuated};

/// The crates the lints read.
pub const CRATES: &[&str] = &["gui", "primitives", "shadcn"];

/// Every `.rs` file under `dir`, in a stable order.
pub fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap_or_else(|e| panic!("{}: {e}", dir.display())).path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every library file of [`CRATES`], parsed: `(crate:path in src, file)`,
/// those only a test build compiles ([`test_only`]) aside.
pub fn parsed() -> Vec<(String, syn::File)> {
    library()
        .into_iter()
        .map(|f| (format!("{}:{}", f.krate, f.rel), f.file))
        .collect()
}

/// The same files as [`parsed`], as text for the lints that read it
/// (`obligations.rs`): `(crates/crate/src/path, text)`.
pub fn texts() -> Vec<(String, String)> {
    library()
        .into_iter()
        .map(|f| (format!("crates/{}/src/{}", f.krate, f.rel), f.text))
        .collect()
}

/// One library file: its crate, its path in `src`, its text, parsed.
struct Source {
    krate: &'static str,
    rel: String,
    text: String,
    file: syn::File,
}

/// Every library file of [`CRATES`], those only a test build compiles
/// ([`test_only`]) aside.
fn library() -> Vec<Source> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = Vec::new();
    for name in CRATES {
        let root = crates.join(name).join("src");
        let mut paths = Vec::new();
        sources(&root, &mut paths);
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        let files: BTreeMap<PathBuf, syn::File> = paths
            .into_iter()
            .map(|path| {
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                let file = syn::parse_file(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                texts.insert(path.clone(), text);
                (path, file)
            })
            .collect();
        let skip = test_only(&root, &files);
        for (path, file) in files {
            if skip.contains(&path) {
                continue;
            }
            let rel = path
                .strip_prefix(&root)
                .unwrap_or_else(|_| panic!("{} is under src", path.display()))
                .to_string_lossy()
                .replace('\\', "/");
            let text = texts.remove(&path).unwrap_or_default();
            all.push(Source {
                krate: name,
                rel,
                text,
                file,
            });
        }
    }
    all
}

/// The files of `files` only a test build compiles: followed from
/// `root/lib.rs` through the module tree as rustc reads it, each file a
/// module declared under a cfg that requires `test` ([`is_test`]) reaches,
/// and those below it or it `include!`s, but no module outside such a cfg
/// reaches. A file no module reaches (one a `macro_rules!` declares) is not
/// one.
fn test_only(root: &Path, files: &BTreeMap<PathBuf, syn::File>) -> BTreeSet<PathBuf> {
    let mut reached = BTreeSet::new();
    module_file(&root.join("lib.rs"), true, false, files, &mut reached);
    let live: BTreeSet<&PathBuf> = reached.iter().filter(|(_, test)| !test).map(|(p, _)| p).collect();
    reached
        .iter()
        .filter(|(p, test)| *test && !live.contains(p))
        .map(|(p, _)| p.clone())
        .collect()
}

/// `path` reached (under a test cfg or not), then the files of the modules
/// it declares and those it `include!`s. `owns_dir`: its modules' files sit
/// beside it (`lib.rs`, `mod.rs`, a `#[path]` file), else in the directory
/// named after it (`a.rs`: `a/`).
fn module_file(
    path: &Path,
    owns_dir: bool,
    test: bool,
    files: &BTreeMap<PathBuf, syn::File>,
    reached: &mut BTreeSet<(PathBuf, bool)>,
) {
    if !reached.insert((path.to_path_buf(), test)) {
        return;
    }
    let Some(file) = files.get(path) else { return };
    let beside = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let nested = if owns_dir {
        beside.clone()
    } else {
        beside.join(path.file_stem().unwrap_or_default())
    };
    let mut includes = Includes(Vec::new());
    includes.visit_file(file);
    for name in includes.0 {
        reached.insert((beside.join(name), test));
    }
    modules(&file.items, &beside, &nested, test, files, reached);
}

/// The module files `items` declare: a `#[path]` one relative to `at`, else
/// `name.rs` or `name/mod.rs` in `nested`; an inline module's, one directory
/// down. `test`: under a cfg that requires it, or a module declared so.
fn modules(
    items: &[syn::Item],
    at: &Path,
    nested: &Path,
    test: bool,
    files: &BTreeMap<PathBuf, syn::File>,
    reached: &mut BTreeSet<(PathBuf, bool)>,
) {
    for item in items {
        let syn::Item::Mod(m) = item else { continue };
        let test = test || is_test(&m.attrs);
        let named = path_attr(&m.attrs).map(|p| at.join(p));
        let name = m.ident.to_string();
        match &m.content {
            Some((_, inner)) => {
                let dir = named.unwrap_or_else(|| nested.join(&name));
                modules(inner, &dir, &dir, test, files, reached);
            }
            None => match named {
                Some(file) => module_file(&file, true, test, files, reached),
                None => {
                    let flat = nested.join(format!("{name}.rs"));
                    if files.contains_key(&flat) {
                        module_file(&flat, false, test, files, reached);
                    } else {
                        module_file(&nested.join(&name).join("mod.rs"), true, test, files, reached);
                    }
                }
            },
        }
    }
}

/// The file a `#[path = ".."]` names.
fn path_attr(attrs: &[syn::Attribute]) -> Option<String> {
    attrs.iter().find_map(|a| match &a.meta {
        Meta::NameValue(nv) if nv.path.is_ident("path") => match &nv.value {
            syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s), ..
            }) => Some(s.value()),
            _ => None,
        },
        _ => None,
    })
}

/// The files a file's `include!("..")`s name by a literal.
struct Includes(Vec<String>);

impl<'v> Visit<'v> for Includes {
    fn visit_macro(&mut self, m: &'v syn::Macro) {
        if m.path.is_ident("include")
            && let Ok(name) = m.parse_body::<syn::LitStr>()
        {
            self.0.push(name.value());
        }
    }
}

/// Whether an item's cfg requires a test build.
pub fn is_test(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") && a.parse_args::<Meta>().is_ok_and(|m| requires_test(&m)))
}

fn requires_test(meta: &Meta) -> bool {
    match meta {
        Meta::Path(path) => path.is_ident("test") || path.is_ident("doctest"),
        Meta::List(list) if list.path.is_ident("all") || list.path.is_ident("any") => {
            let Ok(arms) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
                return false;
            };
            if list.path.is_ident("all") {
                arms.iter().any(requires_test)
            } else {
                !arms.is_empty() && arms.iter().all(requires_test)
            }
        }
        _ => false,
    }
}

#[test]
fn only_cfgs_that_require_test_are_excluded() {
    for (predicate, expected) in [
        ("test", true),
        ("doctest", true),
        ("all(test, debug_assertions)", true),
        ("not(test)", false),
        ("any(test, feature = \"x\")", false),
        ("any(all(test, unix), all(windows, test))", true),
        ("all(debug_assertions, any(test, not(test)))", false),
        ("all(unix, not(not(test)))", false),
        ("test = \"x\"", false),
    ] {
        let item: syn::ItemStruct = syn::parse_str(&format!("#[cfg({predicate})] struct Subject;"))
            .unwrap_or_else(|e| panic!("invalid test cfg {predicate}: {e}"));
        assert_eq!(is_test(&item.attrs), expected, "{predicate}");
    }
}
