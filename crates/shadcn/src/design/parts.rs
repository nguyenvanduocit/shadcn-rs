//! What roles do not explain: one struct per component, as Material 3's component tokens. Each holds only values
//! that differ between styles (research §3.8.2, §3.8.9, §3.8.10). A component's port adds the fields it needs, to
//! every style at once.

use super::{BySize, Corner, Leading, TextRole, TextSize};
use crate::theme::{TextStep, Tone};

/// Insets, gaps and description size for a compact Item.
///
/// | XS, logical pixels | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
/// |---|---|---|---|---|---|---|---|---|
/// | Vertical inset | 8 | 8 | 10 | 8 | 8 | 10 | 8 | 10 |
/// | Row gap | 8 | 8 | 10 | 8 | 10 | 10 | 8 | 10 |
/// | Content gap | 0 | 0 | 2 | 0 | 2 | 2 | 2 | 2 |
/// | Description | xs | xs | sm | xs | xs | sm | sm | sm |
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ItemSizeParts {
    /// Ladder: space s2. Horizontal padding is two pixels wider on each side.
    pub inset_y: f32,
    /// Ladder: space s2. Space between media, content and actions.
    pub gap: f32,
    /// Ladder: space s0. Space between the title and its description.
    pub content_gap: f32,
    /// Size of the description on the theme's type scale.
    pub description_size: TextStep,
}

impl Default for ItemSizeParts {
    fn default() -> Self {
        crate::design::VEGA.parts.item_xs
    }
}

impl ItemSizeParts {
    setters!(const inset_y: f32, gap: f32, content_gap: f32, description_size: TextStep);
}

/// Spacing between messages in a scrollable thread.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MessageScrollerParts {
    /// Ladder: space s8. Gap between consecutive message rows.
    pub gap: f32,
}

impl Default for MessageScrollerParts {
    fn default() -> Self {
        crate::design::VEGA.parts.message_scroller
    }
}

impl MessageScrollerParts {
    setters!(const gap: f32);
}

/// Spacing and icon geometry for trace steps and their expanded content.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraceParts {
    /// Space between successive steps.
    pub gap: f32,
    /// Space above the expanded body.
    pub body_top: f32,
    /// Space after the border inside the expanded body.
    pub body_padding: f32,
    /// Size of a step icon.
    pub icon: f32,
    /// Corner of a focusable step.
    pub corner: Corner,
}

impl Default for TraceParts {
    fn default() -> Self {
        crate::design::VEGA.parts.trace
    }
}

impl TraceParts {
    setters!(const gap: f32, body_top: f32, body_padding: f32, icon: f32, corner: Corner);
}

/// Spacing, text, shortcut geometry and colour states of a questionnaire.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct QuestionnaireParts {
    /// Choice outline.
    pub corner: Corner,
    /// Space between sections.
    pub root_gap: f32,
    /// Space between blocks in a question.
    pub item_gap: f32,
    /// Space between choices.
    pub choices_gap: f32,
    /// Space between an indicator, label and shortcut.
    pub choice_gap: f32,
    /// Horizontal and vertical choice padding.
    pub padding: [f32; 2],
    /// Space between a label and its description.
    pub content_gap: f32,
    /// Question legend typography.
    pub title: TextRole,
    /// Shortcut box corner.
    pub shortcut_corner: Corner,
    /// Side length of the shortcut box.
    pub shortcut_size: f32,
    /// Space between navigation actions.
    pub action_gap: f32,
    /// Shadow on choices and shortcuts.
    pub shadow: crate::theme::ShadowStep,
    /// Unchecked choice fill.
    pub rest: Tone,
    /// Hovered choice fill.
    pub hover: Tone,
    /// Checked choice fill.
    pub checked: Tone,
    /// Checked choice border.
    pub checked_border: Tone,
    /// Shortcut box fill.
    pub shortcut_fill: Tone,
}

impl Default for QuestionnaireParts {
    fn default() -> Self {
        crate::design::VEGA.parts.questionnaire
    }
}

impl QuestionnaireParts {
    setters!(const
        corner: Corner,
        root_gap: f32,
        item_gap: f32,
        choices_gap: f32,
        choice_gap: f32,
        padding: [f32; 2],
        content_gap: f32,
        title: TextRole,
        shortcut_corner: Corner,
        shortcut_size: f32,
        action_gap: f32,
        shadow: crate::theme::ShadowStep,
        rest: Tone,
        hover: Tone,
        checked: Tone,
        checked_border: Tone,
        shortcut_fill: Tone,
    );
}

/// Padding around attachment media, also used vertically for content-only cards.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AttachmentInsets {
    /// Padding for a default-size attachment.
    pub default_size: f32,
    /// Padding for a small attachment.
    pub sm: f32,
    /// Padding for an extra-small attachment.
    pub xs: f32,
}

/// Glyph sizing specific to toggle controls.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToggleParts {
    /// Glyph side length for the small control, in logical pixels.
    pub small_glyph: f32,
}

