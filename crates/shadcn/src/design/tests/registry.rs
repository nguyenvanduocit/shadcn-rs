//! Decode the upstream cells independently of the preset literals. A missing decoder is
//! reported by path, so unsupported legacy syntax cannot turn a bad value into a pass.

use std::collections::BTreeMap;
use std::fmt::Debug;

use crate::design::{
    AccordionFrame, AlertKind, Case, CodeBlockSurface, ControlBox, Corner, Design, DrawerFrame, Leading, RadioChecked,
    SelectPadding, TextRole, TextSize, Tracking,
};
use crate::theme::{ColorRole, Ink, RadiusStep, ShadowStep, TextStep, Tone};

fn tokens(cell: &str) -> impl DoubleEndedIterator<Item = &str> {
    cell.split_whitespace()
        .map(|token| token.rsplit(':').next().unwrap().trim_end_matches('!'))
}

fn px(value: &str) -> Option<f32> {
    if value == "px" {
        return Some(1.0);
    }
    if let Some(value) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        if let Some(px) = value.strip_suffix("px") {
            return px.parse().ok();
        }
        if let Some(rem) = value.strip_suffix("rem") {
            return Some(rem.parse::<f32>().ok()? * 16.0);
        }
        return Some(
            value
                .strip_prefix("calc(--spacing(")?
                .strip_suffix("))")?
                .parse::<f32>()
                .ok()?
                * 4.0,
        );
    }
    Some(value.parse::<f32>().ok()? * 4.0)
}

fn dimension(cell: &str, prefix: &str) -> Option<f32> {
    tokens(cell).find_map(|token| px(token.strip_prefix(prefix)?))
}

fn step(s: &str) -> Option<RadiusStep> {
    Some(match s {
        "sm" => RadiusStep::Sm,
        "md" => RadiusStep::Md,
        "lg" => RadiusStep::Lg,
        "xl" => RadiusStep::Xl,
        "2xl" => RadiusStep::Xl2,
        "3xl" => RadiusStep::Xl3,
        "4xl" => RadiusStep::Xl4,
        _ => return None,
    })
}

fn radius(value: &str) -> Option<Corner> {
    let r = value.strip_prefix("rounded-").unwrap_or(value);
    if let Some(s) = step(r) {
        return Some(Corner::Step(s));
    }
    if let Some(expr) = r.strip_prefix("[calc(var(--radius") {
        let (name, offset) = expr.split_once(')')?;
        let s = if name.is_empty() {
            RadiusStep::Lg
        } else {
            step(name.strip_prefix('-')?)?
        };
        return Some(Corner::Plus(s, offset.strip_suffix("px)]")?.parse().ok()?));
    }
    if let Some(expr) = r.strip_prefix("[min(var(--radius-") {
        let (name, limit) = expr.split_once("),")?;
        return Some(Corner::Capped(step(name)?, limit.strip_suffix("px)]")?.parse().ok()?));
    }
    Some(match r {
        "full" => Corner::Full,
        "none" => Corner::None,
        "xs" => Corner::Px(2.0),
        other => Corner::Px(other.strip_prefix('[')?.strip_suffix("px]")?.parse().ok()?),
    })
}

fn color(s: &str) -> Option<Ink> {
    let token = s
        .strip_prefix("bg-")
        .or_else(|| s.strip_prefix("border-"))
        .or_else(|| s.strip_prefix("ring-"))
        .unwrap_or(s);
    if token == "transparent" {
        return Some(Ink::Clear);
    }
    if token == "white" {
        return Some(Ink::Fixed(gui::Color::WHITE));
    }
    let (name, alpha) = token.split_once('/').map_or((token, None), |(n, a)| (n, Some(a)));
    let role = match name {
        "primary" => ColorRole::Primary,
        "border" => ColorRole::Border,
        "input" => ColorRole::Input,
        "muted" => ColorRole::Muted,
        "foreground" => ColorRole::Foreground,
        "muted-foreground" => ColorRole::MutedForeground,
        "ring" => ColorRole::Ring,
        "background" => ColorRole::Background,
        _ => return None,
    };
    Some(match alpha {
        Some(percent) => Ink::Alpha(role, percent.parse::<f32>().ok()? / 100.0),
        None => Ink::Role(role),
    })
}

