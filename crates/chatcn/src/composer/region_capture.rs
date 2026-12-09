//! Region capture: pick part of a screen frame and attach it. The frame dims except for the selection, which has a
//! crisp edge, eight handles (two on a small selection) and its size in the frame's own pixels. Drag to draw, drag
//! inside to move, drag a handle to resize; Capture hands back the region in frame pixels and, given the frame's
//! pixels, the crop at full resolution, and the selection flashes once.
//!
//! `gui` captures no screen and an [`ImageSource`] gives no pixels back (filed under CHATCN-B03), so the frame comes
//! in typed: the [`ImageSource`] it shows and, to crop, the same frame as [`Pixels`]. The thumbnail's flight to a
//! target elsewhere in the tree is not drawn; the caller shows the result where it lands.
//!
//! Keys: Tab to the frame, then Enter starts a box in the middle; on the selection the arrows move it 1 px (10 with
//! Shift), Alt with the arrows resizes from the end and bottom edges, Enter captures, Escape cancels. The handles
//! are pointer conveniences: everything they do is on the keyboard. A region under `min_size` keeps Capture off
//! and says so; `error` replaces the selection with the words that fix it.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Bounds, Callback, Div, DragEvent, DragPhase, Element, FocusHandle, Icon, ImageSource, KeyEvent,
    Live, Model, NamedKey, Pixels, Role, Signal, div, icon, image, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A selection in fractions of the frame (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RegionRect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub w: f32,
    /// Its height.
    pub h: f32,
}

impl RegionRect {
    /// A selection at `x`, `y`, `w` wide and `h` high, in fractions.
    #[must_use]
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }.clamped()
    }

    /// The same, inside the frame.
    #[must_use]
    fn clamped(self) -> Self {
        let w = self.w.clamp(0.0, 1.0);
        let h = self.h.clamp(0.0, 1.0);
        Self {
            x: self.x.clamp(0.0, 1.0 - w),
            y: self.y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }

    /// The box between two corners.
    fn between(a: (f32, f32), b: (f32, f32)) -> Self {
        let (a, b) = (
            (a.0.clamp(0.0, 1.0), a.1.clamp(0.0, 1.0)),
            (b.0.clamp(0.0, 1.0), b.1.clamp(0.0, 1.0)),
        );
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }
}

/// A region in frame pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct PixelRect {
    /// Its left edge.
    pub x: u32,
    /// Its top edge.
    pub y: u32,
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
}

/// What a capture gives.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RegionCaptureResult {
    /// The region in frame pixels.
    pub rect: PixelRect,
    /// The crop at full resolution, when the frame's pixels were given.
    pub image: Option<ImageSource>,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RegionCaptureLabels {
    /// The frame's button, before a selection.
    pub start: String,
    /// The prompt over the frame while selecting.
    pub prompt: String,
    /// The keys, under the frame.
    pub keys: String,
    /// Under the frame when the region is too small.
    pub too_small: String,
    /// Cancel.
    pub cancel: String,
    /// Capture.
    pub capture: String,
}

impl Default for RegionCaptureLabels {
    fn default() -> Self {
        Self {
            start: "Select a region".to_owned(),
            prompt: "Drag over the part you want to ask about".to_owned(),
            keys: "Arrow keys move it, Shift moves further, Alt with arrows resizes, Enter captures, Escape cancels."
                .to_owned(),
            too_small: "Make the region a little bigger".to_owned(),
            cancel: "Cancel".to_owned(),
            capture: "Capture".to_owned(),
        }
    }
}

/// What region capture shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct RegionCaptureProps {
    /// The screen frame shown.
    pub frame: Option<ImageSource>,
    /// The frame for the dark scheme, when it differs.
    pub dark_frame: Option<ImageSource>,
    /// The same frame's pixels, to crop at full resolution.
    pub pixels: Option<Rc<Pixels>>,
    /// What the frame shows, for a reader.
    pub alt: String,
    /// The smallest region in frame pixels.
    pub min_size: u32,
    /// A blocked capture: shown instead of the selection, with how to fix it. A value or a closure.
    pub error: Value<Option<String>>,
    /// Every string.
    pub labels: RegionCaptureLabels,
    /// The capture.
    pub on_capture: Option<Callback<RegionCaptureResult>>,
}

impl Default for RegionCaptureProps {
    fn default() -> Self {
        Self {
            frame: None,
            dark_frame: None,
            pixels: None,
            alt: "The screen".to_owned(),
            min_size: 24,
            error: Value::Fixed(None),
            labels: RegionCaptureLabels::default(),
            on_capture: None,
        }
    }
}

