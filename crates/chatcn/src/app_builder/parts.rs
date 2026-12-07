//! What the App builder elements share: a box on the preview ([`Rect`]), colour text read as a colour, number text,
//! the step a key takes, a number field that scrubs and types, small buttons and outlines.

use gui::prelude::*;
use gui::{
    Color, Div, DragPhase, FocusHandle, Icon, Interaction, NamedKey, Role, Signal, TextField, ValueRange, div, icon,
    text, text_bound,
};

use crate::motion;
use crate::theme::ChatcnHandle;

pub(crate) use crate::agents::parts::{Latest, announcer};
pub(crate) use crate::observability::parts::{Mark, Sketch, col, glyph, row, sketch};

/// A box on the preview, in the preview's own pixels from its top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// A box at `(x, y)`, `width` by `height`.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    /// Whether `(x, y)` is inside (the right and bottom edges excluded).
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// Its size as text: `488×99`.
    #[must_use]
    pub fn size_text(&self) -> String {
        format!("{}×{}", self.width.round(), self.height.round())
    }

    /// Its size as words: `488 by 99`.
    #[must_use]
    pub fn size_words(&self) -> String {
        format!("{} by {}", self.width.round(), self.height.round())
    }
}

/// A number as short text: whole numbers without a point, others to at most two places (`0.1`, `12`, `1.25`).
#[must_use]
pub fn format_number(n: f64) -> String {
    let s = format!("{n:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".to_owned() } else { s.to_owned() }
}

/// A CSS colour as a colour: `#rgb`, `#rrggbb` or `oklch(L C H)` (L as a fraction or a percent). Anything else is
/// none, never a guess.
#[must_use]
pub fn color_value(css: &str) -> Option<Color> {
    let s = css.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let full: String = match hex.len() {
            3 => hex.chars().flat_map(|ch| [ch, ch]).collect(),
            6 => hex.to_owned(),
            _ => return None,
        };
        return u32::from_str_radix(&full, 16).ok().map(Color::hex);
    }
    let (l, c, h) = parse_oklch(s)?;
    Some(Color::oklch(l, c, h))
}

/// `oklch(L C H)` as its three numbers; L in `0..1` (a percent is divided by 100).
pub(crate) fn parse_oklch(css: &str) -> Option<(f32, f32, f32)> {
    let inner = css.trim().strip_prefix("oklch(")?.strip_suffix(')')?;
    let inner = inner.split('/').next().unwrap_or_default();
    let mut parts = inner.split_whitespace();
    let l = parts.next()?;
    let l = match l.strip_suffix('%') {
        Some(p) => p.parse::<f32>().ok()? / 100.0,
        None => l.parse::<f32>().ok()?,
    };
    let c = parts.next()?.parse::<f32>().ok()?;
    let h = parts.next()?.trim_end_matches("deg").parse::<f32>().ok()?;
    if parts.next().is_some() || !(l.is_finite() && c.is_finite() && h.is_finite()) {
        return None;
    }
    Some((l.clamp(0.0, 1.0), c.max(0.0), h.rem_euclid(360.0)))
}

/// The step an arrow key takes: 10 with Shift, 0.1 with Alt, else 1.
pub(crate) fn key_step(m: gui::Modifiers) -> f64 {
    if m.shift {
        10.0
    } else if m.alt {
        0.1
    } else {
        1.0
    }
}

/// `n` rounded to a tenth, so steps of 0.1 do not drift.
pub(crate) fn tenth(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

/// A small square icon button named `name` with the reader's `label`: a focus ring, a hover fill, and `act` on
/// click, Enter or Space (Div buttons take both from the engine).
pub(crate) fn icon_button(
    c: ChatcnHandle,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    glyph_of: Icon,
    act: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(24.0)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .hit_slop(Edges::all(10.0))
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .on_click(move |_| act())
        .child(icon(glyph_of))
}

/// A text button named `name`: quiet unless `primary`, with an optional leading glyph.
pub(crate) fn text_button(
    c: ChatcnHandle,
    name: &'static str,
    words: impl Fn() -> String + 'static,
    lead: Option<Icon>,
    primary: bool,
    act: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let mut b = div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .flex_shrink(0.0)
        .height(28.0)
        .padding_x(10.0)
        .radius(move || c.get().radius.md)
        .text_size(12.0)
        .font_weight(500)
        .icon_size(13.0)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            if primary {
                c.get().primary_fg
            } else if i.hovered() {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        })
        .background(move || {
            if primary {
                Some(if i.hovered() {
                    c.get().primary_hover
                } else {
                    c.get().primary
                })
            } else {
                i.hovered().then(|| c.get().fill_hover)
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .on_click(move |_| act());
    if let Some(g) = lead {
        b = b.child(glyph(g, 13.0));
    }
    b.child(text_bound(words).nowrap(true))
}

/// A colour square, hidden from the reader (its colour is said in words beside it).
pub(crate) fn swatch(c: ChatcnHandle, color: impl Fn() -> Option<Color> + 'static, size: f32) -> Div {
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .size(size)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || c.get().border_strong)
        .background(color)
}

/// A dashed outline of `r`, `inset` pixels outside it, for a [`Sketch`] in pixels.
pub(crate) fn dashed_box(r: Rect, inset: f32, color: Color) -> Mark {
    let (x0, y0) = (r.x - inset, r.y - inset);
    let (x1, y1) = (r.x + r.width + inset, r.y + r.height + inset);
    Mark::Line {
        pts: vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)],
        color,
        width: 1.0,
        dash: Some((4.0, 3.0)),
    }
}

