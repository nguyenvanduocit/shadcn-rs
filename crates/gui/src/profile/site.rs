//! Interners for the static names that leave the process (ADR-0051 §2.5,
//! §3.1, §3.6, §4.4): component paths as a trie of sites, signal names and
//! pages. Each is bounded; past its bound, new keys fold and the folds are
//! counted (class 13). An id, once given, keeps its meaning for the session:
//! nothing is ever removed, so an id is never reused (class 3).

use std::panic::Location;

use crate::hash::Map;

/// A component path from the root, interned (§3.1): `intern(parent, name)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Site(u32);

impl Site {
    /// The root: the empty path every path starts from.
    pub(crate) const ROOT: Self = Self(0);
    /// `<other>`: where a full tally, block or profile folds what it cannot keep.
    pub(crate) const OTHER: Self = Self(1);

    /// The `u32` it travels as.
    pub(crate) fn raw(self) -> u32 {
        self.0
    }

    /// A site read back (resolved against the interner's table by the reader).
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// The most named sites a session interns (§3.1). Past it, a new path folds
/// into `<parent>>…`.
pub(crate) const MAX_SITES: usize = 16_384;
/// The most fold sites (`<parent>>…`); past them a refused path folds into
/// `<other>`. Their room is allocated before the first fold, so interning
/// past [`MAX_SITES`] allocates nothing.
pub(crate) const MAX_FOLD_SITES: usize = 1_024;
/// The name of a fold site: every path the full interner refused under one parent.
pub(crate) const FOLD_NAME: &str = "…";
/// The name of [`Site::OTHER`].
pub(crate) const OTHER_NAME: &str = "<other>";

/// What a site is under its parent (D392, issue 118): a component body's
/// key, or an engine name. The engine never parses or builds text for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// A component made from a body by the app's code.
    Body(Body),
    /// A site the engine names (`app`, a control such as `each`,
    /// `gui::Scrollbar`, `<other>`, `…`).
    Engine(&'static str),
}

/// A component body as its constructor saw it (D395 §1): the body's type,
/// the call site of the constructor and the label it was given: the static
/// code identity of a component call, never a run-time value. `ty` is the
/// type's name, for display and the field hashes only: equal `type_id`s
/// have equal names, so it takes no part in equality.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Body {
    pub(crate) type_id: std::any::TypeId,
    pub(crate) at: &'static Location<'static>,
    pub(crate) ty: &'static str,
    pub(crate) label: Option<&'static str>,
}

impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        self.type_id == other.type_id && self.at == other.at && self.label == other.label
    }
}

impl Eq for Body {}

impl std::hash::Hash for Body {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // The call site by its line and column: a subset of what `eq`
        // compares, so equal bodies hash equal, with no file text hashed.
        self.type_id.hash(state);
        self.at.line().hash(state);
        self.at.column().hash(state);
        self.label.hash(state);
    }
}

/// A site's name as the field data carries it (D392, D393): what it is,
/// for the reader. Opaque, so the parts can change and the hashes have one
/// definition (class 26).
/// - [`SiteName::name`] is what a reader shows: the label, else the short
///   type name, else the engine name. Two sites may show one name.
/// - [`SiteName::code`] tells sites apart within a build: every aggregation
///   keys on it.
/// - [`SiteName::kind`] is the same across a line shift: signatures take it.
/// - [`SiteName::at`] is the call site, `file:line:col`, the file scrubbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SiteName(Part);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Body {
        ty: &'static str,
        label: Option<&'static str>,
        at: &'static Location<'static>,
        /// [`code_of`] the body, taken when the interner first met it.
        code: u64,
    },
    Engine(&'static str),
}

impl SiteName {
    pub(crate) const fn engine(name: &'static str) -> Self {
        Self(Part::Engine(name))
    }

    /// A body's name, with its [`code_of`].
    pub(crate) fn body(body: &Body, code: u64) -> Self {
        Self(Part::Body {
            ty: body.ty,
            label: body.label,
            at: body.at,
            code,
        })
    }

