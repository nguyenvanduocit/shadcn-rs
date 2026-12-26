//! Sera values from the pinned React sheet at `45bbf9ba` and Vue fallbacks at `d1bf1b3`.

use std::time::Duration;

use gui::Color;

use super::{
    AccordionFrame, AccordionParts, AddonKey, AlertKind, AlertParts, AttachmentInsets, AttachmentParts, Backdrop,
    BadgeKind, BadgeParts, BubbleParts, ButtonParts, BySize, CalendarParts, CardParts, Case, ChartParts, CheckParts,
    ChoiceCardParts, CloseParts, CodeBlockParts, CodeBlockSurface, ColorUse, ComboboxParts, CommandParts, Corner,
    Corners, Density, Design, DialogParts, DrawerFrame, DrawerParts, Elevation, EmptyParts, Field, FieldKind,
    FieldParts, FieldTransition, Focus, Footer, HoverCardParts, HoverOn, InputGroupParts, InputParts, ItemParts,
    ItemSizeParts, KbdParts, LabelParts, Leading, Level, MenuDensity, MenuFrame, MenuParts, MenubarParts, MessageParts,
    MessageScrollerParts, Motion, NavParts, OtpParts, OtpSlots, PaginationParts, Parts, PopoverParts, ProgressParts,
    QuestionnaireParts, RadioChecked, SelectPadding, SelectParts, SheetParts, SidebarParts, SliderParts, Space,
    Spacing, SwitchParts, TableParts, TabsParts, TextRole, TextRoles, TextSize, TextareaParts, ToastParts,
    TogglePadding, ToggleParts, TooltipParts, TraceParts, Tracking,
};
use crate::theme::{ColorRole, Ink, ShadowStep, StateTones, TextStep, Tone};

const BODY: TextRole = TextRole::step(TextStep::Sm, 400);
const CONTROL: TextRole = TextRole::step(TextStep::Xs, 600)
    .case(Case::Upper)
    .tracking(Tracking::Widest);
const TITLE: TextRole = TextRole::step(TextStep::Lg, 600)
    .case(Case::Upper)
    .tracking(Tracking::Wider);
const FRAME_RING: Tone = Tone::of(Ink::Alpha(ColorRole::Foreground, 0.1));

