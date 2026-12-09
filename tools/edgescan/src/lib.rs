//! Generic-edge scan (D262, D269; AGENTS.md "Engineering invariants").
//!
//! A fn that is generic over a caller's closure or element is compiled again for every closure type that reaches
//! it, together with every closure it defines. GUI-MONO measured that as most of chatcn's build cost
//! (`docs/m10/measure-gui-mono.md`). The accepted shape is a shell: the generic fn boxes its argument or forwards it
//! to a non-generic or per-T helper, and defines no closure that it hands to another generic fn. D269's exception is
//! a small inlinable hot path (the engine access chain) whose cold and debug-only steps are out of line; those sites
//! are keep rows in `allow.tsv`.
//!
//! The scan walks each crate's module tree from its root and checks every fn, at every visibility, including fns
//! nested in fn bodies, that is "closure-generic": it has a type parameter (its own or its impl's or trait's) bounded
//! by a closure or element trait ([`EDGE_TRAITS`]), inline or in any where clause of the impl or the method, or an
//! argument of type `impl <EdgeTrait>`. An item is skipped only when its `cfg` requires `test` (`cfg(test)`,
//! `cfg(all(test, ..))`; never under `not(..)`, nor `any(..)` with a non-test arm). Two rules:
//!
//! - `fat`: the body has more than [`FAT_STMTS`] statements or more than [`FAT_SIZE`] expression nodes, so the
//!   logic is compiled per closure type instead of once per value type.
//! - `closure`: the body hands a closure to a call. Caught: a closure literal or a `let` bound to one passed by
//!   value; a closure literal borrowed in place (`g(&|| ..)`, `g(&mut || ..)`); such a `let` or the fn's own
//!   closure parameter passed by reference (`g(&f)`, `g(&mut f)`); any of these inside a tuple or a
//!   tuple-struct/variant constructor (`g(Some(|| ..))`, `g((1, || ..))`). Not caught: the closure parameter
//!   forwarded by value (that is the shell); the boxing calls `Box/Rc/Arc::new` and a constructor called directly
//!   (`Wrapper(|| ..)` stores the closure, legitimate erasure); and method calls named in [`STD_ADAPTERS`]
//!   (iterator, `Option` and `Result` adapters are not engine-chain handoffs). `let` bindings are scoped, so a later
//!   non-closure `let` shadows.
//!
//! **Erased callees are flagged too.** Syntax cannot tell `g(&mut || ..)` to a `&mut impl FnMut` parameter from the
//! same call to a `&mut dyn FnMut` one (the out-slot thunk of handoff form D, already erased), nor `g(&f)` to a
//! `&dyn Fn` parameter. Such a site takes a keep row whose reason says so: "callee takes &mut dyn" (or "&dyn").
//!
//! A site that stays generic on purpose (D269 keeps the engine access chain inlinable) is listed in `allow.tsv` with
//! a reason, as lint sites are. Its key names the impl (`<Type<T> as Trait>::f` or `Type<T>::f`, the trait path as
//! written) and is prefixed by the inline modules it sits in (`a::<Holder<F> as Read>::read`) and by its outer fn
//! for a nested fn (`outer::inner`); with the file path, that makes one key per fn, so one row cannot exempt two
//! impls. An entry that no longer matches a finding is stale and fails the scan, so the list only shrinks.
//!
//! **Blind spots.** The scan is syntactic, so it cannot see: code inside macro bodies and calls wrapped in a macro
//! (`props!`, `format!` arguments, a `macro_rules!` that defines fns); a closure stored in a struct field and passed
//! later; a closure returned from a helper fn and then passed; a callee that is generic only through a trait it
//! cannot resolve (a by-value closure to a non-generic `fn` pointer parameter is reported anyway); and an edge trait
//! that is not in [`EDGE_TRAITS`]. The backstop for all of them is the `score.py` mono-stats ratchet on chatcn's lib
//! (handoff-gui-mono.md "Pending for score.py/measures.txt"), which measures instantiations directly.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Block, Expr, FnArg, GenericParam, Generics, ImplItem, Item, Meta, Pat, Signature, Token, TraitItem,
    Type, TypeParamBound, WherePredicate,
};

