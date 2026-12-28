//! A titled dialog with a focus scope, an optional trigger and a deferred surface.
use crate::{
    base_parts::{Parts, build, frame},
    design::Footer,
    part::Brand,
    theme::{ColorRole, use_theme},
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Computed, Div, Element, Icon, Length, Model, Positioning, ScrollHandle, Text, deferred, div, icon,
    text,
};
pub use primitives::dialog::{OpenAutoFocus, Veto};
pub use primitives::visually_hidden::{Hidden, visually_hidden};
use primitives::{
    alert_dialog::AlertDialog,
    dialog::{Dialog, DialogOptions},
    drawer::Drawer,
};
use std::{marker::PhantomData, rc::Rc};

/// A fixed or signal-bound paragraph that names the window.
pub struct ModalTitle(Text);
impl From<String> for ModalTitle {
    fn from(s: String) -> Self {
        Self(text(s))
    }
}
impl From<&str> for ModalTitle {
    fn from(s: &str) -> Self {
        Self(text(s))
    }
}
impl From<Text> for ModalTitle {
    fn from(t: Text) -> Self {
        Self(t)
    }
}

#[derive(Clone, Copy)]
#[expect(clippy::large_enum_variant, reason = "root handles are Copy and own no heap data")]
pub(crate) enum Modal {
    Dialog(Dialog),
    Alert(AlertDialog),
    Drawer(Drawer),
}
impl Modal {
    /// Presented in a presentation context rather than over the window.
    fn in_place(self) -> bool {
        match self {
            Self::Dialog(d) => d.in_place(),
            Self::Alert(d) => d.dialog().in_place(),
            Self::Drawer(_) => false,
        }
    }
    fn is_open(self) -> bool {
        match self {
            Self::Dialog(d) => d.is_open(),
            Self::Alert(d) => d.is_open(),
            Self::Drawer(d) => d.is_open(),
        }
    }
    fn trigger(self, node: Div) -> Div {
        match self {
            Self::Dialog(d) => d.trigger(node),
            Self::Alert(d) => d.trigger(node),
            Self::Drawer(d) => d.trigger(node),
        }
    }
    fn close(self, node: Div) -> Div {
        match self {
            Self::Dialog(d) => d.close(node),
            Self::Alert(d) => d.dialog().close(node),
            Self::Drawer(d) => d.close(node),
        }
    }
    fn title(self, node: Text) -> Text {
        match self {
            Self::Dialog(d) => {
                d.register_title();
                d.title(node)
            }
            Self::Alert(d) => {
                d.register_title();
                d.title(node)
            }
            Self::Drawer(d) => {
                d.register_title();
                d.title(node)
            }
        }
    }
    fn description(self, node: Text) -> Text {
        match self {
            Self::Dialog(d) => {
                d.register_description();
                d.description(node)
            }
            Self::Alert(d) => {
                d.register_description();
                d.description(node)
            }
            Self::Drawer(d) => {
                d.register_description();
                d.description(node)
            }
        }
    }
}

#[derive(Clone)]
struct Panel {
    media: Option<Div>,
    surface: Div,
    header: fn(Div) -> Div,
    hidden_header: bool,
    title: Text,
    description: Option<Text>,
    /// What [`ModalPanel::footer`] builds on.
    footer_part: Div,
    body: Vec<Element>,
    footer: Option<Element>,
    /// What the header and the body scroll in above a footer.
    scroller: Div,
    inner: Option<Div>,
    look: ModalLook,
}
pub(crate) struct PanelStyle {
    pub(crate) surface: Div,
    pub(crate) header: fn(Div) -> Div,
    pub(crate) title: fn(Text) -> Text,
    pub(crate) footer: Div,
    /// Lays out the header and the body above a footer as `surface` lays
    /// them out without one.
    pub(crate) scroller: Div,
    pub(crate) look: ModalLook,
}

/// Accumulates the title, body and actions for one modal instance.
pub struct ModalPanel<'s, Kind> {
    panel: Panel,
    brand: Brand<'s>,
    kind: PhantomData<Kind>,
}
impl<K> Fluent for ModalPanel<'_, K> {}
impl<K> Styled for ModalPanel<'_, K> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.panel.surface.style_and_bindings()
    }
}
/// Scopes footer actions to the kind of modal that owns them.
pub struct ModalFooter<K>(PhantomData<K>);
impl<K> Parts<'_, ModalFooter<K>> {
    /// Adds a control that dismisses the enclosing panel.
    pub fn close(self, close: impl Into<Div>) -> Self {
        let button = close.into();
        self.child(gui::component::once::component(move || {
            match gui::use_context::<Modal>() {
                Some(d) => d.close(button),
                None => button,
            }
        }))
    }
}
impl<K> ModalPanel<'_, K> {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.panel.body.push(child.into_element());
        self
    }
    /// Supplies secondary text describing the component.
    pub fn description(mut self, label: impl Into<ModalTitle>) -> Self {
        let t = use_theme();
        self.panel.description = Some(
            label
                .into()
                .0
                .named("dialog-description")
                .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::MutedForeground)))
                .text_size(14.0)
                .line_height(20.0),
        );
        self
    }
    /// Adds the footer below the header and the body. It stays in view: where
    /// the panel is taller than its room (a phone's keyboard is up), the
    /// header and the body scroll above it. Buttons added with
    /// [`Self::child`] scroll with the body. A second call replaces the first.
    pub fn footer(mut self, f: impl for<'s> FnOnce(Parts<'s, ModalFooter<K>>) -> Parts<'s, ModalFooter<K>>) -> Self {
        self.panel.footer = Some(build(self.panel.footer_part.clone(), ModalFooter(PhantomData), f).into_element());
        self
    }
    /// Visually hides the panel header.
    pub fn hidden_header(mut self) -> Self {
        self.panel.hidden_header = true;
        self
    }
    /// Applies the supplied text transformation to the panel title.
    pub fn title_style(mut self, f: impl FnOnce(Text) -> Text) -> Self {
        self.panel.title = f(self.panel.title);
        self
    }
    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.panel.surface = self.panel.surface.named(name);
        self
    }
    /// Wraps the panel body in the supplied container.
    pub fn inner(mut self, wrapper: Div) -> Self {
        self.panel.inner = Some(wrapper);
        self
    }
}