/// Sera’s square preset with underlined fields and uppercase control labels.
pub const SERA: Design = Design {
    name: "sera",
    size: BySize {
        xs: 28.0,
        sm: 36.0,
        default_size: 40.0,
        lg: 44.0,
    },
    spacing: Spacing {
        inset: 12.0,
        control_x: BySize {
            xs: 12.0,
            sm: 16.0,
            default_size: 24.0,
            lg: 32.0,
        },
        beside_icon: BySize {
            xs: 8.0,
            sm: 12.0,
            default_size: 16.0,
            lg: 20.0,
        },
        gap: BySize {
            xs: 4.0,
            sm: 4.0,
            default_size: 6.0,
            lg: 6.0,
        },
        glyph: BySize {
            xs: 12.0,
            sm: 14.0,
            default_size: 14.0,
            lg: 14.0,
        },
    },
    space: Space {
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
    corners: Corners {
        control: BySize::all(Corner::None),
        control_in_group: BySize::all(Corner::None),
        field: Corner::None,
        item: Corner::None,
        popup: Corner::None,
        modal: Corner::None,
        indicator: Corner::None,
    },
    text: TextRoles {
        control: BySize::all(CONTROL),
        field: BODY,
        legend: TextRole::step(TextStep::Xs, 600).case(Case::Upper),
        legend_label: TextRole::step(TextStep::Xs, 600).case(Case::Upper),
        item: BODY,
        list_item: BODY,
        body: BODY,
        metadata: TextRole::step(TextStep::Xs, 400)
            .case(Case::Upper)
            .tracking(Tracking::Wide),
        description: BODY,
        title: TextRole::step(TextStep::Lg, 600)
            .leading(Leading::None)
            .case(Case::Upper)
            .tracking(Tracking::Wider),
        title_large: TITLE,
        label: TextRole::step(TextStep::Xs, 600)
            .leading(Leading::Relaxed)
            .case(Case::Upper)
            .tracking(Tracking::Wide),
        group_label: TextRole::step(TextStep::Xs, 600)
            .case(Case::Upper)
            .tracking(Tracking::Wider),
    },
    focus: Focus {
        ring: 2.0,
        ring_alpha: 0.3,
    },
    elevation: Elevation {
        popup: Level {
            ring: FRAME_RING,
            shadow: ShadowStep::Md,
        },
        submenu: Level {
            ring: FRAME_RING,
            shadow: ShadowStep::Md,
        },
        modal: Level {
            ring: FRAME_RING,
            shadow: ShadowStep::Md,
        },
        control: ShadowStep::None,
    },
    field: Field {
        kind: FieldKind::Underline,
        invalid_border: Tone {
            light: Ink::Role(ColorRole::Destructive),
            dark: Ink::Alpha(ColorRole::Destructive, 0.5),
        },
        invalid_ring_at_rest: false,
        fill: Tone::CLEAR,
        hover_fill: Tone::CLEAR,
        disabled_fill: Tone::CLEAR,
        padding: [0.0, 4.0],
        multiline_padding: [0.0, 12.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 6.0,
            item: [12.0, 8.0],
        },
    },
    motion: Motion {
        duration: Duration::from_millis(150),
        field: FieldTransition::TextAndBorder,
    },
    colors: ColorUse {
        outline: StateTones {
            rest: Tone::CLEAR,
            hovered: Tone {
                light: Ink::Role(ColorRole::Muted),
                dark: Ink::Alpha(ColorRole::Input, 0.3),
            },
            expanded: Tone::role(ColorRole::Muted),
            expanded_hovered: Tone::role(ColorRole::Muted),
        },
        default_hover: HoverOn::All,
        secondary_hover: Tone::of(Ink::Mix(ColorRole::Secondary, ColorRole::Foreground, 0.05)),
        backdrop: Backdrop {
            tint: Tone::of(Ink::Fixed(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.2,
            })),
            blur: 4.0,
        },
        unchecked: Tone::role(ColorRole::Input),
        chip: Tone::role(ColorRole::Muted),
    },
    parts: Parts {
        label: LabelParts {
            inline: TextRole::step(TextStep::Sm, 400).leading(Leading::Relaxed),
        },
        input: InputParts { file_button_inset: 8.0 },
        toast: ToastParts { corner: Corner::None },
        progress: ProgressParts { height: 2.0 },
        chart: ChartParts { tooltip: Corner::None },
        calendar: CalendarParts {
            padding: 12.0,
            cell_size: 32.0,
            caption_padding: [12.0, 8.0],
            caption_height: 32.0,
        },
        textarea: TextareaParts { corner: Corner::None },
        sheet: SheetParts {
            close_offset: 16.0,
            shadow: ShadowStep::Md,
        },
        field_layout: FieldParts {
            title: TextRole::step(TextStep::Xs, 600)
                .leading(Leading::Normal)
                .case(Case::Upper),
            group_gap: 40.0,
            legend_margin: 12.0,
        },
        button: ButtonParts { icon_sm_glyph: 16.0 },
        item: ItemParts {
            padding: [16.0, 14.0],
            corner: Corner::None,
            small_padding: 12.0,
            small_gap: 14.0,
            xs: ItemSizeParts {
                inset_y: 10.0,
                gap: 10.0,
                content_gap: 2.0,
                description_size: TextStep::Sm,
            },
            title: TextRole::step(TextStep::Xs, 600)
                .leading(Leading::Snug)
                .case(Case::Upper),
            description_leading: Leading::Relaxed,
            image_corner: Corner::None,
        },
        message: MessageParts {
            caption: TextRole::step(TextStep::Xs, 500)
                .case(Case::Upper)
                .tracking(Tracking::Wide),
            gap: 8.0,
            content_gap: 10.0,
        },
        bubble: BubbleParts {
            reaction_ring: 3.0,
            corner: Corner::None,
            padding: [16.0, 12.0],
        },
        attachment: AttachmentParts {
            corner: Corner::None,
            media_corner: Corner::None,
            insets: AttachmentInsets {
                default_size: 10.0,
                sm: 8.0,
                xs: 6.0,
            },
        },
        pagination: PaginationParts { step_inset: 8.0 },
        accordion: AccordionParts {
            content_bottom: 16.0,
            frame: AccordionFrame::Divided { trigger_y: 16.0 },
        },
        alert: AlertParts {
            row_gap: 4.0,
            kind: AlertKind::Striped,
            paragraph_gap: 16.0,
            padding: [16.0, 12.0],
            icon_gap: 10.0,
            icon_top: 2.0,
            corner: Corner::None,
            title: TextRole::step(TextStep::Sm, 600),
        },
        badge: BadgeParts {
            corner: Corner::None,
            kind: BadgeKind::Text,
            height: 0.0,
            padding_x: 0.0,
            text: TextRole::step(TextStep::Sm, 600)
                .size(TextSize::Px(10.0))
                .case(Case::Upper)
                .tracking(Tracking::Widest),
        },
        message_scroller: MessageScrollerParts { gap: 32.0 },
        card: CardParts {
            description_leading: Some(Leading::Relaxed),
            spacing: 32.0,
            elevation: Level {
                ring: Tone::of(Ink::Alpha(ColorRole::Foreground, 0.05)),
                shadow: ShadowStep::Sm,
            },
            corner: Corner::None,
            body: Some(BODY),
            title: TITLE,
            header_gap: 6.0,
            footer: Footer::Plain,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(ColorRole::Primary, 0.05),
                dark: Ink::Alpha(ColorRole::Primary, 0.1),
            },
            corner: Corner::None,
            padding: 16.0,
            checked_border: Tone {
                light: Ink::Alpha(ColorRole::Primary, 0.3),
                dark: Ink::Alpha(ColorRole::Primary, 0.2),
            },
        },
        check: CheckParts {
            size: 18.0,
            off: Tone::CLEAR,
            radio_gap: 12.0,
            corner: Corner::None,
            radio_checked: RadioChecked::Dot(8.0),
        },
        close: CloseParts {
            dialog: 20.0,
            filled: true,
        },
        code_block: CodeBlockParts {
            surface: CodeBlockSurface::Border,
            action_inset: 12.0,
            corner_small: Corner::None,
            corner: Corner::None,
            inset: 16.0,
            inset_small: 12.0,
            title_glyph: 16.0,
        },
        combobox: ComboboxParts {
            chip_padding_start: 8.0,
            chip_height: 22.0,
            chips_inset: 0.0,
        },
        command: CommandParts {
            item_in_dialog: Corner::None,
            input_height: 40.0,
            corner: Corner::None,
            item_padding: [12.0, 8.0],
            heading_text: TextRole::step(TextStep::Xs, 600).tracking(Tracking::Wider),
            heading_padding: [12.0, 8.0],
            separator_margin: [-6.0, 6.0],
            combobox_label_padding: [12.0, 8.0],
            item: Corner::None,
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
            frame: DrawerFrame::Edge { corner: Corner::None },
            shadow: ShadowStep::None,
            handle: 6.0,
        },
        empty: EmptyParts {
            media_corner: Corner::None,
            header_gap: 8.0,
            content_gap: 16.0,
            title: TITLE,
            description_top: 2.0,
            corner: Corner::None,
            media: 40.0,
            glyph: 20.0,
        },
        hover_card: HoverCardParts {
            corner: Corner::None,
            width: 288.0,
        },
        input_group: InputGroupParts {
            addon_y: 8.0,
            kbd_corner: Corner::None,
            addon_key: AddonKey {
                fill: Tone::of(Ink::Alpha(ColorRole::MutedForeground, 0.1)),
                padding_x: 6.0,
            },
            button_xs_height: 24.0,
            button_xs_corner: Corner::None,
            button_sm: None,
            icon_sm_size: 32.0,
            icon_xs_corner: Corner::None,
            block_x: 0.0,
            block_edge: 14.0,
            textarea_y: 10.0,
            inline_x: 0.0,
            pull_button: 0.0,
            pull_kbd: 0.0,
            control_beside: 8.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::None,
            corner: Corner::None,
            height: 22.0,
            padding_x: 6.0,
            text: TextSize::Step(TextStep::Xs),
        },
        menu: MenuParts {
            separator: Tone::of(Ink::Alpha(ColorRole::Border, 0.5)),
            min_width: 192.0,
            frame: MenuFrame::Padded,
        },
        menubar: MenubarParts {
            gap: 0.0,
            padding: 4.0,
            corner: Corner::None,
            trigger_padding: [8.0, 3.0],
            trigger_corner: Corner::None,
            height: 40.0,
        },
        nav: NavParts {
            link_padding: [12.0, 12.0],
            link_gap: 6.0,
            trigger_padding: [18.0, 10.0],
            viewport: Corner::None,
            padding: 10.0,
            padding_right: 12.0,
            shadow: ShadowStep::Md,
        },
        toggle: ToggleParts {
            small_text: CONTROL,
            padding: TogglePadding {
                sm: 16.0,
                default_size: 24.0,
                lg: 32.0,
            },
            joined_padding: 24.0,
            small_glyph: 16.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Separate { gap: 4.0 },
        },
        popover: PopoverParts { corner: Corner::None },
        questionnaire: QuestionnaireParts {
            corner: Corner::None,
            item_gap: 20.0,
            choices_gap: 12.0,
            choice_gap: 12.0,
            padding: [16.0, 16.0],
            title: TextRole::step(TextStep::Xs, 600)
                .case(Case::Upper)
                .tracking(Tracking::Wide),
            shortcut_corner: Corner::None,
            shortcut_size: 20.0,
            action_gap: 8.0,
            rest: Tone::CLEAR,
            hover: Tone::of(Ink::Alpha(ColorRole::Muted, 0.5)),
            checked: Tone {
                light: Ink::Alpha(ColorRole::Primary, 0.05),
                dark: Ink::Alpha(ColorRole::Primary, 0.1),
            },
            checked_border: Tone {
                light: Ink::Alpha(ColorRole::Primary, 0.3),
                dark: Ink::Alpha(ColorRole::Primary, 0.2),
            },
            shortcut_fill: Tone::role(ColorRole::Background),
        },
        select: SelectParts {
            min_width: 144.0,
            small_corner: Corner::None,
            label_y: 8.0,
            item_gap: 10.0,
            trigger_x: SelectPadding::AsField,
            trigger_end: 0.0,
            native_end: 32.0,
            native_icon_end: 0.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, 600)
                .case(Case::Upper)
                .tracking(Tracking::Wider),
            row_padding_x: 12.0,
            menu_button_sm: 32.0,
            menu_button_lg: 56.0,
            content_gap: 8.0,
            menu_gap: 2.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 8.0, 10.0],
            menu_button: 36.0,
            menu_button_corner: Corner::None,
        },
        slider: SliderParts {
            track_fill: Tone::of(Ink::Alpha(ColorRole::Input, 0.5)),
            thumb_fill: Tone::role(ColorRole::Primary),
            thumb_border: Tone::CLEAR,
            thumb_border_width: 0.0,
            thumb_shadow: ShadowStep::None,
            track: 2.0,
            thumb: [12.0, 12.0],
            thumb_rest_ring: Tone::CLEAR,
            thumb_ring: 2.0,
            thumb_ring_pressed: false,
            hit_slop: 0.0,
        },
        switch: SwitchParts {
            thumb_small: [10.0, 10.0],
            track_small: [25.0, 14.0],
            off: Tone::role(ColorRole::Input),
            thumb_shadow: ShadowStep::None,
            checked_offset: 2.0,
            unchecked_offset: 1.0,
            track: [33.0, 18.0],
            thumb: [14.0, 14.0],
            border: 1.0,
            corner: Corner::None,
        },
        table: TableParts { head: 48.0 },
        tabs: TabsParts {
            trigger_padding: [16.0, 6.0],
            list_corner: Corner::None,
            list_padding: 4.0,
            active_shadow: ShadowStep::None,
            list_height: 40.0,
            trigger: Corner::None,
        },
        trace: TraceParts {
            body_leading: Some(Leading::Relaxed),
            gap: 12.0,
            body_top: 12.0,
            body_padding: 16.0,
            icon: 16.0,
            corner: Corner::None,
        },
        tooltip: TooltipParts {
            side_shift: 0.0,
            corner: Corner::None,
            arrow: Corner::None,
        },
    },
};