/// Traits whose implementors are closures or elements: a type parameter bounded by one of them is a caller's
/// closure or element. `IntoValue`, `ScopeBody` and `ListRows` have blanket impls for closures; `View` is an element.
/// To extend it: add the trait's name (its last path segment) when gui, primitives or shadcn gains a trait with a
/// blanket impl over `F: Fn*` or one that takes an element, then run the scan and seed or fix what it finds.
pub const EDGE_TRAITS: &[&str] = &[
    "Fn",
    "FnMut",
    "FnOnce",
    "IntoElement",
    "IntoValue",
    "ScopeBody",
    "ListRows",
    "View",
];

/// A shell has at most this many statements: convert, box or enter its guards, call the inner fn. The accepted
/// GUI-MONO shells (`Signal::with`, `Computed::new`, `Effect::new`, `turn`) have five or six.
pub const FAT_STMTS: usize = 8;
/// ... and at most this many expression nodes (macro bodies count one node per three tokens).
pub const FAT_SIZE: usize = 40;

/// Calls that box a closure at the edge; passing a closure literal to them is the accepted shell.
const BOXING: &[&str] = &["Box::new", "Rc::new", "Arc::new"];

/// Method names of std iterator, `Option`, `Result`, slice and map adapters. A closure handed to one of them is not
/// an engine-chain handoff; its cost is std's own and shows only in the mono-stats ratchet.
pub const STD_ADAPTERS: &[&str] = &[
    "all",
    "and_then",
    "any",
    "binary_search_by",
    "binary_search_by_key",
    "dedup_by",
    "dedup_by_key",
    "filter",
    "filter_map",
    "find",
    "find_map",
    "flat_map",
    "fold",
    "for_each",
    "get_or_insert_with",
    "inspect",
    "is_none_or",
    "is_ok_and",
    "is_some_and",
    "map",
    "map_err",
    "map_or",
    "map_or_else",
    "map_while",
    "max_by",
    "max_by_key",
    "min_by",
    "min_by_key",
    "ok_or_else",
    "or_else",
    "or_insert_with",
    "partition",
    "position",
    "reduce",
    "retain",
    "retain_mut",
    "rposition",
    "scan",
    "skip_while",
    "sort_by",
    "sort_by_cached_key",
    "sort_by_key",
    "sort_unstable_by",
    "sort_unstable_by_key",
    "take_while",
    "then",
    "try_fold",
    "try_for_each",
    "unwrap_or_else",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    Fat,
    Closure,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::Fat => "fat",
            Rule::Closure => "closure",
        }
    }

    fn parse(s: &str) -> Option<Rule> {
        match s {
            "fat" => Some(Rule::Fat),
            "closure" => Some(Rule::Closure),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Finding {
    /// Path relative to the scan root, with `/` separators.
    pub path: String,
    pub line: usize,
    /// `<Type<T> as Trait>::f`, `Type<T>::f`, `Trait::f` (a default method), a free fn's name, or
    /// `outer::inner` for a fn nested in a body. Spaces are dropped.
    pub item: String,
    pub rule: Rule,
    pub detail: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}\t{}\t{}\t{}",
            self.path,
            self.line,
            self.item,
            self.rule.name(),
            self.detail
        )
    }
}

/// Totals of one scan, for the summary line, and the modules it could not read.
#[derive(Default, Debug)]
pub struct Stats {
    pub files: usize,
    pub fns: usize,
    pub edge_fns: usize,
    /// A conditional module (`cfg`, `cfg_attr(.., path = ..)`) whose file is missing: printed, not failed.
    pub warnings: Vec<String>,
}