impl ModalPanel<'_, DialogProps> {
    /// Controls whether the panel includes its built-in close button.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.panel.look.close_button = shown;
        self
    }
}
impl ModalPanel<'_, crate::sheet::SheetSide> {
    /// Controls whether the panel includes its built-in close button.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.panel.look.close_button = shown;
        self
    }
}

type MountModal<P> = fn(P, Bind<bool>, bool) -> (Modal, Value<bool>);

/// Connects a titled panel and optional trigger to the modal’s open state.
pub struct ModalRoot<P> {
    pub(crate) props: P,
    open: Bind<bool>,
    root: Div,
    trigger: Option<Div>,
    trigger_when: Option<Rc<dyn Fn() -> bool>>,
    panel: Panel,
    mount: MountModal<P>,
}
impl<P> Fluent for ModalRoot<P> {}
impl<P> Styled for ModalRoot<P> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}
impl<P> ModalRoot<P> {
    /// Connects the supplied trigger to the component’s interaction state.
    pub fn trigger(mut self, trigger: impl Into<Div>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }
    /// Shows the supplied trigger while the predicate is true.
    pub fn trigger_when(mut self, shown: impl Fn() -> bool + 'static, trigger: impl Into<Div>) -> Self {
        self.trigger_when = Some(Rc::new(shown));
        self.trigger(trigger)
    }
    /// Binds whether the panel is open to the supplied model.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }
    /// Sets the initial open state for an uncontrolled panel.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }
    /// Reports the updated open state to the supplied callback.
    pub fn on_open_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}
impl<P: Clone + 'static> IntoElement for ModalRoot<P> {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let panel = self.panel;
            let (d, overlay) = (self.mount)(self.props, self.open, panel.description.is_some());
            gui::provide(d);
            // Fixed for the root's life: where it presents does not move while it is open.
            let in_place = gui::untracked(|| d.in_place());
            // Radix `Dialog.Root` renders no box; only its trigger sits in flow. With no shown trigger the
            // root leaves the flow (absolute, no inset: zero size, no flex gap), since the panel presents on
            // a layer. In place, the panel presents in the root, which fills what its context presents.
            let root = match (&self.trigger, &self.trigger_when) {
                (None, _) if in_place => self.root.size(pct(100.0)),
                (None, _) => self.root.position(Position::Absolute),
                (Some(_), Some(shown)) => {
                    let shown = shown.clone();
                    self.root.position(move || {
                        if shown() {
                            Position::Relative
                        } else {
                            Position::Absolute
                        }
                    })
                }
                (Some(_), None) => self.root,
            };
            let trigger = self.trigger.map(|node| match self.trigger_when {
                Some(shown) => gui::component::show(move || shown(), move || d.trigger(node.clone())).into_element(),
                None => d.trigger(node).into_element(),
            });
            root.child(trigger).child(gui::component::show(
                move || d.is_open(),
                move || panel.present(d, overlay.clone(), in_place),
            ))
        })
        .into_element()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct DialogContent(pub bool);

impl ModalPanel<'_, crate::alert_dialog::AlertDialogProps> {
    /// Place a glyph in the alert dialog's media surface above the title.
    pub fn media(mut self, glyph: Icon) -> Self {
        let design = crate::use_design();
        let theme = use_theme();
        self.panel.media = Some(
            div()
                .named("alert-dialog-media")
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .size(move || design.dialog().alert_media)
                .background(move || theme.colors().muted)
                .child(icon(glyph).size(move || design.dialog().alert_glyph)),
        );
        self
    }
}

