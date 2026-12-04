//! Package info: a package the agent added, removed or bumped. The kind of change is read from the two versions
//! (or given) and said in words; a major bump says it may break, which is what a reviewer must notice. The
//! dependencies the install changed sit behind a count, each with a plus, minus or tilde and its kind in words.
//! Installing shows a spinner in place; a failed install says how to fix it and offers Retry. Colour is only the
//! second signal everywhere.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Role, Signal, div, icon, text, text_bound};

use crate::code::glyphs;
use crate::code::parts::{announcer, card, chevron, copy_button, format_bytes, ghost, outline};
use crate::hooks::use_copy;
use crate::theme::{ChatcnTokens, StatusTone, use_chatcn};

/// The kind of change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PackageChange {
    /// The major version moved: it may break.
    Major,
    /// New features.
    Minor,
    /// Fixes.
    Patch,
    /// A new package.
    Added,
    /// A package taken out.
    Removed,
}

impl PackageChange {
    /// The change in words.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Major => "Major update, may break",
            Self::Minor => "Minor update",
            Self::Patch => "Patch",
            Self::Added => "Added",
            Self::Removed => "Removed",
        }
    }

    fn tone(self, t: &ChatcnTokens) -> StatusTone {
        match self {
            Self::Major => t.status.amber,
            Self::Minor | Self::Patch => t.status.blue,
            Self::Added => t.status.green,
            Self::Removed => t.status.red,
        }
    }
}

/// What happened to a dependency of the package.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DependencyChange {
    /// Pulled in.
    #[default]
    Added,
    /// Dropped.
    Removed,
    /// Moved to another version.
    Updated,
}

/// A dependency the install changed.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PackageDependency {
    /// Its name.
    pub name: String,
    /// Its version now.
    pub version: Option<String>,
    /// Its version before an update.
    pub from: Option<String>,
    /// What happened.
    pub change: DependencyChange,
}

impl PackageDependency {
    setters!(name: String, version: Option<String>, from: Option<String>, change: DependencyChange);

    /// `name` at `version`, with `change`.
    #[must_use]
    pub fn new(name: impl Into<String>, version: Option<&str>, change: DependencyChange) -> Self {
        Self {
            name: name.into(),
            version: version.map(str::to_owned),
            from: None,
            change,
        }
    }

    /// How a screen reader hears it.
    #[must_use]
    pub fn said(&self) -> String {
        let v = self.version.clone().unwrap_or_default();
        match (self.change, &self.from) {
            (DependencyChange::Added, _) => format!("Added {} {v}", self.name),
            (DependencyChange::Removed, _) => format!("Removed {} {v}", self.name),
            (DependencyChange::Updated, Some(f)) => format!("Updated {} from {f} to {v}", self.name),
            (DependencyChange::Updated, None) => format!("Updated {} to {v}", self.name),
        }
        .trim_end()
        .to_owned()
    }
}

/// Where the install is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PackageState {
    /// Installing.
    Installing,
    /// Done.
    #[default]
    Installed,
    /// It failed.
    Failed,
}

/// What a package info card shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PackageInfoProps {
    /// The package.
    pub name: String,
    /// Its version now (none once removed).
    pub version: Option<String>,
    /// Its version before (none when added).
    pub previous_version: Option<String>,
    /// The kind of change; read from the versions when `None`.
    pub change: Option<PackageChange>,
    /// What it is.
    pub description: Option<String>,
    /// The dependencies the install changed.
    pub dependencies: Vec<PackageDependency>,
    /// Its licence.
    pub license: Option<String>,
    /// Its gzip size in bytes.
    pub size: Option<u64>,
    /// Its registry page.
    pub href: Option<String>,
    /// The command that made the change.
    pub command: Option<String>,
    /// Where the install is.
    pub state: PackageState,
    /// What failed and how to fix it.
    pub error: Option<String>,
}