/// Scans the crate whose root file is `root_file` (`crates/gui/src/lib.rs`). Paths in findings are relative to `base`.
pub fn scan_crate(root_file: &Path, base: &Path, stats: &mut Stats) -> Result<Vec<Finding>, String> {
    let mut out = Vec::new();
    let dir = root_file
        .parent()
        .ok_or_else(|| format!("{}: no parent dir", root_file.display()))?;
    scan_file(root_file, dir, base, stats, &mut out)?;
    Ok(out)
}

fn scan_file(
    file: &Path,
    mod_dir: &Path,
    base: &Path,
    stats: &mut Stats,
    out: &mut Vec<Finding>,
) -> Result<(), String> {
    let src = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let parsed = syn::parse_file(&src).map_err(|e| {
        let at = e.span().start();
        format!("{}:{}:{}: {e}", file.display(), at.line, at.column)
    })?;
    stats.files += 1;
    let rel = file
        .strip_prefix(base)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/");
    let mut cx = FileCx {
        file,
        rel: &rel,
        base,
        stats,
        out,
    };
    for item in &parsed.items {
        cx.item(item, mod_dir, "")?;
    }
    Ok(())
}

struct FileCx<'a> {
    file: &'a Path,
    rel: &'a str,
    base: &'a Path,
    stats: &'a mut Stats,
    out: &'a mut Vec<Finding>,
}

fn tokens(t: &impl quote::ToTokens) -> String {
    t.to_token_stream().to_string().replace(' ', "")
}