    /// What a reader shows: the label, else the short type name, else the
    /// engine name. Display only: two sites may show one name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self.0 {
            Part::Body { label: Some(label), .. } => label,
            Part::Body { ty, label: None, .. } => short_type_name(ty),
            Part::Engine(name) => name,
        }
    }

    /// What it is across builds and line shifts (D395 §4): FNV-1a over the
    /// body's full type name, its label and its file (scrubbed as
    /// [`SiteName::at`] writes it), no line; an engine name for an engine
    /// site. Incident signatures take it.
    #[must_use]
    pub fn kind(&self) -> u64 {
        match self.0 {
            Part::Body { ty, label, at, .. } => kind_of(ty, label, at.file()),
            Part::Engine(name) => engine_kind(name),
        }
    }

    /// Which site it is within a build, the same in every session (D395
    /// §2): FNV-1a over the body's `TypeId`, its label and its call site
    /// (the file scrubbed, line, column). Every aggregation keys a path on
    /// its codes. An engine site's code is its kind.
    #[must_use]
    pub fn code(&self) -> u64 {
        match self.0 {
            Part::Body { code, .. } => code,
            Part::Engine(name) => engine_kind(name),
        }
    }

    /// The call site of a body's constructor, `file:line:col`, the file
    /// with no machine prefix (a registry path holds the user's home).
    #[must_use]
    pub fn at(&self) -> Option<String> {
        match self.0 {
            Part::Body { at, .. } => Some(format!(
                "{}:{}:{}",
                crate::field::signature_path(at.file()),
                at.line(),
                at.column()
            )),
            Part::Engine(_) => None,
        }
    }

    /// An engine site's name, as a consumer's test builds a delta.
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    #[must_use]
    pub const fn testing_engine(name: &'static str) -> Self {
        Self::engine(name)
    }

    /// A body site's name, as a consumer's test builds a delta: the body's
    /// type, its type name, its label and its constructor's call site.
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    #[must_use]
    pub fn testing_body(
        type_id: std::any::TypeId,
        ty: &'static str,
        label: Option<&'static str>,
        at: &'static Location<'static>,
    ) -> Self {
        let body = Body { type_id, at, ty, label };
        Self::body(&body, code_of(&body))
    }

    /// Whether it is a body's (tests).
    #[cfg(test)]
    pub(crate) fn is_body(&self) -> bool {
        matches!(self.0, Part::Body { .. })
    }

    /// Its full type name, or its engine name (tests).
    #[cfg(test)]
    pub(crate) fn ty(&self) -> &'static str {
        match self.0 {
            Part::Body { ty, .. } => ty,
            Part::Engine(name) => name,
        }
    }
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// FNV-1a as a [`std::hash::Hasher`], so a `TypeId` feeds it through its
/// own `Hash` (fixed per build, D395 §2).
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = fnv(self.0, bytes);
    }
}

fn with_label(h: u64, label: Option<&str>) -> u64 {
    match label {
        Some(label) => fnv(fnv(h, b"\0label\0"), label.as_bytes()),
        None => h,
    }
}

/// `file` scrubbed ([`crate::field::scrubbed_segments`]) into `h`, with no
/// allocation.
fn with_file(h: u64, file: &str) -> u64 {
    crate::field::scrubbed_segments(file)
        .enumerate()
        .fold(fnv(h, b"\0file\0"), |h, (i, segment)| {
            let h = if i == 0 { h } else { fnv(h, b"/") };
            fnv(h, segment.as_bytes())
        })
}

/// [`SiteName::kind`] of a body of type `ty` labelled `label`, made in
/// `file` (unscrubbed): the field recorder's owners take it too, so a
/// signature and a site read one judgement (class 26).
pub(crate) fn kind_of(ty: &str, label: Option<&str>, file: &str) -> u64 {
    let h = fnv(fnv(FNV, b"body\0"), ty.as_bytes());
    with_file(with_label(h, label), file)
}

/// [`SiteName::code`] of `body` (D395 §2): its `TypeId`, its label and its
/// call site, the file scrubbed. The same in every session of one build;
/// allocates nothing.
pub(crate) fn code_of(body: &Body) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut h = Fnv(fnv(FNV, b"code\0"));
    body.type_id.hash(&mut h);
    let h = with_file(with_label(h.finish(), body.label), body.at.file());
    let h = fnv(h, &body.at.line().to_le_bytes());
    fnv(h, &body.at.column().to_le_bytes())
}

