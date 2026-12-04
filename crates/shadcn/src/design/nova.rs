//! Nova, from shadcn's React `style-nova.css` at `45bbf9ba` and Vue fallbacks at `d1bf1b3`.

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

/// Nova.
pub const NOVA: Design = Design {
    name: "nova",
    size: BySize {
        xs: 24.0,
        sm: 28.0,
        default_size: 32.0,
        lg: 36.0,
    },
    space: super::Space {
        s0_5: 1.0,
        s1: 2.0,
        s1_5: 4.0,
        s2: 6.0,
        s2_5: 6.0,
        s3: 8.0,
        s4: 10.0,
        s5: 16.0,
        s6: 16.0,
        s7: 20.0,
        s12: 24.0,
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
            sm: 14.0,
            default_size: 16.0,
            lg: 16.0,
        },
    },
    corners: Corners {
        control: BySize {
            xs: Corner::Capped(Md, 10.0),
            sm: Corner::Capped(Md, 12.0),
            default_size: Corner::Step(Lg),
            lg: Corner::Step(Lg),
        },
        control_in_group: BySize::all(Corner::Step(Lg)),
        field: Corner::Step(Lg),
        item: Corner::Step(Md),
        popup: Corner::Step(Lg),
        modal: Corner::Step(Xl),
        indicator: Corner::Full,
    },
    text: TextRoles {
        control: BySize {
            xs: TextRole::step(TextStep::Xs, MEDIUM),
            sm: TextRole {
                size: TextSize::Px(12.8),
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            default_size: TextRole::step(TextStep::Sm, MEDIUM),
            lg: TextRole::step(TextStep::Sm, MEDIUM),
        },
        field: TextRole::step(TextStep::Sm, NORMAL),
        legend: TextRole::step(TextStep::Base, MEDIUM),
        item: TextRole::step(TextStep::Sm, NORMAL),
        list_item: TextRole::step(TextStep::Sm, NORMAL),
        body: TextRole::step(TextStep::Sm, NORMAL),
        description: TextRole::step(TextStep::Sm, NORMAL),
        title: solid(TextStep::Base, MEDIUM),
        title_large: TextRole::step(TextStep::Base, MEDIUM),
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
        control: ShadowStep::None,
    },
    field: Field {
        kind: FieldKind::Outline,
        invalid_border: Tone {
            light: Ink::Role(crate::theme::ColorRole::Destructive),
            dark: Ink::Alpha(crate::theme::ColorRole::Destructive, 0.5),
        },
        invalid_ring_at_rest: true,
        fill: Tone {
            light: Ink::Clear,
            dark: Ink::Alpha(Input, 0.3),
        },
        hover_fill: Tone {
            light: Ink::Clear,
            dark: Ink::Alpha(Input, 0.5),
        },
        disabled_fill: Tone {
            light: Ink::Alpha(Input, 0.5),
            dark: Ink::Alpha(Input, 0.8),
        },
        padding: [10.0, 4.0],
        multiline_padding: [10.0, 8.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 4.0,
            item: [6.0, 4.0],
        },
    },
    motion: Motion {
        duration: Duration::from_millis(150),
        field: FieldTransition::AllColors,
    },
    colors: ColorUse {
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
        progress: super::ProgressParts { height: 4.0 },
        chart: super::ChartParts {
            tooltip: Corner::Step(Lg),
        },
        calendar: super::CalendarParts {
            padding: 8.0,
            caption_padding: [6.0, 4.0],
            caption_height: 24.0,
        },
        textarea: super::TextareaParts {
            corner: Corner::Step(Lg),
        },
        sheet: super::SheetParts {
            close_offset: 12.0,
            shadow: ShadowStep::Lg,
        },
        field_layout: super::FieldParts {
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            group_gap: 20.0,
            legend_margin: 6.0,
        },
        number_field: super::NumberFieldParts {
            shadow: ShadowStep::None,
        },
        button: super::ButtonParts { icon_sm_glyph: 16.0 },
        item: super::ItemParts {
            padding: [12.0, 10.0],
            corner: Corner::Step(Lg),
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
        pagination: super::PaginationParts { step_inset: 6.0 },
        accordion: AccordionParts {
            content_bottom: 10.0,
            frame: AccordionFrame::Divided { trigger_y: 10.0 },
        },
        alert: AlertParts {
            paragraph_gap: 16.0,
            padding: [10.0, 8.0],
            icon_gap: 8.0,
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
        message_scroller: super::MessageScrollerParts { gap: 24.0 },
        card: CardParts {
            spacing: 16.0,
            elevation: Level {
                ring: RING_10,
                shadow: ShadowStep::None,
            },
            corner: Corner::Step(Xl),
            body: Some(TextRole::step(TextStep::Sm, NORMAL)),
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Base, MEDIUM)
            },
            header_gap: 4.0,
            footer: Footer::Bar,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(Primary, 0.05),
                dark: Ink::Alpha(Primary, 0.1),
            },
            corner: Corner::Step(Lg),
            padding: 10.0,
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
            radio_gap: 8.0,
            corner: Corner::Px(4.0),
            radio_checked: RadioChecked::Filled(8.0),
        },
        close: CloseParts {
            dialog: 8.0,
            filled: false,
        },
        code_block: CodeBlockParts {
            corner_small: Corner::Step(Lg),
            action_inset: 8.0,
            action_inset_small: 6.0,
            corner: Corner::Step(Lg),
            inset: 12.0,
            inset_small: 10.0,
            title_glyph: 14.0,
            title_glyph_small: 14.0,
        },
        combobox: super::ComboboxParts {
            chips_inset: 4.0,
            chip_padding_start: 6.0,
            chip_height: 21.0,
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
            alert_glyph: 24.0,
            alert_media: 40.0,
            max_width: 384.0,
            alert_max_width: 384.0,
            alert_gap: 16.0,
            footer: Footer::Bar,
        },
        drawer: DrawerParts {
            frame: DrawerFrame::Edge {
                corner: Corner::Step(Xl),
            },
            shadow: ShadowStep::None,
            handle: 4.0,
        },
        empty: EmptyParts {
            media_corner: Corner::Step(Lg),
            header_gap: 8.0,
            content_gap: 10.0,
            title: TextRole {
                tracking: super::Tracking::Tight,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            description_top: 0.0,
            corner: Corner::Step(Xl),
            media: 32.0,
            glyph: 16.0,
        },
        hover_card: HoverCardParts {
            corner: Corner::Step(Lg),
            width: 256.0,
        },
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
                corner: Corner::Plus(Lg, -3.0),
            },
            icon_sm_size: 32.0,
            icon_xs_corner: Corner::Plus(Lg, -3.0),
            button_sm: None,
            block_x: 10.0,
            textarea_y: 8.0,
            inline_x: 8.0,
            pull_button: -4.8,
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
            gap: 2.0,
            padding: 3.0,
            corner: Corner::Step(Lg),
            height: 32.0,
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            trigger_padding: [6.0, 2.0],
            trigger_corner: Corner::Step(Sm),
        },
        nav: NavParts {
            link_padding: [8.0; 2],
            link_gap: 8.0,
            trigger_padding: [10.0, 6.0],
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            viewport: Corner::Step(Lg),
            padding: 4.0,
            padding_right: 4.0,
            shadow: ShadowStep::Sm,
        },
        toggle: super::ToggleParts {
            small_text: TextRole {
                size: TextSize::Px(12.8),
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            small_glyph: 14.0,
            padding: super::TogglePadding::new(10.0, 10.0, 10.0),
            joined_padding: 8.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Joined,
            separator_glyph: 16.0,
        },
        popover: super::PopoverParts {
            corner: Corner::Step(Lg),
        },
        questionnaire: super::QuestionnaireParts {
            corner: Corner::Step(Lg),
            item_gap: 16.0,
            choices_gap: 8.0,
            choice_gap: 10.0,
            padding: [12.0, 10.0],
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Base, MEDIUM)
            },
            shortcut_corner: Corner::Step(Md),
            shortcut_size: 20.0,
            action_gap: 8.0,
            shadow: ShadowStep::None,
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
            small_corner: Corner::Capped(Md, 10.0),
            label_y: 4.0,
            item_gap: 6.0,
            trigger_x: SelectPadding::AsField,
            trigger_end: 8.0,
            native_end: 32.0,
            native_icon_end: 10.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, MEDIUM),
            row_padding_x: 8.0,
            menu_button_sm: 28.0,
            menu_button_lg: 48.0,
            content_gap: 0.0,
            menu_gap: 0.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 6.0, 10.0],
            menu_button: 32.0,
            menu_button_corner: Corner::Step(Md),
        },
        slider: SliderParts {
            track_fill: Tone::role(Muted),
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::role(crate::theme::ColorRole::Ring),
            thumb_border_width: 1.0,
            thumb_shadow: ShadowStep::None,
            track: 4.0,
            thumb: [12.0, 12.0],
            thumb_ring: 3.0,
            hit_slop: 8.0,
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
            trigger_padding: [6.0, 2.0],
            list_corner: Corner::Step(Lg),
            list_padding: 3.0,
            active_shadow: ShadowStep::Sm,
            list_height: 32.0,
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

#[cfg(test)]
mod tests {
    use super::NOVA;
    use crate::{ToggleSize, ToggleVariant, VEGA, toggle, use_design};
    use gui::prelude::*;

    #[test]
    fn card_title_uses_snug_leading() {
        let title = crate::use_theme().text(NOVA.parts.card.title);
        assert_eq!((title.size, title.line_height), (16.0, 22.0));
    }

    #[test]
    fn vega_to_nova_updates_toggle_height_without_rendering() {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(toggle(ToggleVariant::Default, ToggleSize::Default))
                    .into_element()
            },
            240,
            100,
            1.0,
        )
        .expect("mount");
        let design = use_design();
        scene.act("Vega", || design.set(VEGA));
        scene.settle().expect("Vega layout");
        let toggle_bounds = |scene: &gui::Scenario| {
            let node = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("toggle"))
                .expect("toggle");
            (node.id, node.bounds(gui::inspect::OUTSIDE).height)
        };
        let (id, height) = toggle_bounds(&scene);
        assert_eq!(height, 36.0);
        let before = gui::component::stats();
        scene.act("Nova", || design.set(NOVA));
        scene.settle().expect("Nova layout");
        assert_eq!(toggle_bounds(&scene), (id, 32.0));
        assert_eq!(gui::component::stats(), before);
    }
}