impl FileCx<'_> {
    /// `mod_dir` is where this module's child module files live; `prefix` names the fn a nested item sits in.
    fn item(&mut self, item: &Item, mod_dir: &Path, prefix: &str) -> Result<(), String> {
        match item {
            Item::Fn(f) if !test_only(&f.attrs) => {
                let name = format!("{prefix}{}", f.sig.ident);
                self.check(&f.sig, &f.block, &[], name, mod_dir)?;
            }
            Item::Impl(imp) if !test_only(&imp.attrs) => {
                let ty = tokens(&imp.self_ty);
                let owner = match &imp.trait_ {
                    Some((bang, path, _)) => {
                        let not = if bang.is_some() { "!" } else { "" };
                        format!("<{ty} as {not}{}>", tokens(path))
                    }
                    None => ty,
                };
                for it in &imp.items {
                    if let ImplItem::Fn(m) = it
                        && !test_only(&m.attrs)
                    {
                        let name = format!("{prefix}{owner}::{}", m.sig.ident);
                        self.check(&m.sig, &m.block, &[&imp.generics], name, mod_dir)?;
                    }
                }
            }
            Item::Trait(tr) if !test_only(&tr.attrs) => {
                for it in &tr.items {
                    if let TraitItem::Fn(m) = it
                        && let Some(body) = &m.default
                        && !test_only(&m.attrs)
                    {
                        let name = format!("{prefix}{}::{}", tr.ident, m.sig.ident);
                        self.check(&m.sig, body, &[&tr.generics], name, mod_dir)?;
                    }
                }
            }
            Item::Mod(m) if !test_only(&m.attrs) => self.module(m, mod_dir, prefix)?,
            _ => {}
        }
        Ok(())
    }

    fn module(&mut self, m: &syn::ItemMod, mod_dir: &Path, prefix: &str) -> Result<(), String> {
        let name = m.ident.to_string();
        let plain = path_attr(&m.attrs);
        if let Some((_, inner)) = &m.content {
            let dir = match &plain {
                Some(p) => mod_dir.join(p),
                None => mod_dir.join(&name),
            };
            // Keys inside an inline module carry its name, so `a::Read` and `b::Read` impls in one file differ.
            let inner_prefix = format!("{prefix}{name}::");
            for it in inner {
                self.item(it, &dir, &inner_prefix)?;
            }
            return Ok(());
        }
        // The files this declaration may name: `#[path]`, else the default and every `cfg_attr(.., path = ..)`.
        let alt = cfg_attr_paths(&m.attrs);
        let conditional = !alt.is_empty() || m.attrs.iter().any(|a| a.path().is_ident("cfg"));
        let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
        if let Some(p) = &plain {
            let file = mod_dir.join(p);
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            files.push((file, dir));
        } else {
            if let Some(found) = resolve_mod(mod_dir, &name) {
                files.push(found);
            }
            for p in &alt {
                let file = mod_dir.join(p);
                let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
                files.push((file, dir));
            }
        }
        files.dedup();
        let mut read = 0;
        for (file, dir) in &files {
            if file.is_file() {
                scan_file(file, dir, self.base, self.stats, self.out)?;
                read += 1;
            } else if conditional {
                self.stats.warnings.push(format!(
                    "{}: mod {name}: conditional file {} not found, not scanned",
                    self.file.display(),
                    file.display()
                ));
            } else {
                return Err(format!(
                    "{}: mod {name}: {} not found",
                    self.file.display(),
                    file.display()
                ));
            }
        }
        if read == 0 {
            if conditional {
                self.stats.warnings.push(format!(
                    "{}: mod {name}: no file found for any cfg branch, module not scanned",
                    self.file.display()
                ));
            } else {
                return Err(format!("{}: mod {name}: file not found", self.file.display()));
            }
        }
        Ok(())
    }

    fn check(
        &mut self,
        sig: &Signature,
        body: &Block,
        outer: &[&Generics],
        item: String,
        mod_dir: &Path,
    ) -> Result<(), String> {
        self.stats.fns += 1;
        let gens: Vec<&Generics> = outer.iter().copied().chain(std::iter::once(&sig.generics)).collect();
        let (mut params, names) = edge_params(&gens);
        // The fn's own closure and element parameters, by name, for the by-reference rule.
        let mut closure_args: HashMap<String, Bound> = HashMap::new();
        for arg in &sig.inputs {
            if let FnArg::Typed(pt) = arg {
                let mut v = ImplTraitFinder::default();
                v.visit_type(&pt.ty);
                let edge = !v.found.is_empty() || names_type_param(&pt.ty, &names);
                params.extend(v.found);
                if edge && let Pat::Ident(pi) = &*pt.pat {
                    closure_args.insert(pi.ident.to_string(), Bound::Param);
                }
            }
        }
        if !params.is_empty() {
            self.stats.edge_fns += 1;
            self.rules(sig, body, &params.join(", "), &item, closure_args);
        }
        // Fns and impls nested in the body are items of their own (they cannot name the outer generics).
        let mut nested = NestedItems::default();
        nested.visit_block(body);
        let prefix = format!("{item}::");
        for it in nested.items {
            self.item(it, mod_dir, &prefix)?;
        }
        Ok(())
    }

    fn rules(&mut self, sig: &Signature, body: &Block, over: &str, item: &str, args: HashMap<String, Bound>) {
        let line = sig.ident.span().start().line;
        // A nested item (a guard type and its `Drop`) is not generic over the caller's closure.
        let stmts = body.stmts.iter().filter(|s| !matches!(s, syn::Stmt::Item(_))).count();
        let mut size = SizeCounter::default();
        size.visit_block(body);
        if stmts > FAT_STMTS || size.nodes > FAT_SIZE {
            self.out.push(Finding {
                path: self.rel.to_string(),
                line,
                item: item.to_string(),
                rule: Rule::Fat,
                detail: format!(
                    "generic over {over}: {stmts} statements, size {} (shell limit {FAT_STMTS}/{FAT_SIZE})",
                    size.nodes
                ),
            });
        }

        let mut cl = ClosureHandoff {
            scopes: vec![args],
            hits: Vec::new(),
        };
        cl.visit_block(body);
        if let Some((callee, at)) = cl.hits.first() {
            let more = if cl.hits.len() > 1 {
                format!(" (+{} more)", cl.hits.len() - 1)
            } else {
                String::new()
            };
            self.out.push(Finding {
                path: self.rel.to_string(),
                line,
                item: item.to_string(),
                rule: Rule::Closure,
                detail: format!("generic over {over}: closure handed to `{callee}` at line {at}{more}"),
            });
        }
    }
}