fn tone(cell: &str) -> Option<Tone> {
    let mut light = Ink::Clear;
    let mut dark = None;
    for token in cell.split_whitespace() {
        let (variants, utility) = token.rsplit_once(':').unwrap_or(("", token));
        let ink = color(utility)?;
        if variants.split(':').any(|v| v == "dark") {
            dark = Some(ink);
        } else {
            light = ink;
        }
    }
    Some(Tone {
        light,
        dark: dark.unwrap_or(light),
    })
}

fn field_title(cell: &str) -> Option<TextRole> {
    let words: Vec<_> = cell.split_whitespace().collect();
    let [size, weight, leading, case @ ..] = words.as_slice() else {
        return None;
    };
    let size = match *size {
        "sm" => TextStep::Sm,
        "xs" => TextStep::Xs,
        _ => return None,
    };
    let weight = match *weight {
        "medium" => 500,
        "inherited" => 400,
        "semibold" => 600,
        _ => return None,
    };
    Some(TextRole {
        leading: match *leading {
            "snug" => Leading::Snug,
            "relaxed" => Leading::Relaxed,
            "normal" => Leading::Normal,
            _ => return None,
        },
        case: match case {
            [] => Case::AsWritten,
            ["uppercase"] => Case::Upper,
            _ => return None,
        },
        ..TextRole::step(size, weight)
    })
}

fn repr(value: impl Debug) -> String {
    // Match the inventory's pretty Debug tokens while keeping adjacent numbers distinct.
    format!("{value:#?}")
        .lines()
        .map(|line| line.trim().trim_end_matches(','))
        .collect::<Vec<_>>()
        .join(" ")
}

fn text_role(path: &str, cell: &str, body: Option<TextRole>) -> Option<TextRole> {
    if path == "label.inline" && cell.contains("peer-data-") {
        let mut peers = ["checkbox", "radio-group-item", "switch"]
            .map(|slot| {
                let prefix = format!("peer-data-[slot={slot}]:");
                let base = cell.split_whitespace().filter(|word| !word.contains(':'));
                let overrides = cell.split_whitespace().filter_map(|word| word.strip_prefix(&prefix));
                let effective = base.chain(overrides).collect::<Vec<_>>().join(" ");
                text_role("label", &effective, body)
            })
            .into_iter();
        let first = peers.next()??;
        return peers.all(|peer| peer == Some(first)).then_some(first);
    }
    // Fields without a font-weight utility inherit the normal body weight. Alert
    // titles inherit the alert's text size and leading before applying font-medium.
    let mut role = if matches!(path, "alert.title" | "message.caption") {
        body?
    } else {
        TextRole::step(TextStep::Sm, 400)
    };
    let mut found = false;
    for word in cell
        .split_whitespace()
        .filter(|word| !word.contains("group-data-[size=sm]"))
    {
        let token = word.rsplit(':').next()?;
        match token {
            "text-muted-foreground" | "text-sidebar-foreground/70" => continue,
            "normal-case" => role.case = Case::AsWritten,
            "tracking-normal" => role.tracking = Tracking::Normal,
            "font-normal" => role.weight = 400,
            "font-medium" => role.weight = 500,
            "font-semibold" => role.weight = 600,
            "leading-none" => role.leading = Leading::None,
            "leading-normal" => role.leading = Leading::Normal,
            "leading-snug" => role.leading = Leading::Snug,
            "leading-relaxed" => role.leading = Leading::Relaxed,
            "tracking-tight" => role.tracking = Tracking::Tight,
            "tracking-wide" => role.tracking = Tracking::Wide,
            "tracking-wider" => role.tracking = Tracking::Wider,
            "tracking-widest" => role.tracking = Tracking::Widest,
            "uppercase" => role.case = Case::Upper,
            "text-[0.625rem]" => role.size = TextSize::Px(10.0),
            "text-[0.8rem]" => role.size = TextSize::Px(12.8),
            _ => {
                let text = token.strip_prefix("text-")?;
                let (size, line) = text.split_once('/').unwrap_or((text, ""));
                role.size = TextSize::Step(match size {
                    "xs" => TextStep::Xs,
                    "sm" => TextStep::Sm,
                    "base" => TextStep::Base,
                    "lg" => TextStep::Lg,
                    _ => return None,
                });
                role.leading = match line {
                    "" => Leading::Step,
                    "relaxed" => Leading::Relaxed,
                    _ => return None,
                };
            }
        }
        found = true;
    }
    // An explicit leading utility wins over the default leading supplied by a size.
    if let Some(leading) = tokens(cell)
        .filter_map(|word| match word {
            "leading-none" => Some(Leading::None),
            "leading-normal" => Some(Leading::Normal),
            "leading-snug" => Some(Leading::Snug),
            "leading-relaxed" => Some(Leading::Relaxed),
            _ => None,
        })
        .next_back()
    {
        role.leading = leading;
    }
    found.then_some(role)
}

