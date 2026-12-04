//! Mira preset for the React Radix style sheet at `45bbf9ba` and its Vue-only components.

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
use crate::theme::RadiusStep::{Lg, Md, Sm, Xl};
use crate::theme::{Ink, ShadowStep, StateTones, TextStep, Tone};

const MEDIUM: u16 = 500;
const NORMAL: u16 = 400;
const RING_10: Tone = Tone::of(Ink::Alpha(Foreground, 0.1));
const RELAXED: TextRole = TextRole {
    leading: Leading::Relaxed,
    ..TextRole::step(TextStep::Xs, NORMAL)
};

const RELAXED_MEDIUM: TextRole = TextRole {
    weight: MEDIUM,
    ..RELAXED
};
const TINY: TextRole = TextRole {
    size: TextSize::Px(10.0),
    ..TextRole::step(TextStep::Xs, MEDIUM)
};
const CONTROL_HEIGHT: BySize<f32> = BySize::new(20.0, 24.0, 28.0, 32.0);
const CONTROL_PADDING_X: BySize<f32> = BySize::new(8.0, 8.0, 8.0, 10.0);
const CONTROLS: BySize<Corner> = BySize {
    xs: Corner::Step(Sm),
    sm: Corner::Step(Md),
    default_size: Corner::Step(Md),
    lg: Corner::Step(Md),
};
const LABEL: TextRole = TextRole {
    leading: Leading::None,
    ..RELAXED_MEDIUM
};