/// `x.rs` or `x/mod.rs` under the parent module's directory; returns the file and its children's directory.
fn resolve_mod(mod_dir: &Path, name: &str) -> Option<(PathBuf, PathBuf)> {
    let flat = mod_dir.join(format!("{name}.rs"));
    if flat.is_file() {
        return Some((flat, mod_dir.join(name)));
    }
    let nested = mod_dir.join(name).join("mod.rs");
    nested.is_file().then(|| (nested, mod_dir.join(name)))
}

fn str_value(e: &Expr) -> Option<String> {
    match e {
        Expr::Lit(l) => match &l.lit {
            syn::Lit::Str(s) => Some(s.value()),
            _ => None,
        },
        _ => None,
    }
}

/// The value of `#[path = ".."]`; a file named by it keeps its child modules in its own directory, as in rustc.
fn path_attr(attrs: &[Attribute]) -> Option<String> {
    attrs.iter().find_map(|a| match &a.meta {
        Meta::NameValue(nv) if nv.path.is_ident("path") => str_value(&nv.value),
        _ => None,
    })
}

/// Every `path = ".."` inside `#[cfg_attr(pred, ..)]`.
fn cfg_attr_paths(attrs: &[Attribute]) -> Vec<String> {
    let mut out = Vec::new();
    for a in attrs {
        let Meta::List(l) = &a.meta else { continue };
        if !l.path.is_ident("cfg_attr") {
            continue;
        }
        let Ok(args) = l.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
            continue;
        };
        for m in args.iter().skip(1) {
            if let Meta::NameValue(nv) = m
                && nv.path.is_ident("path")
                && let Some(p) = str_value(&nv.value)
            {
                out.push(p);
            }
        }
    }
    out
}

/// The item exists only when compiled for tests: some `#[cfg(..)]` on it requires `test`.
fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| match &a.meta {
        Meta::List(l) if l.path.is_ident("cfg") => l.parse_args::<Meta>().is_ok_and(|m| requires_test(&m)),
        _ => false,
    })
}

/// `test` is required: `test`, `all(.., test, ..)`, or `any(..)` whose every arm requires it. `not(..)` and any
/// other predicate never require it.
fn requires_test(m: &Meta) -> bool {
    match m {
        Meta::Path(p) => p.is_ident("test"),
        Meta::List(l) => {
            let Ok(args) = l.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
                return false;
            };
            if l.path.is_ident("all") {
                args.iter().any(requires_test)
            } else if l.path.is_ident("any") {
                !args.is_empty() && args.iter().all(requires_test)
            } else {
                false
            }
        }
        Meta::NameValue(_) => false,
    }
}

fn bound_is_edge(b: &TypeParamBound) -> Option<String> {
    if let TypeParamBound::Trait(t) = b {
        let last = t.path.segments.last()?;
        let name = last.ident.to_string();
        if EDGE_TRAITS.contains(&name.as_str()) {
            return Some(name);
        }
    }
    None
}

