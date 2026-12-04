//! Vega, the default style: shadcn-vue's `registry/styles/style-vega.css` (pin `d1bf1b3`), read once, its values
//! written here by meaning (research §3.8). Its verdict judges them.

use std::time::Duration;

use gui::Color;

use super::{
    AccordionFrame, AccordionParts, AlertParts, Backdrop, BadgeKind, BadgeParts, BySize, CardParts, CheckParts,
    ChoiceCardParts, CloseParts, CodeBlockParts, ColorUse, CommandParts, ControlBox, Corner, Corners, Density, Design,
    DialogParts, DrawerFrame, DrawerParts, Elevation, EmptyParts, Field, FieldKind, FieldTransition, Focus, Footer,
    HoverCardParts, HoverOn, InputGroupParts, KbdParts, Leading, Level, MenuDensity, MenuFrame, MenuParts,
    MenubarParts, Motion, NavParts, OtpParts, OtpSlots, Parts, RadioChecked, SelectPadding, SelectParts, SidebarParts,
    SliderParts, Spacing, SwitchParts, TableParts, TabsParts, TextRole, TextRoles, TextSize, TooltipParts,
};
use crate::theme::ColorRole::{Foreground, Input, Muted, Primary, Secondary};
use crate::theme::RadiusStep::{Lg, Md, Sm, Xl, Xl2, Xl4};
use crate::theme::{Ink, ShadowStep, StateTones, TextStep, Tone};

const MEDIUM: u16 = 500;
const NORMAL: u16 = 400;

/// `ring-foreground/10`.
const RING_10: Tone = Tone::of(Ink::Alpha(Foreground, 0.1));

const fn solid(step: TextStep, weight: u16) -> TextRole {
    TextRole {
        leading: Leading::None,
        ..TextRole::step(step, weight)
    }
}