fn shadow(path: &str, cell: &str) -> Option<ShadowStep> {
    if cell == "no override" && path == "nav.shadow" {
        return Some(ShadowStep::Sm);
    }
    if matches!(cell, "none" | "no override" | "transition-[color,box-shadow]") {
        return Some(ShadowStep::None);
    }
    Some(match tokens(cell).find_map(|t| t.strip_prefix("shadow-"))? {
        "xs" => ShadowStep::Xs,
        "sm" => ShadowStep::Sm,
        "md" => ShadowStep::Md,
        "lg" => ShadowStep::Lg,
        "xl" => ShadowStep::Xl,
        "2xl" => ShadowStep::Xl2,
        "none" => ShadowStep::None,
        _ => return None,
    })
}

fn scalar(path: &str, cell: &str, d: Option<&Design>) -> Option<f32> {
    if let Ok(px) = cell.parse() {
        return Some(px);
    }
    if cell == "no override" {
        return Some(match path {
            "empty.description_top"
            | "menubar.gap"
            | "tooltip.side_shift"
            | "slider.hit_slop"
            | "slider.thumb_border_width" => 0.0,
            "command.input_height" => d?.size.default_size,
            "input_group.addon_key.padding_x" => d?.parts.kbd.padding_x,
            "button.icon_sm_glyph" | "toggle.small_glyph" => 16.0,
            _ => return None,
        });
    }
    match path {
        "input_group.control_beside" => {
            let start = dimension(cell, "pl-")?;
            return (start == dimension(cell, "pr-")?).then_some(start);
        }
        "input.file_button_inset" => {
            let height = cell.split_whitespace().find_map(|t| t.strip_prefix("file:h-"))?;
            return Some(d?.size.sm - px(height)?);
        }
        "input_group.pull_button" | "input_group.pull_kbd" => {
            return dimension(cell, "ml-").or_else(|| dimension(cell, "-ml-").map(|px| -px));
        }
        "nav.padding_right" => return dimension(cell, "pr-").or_else(|| dimension(cell, "p-")),
        "card.spacing" => {
            return Some(
                cell.strip_prefix("[--card-spacing:--spacing(")?
                    .strip_suffix(")]")?
                    .parse::<f32>()
                    .ok()?
                    * 4.0,
            );
        }
        "slider.thumb_ring" | "sidebar.focus_ring" | "bubble.reaction_ring" => {
            return tokens(cell).find_map(|t| t.strip_prefix("ring-")?.parse().ok());
        }
        "switch.border" | "slider.thumb_border_width" => {
            return match cell {
                "border" => Some(1.0),
                "border-2" => Some(2.0),
                "border-0" => Some(0.0),
                _ => None,
            };
        }
        "switch.checked_offset" | "switch.unchecked_offset" => {
            let state = if path == "switch.checked_offset" {
                "data-checked:"
            } else {
                "data-unchecked:"
            };
            let rule = cell
                .split_whitespace()
                .find(|t| t.contains(state))?
                .rsplit(':')
                .next()?;
            let x = rule.strip_prefix("translate-x-")?;
            return if let Some(calc) = x.strip_prefix("[calc(100%") {
                calc.strip_suffix("px)]")?.parse().ok()
            } else {
                px(x)
            };
        }
        "tooltip.side_shift" => return dimension(cell, "translate-x-").map(f32::abs),
        "dialog.max_width" | "dialog.alert_max_width" => {
            return match tokens(cell).next_back()? {
                "max-w-sm" => Some(384.0),
                "max-w-md" => Some(448.0),
                "max-w-lg" => Some(512.0),
                _ => None,
            };
        }
        _ => (),
    }
    for prefix in [
        "gap-x-",
        "gap-",
        "size-",
        "min-w-",
        "h-",
        "w-",
        "px-",
        "py-",
        "p-",
        "pl-",
        "pr-",
        "pt-",
        "pb-",
        "top-",
        "right-",
        "mt-",
        "mb-",
        "translate-y-",
        "-inset-",
    ] {
        if let Some(length) = dimension(cell, prefix) {
            return Some(length);
        }
    }
    None
}