/// [`SiteName::kind`] of an engine name.
pub(crate) fn engine_kind(name: &str) -> u64 {
    fnv(fnv(FNV, b"engine\0"), name.as_bytes())
}

/// A type's short name, for display: `a::b::card::{{closure}}` is `card`,
/// `a::item<alloc::string::String>::{{closure}}` is `item`. Display only:
/// what it cannot read (a char `'>'` among the arguments) it shows whole.
pub(crate) fn short_type_name(ty: &'static str) -> &'static str {
    let trimmed = ty.trim_end_matches("::{{closure}}");
    let bare = without_trailing_arguments(trimmed).unwrap_or(trimmed);
    bare.rsplit("::").next().unwrap_or(bare)
}

/// `ty` without the generic arguments it ends with (`a::item<u8>` is
/// `a::item`), when they close; `None` when it ends in none.
fn without_trailing_arguments(ty: &str) -> Option<&str> {
    if !ty.ends_with('>') || ty.ends_with("->") {
        return None;
    }
    let mut depth = 0usize;
    let bytes = ty.as_bytes();
    for (i, &b) in bytes.iter().enumerate().rev() {
        match b {
            b'>' if i.checked_sub(1).and_then(|j| bytes.get(j)) != Some(&b'-') => depth = depth.saturating_add(1),
            b'<' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    let head = ty.get(..i)?;
                    return Some(head.strip_suffix("::").unwrap_or(head)).filter(|head| !head.is_empty());
                }
            }
            _ => {}
        }
    }
    None
}

/// A broken variant the identity referee must catch (tests).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Broken {
    /// A body keyed by a text made of its type name and label.
    Text(fn(&'static str, Option<&'static str>) -> &'static str),
    /// r2's rule: a code also takes the body's first-mount order among the
    /// bodies of its type name, label and call site (class 47).
    FirstMountOrder,
    /// Sites by raw key only: no alias on a known code (scrub drift).
    NoAlias,
    /// A code without the `TypeId`.
    NoTypeId,
    /// The cap is checked before the known site.
    CapFirst,
}

#[derive(Clone, Copy, Debug)]
struct SiteEntry {
    parent: Site,
    name: SiteName,
    /// A fold site (`<parent>>…`), or `<other>`: it absorbs its descendants.
    absorbs: bool,
}

/// The session's sites, as a trie (§3.1), keyed by `(parent, Key)`.
/// Interning a path the session has seen allocates nothing; a new one
/// happens at mount. Nothing outlives the session.
#[derive(Debug)]
pub(crate) struct Sites {
    entries: Vec<SiteEntry>,
    /// The fast path: a raw key's site.
    index: Map<(Site, Key), Site>,
    /// The judgement (D395 §3): a site is its code under its parent, so two
    /// raw keys whose call sites scrub to one path are one site.
    codes: Map<(Site, u64), Site>,
    /// [`Broken::FirstMountOrder`]'s orders (tests).
    #[cfg(test)]
    ords: Map<(Site, &'static str, Option<&'static str>, &'static Location<'static>), u64>,
    /// The fold site of each parent that has one.
    folds: Map<Site, Site>,
    named: usize,
    folded: u64,
    #[cfg(test)]
    pub(crate) broken: Option<Broken>,
    /// [`MAX_SITES`], lowered by a test.
    #[cfg(test)]
    pub(crate) cap: usize,
}

impl Default for Sites {
    fn default() -> Self {
        Self::new()
    }
}

impl Sites {
    /// The root and `<other>` alone.
    pub(crate) fn new() -> Self {
        Self {
            entries: vec![
                SiteEntry {
                    parent: Site::ROOT,
                    name: SiteName::engine(""),
                    absorbs: false,
                },
                SiteEntry {
                    parent: Site::ROOT,
                    name: SiteName::engine(OTHER_NAME),
                    absorbs: true,
                },
            ],
            index: Map::default(),
            codes: Map::default(),
            #[cfg(test)]
            ords: Map::default(),
            // Allocated up front: a fold happens past the bound, where no
            // intern may allocate (class 13, D300).
            folds: Map::with_capacity_and_hasher(MAX_FOLD_SITES, crate::hash::Fixed::default()),
            named: 0,
            folded: 0,
            #[cfg(test)]
            broken: None,
            #[cfg(test)]
            cap: MAX_SITES,
        }
    }