impl Default for ToggleParts {
    fn default() -> Self {
        super::VEGA.parts.toggle
    }
}

impl ToggleParts {
    setters!(const small_glyph: f32);
}

/// Spacing between page controls.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PaginationParts {
    /// Ladder: space s1. Vega/Nova/Maia/Lyra/Mira/Luma/Rhea/Sera use 4/2/4/2/2/4/4/4 px.
    pub gap: f32,
}

impl Default for PaginationParts {
    fn default() -> Self {
        crate::design::VEGA.parts.pagination
    }
}

impl PaginationParts {
    setters!(const gap: f32);
}

/// Per-component values.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Parts {
    /// Pagination layout.
    pub pagination: PaginationParts,
    /// Outer icon inset on previous and next page buttons.
    pub pagination_step_inset: f32,
    /// Corner of carousel direction buttons.
    pub carousel_arrow_corner: Corner,
    /// Corner of attachment media and extra-small cards.
    pub attachment_media_corner: Corner,
    /// Corner of extra-small attachment media.
    pub attachment_media_xs_corner: Corner,
    /// Padding around media or content, by attachment size.
    pub attachment_insets: AttachmentInsets,
    /// Divider spacing and optional frames for expanded sections.
    pub accordion: AccordionParts,
    /// Alert frame, accent stripe and title typography.
    pub alert: AlertParts,
    /// Corner treatment for the attachment surface.
    pub attachment: Corner,
    /// Label typography and dimensions for boxed and text-only badges.
    pub badge: BadgeParts,
    /// Corner treatment for the bubble surface.
    pub bubble: Corner,
    /// Horizontal and vertical padding of a message bubble.
    pub bubble_padding: [f32; 2],
    /// Layout of the virtualized message thread.
    pub message_scroller: MessageScrollerParts,
    /// Space between consecutive messages and between avatar and content.
    pub message_gap: f32,
    /// Space between the header, body and footer of a message.
    pub message_content_gap: f32,
    /// Horizontal padding of a joined toggle group item.
    pub joined_toggle_padding: f32,
    /// Small Item vertical inset. Horizontal inset adds 2 px. Ladder: space s2.5.
    pub item_small_padding: f32,
    /// Space between parts of a small item.
    pub item_small_gap: f32,
    /// Geometry and description size of an extra-small item.
    pub item_xs: ItemSizeParts,
    /// Corner of an item image.
    pub item_image_corner: Corner,
    /// Typography of an item title.
    pub item_title: TextRole,
    /// Line height of the item description.
    pub item_description_leading: Leading,
    /// Corner at the outer ends of joined toggle items.
    pub joined_toggle_corner: Corner,
    /// Calendar padding.
    pub calendar: f32,
    /// Title and body typography, header spacing and footer frame.
    pub card: CardParts,
    /// A label that is a card around a field (`cn-field-label` holding a `field`).
    pub choice_card: ChoiceCardParts,
    /// Corner treatment for the chart tooltip surface.
    pub chart_tooltip: Corner,
    /// Checkbox and radio.
    pub check: CheckParts,
    /// The close button of dialog and sheet.
    pub close: CloseParts,
    /// Frame radius, content insets and title glyph sizes.
    pub code_block: CodeBlockParts,
    /// Corner treatment for command entries inside and outside dialogs.
    pub command: CommandParts,
    /// Footer layout and alert-dialog media dimensions.
    pub dialog: DialogParts,
    /// Panel frame and drag-handle height.
    pub drawer: DrawerParts,
    /// Frame radius and media dimensions for the empty state.
    pub empty: EmptyParts,
    /// Between a field content's title and description (`cn-field-content`'s `gap-*`).
    pub field_content: f32,
    /// Width and corner radius of the floating preview.
    pub hover_card: OverlayParts,
    /// Insets and control dimensions for grouped input adornments.
    pub input_group: InputGroupParts,
    /// The `Item` component.
    pub item: Corner,
    /// Dimensions, corners and text size of a keycap.
    pub kbd: KbdParts,
    /// Menu frame and minimum width.
    pub menu: MenuParts,
    /// Height of the top-level menu strip.
    pub menubar: MenubarParts,
    /// Geometry and elevation of navigation panels.
    pub nav: NavParts,
    /// Toggle-specific glyph sizing.
    pub toggle: ToggleParts,
    /// Horizontal padding of toggles by size.
    pub toggle_padding: BySize<f32>,
    /// Slot grouping and separator glyph size for one-time codes.
    pub otp: OtpParts,
    /// Width and corner radius of the anchored surface.
    pub popover: OverlayParts,
    /// Progress height.
    pub progress: f32,
    /// A questionnaire choice.
    pub questionnaire: QuestionnaireParts,
    /// Trigger and native-select padding and chevron placement.
    pub select: SelectParts,
    /// Navigation corner scale and menu button dimensions.
    pub sidebar: SidebarParts,
    /// Track, thumb and hit-target dimensions.
    pub slider: SliderParts,
    /// Track and thumb dimensions for both switch sizes.
    pub switch: SwitchParts,
    /// Height of the table header row.
    pub table: TableParts,
    /// Tab-list height and trigger corners.
    pub tabs: TabsParts,
    /// Corner treatment for the toast surface.
    pub toast: Corner,
    /// Spacing and controls in a trace.
    pub trace: TraceParts,
    /// Corner treatment for both the floating tip and its arrow.
    pub tooltip: TooltipParts,
}