/// Type parameters across `gens` (impl or trait, then the fn) bounded by an edge trait, inline or in any of their
/// where clauses (a method's `where F: Fn()` bounds the impl's `F`): as `F: Fn`, and the set of their names.
fn edge_params(gens: &[&Generics]) -> (Vec<String>, HashSet<String>) {
    let declared: HashSet<String> = gens
        .iter()
        .flat_map(|g| g.params.iter())
        .filter_map(|p| match p {
            GenericParam::Type(t) => Some(t.ident.to_string()),
            _ => None,
        })
        .collect();
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut note = |id: String, t: String| {
        if seen.insert(id.clone()) {
            found.push(format!("{id}: {t}"));
        }
    };
    for g in gens {
        for p in &g.params {
            if let GenericParam::Type(tp) = p {
                for b in &tp.bounds {
                    if let Some(t) = bound_is_edge(b) {
                        note(tp.ident.to_string(), t);
                    }
                }
            }
        }
        if let Some(wc) = &g.where_clause {
            for pred in &wc.predicates {
                if let WherePredicate::Type(pt) = pred
                    && let Type::Path(tp) = &pt.bounded_ty
                    && let Some(id) = tp.path.get_ident()
                    && declared.contains(&id.to_string())
                {
                    for b in &pt.bounds {
                        if let Some(t) = bound_is_edge(b) {
                            note(id.to_string(), t);
                        }
                    }
                }
            }
        }
    }
    let names = found
        .iter()
        .filter_map(|s| s.split(':').next().map(str::to_string))
        .collect();
    (found, names)
}

/// `F`, `&F` or `&mut F` for an edge parameter `F`.
fn names_type_param(ty: &Type, names: &HashSet<String>) -> bool {
    match ty {
        Type::Reference(r) => names_type_param(&r.elem, names),
        Type::Paren(p) => names_type_param(&p.elem, names),
        Type::Path(p) => p.path.get_ident().is_some_and(|id| names.contains(&id.to_string())),
        _ => false,
    }
}

#[derive(Default)]
struct ImplTraitFinder {
    found: Vec<String>,
}

impl<'ast> Visit<'ast> for ImplTraitFinder {
    fn visit_type_impl_trait(&mut self, i: &'ast syn::TypeImplTrait) {
        for b in &i.bounds {
            if let Some(t) = bound_is_edge(b) {
                self.found.push(format!("impl {t}"));
                return;
            }
        }
        visit::visit_type_impl_trait(self, i);
    }
}

#[derive(Default)]
struct SizeCounter {
    nodes: usize,
}

impl<'ast> Visit<'ast> for SizeCounter {
    fn visit_expr(&mut self, e: &'ast Expr) {
        self.nodes += 1;
        visit::visit_expr(self, e);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        self.nodes += 1 + m.tokens.clone().into_iter().count() / 3;
    }

    // An item nested in the body (a helper fn or a static) is not generic over the caller's closure.
    fn visit_item(&mut self, _: &'ast Item) {}
}

/// Items written inside a fn body, at any block depth; not the items inside those (they are walked as items).
#[derive(Default)]
struct NestedItems<'ast> {
    items: Vec<&'ast Item>,
}

impl<'ast> Visit<'ast> for NestedItems<'ast> {
    fn visit_item(&mut self, i: &'ast Item) {
        self.items.push(i);
    }
}

/// What a name in scope is, for the handoff rule.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    /// A `let` bound to a closure literal: flagged by value and by reference.
    Literal,
    /// The fn's own closure or element parameter: flagged by reference only (by value it is the shell's forward).
    Param,
    /// Anything else, including a later `let` that shadows one of the above.
    Other,
}

/// Closures handed to a call or method call, other than the exempt callees.
struct ClosureHandoff {
    /// `let` scopes, innermost last; the first holds the fn's parameters.
    scopes: Vec<HashMap<String, Bound>>,
    hits: Vec<(String, usize)>,
}