fn pair(cell: &str) -> Option<[f32; 2]> {
    if let Some((w, h)) = cell.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
    {
        return Some([w, h]);
    }
    if let Some(side) = dimension(cell, "size-").or_else(|| dimension(cell, "p-")) {
        return Some([side; 2]);
    }
    if let Some(x) = dimension(cell, "px-") {
        return Some([x, dimension(cell, "py-")?]);
    }
    Some([dimension(cell, "w-")?, dimension(cell, "h-")?])
}

fn decode(path: &str, ty: &str, cell: &str, d: Option<&Design>, body: Option<TextRole>) -> Option<String> {
    let value = match path {
        "alert.kind" => repr(match cell {
            "border" => AlertKind::Bordered,
            "border after:absolute after:-inset-y-px after:-left-px after:w-0.5" => AlertKind::Striped,
            _ => return None,
        }),
        "code_block.surface" => repr(match cell {
            "border border-input dark:bg-input/30 | border border-destructive/30 dark:border-destructive/40" => {
                CodeBlockSurface::Border
            }
            "bg-muted ring-1 ring-foreground/5 dark:ring-foreground/10 | bg-destructive/5 dark:bg-destructive/10 ring-1 ring-destructive/15 dark:ring-destructive/20" => {
                CodeBlockSurface::Ring
            }
            _ => return None,
        }),
        "card.description_leading" | "trace.body_leading" => match cell {
            "inherited" | "no override" => repr(None::<Leading>),
            "leading-relaxed" => repr(Some(Leading::Relaxed)),
            _ => return None,
        },
        "nav.link_padding" => {
            let top_level = cell
                .split_whitespace()
                .filter(|utility| !utility.contains(':'))
                .collect::<Vec<_>>()
                .join(" ");
            repr(pair(&top_level)?)
        }
        "calendar.caption_padding" => repr([dimension(cell, "pl-")?, dimension(cell, "pr-")?]),
        "calendar.cell_size" => repr(px(cell.strip_prefix("[--cell-size:--spacing(")?.strip_suffix(")]")?)?),
        "command.separator_margin" => {
            let mut margin = [0.0, 0.0];
            for utility in tokens(cell) {
                if let Some(value) = utility.strip_prefix("-mx-") {
                    margin[0] = -px(value)?;
                } else {
                    margin[1] = px(utility.strip_prefix("my-")?)?;
                }
            }
            repr(margin)
        }
        "input_group.inline_x" if cell == "no hook" => repr(0.0_f32),
        "input_group.pull_button" | "input_group.pull_kbd" if cell == "no hook" => repr(0.0_f32),
        "input_group.block_x" if cell == "no override" => repr(0.0_f32),
        "command.corner" if cell == "no override" => repr(Corner::None),
        "badge.height" if cell == "no override" => repr(0.0_f32),
        "otp.slots" if cell.contains("has-aria-invalid:border-b-destructive") => {
            repr(crate::design::OtpSlots::Separate {
                gap: dimension(cell, "gap-")?,
            })
        }
        "accordion.frame" => {
            if cell.split_whitespace().any(|t| t == "border") {
                repr(AccordionFrame::Boxed {
                    corner: radius(tokens(cell).find(|t| t.starts_with("rounded-"))?)?,
                    padding: dimension(cell, "p-")?,
                    open: tone(cell.split_whitespace().find(|t| t.starts_with("data-open:bg-"))?)?,
                })
            } else {
                repr(AccordionFrame::Divided {
                    trigger_y: dimension(cell, "py-")?,
                })
            }
        }
        "check.radio_checked" => {
            let light = cell
                .split_whitespace()
                .find_map(|word| px(word.strip_prefix("size-")?))?;
            let dark = cell.split_whitespace().find_map(|word| word.strip_prefix("dark:size-"));
            if cell.split_whitespace().any(|t| t == "data-checked:bg-primary") {
                repr(RadioChecked::Filled {
                    light,
                    dark: match dark {
                        Some(size) => px(size)?,
                        None => light,
                    },
                })
            } else if cell.split_whitespace().any(|t| t == "data-checked:border-foreground") {
                if dark.is_some() {
                    return None;
                }
                repr(RadioChecked::Dot(light))
            } else {
                return None;
            }
        }
        "drawer.frame" => {
            if let Some(inset) = dimension(cell, "inset-") {
                repr(DrawerFrame::Floating {
                    inset,
                    padding: dimension(cell, "p-")?,
                    corner: radius(
                        cell.split_whitespace()
                            .find_map(|t| t.strip_prefix("before:rounded-"))?,
                    )?,
                })
            } else {
                let mut corners = tokens(cell).map(|t| {
                    let r = t.strip_prefix("rounded-")?;
                    radius(r.split_once('-').map_or(r, |(_, step)| step))
                });
                let corner = corners.next()??;
                if !corners.all(|r| r == Some(corner)) {
                    return None;
                }
                repr(DrawerFrame::Edge { corner })
            }
        }
        "questionnaire.rest" if cell == "no override" => repr(Tone::of(Ink::Clear)),
        "field_layout.title" => repr(field_title(cell)?),
        "input_group.addon_key.fill" if cell == "no override" => repr(Tone::role(ColorRole::Muted)),
        "slider.thumb_border" if matches!(cell, "no override" | "border-none") => repr(Tone::of(Ink::Clear)),
        "slider.thumb_ring_pressed" => repr(match cell {
            "no override" => false,
            _ => cell.starts_with("active:ring-").then_some(true)?,
        }),
        "slider.thumb_rest_ring" => repr(match cell {
            "no override" => Tone::CLEAR,
            "ring-black/10 ring-1" => Tone::of(Ink::Fixed(gui::Color::BLACK.opacity(0.1))),
            _ => return None,
        }),
        "choice_card.checked_border" if cell == "no override" => repr(Tone::role(ColorRole::Border)),
        "card.body" => repr(Some(text_role(path, cell, body)?)),
        "kbd.text" => repr(text_role(path, cell, body)?.size),
        "item.xs.description_size" if cell == "no override" => match body?.size {
            TextSize::Step(step) => repr(step),
            _ => return None,
        },
        "item.xs.description_size" => {
            let text = tokens(cell).find(|t| t.starts_with("text-"))?;
            match text_role(path, text, body)?.size {
                TextSize::Step(step) => repr(step),
                _ => return None,
            }
        }
        "item.description_leading" if cell == "no override" => repr(Leading::Step),
        "item.description_leading" => repr(text_role(path, cell, body)?.leading),
        "menu.frame" => match cell {
            "no override" => "Flush",
            "p-1" | "p-1.5" => "Padded",
            _ => return None,
        }
        .into(),
        "otp.slots" if cell == "has-aria-invalid:border-destructive" => "Joined".into(),
        "close.filled" => match cell {
            "no override" => "false",
            "bg-secondary" => "true",
            _ => return None,
        }
        .into(),
        "badge.kind" => match cell {
            "h-5 border border-transparent" => "Box",
            "border-0 bg-transparent" => "Text",
            _ => return None,
        }
        .into(),
        "card.footer" | "dialog.footer" => match cell {
            "no override" | "no hook" | "px-(--card-spacing) [.border-t]:pt-(--card-spacing)" => "Plain",
            "border-t" => "Line",
            "bg-muted/50 border-t" | "bg-muted/50 border-t p-4" => "Bar",
            _ => return None,
        }
        .into(),
        "select.trigger_x" => {
            let inset = dimension(cell, "pl-").or_else(|| dimension(cell, "px-"))?;
            repr(inset)
        }
        "sidebar.adornment_top" => {
            let top = |size| {
                cell.split_whitespace()
                    .find(|t| t.contains(size))
                    .and_then(|t| dimension(t, "top-"))
            };
            repr([top("size=sm")?, top("size=default")?, top("size=lg")?])
        }
        "input_group.button_sm" => match cell {
            "no hook" => repr(None::<ControlBox>),
            "gap-1" => repr(Some(ControlBox {
                height: d?.size.default_size,
                padding_x: d?.spacing.control_x.default_size,
                corner: d?.corners.control.default_size,
            })),
            _ => return None,
        },
        _ if ty == "Tone" => repr(tone(cell)?),
        _ if ty == "TextRole" => repr(text_role(path, cell, body)?),
        _ if ty == "ShadowStep" => repr(shadow(path, cell)?),
        _ if ty == "Corner" => repr(match (path, cell) {
            (
                "alert.corner" | "card.corner" | "chart.tooltip" | "empty.corner" | "hover_card.corner"
                | "tabs.list_corner" | "tabs.trigger",
                "no override",
            ) => Corner::None,
            ("code_block.corner_small", "no override") => d?.parts.code_block.corner,
            ("input_group.button_xs_corner", "no override") => d?.corners.control.default_size,
            _ => radius(tokens(cell).next_back()?)?,
        }),
        _ if ty == "f32" => repr(scalar(path, cell, d)?),
        _ if ty == "[f32; 2]" => repr(pair(cell)?),
        _ => return None,
    };
    Some(value)
}