impl Default for Parts {
    fn default() -> Self {
        crate::design::VEGA.parts
    }
}

impl Parts {
    setters!(const
        pagination: PaginationParts,
        pagination_step_inset: f32,
        carousel_arrow_corner: Corner,
        attachment_media_corner: Corner,
        attachment_media_xs_corner: Corner,
        attachment_insets: AttachmentInsets,
        accordion: AccordionParts,
        alert: AlertParts,
        attachment: Corner,
        badge: BadgeParts,
        bubble: Corner,
        bubble_padding: [f32; 2],
        message_scroller: MessageScrollerParts,
        message_gap: f32,
        message_content_gap: f32,
        joined_toggle_padding: f32,
        item_small_padding: f32,
        item_small_gap: f32,
        item_xs: ItemSizeParts,
        item_image_corner: Corner,
        item_title: TextRole,
        item_description_leading: Leading,
        joined_toggle_corner: Corner,
        calendar: f32,
        card: CardParts,
        choice_card: ChoiceCardParts,
        chart_tooltip: Corner,
        check: CheckParts,
        close: CloseParts,
        code_block: CodeBlockParts,
        command: CommandParts,
        dialog: DialogParts,
        drawer: DrawerParts,
        empty: EmptyParts,
        field_content: f32,
        hover_card: OverlayParts,
        input_group: InputGroupParts,
        item: Corner,
        kbd: KbdParts,
        menu: MenuParts,
        menubar: MenubarParts,
        nav: NavParts,
        toggle: ToggleParts,
        toggle_padding: BySize<f32>,
        otp: OtpParts,
        popover: OverlayParts,
        progress: f32,
        questionnaire: QuestionnaireParts,
        select: SelectParts,
        sidebar: SidebarParts,
        slider: SliderParts,
        switch: SwitchParts,
        table: TableParts,
        tabs: TabsParts,
        toast: Corner,
        trace: TraceParts,
        tooltip: TooltipParts,
    );
}

/// How an accordion is framed.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum AccordionFrame {
    /// A list with dividers; the trigger's vertical padding.
    Divided {
        /// Vertical padding inside each section trigger, in logical pixels.
        trigger_y: f32,
    },
    /// A bordered box: its corner, the trigger's padding, the open item's fill.
    Boxed {
        /// Corner treatment for the panel frame.
        corner: Corner,
        /// Inset between the frame and its content, in logical pixels.
        padding: f32,
        /// Surface tone used while the section is open.
        open: Tone,
    },
}

/// Divider spacing and optional frames for expanded sections.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AccordionParts {
    /// Bottom inset of an open panel.
    pub content_bottom: f32,
    /// Selects divided rows or individually boxed sections.
    pub frame: AccordionFrame,
}

impl Default for AccordionParts {
    fn default() -> Self {
        crate::design::VEGA.parts.accordion
    }
}

impl AccordionParts {
    setters!(const
        content_bottom: f32,
        frame: AccordionFrame,
    );
}

/// How an alert is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum AlertKind {
    /// A bordered box.
    Plain,
    /// Square, with an accent bar of this width on its start edge (sera).
    AccentBar {
        /// Width of the accent stripe in logical pixels.
        width: f32,
    },
}

/// Alert frame, accent stripe and title typography.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AlertParts {
    /// Space between the icon and text.
    pub icon_gap: f32,
    /// Vertical offset of the icon.
    pub icon_top: f32,
    /// Space following a paragraph that has another description block after it.
    pub paragraph_gap: f32,
    /// Corner treatment for the alert.
    pub corner: Corner,
    /// Chooses the alert frame, including the optional leading accent stripe.
    pub kind: AlertKind,
    /// Typography applied to alert title content.
    pub title: TextRole,
}

impl Default for AlertParts {
    fn default() -> Self {
        crate::design::VEGA.parts.alert
    }
}

impl AlertParts {
    setters!(const
        paragraph_gap: f32,
        icon_gap: f32,
        icon_top: f32,
        corner: Corner,
        kind: AlertKind,
        title: TextRole,
    );
}

/// How a badge is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BadgeKind {
    /// A filled, bordered chip.
    Box,
    /// Text only: no border, padding, fill or height (sera).
    Text,
}

/// Label typography and dimensions for boxed and text-only badges.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BadgeParts {
    /// Corner treatment for the badge.
    pub corner: Corner,
    /// Selects a boxed chip or text-only label.
    pub kind: BadgeKind,
    /// Height of the styled part in logical pixels.
    pub height: f32,
    /// Horizontal padding on each side, in logical pixels.
    pub padding_x: f32,
    /// Typography applied to badge text content.
    pub text: TextRole,
}