impl PackageInfoProps {
    setters!(
        name: String,
        version: Option<String>,
        previous_version: Option<String>,
        change: Option<PackageChange>,
        description: Option<String>,
        dependencies: Vec<PackageDependency>,
        license: Option<String>,
        size: Option<u64>,
        href: Option<String>,
        command: Option<String>,
        state: PackageState,
        error: Option<String>,
    );

    /// `name` moving from `from` to `to`.
    #[must_use]
    pub fn new(name: impl Into<String>, from: Option<&str>, to: Option<&str>) -> Self {
        Self {
            name: name.into(),
            previous_version: from.map(str::to_owned),
            version: to.map(str::to_owned),
            ..Self::default()
        }
    }

    /// The kind of change, given or read from the versions.
    #[must_use]
    pub fn kind(&self) -> Option<PackageChange> {
        self.change
            .or_else(|| change_of(self.previous_version.as_deref(), self.version.as_deref()))
    }

    /// What the live region says.
    #[must_use]
    pub fn said(&self) -> String {
        match self.state {
            PackageState::Installing => format!("Installing {}", self.name),
            PackageState::Failed => format!("Installing {} failed", self.name),
            PackageState::Installed => match self.kind() {
                Some(k) => format!("{}: {}", self.name, k.word()),
                None => self.name.clone(),
            },
        }
    }
}

/// `1.2.3` (a leading `^`, `~`, `=` or `v` dropped; missing parts zero) as numbers.
fn semver(v: &str) -> Option<[u64; 3]> {
    let v = v.trim().trim_start_matches(['^', '~', '=', 'v']);
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let major = parts.next().flatten()?;
    let minor = parts.next().flatten().unwrap_or(0);
    let patch = parts.next().flatten().unwrap_or(0);
    Some([major, minor, patch])
}

/// The kind of change from `from` to `to`: added or removed when one is missing, else the first part that moved.
#[must_use]
pub fn change_of(from: Option<&str>, to: Option<&str>) -> Option<PackageChange> {
    match (from, to) {
        (None, Some(_)) => Some(PackageChange::Added),
        (Some(_), None) => Some(PackageChange::Removed),
        (Some(a), Some(b)) => {
            let ([a0, a1, _], [b0, b1, _]) = (semver(a)?, semver(b)?);
            Some(if a0 != b0 {
                PackageChange::Major
            } else if a1 != b1 {
                PackageChange::Minor
            } else {
                PackageChange::Patch
            })
        }
        (None, None) => None,
    }
}

/// A package info card being built.
#[must_use]
pub struct PackageInfo {
    props: Value<PackageInfoProps>,
    on_retry: Option<Callback<()>>,
    on_open_link: Option<Callback<String>>,
}

/// A package info card showing `props`.
pub fn package_info<M>(props: impl IntoValue<PackageInfoProps, M>) -> PackageInfo {
    PackageInfo {
        props: props.into_value(),
        on_retry: None,
        on_open_link: None,
    }
}

impl PackageInfo {
    /// Shows Retry once failed.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears the registry link pressed, with its address.
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }
}