    /// [`MAX_SITES`] (a test may lower it).
    fn cap(&self) -> usize {
        #[cfg(test)]
        return self.cap;
        #[cfg(not(test))]
        MAX_SITES
    }

    /// The site of `name` under `parent`. A parent that absorbs (a fold
    /// site, `<other>`) answers for all its descendants; an unknown parent
    /// folds into `<other>`; past [`MAX_SITES`] a new path folds into its
    /// parent's `…` site. Each fold is counted ([`Sites::folded`]).
    pub(crate) fn intern(&mut self, parent: Site, name: &'static str) -> Site {
        self.intern_as(parent, Key::Engine(name))
    }

    /// The site of `key` under `parent` (D395 §3), in this order: an
    /// unknown or absorbing parent folds; a known raw `(parent, key)` is its
    /// site, past the cap too, with no allocation (the fast path); else the
    /// key's code, computed with no allocation: a known `(parent, code)` is
    /// that site (the raw key is kept as its alias below the cap); past the
    /// cap a new code folds; else a new site.
    pub(crate) fn intern_as(&mut self, parent: Site, key: Key) -> Site {
        let Some(entry) = self.entry(parent) else {
            self.folded = self.folded.saturating_add(1);
            return Site::OTHER;
        };
        if entry.absorbs {
            self.folded = self.folded.saturating_add(1);
            return parent;
        }
        #[cfg(test)]
        let key = match (self.broken, key) {
            (Some(Broken::Text(text)), Key::Body(b)) => Key::Engine(text(b.ty, b.label)),
            _ => key,
        };
        #[cfg(test)]
        if matches!(self.broken, Some(Broken::CapFirst)) && self.named >= self.cap() {
            return self.fold(parent);
        }
        if let Some(&site) = self.index.get(&(parent, key)) {
            return site;
        }
        self.by_code(parent, key)
    }

    /// [`Self::intern_as`] for a raw key not met under `parent`: the site of
    /// its code (a mount).
    #[cold]
    #[inline(never)]
    fn by_code(&mut self, parent: Site, key: Key) -> Site {
        let code = match key {
            Key::Body(body) => self.body_code(parent, &body),
            Key::Engine(name) => engine_kind(name),
        };
        #[cfg(test)]
        let alias = !matches!(self.broken, Some(Broken::NoAlias));
        #[cfg(not(test))]
        let alias = true;
        if let Some(&site) = self.codes.get(&(parent, code)).filter(|_| alias) {
            if self.named < self.cap() {
                self.index.insert((parent, key), site);
            }
            return site;
        }
        if self.named >= self.cap() {
            return self.fold(parent);
        }
        self.new_site(parent, key, code)
    }

    /// A body's code under `parent`: [`code_of`].
    #[cfg(not(test))]
    fn body_code(&mut self, _parent: Site, body: &Body) -> u64 {
        code_of(body)
    }

    /// A body's code under `parent`: [`code_of`], or a broken variant's.
    #[cfg(test)]
    fn body_code(&mut self, parent: Site, body: &Body) -> u64 {
        match self.broken {
            Some(Broken::NoTypeId) => {
                let h = with_file(with_label(fnv(FNV, b"code\0"), body.label), body.at.file());
                fnv(fnv(h, &body.at.line().to_le_bytes()), &body.at.column().to_le_bytes())
            }
            Some(Broken::FirstMountOrder) => {
                let next = self.ords.entry((parent, body.ty, body.label, body.at)).or_insert(0);
                let ord = *next;
                *next = next.saturating_add(1);
                fnv(code_of(body), &ord.to_le_bytes())
            }
            _ => code_of(body),
        }
    }

    /// A new named site of `key` under `parent` (below the cap: a mount,
    /// which may allocate).
    fn new_site(&mut self, parent: Site, key: Key, code: u64) -> Site {
        let name = match key {
            Key::Engine(name) => SiteName::engine(name),
            Key::Body(body) => SiteName::body(&body, code),
        };
        let site = self.push(SiteEntry {
            parent,
            name,
            absorbs: false,
        });
        self.index.insert((parent, key), site);
        self.codes.insert((parent, code), site);
        self.named = self.named.saturating_add(1);
        if self.named == self.cap() {
            // The last named site makes room for every fold site, so a
            // fold never allocates.
            self.entries.reserve(MAX_FOLD_SITES);
        }
        site
    }