impl Panel {
    fn present(&self, d: Modal, overlay: Value<bool>, in_place: bool) -> Element {
        gui::provide(DialogContent(matches!(d, Modal::Dialog(_)) && self.look.centred));
        let header = (self.header)(gui::column(|column| {
            if let Some(media) = self.media.clone() {
                column.hug(media);
            }
            column.hug(d.title(self.title.clone()));
            if let Some(desc) = self.description.clone() {
                column.hug(d.description(desc));
            }
        }))
        .when(self.hidden_header, |h| visually_hidden(h, Hidden::Visually));
        let body = std::iter::once(header.into_element()).chain(self.body.iter().cloned());
        let surface = self.surface.clone();
        let surface = match (&self.footer, &self.inner) {
            (None, Some(wrapper)) => surface.child(wrapper.clone().children(body)),
            (None, None) => surface.children(body),
            (Some(footer), inner) => {
                // What a presentation context leaves is not known here, so there the panel scrolls whole.
                let scroller = scrolls_above(self.scroller.clone(), !in_place);
                let (surface, scroller) = if matches!(d, Modal::Dialog(_)) && self.look.close_button {
                    clears_close(surface, scroller, self.look.centred)
                } else {
                    (surface, scroller)
                };
                let body = scroller.children(body);
                let parts = [body.into_element(), footer.clone()];
                let surface = if matches!(d, Modal::Drawer(_)) {
                    surface
                } else {
                    holds_footer(surface)
                };
                let wrapped = |d: Div| holds_footer(d).flex(Flex::AUTO).min_height(0.0).children(parts.clone());
                match inner {
                    Some(wrapper) => surface.child(wrapped(wrapper.clone())),
                    // Its handle and its floating frame lie beside the parts and do not scroll.
                    None if matches!(d, Modal::Drawer(_)) => surface.child(wrapped(div())),
                    None => surface.children(parts),
                }
            }
        };
        match d {
            Modal::Dialog(dialog) => {
                let surface = surface.when(self.look.close_button, |s| {
                    s.child(corner_close(dialog, self.look.centred))
                });
                modal_layer(overlay, self.look, in_place, dialog.content(surface))
            }
            Modal::Alert(alert) => modal_layer(overlay, self.look, in_place, alert.content(surface)),
            Modal::Drawer(drawer) => crate::drawer::drawer_layer(drawer, overlay, surface, self.look),
        }
    }
}

/// The window height, in points, from which a panel's footer stays put: the
/// margins around a dialog (32), its border (2), its top padding (24), one
/// field under its label (14 + 8 + 36), the gap below (16) and a barred
/// footer of one row of buttons (1 + 24 + 36 + 24). Below a corner X the body
/// starts up to 12 lower, which the gap holds. In a shorter window (a
/// phone on its side with its keyboard up) the footer would leave the body
/// less than a field, so it scrolls with the body.
const FOOTER_STAYS_FROM: f32 = 217.0;

/// Whether the window, less what the system covers, is tall enough for a
/// footer that stays put (tracked). The keyboard's height is off it already.
fn footer_stays() -> bool {
    let covered = gui::environment::safe_area().map_or(0.0, |e| e.top + e.bottom);
    gui::environment::window_size().is_none_or(|(_, height)| height - covered >= FOOTER_STAYS_FROM)
}

/// `d` as the column that holds a panel's scroller and its footer, no taller
/// than its room. It scrolls as a whole while the footer does not stay put.
/// What the app chose for the panel stays: only a look's own values change.
fn holds_footer(mut d: Div) -> Div {
    let style = d.style_mut();
    if matches!(style.display, Display::Grid | Display::Block) {
        style.display = Display::Flex;
        style.flex_direction = FlexDirection::Column;
    }
    if style.overflow_y == Overflow::Visible {
        style.overflow_y = Overflow::Scroll;
    }
    if style.max_height == Length::Auto {
        style.max_height = Length::Fraction(1.0);
    }
    d
}

/// `d` as what gives way in that column: where the footer `may_stay`, it
/// scrolls while the footer does stay put. Bound, so that nothing mounts
/// again as a keyboard comes and goes.
fn scrolls_above(d: Div, may_stay: bool) -> Div {
    let stays = move || may_stay && footer_stays();
    d.named("dialog-body")
        .min_height(0.0)
        .flex_grow(1.0)
        .flex_shrink(move || if stays() { 1.0 } else { 0.0 })
        .overflow_y(move || if stays() { Overflow::Scroll } else { Overflow::Visible })
}

/// `surface` and its `scroller`, which starts below the corner X while its
/// content does not fit, so that nothing scrolls under the X. A panel that
/// fits has the boxes of its look. Decided by the last layout, which is
/// followed by another in the same frame when that changes.
fn clears_close(surface: Div, scroller: Div, centred: bool) -> (Div, Div) {
    /// Room for a focus ring above the first part, which scrolls away.
    const RING: f32 = 4.0;
    let design = crate::use_design();
    let (panel, body) = (ScrollHandle::new(), ScrollHandle::new());
    // The X's lower edge, from the panel's.
    let close = move || close_inset(&design, centred) + CLOSE_SIZE;
    // How far a centred look's scroller covers the panel's padding ([`centred_scroller`]).
    let covers = move || if centred { design.space().s6 } else { 0.0 };
    // The panel's own top padding, which the app may have set.
    let pad = Computed::new(move || panel.layout().map_or_else(covers, |l| l.padding.top));
    let inside = move || (pad.get() - close()).max(RING);
    let cut = Computed::new(move || {
        body.layout().is_some_and(|l| {
            // What starting below the X added to what was laid out: without it, would the content fit?
            let below = (l.padding.top - covers()).abs() > 0.5;
            let added = if below { close() + inside() - pad.get() } else { 0.0 };
            // The range is not rounded to pixels: this much is the error of the sums.
            l.max.1 - added > 0.01
        })
    });
    let scroller = scroller
        .track_scroll(&body)
        .margin_top(move || if cut.get() { close() - pad.get() } else { -covers() })
        .padding_top(move || if cut.get() { inside() } else { covers() });
    (surface.track_scroll(&panel), scroller)
}