/// Decode a pinned sheet before a production Design for it exists. Inherited text
/// uses that sheet's registered body role. Other dependencies must be explicit.
pub(super) fn upstream(key: &str, ty: &str, cell: &str, body_cell: Option<&str>) -> Option<String> {
    let body = body_cell.and_then(|cell| text_role("text.body", cell, None));
    let path = key.strip_prefix("parts.").unwrap_or(key);
    decode(path, ty, cell, None, body)
}

#[test]
fn nav_link_padding_ignores_the_panel_override() {
    let cell = "px-2.5 py-1.5 in-data-[slot=navigation-menu-content]:p-2";
    assert_eq!(
        decode("nav.link_padding", "[f32; 2]", cell, None, None),
        Some(repr([10.0_f32, 6.0]))
    );
}

#[test]
fn checked_radio_cells_include_the_treatment_and_each_scheme() {
    let cells: Vec<_> = super::REGISTRY
        .lines()
        .find(|row| row.starts_with("parts.check.radio_checked\t"))
        .unwrap()
        .split('\t')
        .collect();
    for (style, cell) in ["vega", "nova", "maia", "lyra", "mira", "luma", "rhea", "sera"]
        .into_iter()
        .zip(&cells[2..10])
    {
        let expected = match style {
            "sera" => RadioChecked::Dot(8.0),
            "luma" | "rhea" => RadioChecked::Filled { light: 8.0, dark: 10.0 },
            _ => RadioChecked::Filled { light: 8.0, dark: 8.0 },
        };
        assert_eq!(
            decode("check.radio_checked", "RadioChecked", cell, None, None),
            Some(repr(expected)),
            "{style}"
        );
    }
}