/// A number field named `name`: a spin button the reader hears with its unit, stepped by the arrow keys (1, Shift
/// 10, Alt 0.1), typed and committed with Enter (Escape reverts), and scrubbed by dragging its `lead` label
/// sideways, one unit a pixel. `None` is shown as `Auto` when `auto` allows it. Every path goes through one clamp.
pub(crate) struct NumberField {
    pub(crate) name: &'static str,
    pub(crate) label: String,
    pub(crate) lead: Option<&'static str>,
    pub(crate) unit: &'static str,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) auto: bool,
    pub(crate) width: f32,
}

impl NumberField {
    pub(crate) fn new(name: &'static str, label: impl Into<String>, unit: &'static str) -> Self {
        Self {
            name,
            label: label.into(),
            lead: None,
            unit,
            min: 0.0,
            max: 9999.0,
            auto: false,
            width: 72.0,
        }
    }

    pub(crate) fn lead(mut self, lead: &'static str) -> Self {
        self.lead = Some(lead);
        self
    }

    pub(crate) fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    pub(crate) fn auto(mut self) -> Self {
        self.auto = true;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The field, showing `value()` and writing through `set` (already clamped).
    pub(crate) fn build(
        self,
        c: ChatcnHandle,
        value: impl Fn() -> Option<f64> + Copy + 'static,
        set: impl Fn(Option<f64>) + Copy + 'static,
        disabled: impl Fn() -> bool + Copy + 'static,
    ) -> Div {
        let Self {
            name,
            label,
            lead,
            unit,
            min,
            max,
            auto,
            width,
        } = self;
        let clamp = move |n: f64| tenth(n.clamp(min, max));
        let shown =
            move |v: Option<f64>| v.map_or_else(|| if auto { "Auto".to_owned() } else { String::new() }, format_number);
        let field = TextField::new(shown(gui::untrack(value)));
        let focus = FocusHandle::new();
        // Typed text not yet committed: the field's text differs from what the value shows. Keys that do not change
        // the text (arrows, modifiers, Tab) never start an edit.
        let edited = move || gui::untrack(|| field.text() != shown(value()));
        // The field follows its value unless it holds focus with an edit in it.
        let _follow = gui::watch(value, move |v: &Option<f64>, _| {
            if !(gui::untrack(|| focus.is_focused()) && edited()) {
                field.set_text(shown(*v));
            }
        });
        let commit = move || {
            let typed = field.text();
            let typed = typed.trim().trim_end_matches(unit).trim();
            let next = if auto && (typed.is_empty() || typed.eq_ignore_ascii_case("auto")) {
                Some(None)
            } else {
                typed
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(|n| Some(clamp(n)))
            };
            match next {
                Some(v) => {
                    set(v);
                    field.set_text(shown(v));
                }
                None => field.set_text(shown(gui::untrack(value))),
            }
        };
        // Every way out of the field (Tab, a click elsewhere, focus taken by code) ends the edit: what was typed is
        // committed, and the field shows its value again.
        let _blur = gui::watch(
            move || focus.is_focused(),
            move |on: &bool, _| {
                if !*on {
                    if edited() {
                        commit();
                    } else {
                        field.set_text(shown(gui::untrack(value)));
                    }
                }
            },
        );
        let nudge = move |by: f64| {
            let base = gui::untrack(value).unwrap_or(min.max(0.0));
            let v = Some(clamp(base + by));
            set(v);
            field.set_text(shown(v));
        };
        let scrub: Signal<Option<(f32, f64, bool)>> = Signal::new(None);
        let words = move || match value() {
            Some(v) if unit.is_empty() => format_number(v),
            Some(v) => format!("{} {unit}", format_number(v)),
            None => "Auto".to_owned(),
        };
        let label_for_input = label;
        row(4.0)
            .named(name)
            .height(28.0)
            .width(width)
            .padding_x(8.0)
            .radius(move || c.get().radius.sm)
            .background(move || c.get().inset)
            .text_size(12.0)
            .font_family(move || c.mono())
            .opacity(move || if disabled() { 0.5 } else { 1.0 })
            .when_some(lead, |d, lead| {
                d.child(
                    text(lead)
                        .named("number-field-scrub")
                        .cursor(Cursor::ResizeEastWest)
                        .text_color(move || c.get().fg_subtle)
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => {
                                if !disabled() {
                                    scrub.set(Some((e.x, gui::untrack(value).unwrap_or(min.max(0.0)), false)));
                                }
                            }
                            DragPhase::Move => {
                                if let Some((x0, v0, claimed)) = scrub.get_untracked() {
                                    let dx = e.x - x0;
                                    if !claimed {
                                        // A scrub starts only past the slop, and claims the press once.
                                        if dx.abs() < primitives::carousel::CLICK_SLOP {
                                            return;
                                        }
                                        gui::interact::claim_press();
                                        scrub.set(Some((x0, v0, true)));
                                    }
                                    let v = Some(clamp(v0 + f64::from(dx.round())));
                                    set(v);
                                    field.set_text(shown(v));
                                }
                            }
                            DragPhase::End | DragPhase::Cancel => scrub.set(None),
                        }),
                )
            })
            .child(
                shadcn::input()
                    .field(field)
                    .named("number-field-input")
                    .disabled(disabled)
                    .map(move |t| {
                        t.role(Role::SpinButton)
                            .aria_label(label_for_input.clone())
                            .aria_value_range(move || {
                                ValueRange::default().now(value()).min(min).max(max).text(Some(words()))
                            })
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .height(24.0)
                            .padding_x(0.0)
                            .border(0.0)
                            .background(Color::TRANSPARENT)
                            .tabular_nums(true)
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::ArrowUp) {
                                    nudge(key_step(ev.modifiers));
                                    true
                                } else if ev.is(NamedKey::ArrowDown) {
                                    nudge(-key_step(ev.modifiers));
                                    true
                                } else if ev.is(NamedKey::Enter) {
                                    commit();
                                    true
                                } else if ev.is(NamedKey::Escape) {
                                    let was = edited();
                                    field.set_text(shown(gui::untrack(value)));
                                    was
                                } else {
                                    false
                                }
                            })
                            .track_focus(focus)
                    }),
            )
            .when(!unit.is_empty(), |d| {
                d.child(text(unit).aria_hidden(true).text_color(move || c.get().fg_subtle))
            })
    }
}

