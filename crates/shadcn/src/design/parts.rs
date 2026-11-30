//! What roles do not explain: one struct per component, as Material 3's component tokens. Each holds only values
//! that differ between styles (research §3.8.2, §3.8.9, §3.8.10). A component's port adds the fields it needs, to
//! every style at once.

use super::{Corner, TextRole, TextSize};
use crate::theme::Tone;

/// Per-component values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub accordion: AccordionParts,
    pub alert: AlertParts,
    pub attachment: Corner,
    pub badge: BadgeParts,
    pub bubble: Corner,
    /// Calendar padding.
    pub calendar: f32,
    pub card: CardParts,
    /// A label that is a card around a field (`cn-field-label` holding a `field`).
    pub choice_card: ChoiceCardParts,
    pub chart_tooltip: Corner,
    /// Checkbox and radio.
    pub check: CheckParts,
    /// The close button of dialog and sheet.
    pub close: CloseParts,
    pub code_block: CodeBlockParts,
    pub command: CommandParts,
    pub dialog: DialogParts,
    pub drawer: DrawerParts,
    pub empty: EmptyParts,
    /// Between a field content's title and description (`cn-field-content`'s `gap-*`).
    pub field_content: f32,
    pub hover_card: OverlayParts,
    pub input_group: InputGroupParts,
    /// The `Item` component.
    pub item: Corner,
    pub kbd: KbdParts,
    pub menu: MenuParts,
    pub menubar: MenubarParts,
    pub otp: OtpParts,
    pub popover: OverlayParts,
    /// Progress height.
    pub progress: f32,
    /// A questionnaire choice.
    pub questionnaire: Corner,
    pub select: SelectParts,
    pub sidebar: SidebarParts,
    pub slider: SliderParts,
    pub switch: SwitchParts,
    pub table: TableParts,
    pub tabs: TabsParts,
    pub toast: Corner,
    pub tooltip: TooltipParts,
}

/// How an accordion is framed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AccordionFrame {
    /// A list with dividers; the trigger's vertical padding.
    Divided { trigger_y: f32 },
    /// A bordered box: its corner, the trigger's padding, the open item's fill.
    Boxed { corner: Corner, padding: f32, open: Tone },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccordionParts {
    pub frame: AccordionFrame,
}

/// How an alert is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlertKind {
    /// A bordered box.
    Plain,
    /// Square, with an accent bar of this width on its start edge (sera).
    AccentBar { width: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertParts {
    pub corner: Corner,
    pub kind: AlertKind,
    pub title: TextRole,
}

/// How a badge is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeKind {
    /// A filled, bordered chip.
    Box,
    /// Text only: no border, padding, fill or height (sera).
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeParts {
    pub corner: Corner,
    pub kind: BadgeKind,
    pub height: f32,
    pub padding_x: f32,
    pub text: TextRole,
}

/// A footer of a card or dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Footer {
    Plain,
    /// A bar reaching the edges: a top border and a muted fill (nova).
    Bar,
    /// A top border (lyra's card).
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardParts {
    pub corner: Corner,
    /// The text the card sets for what it holds (`cn-card`'s `text-sm`), or none: it inherits.
    pub body: Option<TextRole>,
    pub title: TextRole,
    /// Between the header's title and description (`cn-card-header`'s `gap-*`).
    pub header_gap: f32,
    pub footer: Footer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceCardParts {
    /// Around the field inside (`*:data-[slot=field]:p-*`).
    pub padding: f32,
    /// The border while its choice is checked (`has-data-checked:border-*`).
    pub checked_border: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckParts {
    pub size: f32,
    /// The checkbox's corner (a radio is round in every style).
    pub corner: Corner,
    /// Unchecked boxes are filled, not outlined.
    pub filled: bool,
    /// A checked radio's look.
    pub radio_checked: RadioChecked,
}

/// How a checked radio shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadioChecked {
    /// The ring stays; a `primary` dot of this diameter sits inside (lucide's circle at `size-2`).
    Dot(f32),
    /// The whole radio fills with `primary` and a `primary-foreground` dot of this diameter sits inside
    /// (`data-checked:bg-primary`, the indicator icon `bg-primary-foreground size-2`).
    Filled(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloseParts {
    /// Offset from the dialog's top and end edges.
    pub dialog: f32,
    /// Offset from the sheet's top and end edges.
    pub sheet: f32,
    /// Filled with `secondary`.
    pub filled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommandParts {
    pub item: Corner,
    pub item_in_dialog: Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogParts {
    pub footer: Footer,
    /// The alert dialog's media box and its glyph.
    pub alert_media: f32,
    pub alert_glyph: f32,
}

/// How a drawer sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawerFrame {
    /// On the edge: a border and corners on its inner side.
    Edge { corner: Corner },
    /// Floating: a panel inset from the edge, with its own corner and padding.
    Floating { inset: f32, corner: Corner, padding: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerParts {
    pub frame: DrawerFrame,
    /// The handle's height.
    pub handle: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmptyParts {
    pub corner: Corner,
    /// The icon media box and its glyph.
    pub media: f32,
    pub glyph: f32,
}

/// A floating surface's own corner and width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayParts {
    pub corner: Corner,
    pub width: f32,
}

/// A control's box at one size: height, inline padding, gap and corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlBox {
    pub height: f32,
    pub padding_x: f32,
    pub gap: f32,
    pub corner: Corner,
}

/// Input group: its addon button by size (`cn-input-group-button-size-*` over the button's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputGroupParts {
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
    pub pull_kbd: f32,
    /// A one-line control's padding on the side of an inline addon (`[&>input]:pl-1.5`).
    pub control_beside: f32,
}

/// Code block: its corner, and the inset of its header, code and footer from its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeBlockParts {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KbdParts {
    pub corner: Corner,
    pub height: f32,
    pub padding_x: f32,
    pub text: TextSize,
}

/// How menu content holds its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuFrame {
    /// With padding around the items.
    Padded,
    /// Items flush with the edges; separators without vertical margin (lyra).
    Flush,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuParts {
    pub frame: MenuFrame,
    pub min_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenubarParts {
    pub height: f32,
}

/// How OTP slots sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OtpSlots {
    /// Joined, sharing borders.
    Joined,
    /// Apart, with a gap.
    Separate { gap: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OtpParts {
    pub slots: OtpSlots,
    /// The separator's icon (`cn-input-otp-separator`'s svg `size-*`; lucide's own 24 when it has none).
    pub separator_glyph: f32,
}

/// The select trigger's horizontal padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectPadding {
    /// A field's.
    AsField,
    Px(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectParts {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarParts {
    /// The theme radius inside the sidebar's header and content, as a factor (1.4 is `--radius-xl`; 0 squares it).
    pub radius_scale: f32,
    pub menu_button: f32,
    pub menu_button_corner: Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderParts {
    /// Track thickness.
    pub track: f32,
    /// Thumb `[width, height]`.
    pub thumb: [f32; 2],
    /// The thumb's ring on hover and focus.
    pub thumb_ring: f32,
    /// How far the thumb's hit area reaches past it.
    pub hit_slop: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchParts {
    /// Track `[width, height]`, default and small.
    pub track: [f32; 2],
    pub track_small: [f32; 2],
    /// Thumb `[width, height]`, default and small.
    pub thumb: [f32; 2],
    pub thumb_small: [f32; 2],
    pub border: f32,
    pub corner: Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableParts {
    /// Head row height.
    pub head: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsParts {
    pub list_height: f32,
    pub trigger: Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipParts {
    pub corner: Corner,
    pub arrow: Corner,
}