    #[cold]
    #[inline(never)]
    fn fold(&mut self, parent: Site) -> Site {
        self.folded = self.folded.saturating_add(1);
        if let Some(&site) = self.folds.get(&parent) {
            return site;
        }
        if self.folds.len() >= MAX_FOLD_SITES {
            return Site::OTHER;
        }
        let site = self.push(SiteEntry {
            parent,
            name: SiteName::engine(FOLD_NAME),
            absorbs: true,
        });
        self.folds.insert(parent, site);
        site
    }

    fn push(&mut self, entry: SiteEntry) -> Site {
        let id = u32::try_from(self.entries.len()).unwrap_or(u32::MAX);
        self.entries.push(entry);
        Site(id)
    }

    fn entry(&self, site: Site) -> Option<SiteEntry> {
        self.entries.get(usize::try_from(site.0).ok()?).copied()
    }

    /// The parent of `site` (`None` for the root or an unknown site).
    pub(crate) fn parent(&self, site: Site) -> Option<Site> {
        if site == Site::ROOT {
            return None;
        }
        self.entry(site).map(|e| e.parent)
    }

    /// The name of `site`, its path's last segment.
    pub(crate) fn name(&self, site: Site) -> Option<SiteName> {
        self.entry(site).map(|e| e.name)
    }

    /// `site`'s path from the root, shown names joined by `>`: for reports
    /// and tests, never on a counting path, never a key (two paths may show
    /// one text).
    pub(crate) fn path(&self, site: Site) -> String {
        let mut names = Vec::new();
        let mut at = site;
        while at != Site::ROOT && names.len() <= self.entries.len() {
            match self.entry(at) {
                Some(e) => {
                    names.push(e.name.name());
                    at = e.parent;
                }
                None => {
                    names.push("?");
                    break;
                }
            }
        }
        names.reverse();
        names.join(">")
    }

    /// Every site interned, `<other>` and fold sites included.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// The named sites: what the cap counts (tests).
    #[cfg(test)]
    pub(crate) fn named(&self) -> usize {
        self.named
    }

    /// How many interns folded (into `…`, into an absorbing parent, or into `<other>`).
    pub(crate) fn folded(&self) -> u64 {
        self.folded
    }

    /// The sites added since `from` (an earlier [`Sites::len`]), as `(site,
    /// parent, name)`: the name-table delta gui-telemetry sends (§4.4).
    pub(crate) fn since(&self, from: usize) -> impl Iterator<Item = (Site, Site, SiteName)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .skip(from)
            .map(|(i, e)| (Site(u32::try_from(i).unwrap_or(u32::MAX)), e.parent, e.name))
    }
}

/// A static name a signal goes by (§3.2): its label, else where it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Name {
    /// A label the app gave.
    Label(&'static str),
    /// The `#[track_caller]` location it was created at.
    At(&'static Location<'static>),
}

/// An interned [`Name`]. `0` is `<other>`: what a full table answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NameId(u32);

impl NameId {
    /// `<other>`.
    pub(crate) const OTHER: Self = Self(0);

    /// The `u32` it travels as.
    pub(crate) fn raw(self) -> u32 {
        self.0
    }

    /// A name id read back.
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// The most names a session interns.
pub(crate) const MAX_NAMES: usize = 16_384;

/// The names a session's table holds before it grows: the engine's own
/// and an app's first screens', so mounting a row with a new signal site
/// in a frame does not grow it (D384), and one more window signal does not
/// move where it grows. About 10 KiB.
pub(crate) const NAMES_SIZED: usize = 256;

/// The session's signal names (§3.2, §4.4).
#[derive(Debug, Default)]
pub(crate) struct Names {
    names: Vec<Name>,
    index: Map<Name, NameId>,
    folded: u64,
}

impl Names {
    /// A session's table, sized for [`NAMES_SIZED`] names.
    pub(crate) fn sized() -> Self {
        Self {
            names: Vec::with_capacity(NAMES_SIZED),
            index: Map::with_capacity_and_hasher(NAMES_SIZED, crate::hash::Fixed::default()),
            folded: 0,
        }
    }