impl Default for BadgeParts {
    fn default() -> Self {
        crate::design::VEGA.parts.badge
    }
}

impl BadgeParts {
    setters!(const
        corner: Corner,
        kind: BadgeKind,
        height: f32,
        padding_x: f32,
        text: TextRole,
    );
}

/// A footer of a card or dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Footer {
    /// Keeps the footer within the content padding without a separating rule.
    Plain,
    /// A bar reaching the edges: a top border and a muted fill (nova).
    Bar,
    /// A top border (lyra's card).
    Line,
}

/// Title and body typography, header spacing and footer frame.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CardParts {
    /// Corner treatment for the card.
    pub corner: Corner,
    /// The text the card sets for what it holds (`cn-card`'s `text-sm`), or none: it inherits.
    pub body: Option<TextRole>,
    /// Typography applied to card title content.
    pub title: TextRole,
    /// Between the header's title and description (`cn-card-header`'s `gap-*`).
    pub header_gap: f32,
    /// Selects the frame and spacing treatment for the card’s footer.
    pub footer: Footer,
}

impl Default for CardParts {
    fn default() -> Self {
        crate::design::VEGA.parts.card
    }
}

impl CardParts {
    setters!(const
        corner: Corner,
        body: Option<TextRole>,
        title: TextRole,
        header_gap: f32,
        footer: Footer,
    );
}

/// Padding and selected border tone for a card containing a choice control.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChoiceCardParts {
    /// Radius of the frame around a choice field.
    pub corner: Corner,
    /// Around the field inside (`*:data-[slot=field]:p-*`).
    pub padding: f32,
    /// The border while its choice is checked (`has-data-checked:border-*`).
    pub checked_border: Tone,
}

impl Default for ChoiceCardParts {
    fn default() -> Self {
        crate::design::VEGA.parts.choice_card
    }
}

impl ChoiceCardParts {
    setters!(const
        corner: Corner,
        padding: f32,
        checked_border: Tone,
    );
}

/// Geometry for checkboxes and the selected radio indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CheckParts {
    /// Gap between radio choices.
    pub radio_gap: f32,
    /// Size used to lay out the check.
    pub size: f32,
    /// The checkbox's corner (a radio is round in every style).
    pub corner: Corner,
    /// Unchecked boxes are filled, not outlined.
    pub filled: bool,
    /// A checked radio's look.
    pub radio_checked: RadioChecked,
}

impl Default for CheckParts {
    fn default() -> Self {
        crate::design::VEGA.parts.check
    }
}

impl CheckParts {
    setters!(const
        radio_gap: f32,
        size: f32,
        corner: Corner,
        filled: bool,
        radio_checked: RadioChecked,
    );
}

/// How a checked radio shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum RadioChecked {
    /// The ring stays; a `primary` dot of this diameter sits inside (lucide's circle at `size-2`).
    Dot(f32),
    /// The whole radio fills with `primary` and a `primary-foreground` dot of this diameter sits inside
    /// (`data-checked:bg-primary`, the indicator icon `bg-primary-foreground size-2`).
    Filled(f32),
}

/// Placement and fill of dialog and sheet close buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CloseParts {
    /// Offset from the dialog's top and end edges.
    pub dialog: f32,
    /// Offset from the sheet's top and end edges.
    pub sheet: f32,
    /// Filled with `secondary`.
    pub filled: bool,
}

impl Default for CloseParts {
    fn default() -> Self {
        crate::design::VEGA.parts.close
    }
}

impl CloseParts {
    setters!(const
        dialog: f32,
        sheet: f32,
        filled: bool,
    );
}

/// Corner treatment for command entries inside and outside dialogs.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CommandParts {
    /// Height of the command search field.
    pub input_height: f32,
    /// Corner of the search field.
    pub input_corner: Corner,
    /// Corner of the command surface.
    pub corner: Corner,
    /// Inset before the search icon.
    pub input_start: f32,
    /// Horizontal and vertical option padding.
    pub item_padding: [f32; 2],
    /// Typography of a command group heading.
    pub heading_text: TextRole,
    /// Horizontal and vertical padding of a command group heading.
    pub heading_padding: [f32; 2],
    /// Horizontal and vertical padding of a grouped combobox label.
    pub combobox_label_padding: [f32; 2],
    /// Corner treatment for the item surface.
    pub item: Corner,
    /// Corner treatment for the item in dialog surface.
    pub item_in_dialog: Corner,
}

impl Default for CommandParts {
    fn default() -> Self {
        crate::design::VEGA.parts.command
    }
}

impl CommandParts {
    setters!(const
        input_height: f32,
        input_corner: Corner,
        corner: Corner,
        input_start: f32,
        item_padding: [f32; 2],
        heading_text: TextRole,
        heading_padding: [f32; 2],
        combobox_label_padding: [f32; 2],
        item: Corner,
        item_in_dialog: Corner,
    );
}