/// `d` with `px` more room below its content, taken from the gap under it:
/// a scroller cuts what reaches out of it, as a field's focus ring does.
pub(crate) fn reaches_down(d: Div, px: impl Fn() -> f32 + Copy + 'static) -> Div {
    d.padding_bottom(px).margin_bottom(move || -px())
}

/// The scroller of a centred modal, `gap` between its parts: it covers the
/// panel's padding, so content is cut at the panel's edge.
pub(crate) fn centred_scroller(gap: impl Fn() -> f32 + Copy + 'static) -> Div {
    let design = crate::use_design();
    let pad = move || design.space().s6;
    let body = div()
        .display(Display::Grid)
        .grid_columns(vec![gui::Track::Fr(1.0)])
        .gap(gap)
        .padding_x(pad)
        .margin_x(move || -pad())
        .padding_top(pad)
        .margin_top(move || -pad());
    reaches_down(body, gap)
}

pub(crate) fn modal_root<K, P>(
    name: &'static str,
    props: P,
    mount: MountModal<P>,
    style: PanelStyle,
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, K>) -> ModalPanel<'s, K>,
) -> ModalRoot<P> {
    let panel = Panel {
        media: None,
        surface: style.surface,
        header: style.header,
        hidden_header: false,
        title: (style.title)(title.into().0),
        footer_part: style.footer.flex_shrink(0.0),
        footer: None,
        scroller: style.scroller,
        description: None,
        inner: None,
        body: Vec::new(),
        look: style.look,
    };
    ModalRoot {
        root: div().named(name),
        props,
        mount,
        open: Bind::default(),
        trigger: None,
        trigger_when: None,
        panel: make(ModalPanel {
            panel,
            kind: PhantomData,
            brand: PhantomData,
        })
        .panel,
    }
}

/// Controls modality and dismissal of the dialog.
#[derive(Clone)]
#[non_exhaustive]
pub struct DialogProps {
    /// Modality policy for the open panel.
    pub modal: Value<bool>,
    /// Presented in a presentation context rather than over the window.
    pub in_place: bool,
    /// Where focus goes as it opens.
    pub open_auto_focus: OpenAutoFocus,
    /// Callback consulted before dismissal.
    pub veto: Option<Veto>,
}

impl DialogProps {
    setters!(
        modal: Value<bool>,
        in_place: bool,
        open_auto_focus: OpenAutoFocus,
        veto: Option<Veto>,
    );
}
impl Default for DialogProps {
    fn default() -> Self {
        Self {
            modal: Value::Fixed(true),
            in_place: false,
            open_auto_focus: OpenAutoFocus::Auto,
            veto: None,
        }
    }
}

pub(crate) fn read_policy<T: Copy>(policy: &Value<T>) -> T {
    match policy {
        Value::Fixed(value) => *value,
        Value::Bound(read) => read(),
    }
}

pub(crate) fn mount_dialog(props: DialogProps, open: Bind<bool>, described: bool) -> (Modal, Value<bool>) {
    let overlay = props.modal.clone();
    let dialog = Dialog::new(gui::component::once::use_model(open), move || {
        DialogOptions::default()
            .modal(read_policy(&props.modal))
            .in_place(props.in_place)
            .open_auto_focus(props.open_auto_focus)
            .veto(props.veto.clone())
            .described(described)
    });
    (Modal::Dialog(dialog), overlay)
}

/// Creates a titled dialog whose panel is assembled from scoped parts.
pub fn dialog(
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, DialogProps>) -> ModalPanel<'s, DialogProps>,
) -> ModalRoot<DialogProps> {
    modal_root(
        "dialog",
        DialogProps::default(),
        mount_dialog,
        PanelStyle {
            surface: centred_surface().named("dialog-content"),
            header: dialog_header,
            footer: dialog_footer(),
            scroller: centred_scroller(|| 16.0),
            title: |t| {
                t.named("dialog-title")
                    .text_size(18.0)
                    .line_height(LineHeight::Relative(1.0))
                    .font_weight(600)
            },
            look: ModalLook {
                centred: true,
                overlay_ms: None,
                close_button: true,
            },
        },
        title,
        make,
    )
}
impl ModalRoot<DialogProps> {
    /// Controls whether the open panel restricts interaction with the rest of the app.
    pub fn modal<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.props.modal = value.into_value();
        self
    }
    /// Presents it in place: in what a presentation context presents
    /// ([`gui::component::present`]), which it fills and which blocks the
    /// context's content, rather than over the window.
    pub fn in_place(mut self) -> Self {
        self.props.in_place = true;
        self
    }
    /// Chooses where focus goes as it opens: by default the first Tab stop,
    /// on a phone or a tablet the panel itself, so its fields do not raise
    /// the keyboard. [`OpenAutoFocus::First`] suits a dialog opened to type in.
    pub fn open_auto_focus(mut self, at: OpenAutoFocus) -> Self {
        self.props.open_auto_focus = at;
        self
    }
    /// Installs a callback that can veto dismissal.
    pub fn on_dismiss(mut self, f: impl Into<Veto>) -> Self {
        self.props.veto = Some(f.into());
        self
    }
}