impl ClosureHandoff {
    fn lookup(&self, name: &str) -> Bound {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name).copied())
            .unwrap_or(Bound::Other)
    }

    fn bind_pat(&mut self, pat: &Pat, what: Bound) {
        let mut idents = PatIdents::default();
        idents.visit_pat(pat);
        if let Some(scope) = self.scopes.last_mut() {
            for id in idents.names {
                scope.insert(id, what);
            }
        }
    }

    /// Whether `e`, as a call argument, hands a closure on.
    fn hands_closure(&self, e: &Expr, by_ref: bool) -> bool {
        match e {
            Expr::Closure(_) => true,
            Expr::Paren(p) => self.hands_closure(&p.expr, by_ref),
            Expr::Group(g) => self.hands_closure(&g.expr, by_ref),
            Expr::Path(p) => p.path.get_ident().is_some_and(|id| match self.lookup(&id.to_string()) {
                Bound::Literal => true,
                Bound::Param => by_ref,
                Bound::Other => false,
            }),
            // `&|..| ..` and `&mut |..| ..` written in place are flagged like a bare literal: syntax cannot tell a
            // `&impl Fn` callee from a `&mut dyn FnMut` one, so the erased out-slot thunk takes a keep row.
            Expr::Reference(r) => self.hands_closure(&r.expr, true),
            Expr::Tuple(t) => t.elems.iter().any(|x| self.hands_closure(x, by_ref)),
            Expr::Call(c) if is_ctor(&c.func) => c.args.iter().any(|x| self.hands_closure(x, by_ref)),
            _ => false,
        }
    }

    fn args<'a>(&mut self, callee: String, args: impl Iterator<Item = &'a Expr>) {
        for a in args {
            if self.hands_closure(a, false) {
                self.hits.push((callee.clone(), a.span().start().line));
            }
        }
    }
}

/// A tuple-struct or variant constructor (`Some`, `Closure`, `Self::Variant`): its last segment starts uppercase.
fn is_ctor(func: &Expr) -> bool {
    match func {
        Expr::Path(p) => p
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident.to_string().starts_with(|c: char| c.is_ascii_uppercase())),
        _ => false,
    }
}

#[derive(Default)]
struct PatIdents {
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for PatIdents {
    fn visit_pat_ident(&mut self, i: &'ast syn::PatIdent) {
        self.names.push(i.ident.to_string());
        visit::visit_pat_ident(self, i);
    }
}

impl<'ast> Visit<'ast> for ClosureHandoff {
    fn visit_block(&mut self, b: &'ast Block) {
        self.scopes.push(HashMap::new());
        visit::visit_block(self, b);
        self.scopes.pop();
    }

    fn visit_local(&mut self, l: &'ast syn::Local) {
        if let Some(init) = &l.init {
            self.visit_expr(&init.expr);
            if let Some((_, diverge)) = &init.diverge {
                self.visit_expr(diverge);
            }
        }
        let what = match l.init.as_ref().map(|i| &*i.expr) {
            Some(Expr::Closure(_)) => Bound::Literal,
            _ => Bound::Other,
        };
        self.bind_pat(&l.pat, what);
    }

    fn visit_expr_closure(&mut self, c: &'ast syn::ExprClosure) {
        // Its parameters shadow outer names inside its body.
        self.scopes.push(HashMap::new());
        for p in &c.inputs {
            self.bind_pat(p, Bound::Other);
        }
        self.visit_expr(&c.body);
        self.scopes.pop();
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        let callee = tokens(&c.func);
        // Boxing at the edge, or a constructor called directly: the closure is stored, not handed on.
        if !BOXING.iter().any(|b| callee.ends_with(b)) && !is_ctor(&c.func) {
            self.args(callee, c.args.iter());
        }
        visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, c: &'ast syn::ExprMethodCall) {
        let name = c.method.to_string();
        if !STD_ADAPTERS.contains(&name.as_str()) {
            self.args(format!(".{name}"), c.args.iter());
        }
        visit::visit_expr_method_call(self, c);
    }