impl RegionCaptureProps {
    /// Capture from `frame`.
    #[must_use]
    pub fn new(frame: ImageSource) -> Self {
        Self {
            frame: Some(frame),
            ..Self::default()
        }
    }

    setters!(
        dark_frame: Option<ImageSource>,
        pixels: Option<Rc<Pixels>>,
        alt: String,
        min_size: u32,
        labels: RegionCaptureLabels,
    );

    /// Set [`error`](Self::error): a value or a closure.
    #[must_use]
    pub fn error<M>(mut self, error: impl IntoValue<Option<String>, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// Set [`on_capture`](Self::on_capture).
    #[must_use]
    pub fn on_capture(mut self, f: impl Fn(RegionCaptureResult) + 'static) -> Self {
        self.on_capture = Some(Callback::new(f));
        self
    }
}

/// A region capture being built: selecting (`active`) and the selection (`rect`) are the caller's or its own.
#[must_use]
pub struct RegionCapture {
    props: RegionCaptureProps,
    active: Bind<bool>,
    rect: Bind<Option<RegionRect>>,
}

/// Pick a region of a screen frame.
pub fn region_capture(props: RegionCaptureProps) -> RegionCapture {
    RegionCapture {
        props,
        active: Bind::default_value(true),
        rect: Bind::default_value(None),
    }
}

impl RegionCapture {
    /// Selecting is the caller's, both ways; Cancel and Capture turn it off.
    pub fn active(mut self, active: impl Into<Model<bool>>) -> Self {
        self.active = self.active.with_model(active);
        self
    }

    /// Selecting starts on (or off), kept by the element.
    pub fn default_active(mut self, active: bool) -> Self {
        self.active = self.active.with_default(active);
        self
    }

    /// Hears selecting turn on and off.
    pub fn on_active_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.active = self.active.on_change(f);
        self
    }

    /// The selection is the caller's, both ways.
    pub fn rect(mut self, rect: impl Into<Model<Option<RegionRect>>>) -> Self {
        self.rect = self.rect.with_model(rect);
        self
    }

    /// The selection starts as `rect`, kept by the element.
    pub fn default_rect(mut self, rect: Option<RegionRect>) -> Self {
        self.rect = self.rect.with_default(rect);
        self
    }

    /// Hears every change of the selection.
    pub fn on_rect_change(mut self, f: impl Into<Callback<Option<RegionRect>>>) -> Self {
        self.rect = self.rect.on_change(f);
        self
    }
}

/// What a drag in progress does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Draw from an anchor corner.
    Draw((f32, f32)),
    /// Move, holding the pointer's offset in the selection.
    Move((f32, f32)),
    /// Resize: which edges follow the pointer (left, top, right, bottom), from the selection at the start.
    Resize([bool; 4], RegionRect),
}

#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "frame pixels to fractions"
)]
fn float(n: u32) -> f32 {
    n as f32
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "a non-negative frame pixel, rounded"
)]
fn whole(v: f32) -> u32 {
    if v.is_finite() {
        v.max(0.0).round().min(1.0e9) as u32
    } else {
        0
    }
}

/// What the element's parts share.
#[derive(Clone)]
struct Capture {
    c: ChatcnHandle,
    props: Rc<RegionCaptureProps>,
    active: once::UseModel<bool>,
    rect: once::UseModel<Option<RegionRect>>,
    area: Signal<Bounds>,
    mode: Signal<Option<Mode>>,
    flash: Signal<u32>,
    selection: FocusHandle,
    frame_focus: FocusHandle,
    size: (u32, u32),
}

impl Capture {
    fn rect_now(&self) -> Option<RegionRect> {
        self.rect.get().flatten()
    }

    fn px(&self, r: RegionRect) -> PixelRect {
        let (w, h) = self.size;
        PixelRect {
            x: whole(r.x * float(w)),
            y: whole(r.y * float(h)),
            width: whole(r.w * float(w)),
            height: whole(r.h * float(h)),
        }
    }

    fn too_small(&self, r: RegionRect) -> bool {
        let p = self.px(r);
        p.width < self.props.min_size || p.height < self.props.min_size
    }

    fn blocked(&self) -> bool {
        crate::read(&self.props.error).is_some()
    }

    /// Whether Capture would go now (tracked).
    fn can_capture(&self) -> bool {
        self.active.get().unwrap_or(false) && !self.blocked() && self.rect_now().is_some_and(|r| !self.too_small(r))
    }