/// The page dimmer behind a modal: `fixed inset-0 z-50 bg-black/80`, fading
/// in and out with it.
#[must_use]
pub(crate) fn dialog_overlay() -> Div {
    let t = use_theme();
    let design = crate::use_design();
    crate::motion::fade(
        div()
            .named("dialog-overlay")
            .position(Position::Absolute)
            .inset(0.0)
            .background(move || t.ink(design.colors().backdrop.tint))
            .backdrop(move || {
                let blur = design.colors().backdrop.blur;
                (blur > 0.0).then(|| gui::Backdrop::new(blur))
            }),
    )
}

/// How a modal's content sits on its layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ModalLook {
    /// Centred over the overlay (dialog, alert dialog), or placed by the
    /// content itself (sheet, drawer).
    pub(crate) centred: bool,
    /// How long the overlay fades.
    pub(crate) overlay_ms: Option<f32>,
    /// The X in its top-right corner.
    pub(crate) close_button: bool,
}

/// A modal on its own window-sized layer, or in its root when `in_place`
/// (its presentation context covers the box it fills): the overlay when it
/// has one, then `content` (already its primitive's part), centred or placed
/// by itself, for the lifetime of the root’s open presence row.
pub(crate) fn modal_layer(overlay: Value<bool>, look: ModalLook, in_place: bool, content: impl IntoElement) -> Element {
    let safe = |side: fn(gui::Edges<f32>) -> f32| move || gui::environment::safe_area().map_or(0.0, side);
    // Centred in what a phone's status bar and home indicator leave. A presentation context lies there already.
    let clear = |f: Div| f.padding_top(safe(|e| e.top)).padding_bottom(safe(|e| e.bottom));
    let frame = modal_frame(
        overlay,
        look,
        content,
        |f| if look.centred && !in_place { clear(f) } else { f },
        |o| o,
    );
    if in_place {
        frame.into_element()
    } else {
        deferred(Positioning::Fill, frame).into_element()
    }
}

/// [`modal_layer`], its window-sized `frame` and its `overlay` given to the
/// caller first (a drawer measures the frame and fades the overlay with
/// its swipe).
pub(crate) fn modal_layer_with(
    overlay: Value<bool>,
    look: ModalLook,
    content: impl IntoElement,
    frame_part: impl FnOnce(Div) -> Div,
    overlay_part: impl FnOnce(Div) -> Div,
) -> Element {
    deferred(
        Positioning::Fill,
        modal_frame(overlay, look, content, frame_part, overlay_part),
    )
    .into_element()
}

/// What a modal's layer holds, filling it: the overlay when it has one,
/// then `content`, centred or placed by itself.
fn modal_frame(
    overlay: Value<bool>,
    look: ModalLook,
    content: impl IntoElement,
    frame_part: impl FnOnce(Div) -> Div,
    overlay_part: impl FnOnce(Div) -> Div,
) -> Div {
    let t = use_theme();
    let frame = if look.centred {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
    } else {
        div()
    };
    let scrim = || overlay_part(dialog_overlay().when_some(look.overlay_ms, Div::duration_ms));
    let backdrop = match overlay {
        Value::Fixed(false) => None,
        Value::Fixed(true) => Some(scrim()),
        Value::Bound(read) => Some(scrim().display(move || if read() { Display::Block } else { Display::None })),
    };
    frame_part(frame.named("dialog-portal"))
        .size(pct(100.0))
        .text_color(t.bind_ink(crate::theme::Tone::role(ColorRole::Foreground)))
        .child(backdrop)
        .child(content)
}

/// The side of the X in a modal's corner.
const CLOSE_SIZE: f32 = 16.0;

/// How far the X lies from the panel's top and right edges.
fn close_inset(design: &crate::design::DesignHandle, centred: bool) -> f32 {
    if centred {
        design.close().dialog
    } else {
        design.sheet().close_offset
    }
}

/// The close button in a modal's top-right corner: an X at 70% opacity.
fn corner_close(dialog: Dialog, centred: bool) -> Element {
    let design = crate::use_design();
    let t = use_theme();
    let i = Interaction::new();
    dialog
        .close(
            div()
                .named("dialog-close")
                .interaction(i)
                .position(Position::Absolute)
                .radius(2.0)
                .transition(Properties::OPACITY)
                .cursor(Cursor::Pointer)
                .focusable()
                .aria_label("Close")
                .child(icon(Icon::X).size(CLOSE_SIZE)),
        )
        .into_element()
        .restyle(move |s| {
            let close = design.close();
            let inset = close_inset(&design, centred);
            s.top(inset)
                .right(inset)
                .background(close.filled.then(|| t.color(ColorRole::Secondary)))
                .opacity(if i.hovered() || i.focused() { 1.0 } else { 0.7 })
                .ring(i.focused().then(|| Ring::new(2.0, t.color(ColorRole::Ring))))
        })
}