/// Mira's compact, rounded preset.
pub const MIRA: Design = Design {
    name: "mira",
    size: CONTROL_HEIGHT,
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
        control_x: CONTROL_PADDING_X,
        beside_icon: BySize {
            xs: 6.0,
            sm: 6.0,
            default_size: 6.0,
            lg: 8.0,
        },
        gap: BySize::all(4.0),
        glyph: BySize {
            xs: 10.0,
            sm: 12.0,
            default_size: 14.0,
            lg: 16.0,
        },
    },
    corners: Corners {
        control: CONTROLS,
        control_in_group: CONTROLS,
        field: Corner::Step(Md),
        item: Corner::Step(Md),
        popup: Corner::Step(Lg),
        modal: Corner::Step(Xl),
        indicator: Corner::Step(Md),
    },
    text: TextRoles {
        control: BySize {
            xs: TINY,
            sm: RELAXED_MEDIUM,
            default_size: RELAXED_MEDIUM,
            lg: RELAXED_MEDIUM,
        },
        field: RELAXED,
        legend: TextRole::step(TextStep::Sm, MEDIUM),
        item: RELAXED,
        list_item: RELAXED,
        body: RELAXED,
        description: RELAXED,
        title: TextRole::step(TextStep::Sm, MEDIUM),
        title_large: TextRole::step(TextStep::Sm, MEDIUM),
        label: LABEL,
        group_label: TextRole::step(TextStep::Xs, NORMAL),
    },
    focus: Focus {
        ring: 2.0,
        ring_alpha: 0.3,
    },
    elevation: Elevation {
        popup: Level {
            ring: RING_10,
            shadow: ShadowStep::Md,
        },
        submenu: Level {
            ring: RING_10,
            shadow: ShadowStep::Md,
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
            light: Ink::Alpha(Input, 0.2),
            dark: Ink::Alpha(Input, 0.3),
        },
        hover_fill: Tone {
            light: Ink::Alpha(Input, 0.2),
            dark: Ink::Alpha(Input, 0.5),
        },
        disabled_fill: Tone {
            light: Ink::Alpha(Input, 0.5),
            dark: Ink::Alpha(Input, 0.8),
        },
        padding: [8.0, 2.0],
        multiline_padding: [8.0, 8.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 4.0,
            item: [8.0, 4.0],
        },
    },
    motion: Motion {
        duration: Duration::from_millis(150),
        field: FieldTransition::AllColors,
    },
    colors: ColorUse {
        outline: StateTones {
            rest: Tone {
                light: Ink::Clear,
                dark: Ink::Alpha(Input, 0.3),
            },
            hovered: Tone::of(Ink::Alpha(Input, 0.5)),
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
                a: 0.8,
            })),
            blur: 4.0,
        },
        unchecked: Tone::role(Input),
        chip: Tone::of(Ink::Alpha(crate::theme::ColorRole::MutedForeground, 0.1)),
    },
    parts: Parts {
        label: super::LabelParts { inline: LABEL },
        input: super::InputParts { file_button_inset: 0.0 },
        toast: super::ToastParts {
            corner: Corner::Step(Md),
        },
        progress: super::ProgressParts { height: 4.0 },
        chart: super::ChartParts {
            tooltip: Corner::Step(Lg),
        },
        calendar: super::CalendarParts {
            padding: 12.0,
            caption_padding: [8.0, 6.0],
            caption_height: 28.0,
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
                leading: Leading::Relaxed,
                ..TextRole::step(TextStep::Xs, MEDIUM)
            },
            group_gap: 16.0,
            legend_margin: 8.0,
        },
        number_field: super::NumberFieldParts {
            shadow: ShadowStep::None,
        },
        button: super::ButtonParts { icon_sm_glyph: 12.0 },
        item: super::ItemParts {
            padding: [12.0, 10.0],
            corner: Corner::Step(Md),
            small_padding: 10.0,
            small_gap: 10.0,
            xs: super::ItemSizeParts {
                inset_y: 8.0,
                gap: 10.0,
                content_gap: 2.0,
                description_size: TextStep::Xs,
            },
            title: TextRole {
                leading: Leading::Snug,
                ..RELAXED_MEDIUM
            },
            description_leading: Leading::Relaxed,
            image_corner: Corner::Step(Sm),
        },
        message: super::MessageParts {
            caption: TINY.leading(Leading::Relaxed),
            gap: 6.0,
            content_gap: 8.0,
        },
        bubble: super::BubbleParts {
            reaction_ring: 2.0,
            corner: Corner::Step(Lg),
            padding: [10.0, 6.0],
        },
        attachment: super::AttachmentParts {
            corner: Corner::Step(Lg),
            media_corner: Corner::Step(Md),
            insets: super::AttachmentInsets {
                default_size: 6.0,
                sm: 4.0,
                xs: 4.0,
            },
        },
        pagination: super::PaginationParts { step_inset: 8.0 },
        accordion: AccordionParts {
            content_bottom: 16.0,
            frame: AccordionFrame::Boxed {
                corner: Corner::Step(Md),
                padding: 8.0,
                open: Tone::of(Ink::Alpha(Muted, 0.5)),
            },
        },
        alert: AlertParts {
            paragraph_gap: 16.0,
            padding: [8.0, 6.0],
            icon_gap: 6.0,
            icon_top: 2.0,
            corner: Corner::Step(Lg),
            title: RELAXED_MEDIUM,
        },
        badge: BadgeParts {
            corner: Corner::Full,
            kind: BadgeKind::Box,
            height: 20.0,
            padding_x: 8.0,
            text: TINY,
        },
        message_scroller: super::MessageScrollerParts { gap: 24.0 },
        card: CardParts {
            spacing: 16.0,
            elevation: Level {
                ring: RING_10,
                shadow: ShadowStep::None,
            },
            corner: Corner::Step(Lg),
            body: Some(RELAXED),
            title: TextRole::step(TextStep::Sm, MEDIUM),
            header_gap: 4.0,
            footer: Footer::Plain,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(Primary, 0.05),
                dark: Ink::Alpha(Primary, 0.1),
            },
            corner: Corner::Step(Md),
            padding: 8.0,
            checked_border: Tone::role(crate::theme::ColorRole::Border),
        },
        check: CheckParts {
            off: Tone {
                light: Ink::Clear,
                dark: Ink::Alpha(Input, 0.3),
            },
            radio_gap: 12.0,
            corner: Corner::Px(4.0),
            radio_checked: RadioChecked::Filled(8.0),
        },
        close: CloseParts {
            dialog: 8.0,
            filled: false,
        },
        code_block: CodeBlockParts {
            corner_small: Corner::Step(Md),
            action_inset: 8.0,
            action_inset_small: 6.0,
            corner: Corner::Step(Md),
            inset: 12.0,
            inset_small: 8.0,
            title_glyph: 14.0,
            title_glyph_small: 14.0,
        },
        combobox: super::ComboboxParts {
            chips_inset: 4.0,
            chip_padding_start: 6.0,
            chip_height: 19.0,
        },
        command: CommandParts {
            separator_margin: [-4.0, 4.0],
            item_in_dialog: Corner::Step(Md),
            input_height: 32.0,
            corner: Corner::Step(Xl),
            input_start: 8.0,
            item_padding: [10.0, 6.0],
            heading_text: TextRole::step(TextStep::Xs, MEDIUM),
            heading_padding: [10.0, 6.0],
            combobox_label_padding: [8.0, 6.0],
            item: Corner::Step(Md),
        },
        dialog: DialogParts {
            alert_glyph: 16.0,
            alert_media: 32.0,
            max_width: 384.0,
            alert_max_width: 384.0,
            alert_gap: 12.0,
            footer: Footer::Plain,
        },
        drawer: DrawerParts {
            frame: DrawerFrame::Floating {
                inset: 8.0,
                padding: 8.0,
                corner: Corner::Step(Xl),
            },
            shadow: ShadowStep::None,
            handle: 6.0,
        },
        empty: EmptyParts {
            media_corner: Corner::Step(Md),
            header_gap: 4.0,
            content_gap: 8.0,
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
            width: 288.0,
        },
        input_group: InputGroupParts {
            block_edge: 8.0,
            addon_y: 8.0,
            kbd_corner: Corner::Plus(Sm, -2.0),
            addon_key: super::AddonKey {
                fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::MutedForeground, 0.1)),
                padding_x: 4.0,
            },
            button_xs: ControlBox {
                height: 20.0,
                padding_x: 4.0,
                corner: Corner::Plus(Sm, -2.0),
            },
            icon_sm_size: 28.0,
            icon_xs_corner: CONTROLS.default_size,
            button_sm: Some(ControlBox {
                height: CONTROL_HEIGHT.default_size,
                padding_x: CONTROL_PADDING_X.default_size,
                corner: CONTROLS.default_size,
            }),
            block_x: 8.0,
            textarea_y: 8.0,
            inline_x: 8.0,
            pull_button: -4.4,
            pull_kbd: -4.4,
            control_beside: 6.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::Step(Sm),
            corner: Corner::Px(2.0),
            height: 20.0,
            padding_x: 4.0,
            text: TextSize::Px(10.0),
        },
        menu: MenuParts {
            separator: Tone::of(Ink::Alpha(crate::theme::ColorRole::Border, 0.5)),
            min_width: 128.0,
            frame: MenuFrame::Padded,
        },
        menubar: MenubarParts {
            gap: 0.0,
            padding: 4.0,
            corner: Corner::Step(Lg),
            height: 36.0,
            trigger_text: RELAXED_MEDIUM,
            trigger_padding: [8.0, 3.4],
            trigger_corner: Corner::Plus(Md, -2.0),
        },
        nav: NavParts {
            link_padding: [8.0; 2],
            link_gap: 6.0,
            trigger_padding: [10.0, 6.0],
            trigger_text: RELAXED_MEDIUM,
            viewport: Corner::Step(Xl),
            padding: 6.0,
            padding_right: 6.0,
            shadow: ShadowStep::Md,
        },
        toggle: super::ToggleParts {
            small_text: TINY,
            small_glyph: 12.0,
            padding: super::TogglePadding::new(8.0, 8.0, 10.0),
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
            corner: Corner::Step(Xl),
            item_gap: 12.0,
            choices_gap: 6.0,
            choice_gap: 10.0,
            padding: [12.0, 10.0],
            title: TextRole::step(TextStep::Sm, 600),
            shortcut_corner: Corner::Step(Sm),
            shortcut_size: 16.0,
            action_gap: 6.0,
            shadow: ShadowStep::None,
            rest: Tone::of(Ink::Clear),
            hover: Tone::of(Ink::Alpha(Input, 0.4)),
            checked: Tone::of(Ink::Alpha(Primary, 0.1)),
            checked_border: Tone::of(Ink::Alpha(Primary, 0.4)),
            shortcut_fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::Background, 0.8)),
        },
        select: SelectParts {
            min_width: 128.0,
            small_corner: Corner::Step(Md),
            label_y: 6.0,
            item_gap: 8.0,
            trigger_x: SelectPadding::Px(8.0),
            trigger_end: 8.0,
            native_end: 24.0,
            native_icon_end: 6.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, NORMAL),
            row_padding_x: 8.0,
            menu_button_sm: 28.0,
            menu_button_lg: 48.0,
            content_gap: 0.0,
            menu_gap: 1.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 6.0, 10.0],
            menu_button: 32.0,
            menu_button_corner: Corner::Plus(Sm, 2.0),
        },
        slider: SliderParts {
            track_fill: Tone::role(Muted),
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::role(crate::theme::ColorRole::Ring),
            thumb_border_width: 1.0,
            thumb_shadow: ShadowStep::None,
            track: 4.0,
            thumb: [12.0, 12.0],
            thumb_ring: 2.0,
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
            track: [28.0, 16.6],
            thumb: [14.0, 14.0],
            border: 1.0,
            corner: Corner::Full,
        },
        table: TableParts { head: 40.0 },
        tabs: TabsParts {
            trigger_padding: [6.0, 2.0],
            list_corner: Corner::Step(Lg),
            list_padding: 3.0,
            active_shadow: ShadowStep::None,
            list_height: 32.0,
            trigger: Corner::Step(Md),
        },
        trace: super::TraceParts {
            body_leading: None,
            gap: 6.0,
            body_top: 6.0,
            body_padding: 15.0,
            icon: 14.0,
            corner: Corner::Step(Sm),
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
    use gui::prelude::*;

    #[test]
    fn input_group_button_gap_and_icon_corners() -> Result<(), gui::ScenarioError> {
        use crate::{ButtonVariant, InputGroupButtonSize, input_group_button};

        fn resolved(size: InputGroupButtonSize) -> gui::Style {
            let mut button = input_group_button(ButtonVariant::Ghost, size);
            let (style, bindings) = button.style_and_bindings();
            let mut style = style.clone();
            bindings.expect("bound button").apply_to(&mut style);
            style
        }

        let mut scene = gui::Scenario::measuring(
            || {
                crate::with_design(
                    |d| *d = super::MIRA,
                    || {
                        let sm = resolved(InputGroupButtonSize::Sm);
                        let xs = resolved(InputGroupButtonSize::IconXs);
                        let icon = resolved(InputGroupButtonSize::IconSm);
                        assert_eq!((sm.row_gap, xs.shape), (4.0, icon.shape));
                        assert_eq!(xs.shape.used(24.0, 24.0).top_left, 8.0);
                        gui::div().into_element()
                    },
                )
                .into_element()
            },
            160,
            64,
            1.0,
        )?;
        scene.settle()
    }

    #[test]
    fn input_group_icon_buttons_switch_sizes_in_place() -> Result<(), gui::ScenarioError> {
        use crate::{ButtonVariant, InputGroupButtonSize, input_group_button};

        let mut scene = gui::Scenario::measuring(
            || {
                gui::row(|lay| {
                    lay.hug(input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconXs).named("xs"));
                    lay.hug(input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconSm).named("sm"));
                })
                .into_element()
            },
            160,
            64,
            1.0,
        )?;
        scene.settle()?;
        let counts = gui::component::stats();
        for (design, small) in [
            (crate::design::VEGA, 32.0),
            (crate::design::NOVA, 32.0),
            (crate::design::MAIA, 32.0),
            (crate::design::LYRA, 28.0),
            (super::MIRA, 28.0),
        ] {
            scene.act(design.name, || crate::use_design().set(design));
            scene.settle()?;
            for (name, side) in [("xs", 24.0), ("sm", small)] {
                let node = scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("icon button");
                let bounds = node.bounds(gui::inspect::OUTSIDE);
                assert_eq!((bounds.width, bounds.height), (side, side));
            }
            assert_eq!(gui::component::stats(), counts);
        }
        Ok(())
    }

    #[test]
    fn vega_to_mira_resizes_a_mounted_button() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::column(|lay| {
                    lay.hug(crate::button(crate::ButtonVariant::Default, crate::ButtonSize::Default).child("Save"));
                })
                .into_element()
            },
            160,
            64,
            1.0,
        )?;
        scene.settle()?;
        let button = |s: &gui::Scenario| {
            let node = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("button"))
                .expect("button");
            (node.id, node.bounds(gui::inspect::OUTSIDE).height)
        };
        let (id, height) = button(&scene);
        assert_eq!(height, 36.0);
        let counts = gui::component::stats();
        scene.act("Mira", || crate::use_design().set(super::MIRA));
        scene.settle()?;
        assert_eq!(button(&scene), (id, 28.0));
        assert_eq!(counts, gui::component::stats());
        Ok(())
    }
}
