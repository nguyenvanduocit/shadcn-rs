//! The style in scope, as reactive groups: one node per field of [`Design`] and one per field of its
//! [`Design::parts`], each a computed of the whole value with equality cutoff. A style switch reruns only the
//! bindings that read a group it changed: editing a subtree's accordion frame reruns only accordion bindings.

use std::rc::Rc;

use gui::{ComponentElement, Computed, Preset, Signal, detached, provide, use_context};

use super::{
    AccordionParts, AlertParts, BadgeParts, BySize, CardParts, CheckParts, ChoiceCardParts, CloseParts, CodeBlockParts,
    ColorUse, CommandParts, Corner, Corners, Density, Design, DialogParts, DrawerParts, Elevation, EmptyParts, Field,
    Focus, HoverCardParts, InputGroupParts, KbdParts, MenuParts, MenubarParts, Motion, OtpParts, SelectParts,
    SidebarParts, SliderParts, Spacing, SwitchParts, TableParts, TabsParts, TextRoles, TooltipParts, VEGA,
};
use crate::theme::handle::{ScopeBody, Whole};

macro_rules! groups {
    ($($(#[$doc:meta])* $name:ident: $ty:ty = $($path:ident).+;)*
     @private $( $projection:ident: $result:ty = $read:expr; )*
     @presets $( $preset:ident = $build:expr; )*) => {
        /// The groups of a style in scope.
        #[derive(Clone)]
        struct Groups {
            root: Signal<Design>,
            whole: Whole<Design>,
            $($name: Computed<$ty>,)*
            $($projection: Computed<$result>,)*
            $($preset: Preset,)*
        }

        impl Groups {
            fn new(root: Signal<Design>, whole: Whole<Design>) -> Self {
                $(let $name: Computed<$ty> = Computed::new(move || whole.with(|d| d.$($path).+));)*
                Self {
                    root,
                    whole,
                    $($name,)*
                    $($projection: Computed::new(move || whole.with($read)),)*
                    $($preset: $build,)*
                }
            }
        }

        impl DesignHandle {
            $(
                $(#[$doc])*
                /// Reads the current component settings from the active design.
                #[must_use]
                pub fn $name(self) -> $ty {
                    self.groups(|g| g.$name).get()
                }
            )*
            $(pub(crate) fn $projection(self) -> $result {
                self.groups(|g| g.$projection).get()
            })*
            $(pub(crate) fn $preset(self) -> Preset {
                self.groups(|g| g.$preset.clone())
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
    space: super::Space = space;
    motion: Motion = motion;
    colors: ColorUse = colors;
    attachment: super::AttachmentParts = parts.attachment;
    bubble: super::BubbleParts = parts.bubble;
    message: super::MessageParts = parts.message;
    item: super::ItemParts = parts.item;
    sheet: super::SheetParts = parts.sheet;
    textarea: super::TextareaParts = parts.textarea;
    calendar: super::CalendarParts = parts.calendar;
    chart: super::ChartParts = parts.chart;
    progress: super::ProgressParts = parts.progress;
    toast: super::ToastParts = parts.toast;
    input: super::InputParts = parts.input;
    label: super::LabelParts = parts.label;
    accordion: AccordionParts = parts.accordion;
    alert: AlertParts = parts.alert;
    pagination: super::PaginationParts = parts.pagination;
    badge: BadgeParts = parts.badge;
    message_scroller: super::MessageScrollerParts = parts.message_scroller;
    card: CardParts = parts.card;
    check: CheckParts = parts.check;
    choice_card: ChoiceCardParts = parts.choice_card;
    close: CloseParts = parts.close;
    code_block: CodeBlockParts = parts.code_block;
    combobox: super::ComboboxParts = parts.combobox;
    command: CommandParts = parts.command;
    dialog: DialogParts = parts.dialog;
    drawer: DrawerParts = parts.drawer;
    empty: EmptyParts = parts.empty;
    button: super::ButtonParts = parts.button;
    number_field: super::NumberFieldParts = parts.number_field;
    field_layout: super::FieldParts = parts.field_layout;
    hover_card: HoverCardParts = parts.hover_card;
    input_group: InputGroupParts = parts.input_group;
    kbd: KbdParts = parts.kbd;
    menu: MenuParts = parts.menu;
    menubar: MenubarParts = parts.menubar;
    nav: super::NavParts = parts.nav;
    toggle: super::ToggleParts = parts.toggle;
    otp: OtpParts = parts.otp;
    popover: super::PopoverParts = parts.popover;
    questionnaire: super::QuestionnaireParts = parts.questionnaire;
    select: SelectParts = parts.select;
    sidebar: SidebarParts = parts.sidebar;
    slider: SliderParts = parts.slider;
    switch: SwitchParts = parts.switch;
    table: TableParts = parts.table;
    tabs: TabsParts = parts.tabs;
    trace: super::TraceParts = parts.trace;
    tooltip: TooltipParts = parts.tooltip;
    @private
    flush_menu: bool = |d| d.parts.menu.frame == super::MenuFrame::Flush;
    menu_panel_padding: f32 = |d| if d.parts.menu.frame == super::MenuFrame::Flush { 0.0 } else { d.density.menu.content };
    menu_row_padding: [f32; 2] = |d| d.density.menu.item;
    menu_row_corner: Corner = |d| d.corners.item;
    menu_popup_corner: Corner = |d| d.corners.popup;
    menu_popup_ring: crate::theme::Tone = |d| d.elevation.popup.ring;
    @presets
    table_cell_style = Preset::new(|s| s.padding(move || spacing.get().inset));
    table_head_style = Preset::new(|s| {
        s.height(move || table.get().head)
            .padding_x(move || spacing.get().inset)
    });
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
    pub(crate) fn provider_free() -> Self {
        DEFAULT.with(|d| *d)
    }

    pub(crate) fn root(design: Design) -> Self {
        let root = Signal::labeled("design", design);
        Self(Signal::new(Groups::new(root, Whole::Root(root))))
    }

    fn groups<R>(self, read: impl FnOnce(&Groups) -> R) -> R {
        if self.0.is_alive() {
            self.0.with_untracked(read)
        } else {
            DEFAULT.with(|d| d.0.with_untracked(read))
        }
    }

    /// The whole style in scope (subscribing to all of it).
    #[must_use]
    pub fn get(self) -> Design {
        self.groups(|g| g.whole).with(Design::clone)
    }

    /// Switch the app's style. Each group stops at equality cutoff; a subtree's override applies again on top.
    pub fn set(self, design: Design) {
        if self.0.is_alive() {
            self.groups(|g| g.root).set(design);
        }
    }

    /// Change the app's style in place.
    pub fn update(self, f: impl FnOnce(&mut Design)) {
        if !self.0.is_alive() {
            return;
        }
        let root = self.groups(|g| g.root);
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
        let d = DesignHandle::derived(outer.groups(|g| g.root), whole);
        provide(d);
        crate::item::ItemStyles::provide(crate::use_theme(), d);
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
            DesignHandle::derived(root.groups(|g| g.root), whole)
        });
        let first_consumer = subtree.run(gui::Scope::new);
        first_consumer.run(|| {
            assert!(!root.flush_menu());
            assert!(!derived.flush_menu());
        });
        first_consumer.dispose();
        root.update(|d| d.parts.menu.frame = crate::design::MenuFrame::Flush);
        assert!(root.flush_menu() && derived.flush_menu());
        let parent_projection = root.groups(|g| g.flush_menu);
        let child_projection = derived.groups(|g| g.flush_menu);
        subtree.dispose();
        assert!(!child_projection.is_alive());
        assert!(parent_projection.is_alive());
        owner.dispose();
        assert!(!parent_projection.is_alive());
    }
}