/// The box of a centred modal (dialog, alert dialog), fading and zooming in
/// and out over 200ms (`fade-in-0 zoom-in-95 duration-200` and their `-out`).
pub(crate) fn centred_surface() -> Div {
    let design = crate::use_design();
    let t = use_theme();
    let node = div()
        .animation(Animation::enter().fade(0.0).zoom(0.95))
        .exit_animation(Animation::exit().fade(0.0).zoom(0.95))
        .duration_ms(200.0)
        .background(t.bind_ink(crate::theme::Tone::role(ColorRole::Background)))
        .display(Display::Grid)
        // One column as wide as the panel: an implicit `auto` one grows to a truncated line's full length.
        .grid_columns(vec![gui::Track::Fr(1.0)])
        // `w-full max-w-[calc(100%-2rem)] sm:max-w-lg`: the window less
        // 1rem a side, at most 32rem (where the window is narrower than
        // `sm`, the calc is the smaller of the two, as in CSS).
        .width(Length::Calc {
            fraction: 1.0,
            px: -32.0,
        })
        // 1rem above and below as well, less in a window an on-screen keyboard shortens. What does not fit scrolls.
        .max_height(Length::Calc {
            fraction: 1.0,
            px: -32.0,
        })
        .overflow_y(Overflow::Scroll)
        .gap(16.0)
        .max_width(move || design.dialog().max_width);
    frame(node, move |style| {
        let style = style
            .radius(t.corner(design.corners().modal))
            .padding(design.space().s6)
            .shadow(t.shadow(design.elevation().modal.shadow));
        if design.dialog().footer == Footer::Bar {
            style.ring(Ring::new(1.0, t.ink(design.elevation().modal.ring)))
        } else {
            style.border(1.0).border_color(t.color(ColorRole::Border))
        }
    })
}

#[must_use]
pub(crate) fn dialog_header(column: Div) -> Div {
    column.named("dialog-header").gap(8.0).text_align(TextAlign::Left)
}