pub(super) fn typed_leaf(full: &str) -> (&str, &str) {
    if full.starts_with('[') {
        let end = full.split_inclusive(']').next().expect("array type").len();
        (&full[..end], full[end..].trim_start())
    } else {
        full.split_once(' ').expect("typed leaf")
    }
}

pub(super) fn check(
    built: &[(&str, Design)],
    rows: &BTreeMap<&str, Vec<&str>>,
    presets: &[BTreeMap<String, String>],
    columns: &[usize],
) {
    if let Some(row) = rows.get("parts.calendar.cell_size") {
        // Check the approved upstream values even before every preset is built.
        for (cell, expected) in row[2..10]
            .iter()
            .zip([32.0_f32, 28.0, 32.0, 28.0, 24.0, 32.0, 32.0, 32.0])
        {
            assert_eq!(
                decode("calendar.cell_size", "f32", cell, None, None),
                Some(repr(expected)),
                "{cell}"
            );
        }
    }
    let mut errors = Vec::new();
    for (i, (style, design)) in built.iter().enumerate() {
        for (&key, row) in rows {
            let path = key.strip_prefix("parts.").unwrap_or(key);
            let cell = row[columns[i]];
            let full = &presets[i][key];
            let (ty, actual) = typed_leaf(full);
            // The select may inherit its field inset or hold the same length directly.
            let actual = if path == "select.trigger_x" {
                repr(match design.parts.select.trigger_x {
                    SelectPadding::AsField => design.field.padding[0],
                    SelectPadding::Px(px) => px,
                })
            } else {
                actual.to_owned()
            };
            match decode(path, ty, cell, Some(design), Some(design.text.body)) {
                Some(expected) if actual.trim() != expected => {
                    errors.push(format!("{style} {key}: {cell:?} requires {expected}, got {actual}"));
                }
                None => errors.push(format!("{style} {key}: cannot decode {cell:?} for {ty}")),
                Some(_) => (),
            }
        }
    }
    println!(
        "registry checked {} rows across {} built presets",
        rows.len(),
        presets.len()
    );
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
