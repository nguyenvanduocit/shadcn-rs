//! Rhea values from the pinned React sheet at `45bbf9ba` and Vue fallbacks at `d1bf1b3`.

use std::time::Duration;

use gui::Color;

use super::{
    AccordionFrame, AccordionParts, AlertParts, Backdrop, BadgeKind, BadgeParts, BySize, CardParts, CheckParts,
    ChoiceCardParts, CloseParts, CodeBlockParts, ColorUse, CommandParts, Corner, Corners, Density, Design, DialogParts,
    DrawerFrame, DrawerParts, Elevation, EmptyParts, Field, FieldKind, FieldTransition, Focus, Footer, HoverCardParts,
    HoverOn, InputGroupParts, KbdParts, Leading, Level, MenuDensity, MenuFrame, MenuParts, MenubarParts, Motion,
    NavParts, OtpParts, OtpSlots, Parts, RadioChecked, SelectPadding, SelectParts, SidebarParts, SliderParts, Spacing,
    SwitchParts, TableParts, TabsParts, TextRole, TextRoles, TextSize, TooltipParts,
};
use crate::theme::ColorRole::{Background, Border, Foreground, Input, Muted, Primary, Secondary};
use crate::theme::RadiusStep::{Lg, Xl, Xl2, Xl3, Xl4};
use crate::theme::{Ink, ShadowStep, StateTones, TextStep, Tone};

const MEDIUM: u16 = 500;
const NORMAL: u16 = 400;

const MODAL_CORNER: Corner = Corner::Capped(Xl4, 24.0);
const SURFACE_RING: Tone = Tone {
    light: Ink::Alpha(Foreground, 0.05),
    dark: Ink::Alpha(Foreground, 0.1),
};
const FIELD_FILL: Tone = Tone::of(Ink::Alpha(Input, 0.5));
const UNCHECKED_FILL: Tone = Tone::of(Ink::Alpha(Input, 0.9));

const fn solid(step: TextStep, weight: u16) -> TextRole {
    TextRole {
        leading: Leading::None,
        ..TextRole::step(step, weight)
    }
}