#[must_use]
pub(crate) fn dialog_footer() -> Div {
    let design = crate::use_design();
    let theme = use_theme();
    let node = div()
        .named("dialog-footer")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Row)
        .gap(8.0)
        .justify_content(Justify::End);
    frame(node, move |style| {
        if design.dialog().footer != Footer::Bar {
            return style;
        }
        let pad = design.space().s6;
        style
            .margin_x(-pad)
            .margin_bottom(-pad)
            .padding(pad)
            .border_top(1.0)
            .border_color(theme.color(ColorRole::Border))
            .background(theme.color(ColorRole::Muted).opacity(0.5))
            .radius_bottom(theme.corner(design.corners().modal))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{FocusHandle, Modifiers, NamedKey, Scenario, Signal, focus};

    #[test]
    fn alert_media_resizes_in_an_open_dialog() -> Result<(), gui::ScenarioError> {
        let design = crate::use_design();
        let mut scene = Scenario::measuring(
            || {
                crate::alert_dialog("Confirm", |p| p.media(Icon::Info))
                    .default_open(true)
                    .into_element()
            },
            640,
            480,
            1.0,
        )?;
        scene.settle()?;
        let mounted = gui::component::stats();
        for (preset, side, glyph_side) in [
            (crate::VEGA, 64.0, 32.0),
            (crate::design::NOVA, 40.0, 24.0),
            (crate::design::MIRA, 32.0, 16.0),
        ] {
            scene.act(preset.name, || design.set(preset));
            scene.settle()?;
            let media = scene
                .last()
                .walk()
                .find(|n| n.name == Some("alert-dialog-media"))
                .ok_or_else(|| gui::ScenarioError::TextNotFound("alert media".into()))?
                .bounds(gui::inspect::OUTSIDE);
            assert_eq!((media.width, media.height), (side, side));
            let glyph = scene
                .last()
                .walk()
                .find(|n| matches!(n.content, gui::layout::Content::Icon { icon: Icon::Info, .. }))
                .ok_or_else(|| gui::ScenarioError::TextNotFound("alert glyph".into()))?
                .bounds(gui::inspect::OUTSIDE);
            assert_eq!((glyph.width, glyph.height), (glyph_side, glyph_side));
            assert_eq!(gui::component::stats(), mounted);
        }
        Ok(())
    }

    #[test]
    fn a_long_line_truncates_inside_a_modal() -> Result<(), gui::ScenarioError> {
        for surface in ["dialog-content", "alert-dialog-content"] {
            for width in [1280, 390] {
                let body = || {
                    let line = gui::text("a line far longer than the panel is wide ".repeat(8));
                    div()
                        .named("body")
                        .display(Display::Flex)
                        .child(line.truncate(true).min_width(0.0).flex_grow(1.0))
                };
                let mut scene = Scenario::measuring(
                    move || match surface {
                        "dialog-content" => dialog("Title", |p| p.child(body())).default_open(true).into_element(),
                        _ => crate::alert_dialog("Title", |p| p.child(body()))
                            .default_open(true)
                            .into_element(),
                    },
                    width,
                    800,
                    1.0,
                )?;
                scene.settle()?;
                let rect = |name| {
                    let node = scene.last().walk().find(|n| n.name == Some(name));
                    node.map(|n| n.bounds(gui::inspect::OUTSIDE))
                        .ok_or_else(|| gui::ScenarioError::TextNotFound(name.into()))
                };
                let (panel, body) = (rect(surface)?, rect("body")?);
                assert_eq!(body.right(), panel.right() - 25.0, "{surface} at {width}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_modal_taller_than_the_window_stays_in_it_and_scrolls() -> Result<(), gui::ScenarioError> {
        for surface in ["dialog-content", "alert-dialog-content"] {
            let body = || div().named("body").height(700.0).flex_shrink(0.0);
            let mut scene = Scenario::measuring(
                move || match surface {
                    "dialog-content" => dialog("Title", |p| {
                        p.child(body()).footer(|f| f.child(div().named("end").size(20.0)))
                    })
                    .default_open(true)
                    .into_element(),
                    _ => crate::alert_dialog("Title", |p| {
                        p.child(body()).footer(|f| f.child(div().named("end").size(20.0)))
                    })
                    .default_open(true)
                    .into_element(),
                },
                390,
                477,
                1.0,
            )?;
            // An iPhone with its keyboard up.
            scene.insets(
                Some(gui::Edges {
                    top: 59.0,
                    right: 0.0,
                    bottom: 34.0,
                    left: 0.0,
                }),
                367.0,
            );
            scene.settle()?;
            let rect = |scene: &Scenario, name: &str| {
                let frame = scene.last();
                let node = frame.walk().find(|n| n.name == Some(name));
                node.map(|n| gui::testing::window_bounds(frame, n))
                    .ok_or_else(|| gui::ScenarioError::TextNotFound(name.into()))
            };
            let panel = rect(&scene, surface)?;
            assert_eq!((panel.y, panel.bottom()), (59.0 + 16.0, 477.0 - 16.0), "{surface}");
            let footer = rect(&scene, "end")?;
            assert!(footer.bottom() < panel.bottom(), "{surface}: its footer is in view");
            assert!(rect(&scene, "body")?.bottom() > footer.y, "{surface}: its body goes on");
            scene.hover(195.0, 300.0);
            scene.wheel(2000.0);
            scene.settle()?;
            assert_eq!(rect(&scene, "end")?, footer, "{surface}: its footer stays");
            assert!(
                rect(&scene, "body")?.bottom() <= footer.y,
                "{surface}: its body scrolls to its end above the footer"
            );
        }
        Ok(())
    }

    #[test]
    fn footer_frames_follow_the_design_on_mounted_cards_and_modals() {
        use crate::{alert_dialog, card, use_design};
        for surface in ["card", "dialog-content", "alert-dialog-content"] {
            let child = || div().named("footer-child").width(20.0).height(12.0);
            let mut scene = Scenario::measuring(
                move || {
                    let panel = match surface {
                        "card" => card(|c| c.content(|p| p.child("Body")).footer(|p| p.child(child()))).into_element(),
                        "dialog-content" => dialog("Title", |p| p.footer(|f| f.child(child())))
                            .default_open(true)
                            .into_element(),
                        _ => alert_dialog("Title", |p| p.footer(|f| f.child(child())))
                            .default_open(true)
                            .into_element(),
                    };
                    div()
                        .child(panel)
                        .child(card(|c| {
                            c.named("no-footer").content(|p| p.named("only-content").child("Body"))
                        }))
                        .child(card(|c| {
                            c.named("nested-card")
                                .section(|s| s.fill(div(), |p| p.footer(|f| f.named("nested-footer").child("Action"))))
                        }))
                        .into_element()
                },
                640,
                480,
                1.0,
            )
            .expect("footer scene");
            scene.settle().expect("mount");
            for frame in [Footer::Bar, Footer::Line, Footer::Plain] {
                let is_card = surface == "card";
                let counts = gui::component::stats();
                scene.act("switch footer", || {
                    use_design().update(|d| {
                        d.parts.card.footer = frame;
                        d.parts.dialog.footer = if frame == Footer::Bar { frame } else { Footer::Plain };
                        d.parts.card.spacing = 16.0;
                        d.space.s6 = 16.0;
                    })
                });
                scene.settle().expect("switch");
                let after = gui::component::stats();
                assert_eq!((after.setups, after.unmounts), (counts.setups, counts.unmounts));
                let node = |name| scene.last().walk().find(|n| n.name == Some(name)).expect(name);
                let rect = |name| node(name).bounds(gui::inspect::OUTSIDE);
                let footer = match surface {
                    "card" => "card-footer",
                    "dialog-content" => "dialog-footer",
                    _ => "alert-dialog-footer",
                };
                let (parent, row, item) = (rect(surface), rect(footer), rect("footer-child"));
                let framed = frame == Footer::Bar || (is_card && frame == Footer::Line);
                let plain_inset = if is_card { 16.0 } else { 17.0 };
                assert_eq!(
                    parent.bottom() - row.bottom(),
                    if framed { 0.0 } else { plain_inset },
                    "{surface} {frame:?}"
                );
                let inset_x = if framed || is_card { 0.0 } else { plain_inset };
                assert_eq!((row.x - parent.x, parent.right() - row.right()), (inset_x, inset_x));
                assert_eq!(item.y - row.y, if framed { 17.0 } else { 0.0 });
                assert_eq!(row.bottom() - item.bottom(), if framed { 16.0 } else { 0.0 });
                assert_eq!(
                    if is_card {
                        item.x - row.x
                    } else {
                        row.right() - item.right()
                    },
                    if framed || is_card { 16.0 } else { 0.0 }
                );
                let look = &node(footer).look;
                assert_eq!(look.border.top, f32::from(framed));
                if framed {
                    assert_eq!(look.border_color, Some(use_theme().color(ColorRole::Border)));
                }
                assert_eq!(
                    look.background,
                    (frame == Footer::Bar).then(|| use_theme().color(ColorRole::Muted).opacity(0.5))
                );
                assert_eq!(rect("no-footer").bottom() - rect("only-content").bottom(), 16.0);
                assert_eq!(
                    rect("nested-card").bottom() - rect("nested-footer").bottom(),
                    if frame == Footer::Plain { 16.0 } else { 0.0 }
                );
            }
        }
    }

    /// A page with a focusable box, `before`, and a dialog opened by `open`,
    /// with a trigger when `trigger` holds; its content focuses `inner`.
    fn page(open: Signal<bool>, before: FocusHandle, inner: FocusHandle, trigger: Signal<bool>) -> Scenario {
        let mut s = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(div().named("before").width(40.0).height(20.0).track_focus(before))
                    .child(
                        dialog("Editor", |p| {
                            p.child(div().named("inner").width(40.0).height(20.0).track_focus(inner))
                        })
                        .open(open)
                        .trigger_when(
                            move || trigger.get(),
                            div().named("trigger").width(80.0).height(20.0).child("Open"),
                        ),
                    )
                    .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        s
    }

    /// Open, focus `inner` inside the dialog, then close by writing the model.
    fn open_and_close(s: &mut Scenario, open: Signal<bool>, inner: FocusHandle) {
        s.act("open", || open.set(true));
        s.settle().expect("settled");
        s.act("focus inside", || inner.focus());
        s.settle().expect("settled");
        // Focus is the window's: read in a turn of it (ADR-0015).
        assert!(s.read(|| inner.is_focused()), "the content holds focus while open");
        s.act("close", || open.set(false));
        s.settle().expect("settled");
    }

    #[test]
    fn with_no_trigger_focus_returns_to_what_held_it_as_it_opened() {
        let (open, trigger) = (Signal::new(false), Signal::new(false));
        let (before, inner) = (FocusHandle::new(), FocusHandle::new());
        let mut s = page(open, before, inner, trigger);
        s.act("focus before", || before.focus());
        s.settle().expect("settled");
        open_and_close(&mut s, open, inner);
        assert!(s.read(|| before.is_focused()), "focus is back where it was");
    }

    #[test]
    fn with_nothing_to_return_to_no_node_keeps_focus() {
        // The docs' ⌘K palette: no trigger, nothing focused as it opens.
        let (open, trigger) = (Signal::new(false), Signal::new(false));
        let (before, inner) = (FocusHandle::new(), FocusHandle::new());
        let mut s = page(open, before, inner, trigger);
        open_and_close(&mut s, open, inner);
        assert_eq!(s.read(focus::focused), None, "focus is not left on the closed content");
    }

    #[test]
    fn a_trigger_press_returns_focus_to_the_trigger() {
        let (open, trigger) = (Signal::new(false), Signal::new(true));
        let (before, inner) = (FocusHandle::new(), FocusHandle::new());
        let mut s = page(open, before, inner, trigger);
        s.act("focus before", || before.focus());
        s.settle().expect("settled");
        s.click_text("Open").expect("the trigger");
        s.settle().expect("settled");
        assert!(open.get_untracked(), "the press opened it");
        s.act("focus inside", || inner.focus());
        s.act("close", || open.set(false));
        s.settle().expect("settled");
        let (back, was_before, was_inner) = s.read(|| (focus::focused(), before.is_focused(), inner.is_focused()));
        assert!(back.is_some() && !was_before && !was_inner, "focus is on the trigger");
        // The trigger holds it: Enter presses it and opens the dialog again.
        s.press(NamedKey::Enter, Modifiers::default());
        s.settle().expect("settled");
        assert!(open.get_untracked(), "Enter on the focused trigger opens it");
    }

    #[test]
    fn opened_by_the_caller_focus_returns_to_what_held_it_before_the_trigger() {
        let (open, trigger) = (Signal::new(false), Signal::new(true));
        let (before, inner) = (FocusHandle::new(), FocusHandle::new());
        let mut s = page(open, before, inner, trigger);
        s.act("focus before", || before.focus());
        s.settle().expect("settled");
        open_and_close(&mut s, open, inner);
        assert!(s.read(|| before.is_focused()), "what held focus wins over the trigger");
    }

    #[test]
    fn a_trigger_gone_since_its_press_is_skipped() {
        let (open, trigger) = (Signal::new(false), Signal::new(true));
        let (before, inner) = (FocusHandle::new(), FocusHandle::new());
        let mut s = page(open, before, inner, trigger);
        s.click_text("Open").expect("the trigger");
        s.settle().expect("settled");
        s.act("focus inside", || inner.focus());
        s.act("drop the trigger", || trigger.set(false));
        s.settle().expect("settled");
        s.act("close", || open.set(false));
        s.settle().expect("settled");
        assert_eq!(s.read(focus::focused), None, "nothing keeps focus");
    }
}
