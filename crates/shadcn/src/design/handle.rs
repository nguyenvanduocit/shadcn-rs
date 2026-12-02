//! The style in scope, as reactive groups: one node per field of [`Design`] and one per field of its
//! [`Design::parts`], each a computed of the whole value with equality cutoff. A style switch reruns only the
//! bindings that read a group it changed: editing a subtree's accordion frame reruns only accordion bindings.

use std::rc::Rc;

use gui::{ComponentElement, Computed, Signal, detached, provide, use_context};

use super::{
    AccordionParts, AlertParts, BadgeParts, BySize, CardParts, CheckParts, ChoiceCardParts, CloseParts, CodeBlockParts,
    ColorUse, CommandParts, Corner, Corners, Density, Design, DialogParts, DrawerParts, Elevation, EmptyParts, Field,
    Focus, InputGroupParts, KbdParts, MenuParts, MenubarParts, Motion, OtpParts, OverlayParts, SelectParts,
    SidebarParts, SliderParts, Spacing, SwitchParts, TableParts, TabsParts, TextRoles, TooltipParts, VEGA,
};
use crate::theme::handle::{ScopeBody, Whole};

macro_rules! groups {
    ($($(#[$doc:meta])* $name:ident: $ty:ty = $($path:ident).+;)*
     @private $( $projection:ident: $result:ty = $read:expr; )*) => {
        /// The groups of a style in scope.
        #[derive(Clone, Copy)]
        struct Groups {
            root: Signal<Design>,
            whole: Whole<Design>,
            $($name: Computed<$ty>,)*
            $($projection: Computed<$result>,)*
        }

        impl Groups {
            fn new(root: Signal<Design>, whole: Whole<Design>) -> Self {
                Self {
                    root,
                    whole,
                    $($name: Computed::new(move || whole.with(|d| d.$($path).+)),)*
                    $($projection: Computed::new(move || whole.with($read)),)*
                }
            }
        }

        impl DesignHandle {
            $(
                $(#[$doc])*
                /// Reads the current component settings from the active design.
                #[must_use]
                pub fn $name(self) -> $ty {
                    self.groups().$name.get()
                }
            )*
            $(pub(crate) fn $projection(self) -> $result {
                self.groups().$projection.get()
            })*
        }
    };
}

groups! {
    /// The style's name.
    name: &'static str = name;
    size: BySize<f32> = size;
    spacing: Spacing = spacing;
    corners: Corners = corners;
    text: TextRoles = text;
    focus: Focus = focus;
    elevation: Elevation = elevation;
    field: Field = field;
    density: Density = density;
    motion: Motion = motion;
    colors: ColorUse = colors;
    accordion: AccordionParts = parts.accordion;
    alert: AlertParts = parts.alert;
    attachment: Corner = parts.attachment;
    badge: BadgeParts = parts.badge;
    bubble: Corner = parts.bubble;
    calendar: f32 = parts.calendar;
    card: CardParts = parts.card;
    chart_tooltip: Corner = parts.chart_tooltip;
    check: CheckParts = parts.check;
    choice_card: ChoiceCardParts = parts.choice_card;
    close: CloseParts = parts.close;
    code_block: CodeBlockParts = parts.code_block;
    command: CommandParts = parts.command;
    dialog: DialogParts = parts.dialog;
    drawer: DrawerParts = parts.drawer;
    empty: EmptyParts = parts.empty;
    field_content: f32 = parts.field_content;
    hover_card: OverlayParts = parts.hover_card;
    input_group: InputGroupParts = parts.input_group;
    item: Corner = parts.item;
    kbd: KbdParts = parts.kbd;
    menu: MenuParts = parts.menu;
    menubar: MenubarParts = parts.menubar;
    nav: super::NavParts = parts.nav;
    toggle_padding: BySize<f32> = parts.toggle_padding;
    otp: OtpParts = parts.otp;
    popover: OverlayParts = parts.popover;
    progress: f32 = parts.progress;
    questionnaire: Corner = parts.questionnaire;
    select: SelectParts = parts.select;
    sidebar: SidebarParts = parts.sidebar;
    slider: SliderParts = parts.slider;
    switch: SwitchParts = parts.switch;
    table: TableParts = parts.table;
    tabs: TabsParts = parts.tabs;
    toast: Corner = parts.toast;
    tooltip: TooltipParts = parts.tooltip;
    @private
    flush_menu: bool = |d| d.parts.menu.frame == super::MenuFrame::Flush;
    menu_panel_padding: f32 = |d| if d.parts.menu.frame == super::MenuFrame::Flush { 0.0 } else { d.density.menu.content };
    menu_row_padding: [f32; 2] = |d| d.density.menu.item;
    menu_row_corner: Corner = |d| d.corners.item;
    menu_popup_corner: Corner = |d| d.corners.popup;
    menu_popup_ring: crate::theme::Tone = |d| d.elevation.popup.ring;
}

/// The style in scope: a `Copy` handle a binding captures. Each accessor subscribes the running reader to its one
/// group (`d.size()`, `d.corners()`, `d.accordion()`…).
#[derive(Clone, Copy)]
pub struct DesignHandle(Signal<Groups>);

impl std::fmt::Debug for DesignHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DesignHandle")
    }
}

impl DesignHandle {
    pub(crate) fn root(design: Design) -> Self {
        let root = Signal::labeled("design", design);
        Self(Signal::new(Groups::new(root, Whole::Root(root))))
    }

    fn groups(self) -> Groups {
        if self.0.is_alive() {
            self.0.with_untracked(|g| *g)
        } else {
            DEFAULT.with(|d| d.0.with_untracked(|g| *g))
        }
    }

    /// The whole style in scope (subscribing to all of it).
    #[must_use]
    pub fn get(self) -> Design {
        self.groups().whole.with(Design::clone)
    }

    /// Switch the app's style. Each group stops at equality cutoff; a subtree's override applies again on top.
    pub fn set(self, design: Design) {
        if self.0.is_alive() {
            self.groups().root.set(design);
        }
    }

    /// Change the app's style in place.
    pub fn update(self, f: impl FnOnce(&mut Design)) {
        if !self.0.is_alive() {
            return;
        }
        let root = self.groups().root;
        let mut design = root.get_untracked();
        f(&mut design);
        if self.0.is_alive() {
            root.set(design);
        }
    }
}

gui::engine_local! {
    /// The style read where none is installed: vega. Made once per thread, owned by nothing.
    [Shared("a handle to signals made outside any cold frame, in the live arena")]
    static DEFAULT: DesignHandle = detached(|| DesignHandle::root(VEGA));
}

/// The style in scope: the nearest [`with_design`] above, else the one [`crate::theme::install`]ed, else
/// [`VEGA`].
#[must_use]
pub fn use_design() -> DesignHandle {
    use_context::<DesignHandle>().unwrap_or_else(|| DEFAULT.with(|d| *d))
}

/// `child` under the style around it edited by `edit` (`with_design(|d| d.field.kind = FieldKind::Underline, || form())`):
/// a computed of the enclosing style, so an app-wide style switch reaches the subtree with the edit applied again.
#[must_use]
pub fn with_design<K>(edit: impl Fn(&mut Design) + 'static, child: impl ScopeBody<K>) -> ComponentElement {
    let edit = Rc::new(edit);
    let child = child.into_builder();
    gui::component::once::component(move || {
        let outer = use_design();
        let whole = Computed::new(move || {
            let mut value = outer.get();
            edit(&mut value);
            value
        });
        provide(DesignHandle::derived(outer.groups().root, whole));
        child()
    })
}

impl DesignHandle {
    fn derived(root: Signal<Design>, whole: Computed<Design>) -> Self {
        Self(Signal::new(Groups::new(root, Whole::Derived(whole))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_review_menu_projections_follow_their_handle_lifetime() {
        let owner = gui::Scope::new();
        let root = owner.run(|| DesignHandle::root(VEGA));
        let subtree = owner.run(gui::Scope::new);
        let derived = subtree.run(|| {
            let whole = Computed::new(move || root.get());
            DesignHandle::derived(root.groups().root, whole)
        });
        let first_consumer = subtree.run(gui::Scope::new);
        first_consumer.run(|| {
            assert!(!root.flush_menu());
            assert!(!derived.flush_menu());
        });
        first_consumer.dispose();
        root.update(|d| d.parts.menu.frame = crate::design::MenuFrame::Flush);
        assert!(root.flush_menu() && derived.flush_menu());
        let parent_projection = root.groups().flush_menu;
        let child_projection = derived.groups().flush_menu;
        subtree.dispose();
        assert!(!child_projection.is_alive());
        assert!(parent_projection.is_alive());
        owner.dispose();
        assert!(!parent_projection.is_alive());
    }
}
