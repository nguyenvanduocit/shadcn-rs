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

#[derive(Clone, Copy, Debug)]
struct SiteEntry {
    parent: Site,
    name: &'static str,
    /// A fold site (`<parent>>…`), or `<other>`: it absorbs its descendants.
    absorbs: bool,
}

/// The session's sites, as a trie (§3.1). Interning a path the session has
/// seen allocates nothing; a new one happens at mount.
#[derive(Debug)]
pub(crate) struct Sites {
    entries: Vec<SiteEntry>,
    index: Map<(Site, &'static str), Site>,
    /// The fold site of each parent that has one.
    folds: Map<Site, Site>,
    named: usize,
    folded: u64,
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
                    name: "",
                    absorbs: false,
                },
                SiteEntry {
                    parent: Site::ROOT,
                    name: OTHER_NAME,
                    absorbs: true,
                },
            ],
            index: Map::default(),
            // Allocated up front: a fold happens past the bound, where no
            // intern may allocate (class 13, D300).
            folds: Map::with_capacity_and_hasher(MAX_FOLD_SITES, crate::hash::Fixed::default()),
            named: 0,
            folded: 0,
        }
    }

    /// The site of `name` under `parent`. A parent that absorbs (a fold
    /// site, `<other>`) answers for all its descendants; an unknown parent
    /// folds into `<other>`; past [`MAX_SITES`] a new path folds into its
    /// parent's `…` site. Each fold is counted ([`Sites::folded`]).
    pub(crate) fn intern(&mut self, parent: Site, name: &'static str) -> Site {
        let Some(entry) = self.entry(parent) else {
            self.folded = self.folded.saturating_add(1);
            return Site::OTHER;
        };
        if entry.absorbs {
            self.folded = self.folded.saturating_add(1);
            return parent;
        }
        if let Some(&site) = self.index.get(&(parent, name)) {
            return site;
        }
        if self.named < MAX_SITES {
            let site = self.push(SiteEntry {
                parent,
                name,
                absorbs: false,
            });
            self.index.insert((parent, name), site);
            self.named = self.named.saturating_add(1);
            if self.named == MAX_SITES {
                // The last named site (a mount, which may allocate) makes
                // room for every fold site, so a fold never allocates.
                self.entries.reserve(MAX_FOLD_SITES);
            }
            return site;
        }
        self.fold(parent)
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
            name: FOLD_NAME,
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

    /// The last segment of `site`'s path.
    pub(crate) fn name(&self, site: Site) -> Option<&'static str> {
        self.entry(site).map(|e| e.name)
    }

    /// `site`'s path from the root, segments joined by `>`: for reports and
    /// tests, never on a counting path.
    pub(crate) fn path(&self, site: Site) -> String {
        let mut names = Vec::new();
        let mut at = site;
        while at != Site::ROOT && names.len() <= self.entries.len() {
            match self.entry(at) {
                Some(e) => {
                    names.push(e.name);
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

    /// How many interns folded (into `…`, into an absorbing parent, or into `<other>`).
    pub(crate) fn folded(&self) -> u64 {
        self.folded
    }

    /// The sites added since `from` (an earlier [`Sites::len`]), as `(site,
    /// parent, name)`: the name-table delta gui-telemetry sends (§4.4).
    pub(crate) fn since(&self, from: usize) -> impl Iterator<Item = (Site, Site, &'static str)> + '_ {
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

/// The session's signal names (§3.2, §4.4).
#[derive(Debug, Default)]
pub(crate) struct Names {
    names: Vec<Name>,
    index: Map<Name, NameId>,
    folded: u64,
}

impl Names {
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