/// Footer layout and alert-dialog media dimensions.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DialogParts {
    /// Maximum width of a dialog.
    pub max_width: f32,
    /// Maximum width of an alert dialog.
    pub alert_max_width: f32,
    /// Gap between alert dialog sections.
    pub alert_gap: f32,
    /// Selects the frame and spacing treatment for the dialog’s action row.
    pub footer: Footer,
    /// The alert dialog's media box and its glyph.
    pub alert_media: f32,
    /// Size of the alert-dialog media glyph in logical pixels.
    pub alert_glyph: f32,
}

impl Default for DialogParts {
    fn default() -> Self {
        crate::design::VEGA.parts.dialog
    }
}

impl DialogParts {
    setters!(const
        max_width: f32,
        alert_max_width: f32,
        alert_gap: f32,
        footer: Footer,
        alert_media: f32,
        alert_glyph: f32,
    );
}

/// How a drawer sits.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum DrawerFrame {
    /// On the edge: a border and corners on its inner side.
    Edge {
        /// Corner treatment for the panel frame.
        corner: Corner,
    },
    /// Floating: a panel inset from the edge, with its own corner and padding.
    Floating {
        /// Distance from the viewport edge in logical pixels.
        inset: f32,
        /// Corner treatment for the panel frame.
        corner: Corner,
        /// Inset between the frame and its content, in logical pixels.
        padding: f32,
    },
}

/// Panel frame and drag-handle height.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DrawerParts {
    /// Chooses an edge-attached or inset floating drawer.
    pub frame: DrawerFrame,
    /// Shadow around a floating drawer's inset surface.
    pub shadow: crate::theme::ShadowStep,
    /// The handle's height, or zero to hide it.
    pub handle: f32,
}

impl Default for DrawerParts {
    fn default() -> Self {
        crate::design::VEGA.parts.drawer
    }
}

impl DrawerParts {
    setters!(const
        frame: DrawerFrame,
        shadow: crate::theme::ShadowStep,
        handle: f32,
    );
}

/// Frame radius and media dimensions for the empty state.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct EmptyParts {
    /// Radius of the icon tile.
    pub media_corner: Corner,
    /// Space between header children.
    pub header_gap: f32,
    /// Space between actions.
    pub content_gap: f32,
    /// Title typography.
    pub title: TextRole,
    /// Space above the description.
    pub description_top: f32,
    /// Corner treatment for the empty.
    pub corner: Corner,
    /// The icon media box and its glyph.
    pub media: f32,
    /// Size of the media icon in logical pixels.
    pub glyph: f32,
}

impl Default for EmptyParts {
    fn default() -> Self {
        crate::design::VEGA.parts.empty
    }
}

impl EmptyParts {
    setters!(const
        media_corner: Corner,
        header_gap: f32,
        content_gap: f32,
        title: TextRole,
        description_top: f32,
        corner: Corner,
        media: f32,
        glyph: f32,
    );
}

/// A floating surface's own corner and width.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct OverlayParts {
    /// Corner treatment for the overlay.
    pub corner: Corner,
    /// Width of the styled part in logical pixels.
    pub width: f32,
}

impl Default for OverlayParts {
    fn default() -> Self {
        crate::design::VEGA.parts.hover_card
    }
}

impl OverlayParts {
    setters!(const
        corner: Corner,
        width: f32,
    );
}

/// A control's box at one size: height, inline padding, gap and corner.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ControlBox {
    /// Height of the styled part in logical pixels.
    pub height: f32,
    /// Horizontal padding on each side, in logical pixels.
    pub padding_x: f32,
    /// Spacing between adjacent children in logical pixels.
    pub gap: f32,
    /// Corner treatment for the control box.
    pub corner: Corner,
}

impl Default for ControlBox {
    fn default() -> Self {
        crate::design::VEGA.parts.input_group.button_xs
    }
}

impl ControlBox {
    setters!(const
        height: f32,
        padding_x: f32,
        gap: f32,
        corner: Corner,
    );
}

/// Fill and horizontal padding of a key in an input-group addon.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AddonKey {
    /// Key background resolved in the current theme.
    pub fill: Tone,
    /// Horizontal padding on each side, in logical pixels.
    pub padding_x: f32,
}

impl Default for AddonKey {
    fn default() -> Self {
        crate::design::VEGA.parts.input_group.addon_key
    }
}

impl AddonKey {
    setters!(const fill: Tone, padding_x: f32);
}