    /// The pointer in fractions of the frame.
    fn at(&self, ev: &DragEvent) -> (f32, f32) {
        let b = self.area.get_untracked();
        if b.width <= 0.0 || b.height <= 0.0 {
            return (0.0, 0.0);
        }
        ((ev.x - b.x) / b.width, (ev.y - b.y) / b.height)
    }

    fn set(&self, r: RegionRect) {
        if !self.active.get_untracked().unwrap_or(false) {
            self.active.set(true);
        }
        self.rect.set(Some(r.clamped()));
    }

    fn start_middle(&self) {
        self.active.set(true);
        if gui::untrack(|| self.rect_now()).is_none() {
            self.rect.set(Some(RegionRect::new(0.3, 0.3, 0.4, 0.4)));
        }
        self.selection.focus();
    }

    fn cancel(&self) {
        self.rect.set(None);
        self.active.set(false);
        self.frame_focus.focus();
    }

    fn capture(&self) {
        if !gui::untrack(|| self.can_capture()) {
            return;
        }
        let Some(r) = gui::untrack(|| self.rect_now()) else {
            return;
        };
        let rect = self.px(r);
        let image = self.props.pixels.as_ref().and_then(|p| crop(p, rect));
        self.flash.set(self.flash.get_untracked().wrapping_add(1));
        if let Some(f) = &self.props.on_capture {
            let _ = f.call(RegionCaptureResult { rect, image });
        }
        self.active.set(false);
    }

    /// The selection's keys: move, resize, capture, cancel.
    fn key(&self, ev: &KeyEvent) -> bool {
        if ev.is(NamedKey::Enter) {
            self.capture();
            return true;
        }
        if ev.is(NamedKey::Escape) {
            self.cancel();
            return true;
        }
        let Some(r) = gui::untrack(|| self.rect_now()) else {
            return false;
        };
        let (fw, fh) = (float(self.size.0.max(1)), float(self.size.1.max(1)));
        let step = if ev.modifiers.shift { 10.0 } else { 1.0 };
        let (dx, dy) = if ev.is(NamedKey::ArrowLeft) {
            (-step, 0.0)
        } else if ev.is(NamedKey::ArrowRight) {
            (step, 0.0)
        } else if ev.is(NamedKey::ArrowUp) {
            (0.0, -step)
        } else if ev.is(NamedKey::ArrowDown) {
            (0.0, step)
        } else {
            return false;
        };
        let next = if ev.modifiers.alt {
            RegionRect {
                w: (r.w + dx / fw).max(1.0 / fw),
                h: (r.h + dy / fh).max(1.0 / fh),
                ..r
            }
        } else {
            RegionRect {
                x: r.x + dx / fw,
                y: r.y + dy / fh,
                ..r
            }
        };
        self.set(next);
        true
    }
}

/// `rect` of `pixels`, as an image (straight alpha).
fn crop(pixels: &Pixels, rect: PixelRect) -> Option<ImageSource> {
    let x = i32::try_from(rect.x).ok()?;
    let y = i32::try_from(rect.y).ok()?;
    let part = pixels.crop(x, y, rect.width.max(1), rect.height.max(1))?;
    let mut rgba = Vec::new();
    for py in 0..part.height() {
        for px in 0..part.width() {
            rgba.extend_from_slice(&part.straight(px, py).unwrap_or([0, 0, 0, 0]));
        }
    }
    ImageSource::from_rgba(part.width(), part.height(), &rgba)
}

impl IntoElement for RegionCapture {
    fn into_element(self) -> Element {
        let Self { props, active, rect } = self;
        once::component(move || {
            let c = use_chatcn();
            let size = props.frame.as_ref().map_or((16, 9), ImageSource::size);
            let k = Capture {
                c,
                props: Rc::new(props.clone()),
                active: once::use_model(active),
                rect: once::use_model(rect),
                area: Signal::new(Bounds::default()),
                mode: Signal::new(None),
                flash: Signal::new(0),
                selection: FocusHandle::new(),
                frame_focus: FocusHandle::new(),
                size,
            };
            let ratio = float(size.0.max(1)) / float(size.1.max(1));
            div()
                .named("region-capture")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .min_width(0.0)
                .child(stage(k.clone(), ratio))
                .child(footer(k))
        })
        .into_element()
    }
}