/// Rhea's compact, rounded preset with filled fields and capped modal corners.
pub const RHEA: Design = Design {
    name: "rhea",
    size: BySize {
        xs: 24.0,
        sm: 28.0,
        default_size: 32.0,
        lg: 36.0,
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
            xs: 10.0,
            sm: 12.0,
            default_size: 12.0,
            lg: 16.0,
        },
        beside_icon: BySize {
            xs: 8.0,
            sm: 8.0,
            default_size: 10.0,
            lg: 12.0,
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
        control: BySize::all(Corner::Step(Xl2)),
        control_in_group: BySize::all(Corner::Step(Xl2)),
        field: Corner::Step(Xl2),
        item: Corner::Step(Xl),
        popup: Corner::Step(Xl2),
        modal: MODAL_CORNER,
        indicator: Corner::Step(Xl2),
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
        legend_label: TextRole::step(TextStep::Sm, MEDIUM),
        item: TextRole::step(TextStep::Sm, NORMAL),
        list_item: TextRole::step(TextStep::Sm, NORMAL),
        body: TextRole::step(TextStep::Sm, NORMAL),
        metadata: TextRole::step(TextStep::Sm, NORMAL),
        description: TextRole::step(TextStep::Sm, NORMAL),
        title: solid(TextStep::Base, MEDIUM),
        title_large: TextRole::step(TextStep::Lg, MEDIUM),
        label: solid(TextStep::Sm, MEDIUM),
        group_label: TextRole::step(TextStep::Xs, NORMAL),
    },
    focus: Focus {
        ring: 3.0,
        ring_alpha: 0.3,
    },
    elevation: Elevation {
        popup: Level {
            ring: SURFACE_RING,
            shadow: ShadowStep::Lg,
        },
        submenu: Level {
            ring: SURFACE_RING,
            shadow: ShadowStep::Lg,
        },
        modal: Level {
            ring: SURFACE_RING,
            shadow: ShadowStep::Xl,
        },
        control: ShadowStep::None,
    },
    field: Field {
        kind: FieldKind::Filled,
        invalid_border: Tone {
            light: Ink::Role(crate::theme::ColorRole::Destructive),
            dark: Ink::Alpha(crate::theme::ColorRole::Destructive, 0.5),
        },
        invalid_ring_at_rest: true,
        fill: FIELD_FILL,
        hover_fill: FIELD_FILL,
        disabled_fill: FIELD_FILL,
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
        duration: Duration::from_millis(200),
        field: FieldTransition::TextAndRing,
    },
    colors: ColorUse {
        outline: StateTones {
            rest: Tone {
                light: Ink::Role(Background),
                dark: Ink::Clear,
            },
            hovered: Tone {
                light: Ink::Role(Muted),
                dark: Ink::Alpha(Input, 0.3),
            },
            expanded: Tone::role(Muted),
            expanded_hovered: Tone::role(Muted),
        },
        default_hover: HoverOn::All,
        secondary_hover: Tone::of(Ink::Mix(Secondary, Foreground, 0.05)),
        backdrop: Backdrop {
            tint: Tone::of(Ink::Fixed(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.3,
            })),
            blur: 8.0,
        },
        unchecked: UNCHECKED_FILL,
        chip: Tone {
            light: Ink::Role(Input),
            dark: Ink::Alpha(Input, 0.6),
        },
    },
    parts: Parts {
        label: super::LabelParts {
            inline: solid(TextStep::Sm, MEDIUM),
        },
        input: super::InputParts { file_button_inset: 4.0 },
        toast: super::ToastParts {
            corner: Corner::Step(Xl2),
        },
        progress: super::ProgressParts { height: 8.0 },
        chart: super::ChartParts {
            tooltip: Corner::Step(Xl),
        },
        calendar: super::CalendarParts {
            cell_size: 32.0,
            padding: 12.0,
            caption_padding: [12.0, 8.0],
            caption_height: 32.0,
        },
        textarea: super::TextareaParts {
            corner: Corner::Step(Xl2),
        },
        sheet: super::SheetParts {
            close_offset: 16.0,
            shadow: ShadowStep::Xl,
        },
        field_layout: super::FieldParts {
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            group_gap: 24.0,
            legend_margin: 12.0,
        },
        button: super::ButtonParts { icon_sm_glyph: 16.0 },
        item: super::ItemParts {
            padding: [16.0, 14.0],
            corner: Corner::Step(Xl2),
            small_padding: 12.0,
            small_gap: 14.0,
            xs: super::ItemSizeParts {
                inset_y: 8.0,
                gap: 8.0,
                content_gap: 2.0,
                description_size: TextStep::Sm,
            },
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            description_leading: Leading::Step,
            image_corner: Corner::Step(Xl),
        },
        message: super::MessageParts {
            caption: TextRole::step(TextStep::Xs, 500),
            gap: 8.0,
            content_gap: 10.0,
        },
        bubble: super::BubbleParts {
            reaction_ring: 3.0,
            corner: Corner::Step(Xl3),
            padding: [12.0, 10.0],
        },
        attachment: super::AttachmentParts {
            corner: Corner::Step(Xl2),
            media_corner: Corner::Step(Lg),
            insets: super::AttachmentInsets {
                default_size: 8.0,
                sm: 6.0,
                xs: 4.0,
            },
        },
        pagination: super::PaginationParts { step_inset: 6.0 },
        accordion: AccordionParts {
            content_bottom: 16.0,
            frame: AccordionFrame::Boxed {
                corner: Corner::Step(Xl2),
                padding: 16.0,
                open: Tone::of(Ink::Alpha(Muted, 0.5)),
            },
        },
        alert: AlertParts {
            row_gap: 2.0,
            kind: super::AlertKind::Bordered,
            paragraph_gap: 16.0,
            padding: [16.0, 12.0],
            icon_gap: 10.0,
            icon_top: 2.0,
            corner: Corner::Step(Xl2),
            title: TextRole::step(TextStep::Sm, MEDIUM),
        },
        badge: BadgeParts {
            corner: Corner::Step(Xl2),
            kind: BadgeKind::Box,
            height: 20.0,
            padding_x: 8.0,
            text: TextRole::step(TextStep::Xs, MEDIUM),
        },
        message_scroller: super::MessageScrollerParts { gap: 32.0 },
        card: CardParts {
            description_leading: None,
            spacing: 20.0,
            elevation: Level {
                ring: SURFACE_RING,
                shadow: ShadowStep::Sm,
            },
            corner: MODAL_CORNER,
            body: Some(TextRole::step(TextStep::Sm, NORMAL)),
            title: TextRole::step(TextStep::Base, MEDIUM),
            header_gap: 6.0,
            footer: Footer::Plain,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone::of(Ink::Alpha(Input, 0.3)),
            corner: Corner::Step(Xl2),
            padding: 16.0,
            checked_border: Tone::role(Border),
        },
        check: CheckParts {
            size: 16.0,
            off: UNCHECKED_FILL,
            radio_gap: 12.0,
            corner: Corner::Px(5.0),
            radio_checked: RadioChecked::Filled { light: 8.0, dark: 10.0 },
        },
        close: CloseParts {
            dialog: 16.0,
            filled: true,
        },
        code_block: CodeBlockParts {
            surface: super::CodeBlockSurface::Ring,
            corner_small: Corner::Step(Xl),
            action_inset: 12.0,
            corner: Corner::Step(Xl2),
            inset: 16.0,
            inset_small: 12.0,
            title_glyph: 16.0,
        },
        combobox: super::ComboboxParts {
            chips_inset: 4.0,
            chip_padding_start: 6.0,
            chip_height: 21.0,
        },
        command: CommandParts {
            separator_margin: [0.0, 4.0],
            item_in_dialog: Corner::Step(Xl2),
            input_height: 32.0,
            corner: Corner::Step(Xl3),
            item_padding: [8.0, 6.0],
            heading_text: TextRole::step(TextStep::Xs, MEDIUM),
            heading_padding: [8.0, 6.0],
            combobox_label_padding: [8.0, 6.0],
            item: Corner::Step(Xl),
        },
        dialog: DialogParts {
            alert_glyph: 32.0,
            alert_media: 64.0,
            max_width: 448.0,
            alert_max_width: 448.0,
            alert_gap: 24.0,
            footer: Footer::Plain,
        },
        drawer: DrawerParts {
            frame: DrawerFrame::Floating {
                inset: 8.0,
                padding: 16.0,
                corner: MODAL_CORNER,
            },
            shadow: ShadowStep::Xl,
            handle: 6.0,
        },
        empty: EmptyParts {
            media_corner: Corner::Step(Xl),
            header_gap: 8.0,
            content_gap: 16.0,
            title: TextRole {
                tracking: super::Tracking::Tight,
                ..TextRole::step(TextStep::Lg, MEDIUM)
            },
            description_top: 0.0,
            corner: Corner::Step(Xl3),
            media: 40.0,
            glyph: 20.0,
        },
        hover_card: HoverCardParts {
            corner: Corner::Step(Xl3),
            width: 288.0,
        },
        input_group: InputGroupParts {
            block_edge: 8.0,
            addon_y: 6.0,
            kbd_corner: Corner::Step(Xl2),
            addon_key: super::AddonKey {
                fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::MutedForeground, 0.1)),
                padding_x: 6.0,
            },
            button_xs_height: 24.0,
            button_xs_corner: Corner::Step(Xl),
            icon_sm_size: 32.0,
            icon_xs_corner: Corner::Step(Xl),
            button_sm: None,
            block_x: 10.0,
            textarea_y: 8.0,
            inline_x: 8.0,
            pull_button: -4.8,
            pull_kbd: -2.4,
            control_beside: 6.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::Step(Lg),
            corner: Corner::Step(Lg),
            height: 20.0,
            padding_x: 4.0,
            text: TextSize::Step(TextStep::Xs),
        },
        menu: MenuParts {
            separator: Tone::of(Ink::Alpha(crate::theme::ColorRole::Border, 0.5)),
            min_width: 128.0,
            frame: MenuFrame::Padded,
        },
        menubar: MenubarParts {
            gap: 0.0,
            padding: 3.0,
            corner: Corner::Step(Xl2),
            height: 32.0,
            trigger_padding: [6.0, 2.0],
            trigger_corner: Corner::Step(Xl2),
        },
        nav: NavParts {
            link_padding: [10.0, 6.0],
            link_gap: 8.0,
            trigger_padding: [10.0, 6.0],
            viewport: Corner::Step(Xl2),
            padding: 6.0,
            padding_right: 6.0,
            shadow: ShadowStep::Lg,
        },
        toggle: super::ToggleParts {
            small_text: TextRole::step(TextStep::Sm, MEDIUM),
            small_glyph: 16.0,
            padding: super::TogglePadding::new(10.0, 10.0, 10.0),
            joined_padding: 8.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Joined,
        },
        popover: super::PopoverParts {
            corner: Corner::Step(Xl3),
        },
        questionnaire: super::QuestionnaireParts {
            corner: Corner::Step(Xl2),
            item_gap: 20.0,
            choices_gap: 12.0,
            choice_gap: 12.0,
            padding: [16.0, 12.0],
            title: TextRole::step(TextStep::Base, 600),
            shortcut_corner: Corner::Full,
            shortcut_size: 20.0,
            action_gap: 8.0,
            rest: Tone::of(Ink::Clear),
            hover: Tone::of(Ink::Alpha(Input, 0.4)),
            checked: Tone::of(Ink::Alpha(Primary, 0.1)),
            checked_border: Tone::of(Ink::Alpha(Primary, 0.4)),
            shortcut_fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::Background, 0.8)),
        },
        select: SelectParts {
            min_width: 144.0,
            small_corner: Corner::Step(Xl2),
            label_y: 4.0,
            item_gap: 8.0,
            trigger_x: SelectPadding::Px(12.0),
            trigger_end: 12.0,
            native_end: 32.0,
            native_icon_end: 10.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, MEDIUM),
            row_padding_x: 12.0,
            menu_button_sm: 28.0,
            menu_button_lg: 48.0,
            content_gap: 8.0,
            menu_gap: 2.0,
            focus_ring: 3.0,
            adornment_top: [4.0, 6.0, 10.0],
            menu_button: 32.0,
            menu_button_corner: Corner::Step(Xl),
        },
        slider: SliderParts {
            track_fill: UNCHECKED_FILL,
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::of(Ink::Clear),
            thumb_border_width: 0.0,
            thumb_shadow: ShadowStep::Md,
            track: 4.0,
            thumb: [16.0, 16.0],
            thumb_rest_ring: Tone::of(Ink::Fixed(Color { a: 0.1, ..Color::BLACK })),
            thumb_ring: 4.0,
            thumb_ring_pressed: false,
            hit_slop: 0.0,
        },
        switch: SwitchParts {
            thumb_small: [12.0, 12.0],
            track_small: [24.0, 16.0],
            off: UNCHECKED_FILL,
            thumb_shadow: ShadowStep::Sm,
            checked_offset: -4.0,
            unchecked_offset: 0.0,
            track: [32.0, 20.0],
            thumb: [16.0, 16.0],
            border: 2.0,
            corner: Corner::Step(Xl2),
        },
        table: TableParts { head: 40.0 },
        tabs: TabsParts {
            trigger_padding: [6.0, 2.0],
            list_corner: Corner::Step(Xl2),
            list_padding: 3.0,
            active_shadow: ShadowStep::None,
            list_height: 32.0,
            trigger: Corner::Step(Xl2),
        },
        trace: super::TraceParts {
            body_leading: Some(Leading::Relaxed),
            gap: 8.0,
            body_top: 8.0,
            body_padding: 16.0,
            icon: 16.0,
            corner: Corner::Step(Lg),
        },
        tooltip: TooltipParts {
            side_shift: 1.5,
            corner: Corner::Step(Xl),
            arrow: Corner::Px(2.0),
        },
    },
};