/// Vega.
pub const VEGA: Design = Design {
    name: "vega",
    size: BySize {
        xs: 24.0,
        sm: 32.0,
        default_size: 36.0,
        lg: 40.0,
    },
    space: super::Space {
        s0_5: 2.0,
        s1: 4.0,
        s1_5: 6.0,
        s2: 8.0,
        s2_5: 10.0,
        s3: 12.0,
        s4: 16.0,
        s5: 20.0,
        s6: 24.0,
        s7: 28.0,
        s12: 48.0,
    },
    spacing: Spacing {
        inset: 8.0,
        control_x: BySize {
            xs: 8.0,
            sm: 10.0,
            default_size: 10.0,
            lg: 10.0,
        },
        beside_icon: BySize {
            xs: 6.0,
            sm: 6.0,
            default_size: 8.0,
            lg: 8.0,
        },
        gap: BySize {
            xs: 4.0,
            sm: 4.0,
            default_size: 6.0,
            lg: 6.0,
        },
        glyph: BySize {
            xs: 12.0,
            sm: 16.0,
            default_size: 16.0,
            lg: 16.0,
        },
    },
    corners: Corners {
        control: BySize {
            xs: Corner::Capped(Md, 8.0),
            sm: Corner::Capped(Md, 10.0),
            default_size: Corner::Step(Md),
            lg: Corner::Step(Md),
        },
        control_in_group: BySize::all(Corner::Step(Md)),
        field: Corner::Step(Md),
        item: Corner::Step(Sm),
        popup: Corner::Step(Md),
        modal: Corner::Step(Xl),
        indicator: Corner::Full,
    },
    text: TextRoles {
        control: BySize {
            xs: TextRole::step(TextStep::Xs, MEDIUM),
            sm: TextRole::step(TextStep::Sm, MEDIUM),
            default_size: TextRole::step(TextStep::Sm, MEDIUM),
            lg: TextRole::step(TextStep::Sm, MEDIUM),
        },
        field: TextRole::step(TextStep::Sm, NORMAL),
        legend: TextRole::step(TextStep::Base, MEDIUM),
        item: TextRole::step(TextStep::Sm, NORMAL),
        list_item: TextRole::step(TextStep::Sm, NORMAL),
        body: TextRole::step(TextStep::Sm, NORMAL),
        description: TextRole::step(TextStep::Sm, NORMAL),
        // `cn-dialog-title`: `leading-none font-medium`, at the content's `text-sm`.
        title: solid(TextStep::Sm, MEDIUM),
        title_large: TextRole::step(TextStep::Lg, MEDIUM),
        // `cn-label`: `text-sm leading-none font-medium`.
        label: solid(TextStep::Sm, MEDIUM),
        group_label: TextRole::step(TextStep::Xs, MEDIUM),
    },
    focus: Focus {
        ring: 3.0,
        ring_alpha: 0.5,
    },
    elevation: Elevation {
        popup: Level {
            ring: RING_10,
            shadow: ShadowStep::Md,
        },
        submenu: Level {
            ring: RING_10,
            shadow: ShadowStep::Lg,
        },
        modal: Level {
            ring: RING_10,
            shadow: ShadowStep::None,
        },
        control: ShadowStep::Xs,
    },
    field: Field {
        kind: FieldKind::Outline,
        invalid_border: Tone::role(crate::theme::ColorRole::Destructive),
        invalid_ring_at_rest: false,
        fill: Tone {
            light: Ink::Clear,
            dark: Ink::Alpha(Input, 0.3),
        },
        hover_fill: Tone {
            light: Ink::Clear,
            dark: Ink::Alpha(Input, 0.5),
        },
        disabled_fill: Tone {
            light: Ink::Clear,
            dark: Ink::Alpha(Input, 0.3),
        },
        padding: [10.0, 4.0],
        multiline_padding: [10.0, 8.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 4.0,
            item: [8.0, 6.0],
        },
    },
    motion: Motion {
        duration: Duration::from_millis(150),
        field: FieldTransition::TextAndRing,
    },
    colors: ColorUse {
        // `bg-background hover:bg-muted dark:bg-input/30 dark:hover:bg-input/50 aria-expanded:bg-muted`.
        outline: StateTones {
            rest: Tone {
                light: Ink::Role(crate::theme::ColorRole::Background),
                dark: Ink::Alpha(Input, 0.3),
            },
            hovered: Tone {
                light: Ink::Role(Muted),
                dark: Ink::Alpha(Input, 0.5),
            },
            expanded: Tone::role(Muted),
            expanded_hovered: Tone {
                light: Ink::Role(Muted),
                dark: Ink::Alpha(Input, 0.5),
            },
        },
        default_hover: HoverOn::All,
        secondary_hover: Tone::of(Ink::Mix(Secondary, Foreground, 0.05)),
        // `bg-black/10 supports-backdrop-filter:backdrop-blur-xs`.
        backdrop: Backdrop {
            tint: Tone::of(Ink::Fixed(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.1,
            })),
            blur: 4.0,
        },
        unchecked: Tone::role(Input),
        chip: Tone::role(Muted),
    },
    parts: Parts {
        label: super::LabelParts {
            inline: solid(TextStep::Sm, MEDIUM),
        },
        input: super::InputParts { file_button_inset: 4.0 },
        toast: super::ToastParts {
            corner: Corner::Step(Xl2),
        },
        progress: super::ProgressParts { height: 6.0 },
        chart: super::ChartParts {
            tooltip: Corner::Step(Lg),
        },
        calendar: super::CalendarParts {
            padding: 12.0,
            caption_padding: [8.0, 4.0],
            caption_height: 32.0,
        },
        textarea: super::TextareaParts {
            corner: Corner::Step(Md),
        },
        sheet: super::SheetParts {
            close_offset: 16.0,
            shadow: ShadowStep::Lg,
        },
        field_layout: super::FieldParts {
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            group_gap: 28.0,
            legend_margin: 12.0,
        },
        number_field: super::NumberFieldParts { shadow: ShadowStep::Xs },
        button: super::ButtonParts { icon_sm_glyph: 16.0 },
        item: super::ItemParts {
            padding: [16.0, 14.0],
            corner: Corner::Step(Md),
            small_padding: 10.0,
            small_gap: 10.0,
            xs: super::ItemSizeParts {
                inset_y: 8.0,
                gap: 8.0,
                content_gap: 0.0,
                description_size: TextStep::Xs,
            },
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            description_leading: Leading::Normal,
            image_corner: Corner::Step(Sm),
        },
        message: super::MessageParts {
            caption: TextRole::step(TextStep::Xs, 500),
            gap: 8.0,
            content_gap: 10.0,
        },
        bubble: super::BubbleParts {
            reaction_ring: 3.0,
            corner: Corner::Step(Xl),
            padding: [12.0, 8.0],
        },
        attachment: super::AttachmentParts {
            corner: Corner::Step(Xl),
            media_corner: Corner::Step(Lg),
            insets: super::AttachmentInsets {
                default_size: 8.0,
                sm: 6.0,
                xs: 4.0,
            },
        },
        pagination: super::PaginationParts { step_inset: 8.0 },
        accordion: AccordionParts {
            content_bottom: 16.0,
            frame: AccordionFrame::Divided { trigger_y: 16.0 },
        },
        alert: AlertParts {
            paragraph_gap: 16.0,
            padding: [16.0, 12.0],
            icon_gap: 10.0,
            icon_top: 2.0,
            corner: Corner::Step(Lg),
            title: TextRole::step(TextStep::Sm, MEDIUM),
        },
        badge: BadgeParts {
            corner: Corner::Step(Xl4),
            kind: BadgeKind::Box,
            height: 20.0,
            padding_x: 8.0,
            text: TextRole::step(TextStep::Xs, MEDIUM),
        },
        message_scroller: super::MessageScrollerParts { gap: 32.0 },
        card: CardParts {
            spacing: 24.0,
            elevation: Level {
                ring: RING_10,
                shadow: ShadowStep::Xs,
            },
            corner: Corner::Step(Xl),
            // `cn-card`: `text-sm`.
            body: Some(TextRole::step(TextStep::Sm, NORMAL)),
            // `cn-card-title`: `text-base leading-normal font-medium`.
            title: TextRole {
                leading: Leading::Normal,
                ..TextRole::step(TextStep::Base, MEDIUM)
            },
            // `cn-card-header`: `gap-1`.
            header_gap: 4.0,
            footer: Footer::Plain,
        },
        // `cn-field-label`: `*:data-[slot=field]:p-3`, `has-data-checked:border-primary/30
        // dark:has-data-checked:border-primary/20`.
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(Primary, 0.05),
                dark: Ink::Alpha(Primary, 0.1),
            },
            corner: Corner::Step(Md),
            padding: 12.0,
            checked_border: Tone {
                light: Ink::Alpha(Primary, 0.3),
                dark: Ink::Alpha(Primary, 0.2),
            },
        },
        check: CheckParts {
            off: Tone {
                light: Ink::Clear,
                dark: Ink::Alpha(Input, 0.3),
            },
            radio_gap: 12.0,
            corner: Corner::Px(4.0),
            // `cn-radio-group-item`: `data-checked:bg-primary`; its indicator icon `size-2`.
            radio_checked: RadioChecked::Filled(8.0),
        },
        close: CloseParts {
            dialog: 16.0,
            filled: false,
        },
        // `cn-code-block-content`: `px-4 py-4`, `size=sm`: `px-3 py-3`.
        code_block: CodeBlockParts {
            corner_small: Corner::Step(Lg),
            action_inset: 12.0,
            action_inset_small: 8.0,
            corner: Corner::Step(Lg),
            inset: 16.0,
            inset_small: 12.0,
            // `cn-code-block-title`: svg `size-4`, `size=sm`: `size-3.5`.
            title_glyph: 16.0,
            title_glyph_small: 14.0,
        },
        combobox: super::ComboboxParts {
            chips_inset: 6.0,
            chip_padding_start: 6.0,
            chip_height: 22.0,
        },
        command: CommandParts {
            separator_margin: [-4.0, 0.0],
            item_in_dialog: Corner::Step(Lg),
            input_height: 32.0,
            corner: Corner::Step(Xl),
            input_start: 8.0,
            item_padding: [8.0, 6.0],
            heading_text: TextRole::step(TextStep::Xs, MEDIUM),
            heading_padding: [8.0, 6.0],
            combobox_label_padding: [8.0, 6.0],
            item: Corner::Step(Sm),
        },
        dialog: DialogParts {
            alert_glyph: 32.0,
            alert_media: 64.0,
            max_width: 448.0,
            alert_max_width: 512.0,
            alert_gap: 24.0,
            footer: Footer::Plain,
        },
        drawer: DrawerParts {
            frame: DrawerFrame::Edge {
                corner: Corner::Step(Xl),
            },
            shadow: ShadowStep::None,
            handle: 6.0,
        },
        empty: EmptyParts {
            media_corner: Corner::Step(Lg),
            header_gap: 8.0,
            content_gap: 16.0,
            title: TextRole {
                tracking: super::Tracking::Tight,
                ..TextRole::step(TextStep::Lg, MEDIUM)
            },
            description_top: 0.0,
            corner: Corner::Step(Lg),
            media: 40.0,
            glyph: 24.0,
        },
        // `cn-field-content`: `gap-1`.
        hover_card: HoverCardParts {
            corner: Corner::Step(Lg),
            width: 256.0,
        },
        // `cn-input-group-button-size-xs`: `h-6 gap-1 rounded-[calc(var(--radius)-5px)] px-1.5`. Vega writes no
        // `size-sm`: the button's own default size, at `cn-input-group-button`'s `gap-2`.
        input_group: InputGroupParts {
            block_edge: 8.0,
            addon_y: 6.0,
            kbd_corner: Corner::Plus(Lg, -5.0),
            addon_key: super::AddonKey {
                fill: Tone::role(Muted),
                padding_x: 4.0,
            },
            button_xs: ControlBox {
                height: 24.0,
                padding_x: 6.0,
                corner: Corner::Plus(Lg, -5.0),
            },
            icon_sm_size: 32.0,
            icon_xs_corner: Corner::Plus(Lg, -5.0),
            button_sm: None,
            // `cn-input-group-addon-align-block-end`: `px-2.5 pb-2 [.border-t]:pt-2` (block-start alike).
            block_x: 10.0,
            // `cn-input-group-textarea`: `py-2`.
            textarea_y: 8.0,
            // `cn-input-group-addon-align-inline-start`: `pl-2 has-[>button]:-ml-1 has-[>kbd]:ml-[-0.15rem]`;
            // `cn-input-group`: `has-[>[data-align=inline-start]]:[&>input]:pl-1.5`.
            inline_x: 8.0,
            pull_button: -4.0,
            pull_kbd: -2.4,
            control_beside: 6.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::Step(Sm),
            corner: Corner::Step(Sm),
            height: 20.0,
            padding_x: 4.0,
            text: TextSize::Step(TextStep::Xs),
        },
        menu: MenuParts {
            separator: Tone::role(crate::theme::ColorRole::Border),
            min_width: 128.0,
            frame: MenuFrame::Padded,
        },
        menubar: MenubarParts {
            gap: 4.0,
            padding: 4.0,
            corner: Corner::Step(Md),
            height: 36.0,
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            trigger_padding: [8.0, 4.0],
            trigger_corner: Corner::Step(Sm),
        },
        nav: NavParts {
            link_padding: [8.0; 2],
            link_gap: 6.0,
            trigger_padding: [16.0, 8.0],
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            viewport: Corner::Step(Lg),
            padding: 8.0,
            padding_right: 10.0,
            shadow: ShadowStep::Sm,
        },
        toggle: super::ToggleParts {
            small_text: TextRole::step(TextStep::Sm, MEDIUM),
            small_glyph: 16.0,
            padding: super::TogglePadding::new(10.0, 10.0, 10.0),
            joined_padding: 8.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Joined,
            // `cn-input-otp-separator`: `[&_svg:not([class*=size-])]:size-4`.
            separator_glyph: 16.0,
        },
        popover: super::PopoverParts {
            corner: Corner::Step(Md),
        },
        questionnaire: super::QuestionnaireParts {
            corner: Corner::Step(Md),
            item_gap: 20.0,
            choices_gap: 12.0,
            choice_gap: 12.0,
            padding: [16.0, 14.0],
            title: TextRole::step(TextStep::Base, 600),
            shortcut_corner: Corner::Step(Md),
            shortcut_size: 20.0,
            action_gap: 8.0,
            shadow: ShadowStep::Xs,
            rest: Tone {
                light: Ink::Clear,
                dark: Ink::Alpha(Input, 0.2),
            },
            hover: Tone::of(Ink::Alpha(Muted, 0.5)),
            checked: Tone::role(Muted),
            checked_border: Tone::of(Ink::Alpha(Primary, 0.4)),
            shortcut_fill: Tone::role(crate::theme::ColorRole::Background),
        },
        select: SelectParts {
            min_width: 144.0,
            small_corner: Corner::Step(Md),
            label_y: 6.0,
            item_gap: 8.0,
            trigger_x: SelectPadding::AsField,
            // `cn-select-trigger`: `pl-2.5 pr-2`; `cn-native-select`: `pr-8`, its icon `right-2.5`.
            trigger_end: 8.0,
            native_end: 32.0,
            native_icon_end: 10.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, MEDIUM),
            row_padding_x: 8.0,
            menu_button_sm: 28.0,
            menu_button_lg: 48.0,
            content_gap: 8.0,
            menu_gap: 4.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 6.0, 10.0],
            menu_button: 32.0,
            menu_button_corner: Corner::Step(Md),
        },
        slider: SliderParts {
            track_fill: Tone::role(Muted),
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::role(Primary),
            thumb_border_width: 1.0,
            thumb_shadow: ShadowStep::Sm,
            track: 6.0,
            thumb: [16.0, 16.0],
            thumb_ring: 4.0,
            hit_slop: 0.0,
        },
        switch: SwitchParts {
            thumb_small: [12.0, 12.0],
            track_small: [24.0, 14.0],
            off: Tone {
                light: Ink::Role(Input),
                dark: Ink::Alpha(Input, 0.8),
            },
            thumb_shadow: ShadowStep::None,
            checked_offset: -2.0,
            unchecked_offset: 0.0,
            track: [32.0, 18.4],
            thumb: [16.0, 16.0],
            border: 1.0,
            corner: Corner::Full,
        },
        table: TableParts { head: 40.0 },
        tabs: TabsParts {
            trigger_padding: [8.0, 4.0],
            list_corner: Corner::Step(Lg),
            list_padding: 3.0,
            active_shadow: ShadowStep::Sm,
            list_height: 36.0,
            trigger: Corner::Step(Md),
        },
        trace: super::TraceParts {
            body_leading: Some(Leading::Relaxed),
            gap: 8.0,
            body_top: 8.0,
            body_padding: 16.0,
            icon: 16.0,
            corner: Corner::Step(Md),
        },
        tooltip: TooltipParts {
            side_shift: 0.0,
            corner: Corner::Step(Md),
            arrow: Corner::Px(2.0),
        },
    },
};