/// Input group: its addon button by size (`cn-input-group-button-size-*` over the button's own).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct InputGroupParts {
    /// Vertical padding of an inline addon.
    pub addon_y: f32,
    /// Corner of a keyboard hint inside an addon.
    pub kbd_corner: Corner,
    /// Ladder: space s1. Fill and horizontal padding of an addon keycap.
    ///
    /// | React sheets | Fill | Padding (px) |
    /// |---|---|---|
    /// | Vega, Nova, Lyra | muted | 4 |
    /// | Maia, Luma, Rhea, Sera | muted-foreground/10 | 6 |
    /// | Mira | muted-foreground/10 | 4 |
    pub addon_key: AddonKey,
    /// `size="xs"`; `icon-xs` is a square of its height, with its corner.
    pub button_xs: ControlBox,
    /// `size="sm"`; `None` keeps the button's own default size (its height,
    /// padding and corner), so a change to the button moves it too.
    pub button_sm: Option<ControlBox>,
    /// A block addon's inline padding (`cn-input-group-addon-align-block-*`'s `px-*`).
    pub block_x: f32,
    /// A block addon's padding away from the control, and toward it past a border (`pb-*`/`pt-*`, `[.border-t]:pt-*`).
    pub block_y: f32,
    /// The block padding of a textarea control (`cn-input-group-textarea`'s `py-*`).
    pub textarea_y: f32,
    /// An inline addon's padding on its outer side (`cn-input-group-addon-align-inline-*`'s `pl-*`/`pr-*`).
    pub inline_x: f32,
    /// An inline addon's outer margin when it holds a button (`has-[>button]:-ml-1`), and a kbd.
    pub pull_button: f32,
    /// Amount by which the keyboard hint is pulled toward the group edge.
    pub pull_kbd: f32,
    /// A one-line control's padding on the side of an inline addon (`[&>input]:pl-1.5`).
    pub control_beside: f32,
}

impl Default for InputGroupParts {
    fn default() -> Self {
        crate::design::VEGA.parts.input_group
    }
}

impl InputGroupParts {
    setters!(const
        addon_y: f32,
        kbd_corner: Corner,
        addon_key: AddonKey,
        button_xs: ControlBox,
        button_sm: Option<ControlBox>,
        block_x: f32,
        block_y: f32,
        textarea_y: f32,
        inline_x: f32,
        pull_button: f32,
        pull_kbd: f32,
        control_beside: f32,
    );
}

/// Code block: its corner, and the inset of its header, code and footer from its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CodeBlockParts {
    /// Top and end inset of floating actions.
    pub action_inset: f32,
    /// Floating action inset in a small block.
    pub action_inset_small: f32,
    /// Corner of the small code block.
    pub corner_small: Corner,
    /// Corner treatment for the code block.
    pub corner: Corner,
    /// `px-4 py-4`, the header's `px-4 pt-4` and the footer's `px-4 pb-4`.
    pub inset: f32,
    /// The same at `size="sm"`.
    pub inset_small: f32,
    /// The title's icon (`cn-code-block-title`'s svg size).
    pub title_glyph: f32,
    /// The same at `size="sm"`.
    pub title_glyph_small: f32,
}

impl Default for CodeBlockParts {
    fn default() -> Self {
        crate::design::VEGA.parts.code_block
    }
}

impl CodeBlockParts {
    setters!(const
        action_inset: f32,
        action_inset_small: f32,
        corner_small: Corner,
        corner: Corner,
        inset: f32,
        inset_small: f32,
        title_glyph: f32,
        title_glyph_small: f32,
    );
}

/// Dimensions, corners and text size of a keycap.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct KbdParts {
    /// Corner of a key embedded in a tooltip.
    pub tooltip_corner: Corner,
    /// Corner treatment for the kbd.
    pub corner: Corner,
    /// Height of the styled part in logical pixels.
    pub height: f32,
    /// Horizontal padding on each side, in logical pixels.
    pub padding_x: f32,
    /// Typography settings used by this preset.
    pub text: TextSize,
}

impl Default for KbdParts {
    fn default() -> Self {
        crate::design::VEGA.parts.kbd
    }
}

impl KbdParts {
    setters!(const
        tooltip_corner: Corner,
        corner: Corner,
        height: f32,
        padding_x: f32,
        text: TextSize,
    );
}

/// How menu content holds its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MenuFrame {
    /// With padding around the items.
    Padded,
    /// Items flush with the edges; separators without vertical margin (lyra).
    Flush,
}

/// Menu frame and minimum width.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenuParts {
    /// Chooses whether entries sit flush against the menu edges.
    pub frame: MenuFrame,
    /// Minimum surface width in logical pixels.
    pub min_width: f32,
}

impl Default for MenuParts {
    fn default() -> Self {
        crate::design::VEGA.parts.menu
    }
}

impl MenuParts {
    setters!(const
        frame: MenuFrame,
        min_width: f32,
    );
}

/// Height of the top-level menu strip.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenubarParts {
    /// Space between triggers.
    pub gap: f32,
    /// Bar inset.
    pub padding: f32,
    /// Outer bar corner.
    pub corner: Corner,
    /// Typography of a top-level trigger.
    pub trigger_text: TextRole,
    /// Horizontal and vertical insets of a trigger.
    pub trigger_padding: [f32; 2],
    /// Top-level trigger corner.
    pub trigger_corner: Corner,
    /// Height of the styled part in logical pixels.
    pub height: f32,
}