/// The frame with the dimmed surround, the selection, its handles and size.
fn stage(k: Capture, ratio: f32) -> Div {
    let c = k.c;
    let area = k.area;
    let (light, dark) = (k.props.frame.clone(), k.props.dark_frame.clone());
    let frame = dynamic_view(move || c.get().dark && dark.is_some(), {
        let (light, dark) = (light, k.props.dark_frame.clone());
        move |is_dark| {
            let src = if *is_dark { dark.clone() } else { light.clone() };
            match src {
                Some(src) => image(src).width(pct(100.0)).height(pct(100.0)).into_element(),
                None => div().width(pct(100.0)).height(pct(100.0)).into_element(),
            }
        }
    });
    let (draw, keys, sel_k, said_k, err_k, prompt_k) =
        (k.clone(), k.clone(), k.clone(), k.clone(), k.clone(), k.clone());
    let label = format!("{}: {}", k.props.labels.start, k.props.alt);
    let i = Interaction::new();
    let surface = div()
        .named("region-capture-frame")
        .interaction(i)
        .track_focus(k.frame_focus)
        .focusable()
        .role(Role::Button)
        .aria_label(label)
        .position(Position::Absolute)
        .inset(0.0)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        // The frame's box inside the border: what the selection's fractions are of.
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if area.get_untracked() != *b {
                area.set(*b);
            }
        })
        .on_drag(move |ev| {
            if draw.blocked() {
                return;
            }
            let p = draw.at(ev);
            match ev.phase {
                DragPhase::Start => {
                    draw.mode.set(Some(Mode::Draw(p)));
                    draw.set(RegionRect::between(p, p));
                }
                DragPhase::Move => {
                    if let Some(Mode::Draw(a)) = draw.mode.get_untracked() {
                        draw.set(RegionRect::between(a, p));
                    }
                }
                DragPhase::End | DragPhase::Cancel => draw.mode.set(None),
            }
        })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) && !keys.blocked() {
                keys.start_middle();
                return true;
            }
            if ev.is(NamedKey::Escape) && keys.active.get_untracked().unwrap_or(false) {
                keys.cancel();
                return true;
            }
            false
        });
    let has_rect = move || sel_k.rect_now().is_some() && sel_k.active.get().unwrap_or(false) && !sel_k.blocked();
    let sel_build = k.clone();
    let flash_k = k.clone();
    div()
        .named("region-capture-stage")
        .position(Position::Relative)
        .width(pct(100.0))
        .aspect_ratio(ratio)
        .radius(move || c.get().radius.lg)
        .overflow(Overflow::Hidden)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().inset)
        .child(frame)
        .child(surface)
        .child(show(has_rect, move || selection(sel_build.clone())))
        .child(show(
            move || prompt_k.active.get().unwrap_or(false) && prompt_k.rect_now().is_none() && !prompt_k.blocked(),
            move || pill(c, said_k.props.labels.prompt.clone()),
        ))
        .child(show(move || err_k.blocked(), {
            let k = k.clone();
            move || blocked(k.clone())
        }))
        .child(dynamic_view(
            move || flash_k.flash.get(),
            move |n| flash(flash_k_rect(&k), *n),
        ))
}

fn flash_k_rect(k: &Capture) -> Option<RegionRect> {
    gui::untrack(|| k.rect.get().flatten())
}

/// The white flash over the captured region, once per capture; nothing under reduced motion.
fn flash(r: Option<RegionRect>, n: u32) -> Div {
    let Some(r) = r.filter(|_| n > 0 && !motion::reduced()) else {
        return div().size(0.0).position(Position::Absolute);
    };
    div()
        .named("region-capture-flash")
        .pass_through()
        .position(Position::Absolute)
        .left(pct(r.x * 100.0))
        .top(pct(r.y * 100.0))
        .width(pct(r.w * 100.0))
        .height(pct(r.h * 100.0))
        .background(gui::Color::WHITE)
        .opacity(0.0)
        .animation(Animation::new(
            vec![Keyframe::new(0.0, Pose::default().opacity(Some(0.7)))],
            0.24,
            motion::EASE_OUT,
        ))
}

/// A dark pill in the middle of the frame.
fn pill(c: ChatcnHandle, words: String) -> Div {
    div()
        .named("region-capture-prompt")
        .pass_through()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(
            div()
                .padding_x(10.0)
                .padding_y(5.0)
                .radius(move || c.get().radius.md)
                .background(gui::Color::BLACK.opacity(0.75))
                .text_color(gui::Color::WHITE)
                .text_size(13.0)
                .font_weight(500)
                .child(text(words)),
        )
}