impl IntoElement for PackageInfo {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_retry,
            on_open_link,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let kind = Computed::new(move || data.with(PackageInfoProps::kind));
            let state = move || data.with(|p| p.state);
            let deps_open = Signal::new(false);
            let copier = use_copy();
            let has_retry = on_retry.is_some();
            let has_link = on_open_link.is_some();
            card(c, "package-info")
                .padding(14.0)
                .gap(10.0)
                .child(announcer("package-info-status", move || {
                    data.with(PackageInfoProps::said)
                }))
                .child(
                    div()
                        .named("package-info-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .flex_wrap(true)
                        .gap(8.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .size(16.0)
                                .child(
                                    show(
                                        move || state() == PackageState::Installing,
                                        || shadcn::spinner().size(14.0),
                                    )
                                    .or_else(move || {
                                        icon(glyphs::package())
                                            .size(16.0)
                                            .aria_hidden(true)
                                            .text_color(move || c.get().fg_subtle)
                                    }),
                                ),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.name.clone()))
                                .named("package-info-name")
                                .role(Role::Heading)
                                .font_family(move || c.mono())
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(
                            text_bound(move || {
                                data.with(|p| match (&p.previous_version, &p.version) {
                                    (Some(a), Some(b)) => format!("{a} → {b}"),
                                    (None, Some(v)) | (Some(v), None) => v.clone(),
                                    (None, None) => String::new(),
                                })
                            })
                            .named("package-info-versions")
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                        )
                        .child(show(
                            move || kind.get().is_some() && state() != PackageState::Installing,
                            move || {
                                text_bound(move || kind.get().map(PackageChange::word).unwrap_or_default().to_owned())
                                    .named("package-info-change")
                                    .text_size(11.0)
                                    .font_weight(500)
                                    .padding_x(6.0)
                                    .height(18.0)
                                    .radius(999.0)
                                    .border(1.0)
                                    .border_color(move || {
                                        kind.get().map_or(c.get().border, |k| k.tone(&c.get()).border)
                                    })
                                    .background(move || kind.get().map_or(c.get().fill, |k| k.tone(&c.get()).bg))
                                    .text_color(move || kind.get().map_or(c.get().fg, |k| k.tone(&c.get()).fg))
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.description.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || state() == PackageState::Failed,
                    move || {
                        let retry = on_retry.clone();
                        div()
                            .named("package-info-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Start)
                            .gap(8.0)
                            .padding(10.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .text_size(12.0)
                            .child(
                                icon(Icon::CircleX)
                                    .size(14.0)
                                    .flex_shrink(0.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| p.error.clone().unwrap_or_else(|| "The install failed.".to_owned()))
                                })
                                .flex_grow(1.0)
                                .min_width(0.0),
                            )
                            .child(show(
                                move || has_retry,
                                move || {
                                    let retry = retry.clone();
                                    outline("package-info-retry")
                                        .on_click(move |_| {
                                            if let Some(f) = &retry {
                                                f.call(());
                                            }
                                        })
                                        .child(icon(Icon::RotateCw).size(14.0))
                                        .child(text("Retry"))
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.license.is_some() || p.size.is_some() || p.href.is_some()),
                    move || {
                        let link = on_open_link.clone();
                        div()
                            .named("package-info-meta")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .flex_wrap(true)
                            .gap(12.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(show(
                                move || data.with(|p| p.license.is_some()),
                                move || text_bound(move || data.with(|p| p.license.clone().unwrap_or_default())),
                            ))
                            .child(show(
                                move || data.with(|p| p.size.is_some()),
                                move || {
                                    text_bound(move || {
                                        format!("{} gzip", format_bytes(data.with(|p| p.size.unwrap_or(0))))
                                    })
                                    .named("package-info-size")
                                    .tabular_nums(true)
                                },
                            ))
                            .child(div().flex_grow(1.0))
                            .child(show(
                                move || has_link && data.with(|p| p.href.is_some()),
                                move || {
                                    let link = link.clone();
                                    ghost("package-info-link")
                                        .role(Role::Link)
                                        .aria_label(move || {
                                            Some(format!(
                                                "Open {} in the registry, in a new tab",
                                                data.with(|p| p.name.clone())
                                            ))
                                        })
                                        .on_click(move |_| {
                                            if let (Some(f), Some(h)) = (&link, data.with(|p| p.href.clone())) {
                                                f.call(h);
                                            }
                                        })
                                        .child(text("Registry"))
                                        .child(icon(Icon::ArrowUpRight).size(12.0))
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.command.is_some()),
                    move || {
                        div()
                            .named("package-info-command")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .padding_left(10.0)
                            .padding_right(4.0)
                            .height(32.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().inset)
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .child(text("$").aria_hidden(true).text_color(move || c.get().fg_subtle))
                            .child(
                                text_bound(move || data.with(|p| p.command.clone().unwrap_or_default()))
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .truncate(true)
                                    .nowrap(true),
                            )
                            .child(copy_button(
                                c,
                                "package-info-copy",
                                copier,
                                || "Copy command".to_owned(),
                                move || data.with(|p| p.command.clone().unwrap_or_default()),
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.dependencies.is_empty()),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .child(
                                ghost("package-info-deps")
                                    .aria_expanded(move || Some(deps_open.get()))
                                    .align_self(Align::Start)
                                    .on_click(move |_| deps_open.set(!deps_open.get_untracked()))
                                    .child(chevron(c, move || deps_open.get()))
                                    .child(text_bound(move || {
                                        let n = data.with(|p| p.dependencies.len());
                                        if n == 1 {
                                            "1 dependency changed".to_owned()
                                        } else {
                                            format!("{n} dependencies changed")
                                        }
                                    })),
                            )
                            .child(show(
                                move || deps_open.get(),
                                move || {
                                    div()
                                        .named("package-info-dep-list")
                                        .role(Role::List)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .padding_left(24.0)
                                        .child(each(
                                            move || data.with(|p| p.dependencies.clone()),
                                            |d| d.name.clone(),
                                            move |row| {
                                                let change = move || row.with_item(|d| d.change);
                                                div()
                                                    .named("package-info-dep")
                                                    .role(Role::ListItem)
                                                    .aria_label(move || Some(row.with_item(PackageDependency::said)))
                                                    .display(Display::Flex)
                                                    .align_items(Align::Center)
                                                    .gap(8.0)
                                                    .height(24.0)
                                                    .font_family(move || c.mono())
                                                    .text_size(12.0)
                                                    .child(
                                                        text_bound(move || {
                                                            match change() {
                                                                DependencyChange::Added => "+",
                                                                DependencyChange::Removed => "\u{2212}",
                                                                DependencyChange::Updated => "~",
                                                            }
                                                            .to_owned()
                                                        })
                                                        .aria_hidden(true)
                                                        .width(10.0)
                                                        .text_color(move || {
                                                            let t = c.get();
                                                            match change() {
                                                                DependencyChange::Added => t.status.green.fg,
                                                                DependencyChange::Removed => t.status.red.fg,
                                                                DependencyChange::Updated => t.status.blue.fg,
                                                            }
                                                        }),
                                                    )
                                                    .child(text_bound(move || row.with_item(|d| d.name.clone())))
                                                    .child(
                                                        text_bound(move || {
                                                            row.with_item(|d| match (&d.from, &d.version) {
                                                                (Some(f), Some(v)) => format!("{f} → {v}"),
                                                                (_, Some(v)) => v.clone(),
                                                                _ => String::new(),
                                                            })
                                                        })
                                                        .text_color(move || c.get().fg_subtle),
                                                    )
                                            },
                                        ))
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_change_is_read_from_the_versions() {
        assert_eq!(change_of(Some("3.24.2"), Some("4.1.5")), Some(PackageChange::Major));
        assert_eq!(change_of(Some("^1.2.0"), Some("1.3.0")), Some(PackageChange::Minor));
        assert_eq!(
            change_of(Some("v1.2.0"), Some("1.2.9-beta.1")),
            Some(PackageChange::Patch)
        );
        assert_eq!(change_of(None, Some("1.0.0")), Some(PackageChange::Added));
        assert_eq!(change_of(Some("1.0.0"), None), Some(PackageChange::Removed));
        assert_eq!(change_of(Some("latest"), Some("1.0.0")), None);
    }

    #[test]
    fn a_dependency_is_heard_with_its_kind() {
        let d = PackageDependency::new("@zod/core", Some("0.11.6"), DependencyChange::Updated)
            .from(Some("0.10.0".to_owned()));
        assert_eq!(d.said(), "Updated @zod/core from 0.10.0 to 0.11.6");
    }
}