    fn visit_item(&mut self, _: &'ast Item) {}
}

/// What an allowlist row allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// `path<TAB>item<TAB>fat|closure|*<TAB>reason`: a site that stays generic on purpose.
    Keep { item: String, rule: Option<Rule> },
    /// `path<TAB>*<TAB>debt=N<TAB>reason`: the file's findings before the scan existed, at most `N`. The count only
    /// goes down: more findings fail, fewer print `LOWER` until `N` is lowered.
    Debt(usize),
}

/// One allowlist row.
#[derive(Clone, Debug)]
pub struct Allow {
    pub path: String,
    pub what: Allowed,
    pub reason: String,
    pub line: usize,
}

/// Parses `allow.tsv`; `#` lines and blank lines are skipped. Every row needs a reason.
pub fn parse_allow(text: &str) -> Result<Vec<Allow>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [path, item, rule, reason] = cols.as_slice() else {
            return Err(format!(
                "allow.tsv:{}: want 4 tab-separated columns, got {}",
                i + 1,
                cols.len()
            ));
        };
        let what = if let Some(n) = rule.strip_prefix("debt=") {
            if *item != "*" {
                return Err(format!("allow.tsv:{}: a debt row names the file, item `*`", i + 1));
            }
            Allowed::Debt(
                n.parse()
                    .map_err(|_| format!("allow.tsv:{}: bad debt count {n:?}", i + 1))?,
            )
        } else {
            let rule = match *rule {
                "*" => None,
                r => Some(Rule::parse(r).ok_or_else(|| format!("allow.tsv:{}: unknown rule {r:?}", i + 1))?),
            };
            Allowed::Keep {
                item: item.to_string(),
                rule,
            }
        };
        if reason.trim().len() < 10 {
            return Err(format!("allow.tsv:{}: the reason is missing or too short", i + 1));
        }
        out.push(Allow {
            path: path.to_string(),
            what,
            reason: reason.to_string(),
            line: i + 1,
        });
    }
    Ok(out)
}

/// The verdict: findings no row allows, and rows that no longer fit the tree (stale).
pub struct Verdict {
    pub violations: Vec<Finding>,
    /// A keep row no finding matches, and why: fails the scan.
    pub stale: Vec<(Allow, String)>,
    /// A debt row above its file's findings, and the count to lower it to: reported, not failed, so a task that
    /// erases a site in a shared file is not blocked on this list (the ceiling holds either way).
    pub lower: Vec<(Allow, String)>,
    pub kept: usize,
    pub debt: usize,
}

pub fn judge(findings: Vec<Finding>, allow: &[Allow]) -> Verdict {
    let mut used: BTreeMap<usize, bool> = allow.iter().map(|a| (a.line, false)).collect();
    let mut kept = 0;
    let mut rest: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for f in findings {
        let keep = allow.iter().find(|a| {
            a.path == f.path
                && matches!(&a.what, Allowed::Keep { item, rule } if *item == f.item && rule.is_none_or(|r| r == f.rule))
        });
        match keep {
            Some(a) => {
                used.insert(a.line, true);
                kept += 1;
            }
            None => rest.entry(f.path.clone()).or_default().push(f),
        }
    }
    let mut stale: Vec<(Allow, String)> = allow
        .iter()
        .filter(|a| matches!(a.what, Allowed::Keep { .. }) && !used.get(&a.line).copied().unwrap_or(false))
        .map(|a| (a.clone(), "no finding matches; delete the row".to_string()))
        .collect();
    let mut violations = Vec::new();
    let mut lower = Vec::new();
    let mut debt = 0;
    for a in allow {
        if let Allowed::Debt(n) = a.what {
            let have = rest.remove(&a.path).unwrap_or_default();
            if have.len() > n {
                violations.extend(have);
            } else {
                debt += have.len();
                if have.len() < n {
                    let why = match have.len() {
                        0 => "no findings left; delete the row".to_string(),
                        m => format!("debt is now {m}; lower the count to it"),
                    };
                    lower.push((a.clone(), why));
                }
            }
        }
    }
    violations.extend(rest.into_values().flatten());
    stale.sort_by_key(|(a, _)| a.line);
    Verdict {
        violations,
        stale,
        lower,
        kept,
        debt,
    }
}