/// The blocked capture, in words, in place of the selection.
fn blocked(k: Capture) -> Div {
    let c = k.c;
    let e = k.props.error.clone();
    div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(gui::Color::BLACK.opacity(0.45))
        .child(
            div()
                .named("region-capture-error")
                .role(Role::Alert)
                .aria_live(Live::Assertive)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .max_width(360.0)
                .padding(12.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .text_size(13.0)
                .text_color(move || c.get().fg)
                .icon_size(16.0)
                .child(
                    div()
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(Icon::CircleAlert)),
                )
                .child(text_bound(move || crate::read(&e).unwrap_or_default())),
        )
}

/// The dim around the selection, its edge, its handles and its size.
fn selection(k: Capture) -> Div {
    let c = k.c;
    let r = {
        let k = k.clone();
        move || k.rect_now().unwrap_or_default()
    };
    let dim = |name: &'static str, place: Rc<dyn Fn(RegionRect) -> (f32, f32, f32, f32)>| {
        let r = r.clone();
        let (p1, p2, p3, p4) = (place.clone(), place.clone(), place.clone(), place);
        let (r1, r2, r3, r4) = (r.clone(), r.clone(), r.clone(), r);
        div()
            .named(name)
            .pass_through()
            .position(Position::Absolute)
            .left(move || pct(p1(r1()).0 * 100.0))
            .top(move || pct(p2(r2()).1 * 100.0))
            .width(move || pct(p3(r3()).2 * 100.0))
            .height(move || pct(p4(r4()).3 * 100.0))
            .background(gui::Color::BLACK.opacity(0.5))
    };
    let px_k = k.clone();
    let words = move || {
        let p = px_k.px(px_k.rect_now().unwrap_or_default());
        format!("{} \u{d7} {}", p.width, p.height)
    };
    let name_words = words.clone();
    let mv = k.clone();
    let keys = k.clone();
    let (rx, ry, rw, rh) = (r.clone(), r.clone(), r.clone(), r.clone());
    let i = Interaction::new();
    let edge = div()
        .named("region-capture-selection")
        .interaction(i)
        .track_focus(k.selection)
        .focusable()
        .role(Role::Button)
        .aria_label(move || Some(format!("Selection, {} pixels", name_words())))
        .aria_description(k.props.labels.keys.clone())
        .position(Position::Absolute)
        .left(move || pct(rx().x * 100.0))
        .top(move || pct(ry().y * 100.0))
        .width(move || pct(rw().w * 100.0))
        .height(move || pct(rh().h * 100.0))
        .border(1.5)
        .border_color(gui::Color::WHITE)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_drag(move |ev| {
            let p = mv.at(ev);
            match ev.phase {
                DragPhase::Start => {
                    let r = mv.rect_now().unwrap_or_default();
                    mv.mode.set(Some(Mode::Move((p.0 - r.x, p.1 - r.y))));
                }
                DragPhase::Move => {
                    if let Some(Mode::Move(off)) = mv.mode.get_untracked() {
                        let r = mv.rect_now().unwrap_or_default();
                        mv.set(RegionRect {
                            x: p.0 - off.0,
                            y: p.1 - off.1,
                            ..r
                        });
                    }
                }
                DragPhase::End | DragPhase::Cancel => mv.mode.set(None),
            }
        })
        .on_key_down(move |ev| keys.key(ev));
    // Eight handles; two (opposite corners) when the selection is small on screen.
    let small_k = k.clone();
    let small = move || {
        let b = small_k.area.get();
        let r = small_k.rect_now().unwrap_or_default();
        r.w * b.width < 48.0 || r.h * b.height < 48.0
    };
    let handle_k = k;
    let handles = dynamic_view(small, move |small| {
        let all: [([bool; 4], f32, f32); 8] = [
            ([true, true, false, false], 0.0, 0.0),
            ([false, true, false, false], 0.5, 0.0),
            ([false, true, true, false], 1.0, 0.0),
            ([false, false, true, false], 1.0, 0.5),
            ([false, false, true, true], 1.0, 1.0),
            ([false, false, false, true], 0.5, 1.0),
            ([true, false, false, true], 0.0, 1.0),
            ([true, false, false, false], 0.0, 0.5),
        ];
        let shown: Vec<Div> = all
            .iter()
            .enumerate()
            .filter(|(n, _)| !*small || *n == 0 || *n == 4)
            .map(|(_, &(edges, fx, fy))| handle(handle_k.clone(), edges, fx, fy))
            .collect();
        div()
            .position(Position::Absolute)
            .inset(0.0)
            .pass_through()
            .children(shown)
    });
    let (bx, by) = (r.clone(), r.clone());
    div()
        .named("region-capture-overlay")
        .position(Position::Absolute)
        .inset(0.0)
        .pass_through()
        .child(dim("region-capture-dim", Rc::new(|r| (0.0, 0.0, 1.0, r.y))))
        .child(dim(
            "region-capture-dim",
            Rc::new(|r| (0.0, r.y + r.h, 1.0, 1.0 - r.y - r.h)),
        ))
        .child(dim("region-capture-dim", Rc::new(|r| (0.0, r.y, r.x, r.h))))
        .child(dim(
            "region-capture-dim",
            Rc::new(|r| (r.x + r.w, r.y, 1.0 - r.x - r.w, r.h)),
        ))
        .child(edge)
        .child(handles)
        .child(
            text_bound(words)
                .named("region-capture-size")
                .pass_through()
                .position(Position::Absolute)
                .left(move || pct(bx().x * 100.0))
                .top(move || pct((by().y + by().h) * 100.0))
                .margin_top(6.0)
                .padding_x(6.0)
                .padding_y(2.0)
                .radius(4.0)
                .background(gui::Color::BLACK.opacity(0.8))
                .text_color(gui::Color::WHITE)
                .text_size(12.0)
                .tabular_nums(true)
                .nowrap(true),
        )
}