/// A focus handle per item of a roving set, made in setup.
pub(crate) fn handles(n: usize) -> std::rc::Rc<Vec<FocusHandle>> {
    std::rc::Rc::new((0..n).map(|_| FocusHandle::new()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_parse_from_hex_and_oklch_and_refuse_the_rest() {
        assert_eq!(color_value("#fff"), Some(Color::hex(0xff_ffff)));
        assert_eq!(color_value("#B4532A"), Some(Color::hex(0xb4_532a)));
        assert!(color_value("oklch(0.52 0.135 42)").is_some());
        assert_eq!(parse_oklch("oklch(52% 0.135 42deg)"), Some((0.52, 0.135, 42.0)));
        assert_eq!(color_value("red"), None);
        assert_eq!(color_value("#12345"), None);
        assert_eq!(parse_oklch("oklch(0.5 0.1)"), None);
    }

    #[test]
    fn numbers_read_short() {
        assert_eq!(format_number(12.0), "12");
        assert_eq!(format_number(0.1), "0.1");
        assert_eq!(format_number(1.25), "1.25");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(tenth(0.1 + 0.2), 0.3);
    }

    #[test]
    fn a_rect_holds_its_inside_only() {
        let r = Rect::new(10.0, 10.0, 20.0, 5.0);
        assert!(r.contains(10.0, 10.0));
        assert!(!r.contains(30.0, 12.0));
        assert_eq!(r.size_text(), "20×5");
    }
}