    /// The id of `name`; past [`MAX_NAMES`], [`NameId::OTHER`] (counted).
    pub(crate) fn intern(&mut self, name: Name) -> NameId {
        if let Some(&id) = self.index.get(&name) {
            return id;
        }
        if self.names.len() >= MAX_NAMES {
            self.folded = self.folded.saturating_add(1);
            return NameId::OTHER;
        }
        self.names.push(name);
        let id = NameId(u32::try_from(self.names.len()).unwrap_or(u32::MAX));
        self.index.insert(name, id);
        id
    }

    /// The name of `id` (`None` for `<other>` or an unknown id).
    pub(crate) fn get(&self, id: NameId) -> Option<Name> {
        let at = usize::try_from(id.0.checked_sub(1)?).ok()?;
        self.names.get(at).copied()
    }

    /// How many names are interned.
    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }

    /// How many interns found the table full.
    pub(crate) fn folded(&self) -> u64 {
        self.folded
    }

    /// The names added since `from` (an earlier [`Names::len`]): the delta gui-telemetry sends.
    pub(crate) fn since(&self, from: usize) -> impl Iterator<Item = (NameId, Name)> + '_ {
        self.names
            .iter()
            .enumerate()
            .skip(from)
            .map(|(i, n)| (NameId(u32::try_from(i.saturating_add(1)).unwrap_or(u32::MAX)), *n))
    }
}

/// What names a page (§3.6): the site of the outermost tab or sidebar
/// panel's content, or a name the app set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PageName {
    /// Automatic: the active panel content's site.
    Site(Site),
    /// Explicit: `gui::profile::page(name)`.
    Named(&'static str),
}

/// An interned page, as every record carries it (`u16`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Page(u16);

impl Page {
    /// No page is known.
    pub(crate) const NONE: Self = Self(0);
    /// `<other>`: what a full page table answers.
    pub(crate) const OTHER: Self = Self(u16::MAX);

    /// The `u16` it travels as.
    pub(crate) fn raw(self) -> u16 {
        self.0
    }

    /// A page read back.
    pub(crate) fn from_raw(raw: u16) -> Self {
        Self(raw)
    }
}

/// The session's pages.
#[derive(Debug, Default)]
pub(crate) struct Pages {
    pages: Vec<PageName>,
    index: Map<PageName, Page>,
    folded: u64,
}

/// The most pages a session interns (ids 1..=MAX_PAGES; `u16::MAX` is `<other>`).
pub(crate) const MAX_PAGES: usize = 4_096;

impl Pages {
    /// The page of `name`; past [`MAX_PAGES`], [`Page::OTHER`] (counted).
    pub(crate) fn intern(&mut self, name: PageName) -> Page {
        if let Some(&page) = self.index.get(&name) {
            return page;
        }
        if self.pages.len() >= MAX_PAGES {
            self.folded = self.folded.saturating_add(1);
            return Page::OTHER;
        }
        self.pages.push(name);
        let page = Page(u16::try_from(self.pages.len()).unwrap_or(u16::MAX));
        self.index.insert(name, page);
        page
    }

    /// The name of `page`.
    pub(crate) fn get(&self, page: Page) -> Option<PageName> {
        let at = usize::from(page.0.checked_sub(1)?);
        self.pages.get(at).copied()
    }

    /// How many interns found the table full.
    pub(crate) fn folded(&self) -> u64 {
        self.folded
    }

    /// How many pages are interned.
    pub(crate) fn len(&self) -> usize {
        self.pages.len()
    }

    /// The pages added since `from` (an earlier [`Pages::len`]): the delta gui-telemetry sends (§4.4).
    pub(crate) fn since(&self, from: usize) -> impl Iterator<Item = (Page, PageName)> + '_ {
        self.pages
            .iter()
            .enumerate()
            .skip(from)
            .map(|(i, p)| (Page(u16::try_from(i.saturating_add(1)).unwrap_or(u16::MAX)), *p))
    }
}