impl Default for MenubarParts {
    fn default() -> Self {
        crate::design::VEGA.parts.menubar
    }
}

impl MenubarParts {
    setters!(const
        gap: f32,
        padding: f32,
        corner: Corner,
        trigger_text: TextRole,
        trigger_padding: [f32; 2],
        trigger_corner: Corner,
        height: f32,
    );
}

/// How OTP slots sit.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum OtpSlots {
    /// Joined, sharing borders.
    Joined,
    /// Apart, with a gap.
    Separate {
        /// Space between neighbouring slots in logical pixels.
        gap: f32,
    },
}

/// Slot grouping and separator glyph size for one-time codes.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct OtpParts {
    /// Chooses whether code slots share borders or have gaps between them.
    pub slots: OtpSlots,
    /// The separator's icon (`cn-input-otp-separator`'s svg `size-*`; lucide's own 24 when it has none).
    pub separator_glyph: f32,
}

impl Default for OtpParts {
    fn default() -> Self {
        crate::design::VEGA.parts.otp
    }
}

impl OtpParts {
    setters!(const
        slots: OtpSlots,
        separator_glyph: f32,
    );
}

/// The select trigger's horizontal padding.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum SelectPadding {
    /// A field's.
    AsField,
    /// Sets the trigger padding directly in logical pixels.
    Px(f32),
}

/// Trigger and native-select padding and chevron placement.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SelectParts {
    /// Ladder: residual. Popup minimum width in pixels: Mira 128, Vega, Nova, Maia, Lyra, Luma, Rhea and Sera 144.
    pub min_width: f32,
    /// Corner of the small select trigger.
    pub small_corner: Corner,
    /// Vertical padding of a group label.
    pub label_y: f32,
    /// Space between the contents of an option.
    pub item_gap: f32,
    /// Chooses field-derived or fixed horizontal padding for the trigger.
    pub trigger_x: SelectPadding,
    /// The trigger's end padding, before its chevron (`cn-select-trigger`'s `pr-*`).
    pub trigger_end: f32,
    /// The native select's end padding, which leaves room for its chevron (`cn-native-select`'s `pr-*`).
    pub native_end: f32,
    /// The native select's chevron, from the end edge (`cn-native-select-icon`'s `right-*`).
    pub native_icon_end: f32,
    /// The native select's chevron opacity (`opacity-50` in some styles, none in others).
    pub native_icon_opacity: f32,
}

impl Default for SelectParts {
    fn default() -> Self {
        crate::design::VEGA.parts.select
    }
}

impl SelectParts {
    setters!(const
        min_width: f32,
        small_corner: Corner,
        label_y: f32,
        item_gap: f32,
        trigger_x: SelectPadding,
        trigger_end: f32,
        native_end: f32,
        native_icon_end: f32,
        native_icon_opacity: f32,
    );
}

impl SelectParts {
    /// The trigger's start padding: `field_x` when it is the field's.
    #[must_use]
    pub fn trigger_start(self, field_x: f32) -> f32 {
        match self.trigger_x {
            SelectPadding::AsField => field_x,
            SelectPadding::Px(px) => px,
        }
    }
}

/// Navigation corner scale and menu button dimensions.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SidebarParts {
    /// Typography of the label above a navigation group.
    pub group_label: TextRole,
    /// Horizontal padding of group labels and expanded menu buttons.
    pub row_padding_x: f32,
    /// Height of a small menu button.
    pub menu_button_sm: f32,
    /// Height of a large menu button.
    pub menu_button_lg: f32,
    /// Ladder: space s2. Vega/Nova/Maia/Lyra/Mira/Luma/Rhea/Sera use 8/0/8/0/0/8/8/8 px between groups.
    pub content_gap: f32,
    /// Space between menu rows.
    pub menu_gap: f32,
    /// Width of the sidebar focus ring.
    pub focus_ring: f32,
    /// Action and badge top offsets for small, default and large buttons.
    pub adornment_top: [f32; 3],
    /// The theme radius inside the sidebar's header and content, as a factor (1.4 is `--radius-xl`; 0 squares it).
    pub radius_scale: f32,
    /// Default height of the sidebar menu control in logical pixels.
    pub menu_button: f32,
    /// Corner treatment for the menu button corner surface.
    pub menu_button_corner: Corner,
}

impl Default for SidebarParts {
    fn default() -> Self {
        crate::design::VEGA.parts.sidebar
    }
}

impl SidebarParts {
    setters!(const
        group_label: TextRole,
        row_padding_x: f32,
        menu_button_sm: f32,
        menu_button_lg: f32,
        content_gap: f32,
        menu_gap: f32,
        focus_ring: f32,
        adornment_top: [f32; 3],
        radius_scale: f32,
        menu_button: f32,
        menu_button_corner: Corner,
    );
}