/// A resize handle at `fx`, `fy` of the selection, moving `edges` (left, top, right, bottom).
fn handle(k: Capture, edges: [bool; 4], fx: f32, fy: f32) -> Div {
    let (r1, r2) = (k.clone(), k.clone());
    let drag = k;
    div()
        .named("region-capture-handle")
        .aria_hidden(true)
        .position(Position::Absolute)
        .left(move || {
            let r = r1.rect_now().unwrap_or_default();
            pct((r.x + r.w * fx) * 100.0)
        })
        .top(move || {
            let r = r2.rect_now().unwrap_or_default();
            pct((r.y + r.h * fy) * 100.0)
        })
        .margin_left(-4.0)
        .margin_top(-4.0)
        .size(8.0)
        .hit_slop(8.0)
        .radius(1.0)
        .background(gui::Color::WHITE)
        .border(1.0)
        .border_color(gui::Color::BLACK.opacity(0.4))
        .cursor(Cursor::Pointer)
        .on_drag(move |ev| {
            let p = drag.at(ev);
            match ev.phase {
                DragPhase::Start => {
                    let r = drag.rect_now().unwrap_or_default();
                    drag.mode.set(Some(Mode::Resize(edges, r)));
                }
                DragPhase::Move => {
                    if let Some(Mode::Resize([l, t, rt, b], r)) = drag.mode.get_untracked() {
                        let (mut x0, mut y0, mut x1, mut y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
                        if l {
                            x0 = p.0;
                        }
                        if rt {
                            x1 = p.0;
                        }
                        if t {
                            y0 = p.1;
                        }
                        if b {
                            y1 = p.1;
                        }
                        drag.set(RegionRect::between((x0, y0), (x1, y1)));
                    }
                }
                DragPhase::End | DragPhase::Cancel => drag.mode.set(None),
            }
        })
}

/// The keys or the too-small words, Cancel and Capture.
fn footer(k: Capture) -> Div {
    let c = k.c;
    let labels = k.props.labels.clone();
    let words_k = k.clone();
    let words = move || {
        if words_k.rect_now().is_some_and(|r| words_k.too_small(r)) && !words_k.blocked() {
            words_k.props.labels.too_small.clone()
        } else {
            words_k.props.labels.keys.clone()
        }
    };
    let (cancel_k, cap_k, off_k) = (k.clone(), k.clone(), k);
    div()
        .named("region-capture-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(
            text_bound(words)
                .named("region-capture-hint")
                .flex_grow(1.0)
                .min_width(0.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("region-capture-cancel")
                .aria_label(labels.cancel.clone())
                .child(labels.cancel.clone())
                .on_click(move |_| cancel_k.cancel()),
        )
        .child(
            button(ButtonVariant::Default, ButtonSize::Sm)
                .named("region-capture-capture")
                .aria_label(labels.capture.clone())
                .child(labels.capture)
                .on_click(move |_| cap_k.capture())
                .into_div()
                .unavailable(move || !off_k.can_capture()),
        )
}