/// Track, thumb and hit-target dimensions.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SliderParts {
    /// Thumb background.
    pub thumb_fill: Tone,
    /// Thumb outline colour.
    pub thumb_border: Tone,
    /// Width of the thumb outline.
    pub thumb_border_width: f32,
    /// Shadow cast by the thumb.
    pub thumb_shadow: crate::theme::ShadowStep,
    /// Track thickness.
    pub track: f32,
    /// Thumb dimensions along and across the track, in logical pixels.
    pub thumb: [f32; 2],
    /// The thumb's ring on hover and focus.
    pub thumb_ring: f32,
    /// How far the thumb's hit area reaches past it.
    pub hit_slop: f32,
}

impl Default for SliderParts {
    fn default() -> Self {
        crate::design::VEGA.parts.slider
    }
}

impl SliderParts {
    setters!(const
        thumb_fill: Tone,
        thumb_border: Tone,
        thumb_border_width: f32,
        thumb_shadow: crate::theme::ShadowStep,
        track: f32,
        thumb: [f32; 2],
        thumb_ring: f32,
        hit_slop: f32,
    );
}

/// Track and thumb dimensions for both switch sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SwitchParts {
    /// Shadow cast by the thumb.
    pub thumb_shadow: crate::theme::ShadowStep,
    /// Checked translation in addition to one thumb width.
    pub checked_offset: f32,
    /// Translation of the unchecked thumb.
    pub unchecked_offset: f32,
    /// Track `[width, height]`, default and small.
    pub track: [f32; 2],
    /// Width and height of the small switch track in logical pixels.
    pub track_small: [f32; 2],
    /// Thumb `[width, height]`, default and small.
    pub thumb: [f32; 2],
    /// Dimensions of the small switch thumb in logical pixels.
    pub thumb_small: [f32; 2],
    /// Width of the switch border in logical pixels.
    pub border: f32,
    /// Corner treatment for the switch.
    pub corner: Corner,
}

impl Default for SwitchParts {
    fn default() -> Self {
        crate::design::VEGA.parts.switch
    }
}

impl SwitchParts {
    setters!(const
        thumb_shadow: crate::theme::ShadowStep,
        checked_offset: f32,
        unchecked_offset: f32,
        track: [f32; 2],
        track_small: [f32; 2],
        thumb: [f32; 2],
        thumb_small: [f32; 2],
        border: f32,
        corner: Corner,
    );
}

/// Height of the table header row.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TableParts {
    /// Head row height.
    pub head: f32,
}

impl Default for TableParts {
    fn default() -> Self {
        crate::design::VEGA.parts.table
    }
}

impl TableParts {
    setters!(const
        head: f32,
    );
}

/// Navigation panel defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct NavParts {
    /// Inset around a navigation link.
    pub link_padding: f32,
    /// Space between link contents.
    pub link_gap: f32,
    /// Horizontal and vertical insets of the trigger.
    pub trigger_padding: [f32; 2],
    /// Navigation trigger label.
    pub trigger_text: TextRole,
    /// Radius of the shared viewport.
    pub viewport: Corner,
    /// Space around the content.
    pub padding: f32,
    /// Space at the right edge of the content.
    pub padding_right: f32,
    /// Shadow below a panel.
    pub shadow: crate::theme::ShadowStep,
}

impl Default for NavParts {
    fn default() -> Self {
        crate::design::VEGA.parts.nav
    }
}

impl NavParts {
    setters!(const
        link_padding: f32,
        link_gap: f32,
        trigger_padding: [f32; 2],
        trigger_text: TextRole,
        viewport: Corner,
        padding: f32,
        padding_right: f32,
        shadow: crate::theme::ShadowStep,
    );
}

/// Tab-list height and trigger corners.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TabsParts {
    /// Horizontal and vertical trigger padding.
    pub trigger_padding: [f32; 2],
    /// Horizontal list corner.
    pub list_corner: Corner,
    /// Inset around the triggers.
    pub list_padding: f32,
    /// Shadow under the selected trigger.
    pub active_shadow: crate::theme::ShadowStep,
    /// Height of the tab list in logical pixels.
    pub list_height: f32,
    /// Corner treatment for the trigger surface.
    pub trigger: Corner,
}

impl Default for TabsParts {
    fn default() -> Self {
        crate::design::VEGA.parts.tabs
    }
}

impl TabsParts {
    setters!(const
        trigger_padding: [f32; 2],
        list_corner: Corner,
        list_padding: f32,
        active_shadow: crate::theme::ShadowStep,
        list_height: f32,
        trigger: Corner,
    );
}

/// Corner treatment for both the floating tip and its arrow.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TooltipParts {
    /// Extra horizontal displacement of the arrow on side placements.
    pub side_shift: f32,
    /// Corner treatment for the tooltip.
    pub corner: Corner,
    /// Corner treatment for the arrow surface.
    pub arrow: Corner,
}

impl Default for TooltipParts {
    fn default() -> Self {
        crate::design::VEGA.parts.tooltip
    }
}

impl TooltipParts {
    setters!(const
        side_shift: f32,
        corner: Corner,
        arrow: Corner,
    );
}
