//! Lyra preset for the React Radix style sheet at `45bbf9ba` and its Vue-only components.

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
use crate::theme::{Ink, ShadowStep, StateTones, TextStep, Tone};

const MEDIUM: u16 = 500;
const NORMAL: u16 = 400;
const RING_10: Tone = Tone::of(Ink::Alpha(Foreground, 0.1));
const RELAXED: TextRole = TextRole {
    leading: Leading::Relaxed,
    ..TextRole::step(TextStep::Xs, NORMAL)
};

const LABEL: TextRole = TextRole {
    leading: Leading::None,
    ..TextRole::step(TextStep::Xs, NORMAL)
};

/// Lyra's compact, square preset.
pub const LYRA: Design = Design {
    name: "lyra",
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
    corners: Corners::SQUARE,
    text: TextRoles {
        control: BySize::all(TextRole::step(TextStep::Xs, MEDIUM)),
        field: TextRole::step(TextStep::Xs, NORMAL),
        legend: TextRole::step(TextStep::Sm, MEDIUM),
        item: TextRole::step(TextStep::Xs, NORMAL),
        list_item: TextRole::step(TextStep::Xs, NORMAL),
        body: TextRole::step(TextStep::Xs, NORMAL),
        description: RELAXED,
        title: TextRole::step(TextStep::Sm, MEDIUM),
        title_large: TextRole::step(TextStep::Sm, MEDIUM),
        label: LABEL,
        group_label: TextRole::step(TextStep::Xs, NORMAL),
    },
    focus: Focus {
        ring: 1.0,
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
            light: Ink::Alpha(Input, 0.5),
            dark: Ink::Alpha(Input, 0.8),
        },
        padding: [10.0, 4.0],
        multiline_padding: [10.0, 8.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 0.0,
            item: [8.0, 8.0],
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
        label: super::LabelParts { inline: LABEL },
        input: super::InputParts { file_button_inset: 4.0 },
        toast: super::ToastParts { corner: Corner::None },
        progress: super::ProgressParts { height: 4.0 },
        chart: super::ChartParts { tooltip: Corner::None },
        calendar: super::CalendarParts {
            padding: 8.0,
            caption_padding: [6.0, 4.0],
            caption_height: 24.0,
        },
        textarea: super::TextareaParts { corner: Corner::None },
        sheet: super::SheetParts {
            close_offset: 12.0,
            shadow: ShadowStep::Lg,
        },
        field_layout: super::FieldParts {
            title: RELAXED,
            group_gap: 20.0,
            legend_margin: 10.0,
        },
        number_field: super::NumberFieldParts {
            shadow: ShadowStep::None,
        },
        button: super::ButtonParts { icon_sm_glyph: 16.0 },
        item: super::ItemParts {
            padding: [12.0, 10.0],
            corner: Corner::None,
            small_padding: 10.0,
            small_gap: 10.0,
            xs: super::ItemSizeParts {
                inset_y: 8.0,
                gap: 8.0,
                content_gap: 0.0,
                description_size: TextStep::Xs,
            },
            title: TextRole::step(TextStep::Xs, MEDIUM),
            description_leading: Leading::Relaxed,
            image_corner: Corner::None,
        },
        message: super::MessageParts {
            caption: TextRole::step(TextStep::Xs, 500),
            gap: 6.0,
            content_gap: 8.0,
        },
        bubble: super::BubbleParts {
            reaction_ring: 2.0,
            corner: Corner::None,
            padding: [10.0, 8.0],
        },
        attachment: super::AttachmentParts {
            corner: Corner::None,
            media_corner: Corner::None,
            insets: super::AttachmentInsets {
                default_size: 6.0,
                sm: 4.0,
                xs: 4.0,
            },
        },
        pagination: super::PaginationParts { step_inset: 6.0 },
        accordion: AccordionParts {
            content_bottom: 10.0,
            frame: AccordionFrame::Divided { trigger_y: 10.0 },
        },
        alert: AlertParts {
            paragraph_gap: 8.0,
            padding: [10.0, 8.0],
            icon_gap: 8.0,
            icon_top: 0.0,
            corner: Corner::None,
            title: TextRole::step(TextStep::Xs, MEDIUM),
        },
        badge: BadgeParts {
            corner: Corner::None,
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
            corner: Corner::None,
            body: Some(RELAXED),
            title: TextRole::step(TextStep::Sm, MEDIUM),
            header_gap: 4.0,
            footer: Footer::Line,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(Primary, 0.05),
                dark: Ink::Alpha(Primary, 0.1),
            },
            corner: Corner::None,
            padding: 8.0,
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
            corner: Corner::None,
            radio_checked: RadioChecked::Filled(8.0),
        },
        close: CloseParts {
            dialog: 8.0,
            filled: false,
        },
        code_block: CodeBlockParts {
            corner_small: Corner::None,
            action_inset: 8.0,
            action_inset_small: 6.0,
            corner: Corner::None,
            inset: 12.0,
            inset_small: 8.0,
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
            item_in_dialog: Corner::None,
            input_height: 32.0,
            corner: Corner::None,
            input_start: 8.0,
            item_padding: [8.0, 8.0],
            heading_text: TextRole::step(TextStep::Xs, NORMAL),
            heading_padding: [8.0, 6.0],
            combobox_label_padding: [8.0, 8.0],
            item: Corner::None,
        },
        dialog: DialogParts {
            alert_glyph: 24.0,
            alert_media: 40.0,
            max_width: 384.0,
            alert_max_width: 384.0,
            alert_gap: 16.0,
            footer: Footer::Plain,
        },
        drawer: DrawerParts {
            frame: DrawerFrame::Edge { corner: Corner::None },
            shadow: ShadowStep::None,
            handle: 4.0,
        },
        empty: EmptyParts {
            media_corner: Corner::None,
            header_gap: 8.0,
            content_gap: 10.0,
            title: TextRole::step(TextStep::Sm, MEDIUM),
            description_top: 0.0,
            corner: Corner::None,
            media: 32.0,
            glyph: 16.0,
        },
        hover_card: HoverCardParts {
            corner: Corner::None,
            width: 256.0,
        },
        input_group: InputGroupParts {
            block_edge: 8.0,
            addon_y: 6.0,
            kbd_corner: Corner::None,
            addon_key: super::AddonKey {
                fill: Tone::role(Muted),
                padding_x: 4.0,
            },
            button_xs: ControlBox {
                height: 24.0,
                padding_x: 6.0,
                corner: Corner::None,
            },
            icon_sm_size: 28.0,
            icon_xs_corner: Corner::None,
            button_sm: Some(ControlBox {
                height: 32.0,
                padding_x: 10.0,
                corner: Corner::None,
            }),
            block_x: 10.0,
            textarea_y: 8.0,
            inline_x: 8.0,
            pull_button: -4.8,
            pull_kbd: -2.4,
            control_beside: 6.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::None,
            corner: Corner::None,
            height: 20.0,
            padding_x: 4.0,
            text: TextSize::Step(TextStep::Xs),
        },
        menu: MenuParts {
            separator: Tone::role(crate::theme::ColorRole::Border),
            min_width: 128.0,
            frame: MenuFrame::Flush,
        },
        menubar: MenubarParts {
            gap: 2.0,
            padding: 4.0,
            corner: Corner::None,
            height: 32.0,
            trigger_text: TextRole::step(TextStep::Xs, MEDIUM),
            trigger_padding: [6.0, 3.2],
            trigger_corner: Corner::None,
        },
        nav: NavParts {
            link_padding: [8.0; 2],
            link_gap: 8.0,
            trigger_padding: [10.0, 6.0],
            trigger_text: TextRole::step(TextStep::Xs, MEDIUM),
            viewport: Corner::None,
            padding: 4.0,
            padding_right: 4.0,
            shadow: ShadowStep::Sm,
        },
        toggle: super::ToggleParts {
            small_text: TextRole::step(TextStep::Xs, MEDIUM),
            small_glyph: 16.0,
            padding: super::TogglePadding::new(10.0, 10.0, 10.0),
            joined_padding: 8.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Joined,
            separator_glyph: 16.0,
        },
        popover: super::PopoverParts { corner: Corner::None },
        questionnaire: super::QuestionnaireParts {
            corner: Corner::None,
            item_gap: 16.0,
            choices_gap: 8.0,
            choice_gap: 10.0,
            padding: [12.0, 10.0],
            title: TextRole::step(TextStep::Sm, MEDIUM),
            shortcut_corner: Corner::None,
            shortcut_size: 16.0,
            action_gap: 6.0,
            shadow: ShadowStep::None,
            rest: Tone::of(Ink::Clear),
            hover: Tone::of(Ink::Alpha(Muted, 0.5)),
            checked: Tone::role(Muted),
            checked_border: Tone::of(Ink::Alpha(Foreground, 0.3)),
            shortcut_fill: Tone::role(crate::theme::ColorRole::Background),
        },
        select: SelectParts {
            min_width: 144.0,
            small_corner: Corner::None,
            label_y: 8.0,
            item_gap: 8.0,
            trigger_x: SelectPadding::AsField,
            trigger_end: 8.0,
            native_end: 32.0,
            native_icon_end: 10.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, NORMAL),
            row_padding_x: 8.0,
            menu_button_sm: 28.0,
            menu_button_lg: 48.0,
            content_gap: 0.0,
            menu_gap: 0.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 6.0, 10.0],
            menu_button: 32.0,
            menu_button_corner: Corner::None,
        },
        slider: SliderParts {
            track_fill: Tone::role(Muted),
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::role(crate::theme::ColorRole::Ring),
            thumb_border_width: 1.0,
            thumb_shadow: ShadowStep::None,
            track: 4.0,
            thumb: [12.0, 12.0],
            thumb_ring: 1.0,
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
            list_corner: Corner::None,
            list_padding: 3.0,
            active_shadow: ShadowStep::None,
            list_height: 32.0,
            trigger: Corner::None,
        },
        trace: super::TraceParts {
            body_leading: Some(Leading::Relaxed),
            gap: 8.0,
            body_top: 8.0,
            body_padding: 15.0,
            icon: 14.0,
            corner: Corner::None,
        },
        tooltip: TooltipParts {
            side_shift: 0.0,
            corner: Corner::None,
            arrow: Corner::None,
        },
    },
};

#[cfg(test)]
mod tests {
    use gui::prelude::*;

    #[test]
    fn marker_and_progress_follow_the_mounted_design() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::column(|lay| {
                    lay.hug(crate::marker(
                        crate::MarkerVariant::Default,
                        gui::icon(gui::Icon::Search).named("marker-glyph"),
                        |content| content.child(gui::text("Thinking").named("words")),
                    ));
                    lay.hug(crate::marker(
                        crate::MarkerVariant::Default,
                        crate::spinner().size(16.0),
                        |content| content.child("Loading"),
                    ));
                    lay.hug(crate::progress(50.0));
                })
                .into_element()
            },
            240,
            100,
            1.0,
        )?;
        scene.settle()?;
        let mounted = gui::component::stats();
        for (design, font, leading, glyph, height, radius) in [
            (crate::design::VEGA, 14.0, 20.0, 16.0, 6.0, 3.0),
            (crate::design::NOVA, 14.0, 20.0, 16.0, 4.0, 2.0),
            (crate::design::MAIA, 14.0, 20.0, 16.0, 12.0, 2.6),
            (super::LYRA, 12.0, 16.0, 14.0, 4.0, 0.0),
        ] {
            scene.act("apply design at a 1 px theme radius", || {
                crate::use_design().set(design);
                crate::use_theme().update(|theme| theme.radius = 1.0);
            });
            scene.settle()?;
            let node = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("mounted part")
            };
            let words = &node("words").look.text;
            assert_eq!((words.size, words.line_height), (font, leading));
            for name in ["marker-icon", "marker-glyph"] {
                let bounds = node(name).bounds(gui::inspect::OUTSIDE);
                assert_eq!((bounds.width, bounds.height), (glyph, glyph));
            }
            let spinner = node("spinner");
            let slot = spinner
                .parent
                .and_then(|i| scene.last().nodes.get(i))
                .expect("spinner slot");
            let slot = slot.bounds(gui::inspect::OUTSIDE);
            let spinner = spinner.bounds(gui::inspect::OUTSIDE);
            assert_eq!((spinner.width, spinner.height), (16.0, 16.0));
            assert_eq!((spinner.x, spinner.y), (slot.x, slot.y));
            let track = node("progress");
            let bounds = track.bounds(gui::inspect::OUTSIDE);
            assert_eq!(bounds.height, height);
            assert_eq!(track.look.shape.used(bounds.width, height).top_left, radius);
            assert_eq!(
                track.look.background,
                Some(crate::Theme::default().colors.light.painted().muted)
            );
            assert_eq!(mounted, gui::component::stats());
        }
        Ok(())
    }

    #[test]
    fn vega_to_lyra_resizes_the_mounted_toggle_without_rendering() {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(crate::toggle(crate::ToggleVariant::Default, crate::ToggleSize::Default))
                    .child(
                        crate::toggle(crate::ToggleVariant::Default, crate::ToggleSize::Sm)
                            .child(gui::icon(gui::Icon::Italic).named("small-glyph")),
                    )
                    .into_element()
            },
            240,
            100,
            1.0,
        )
        .expect("toggle scene");
        scene.settle().expect("Vega frame");
        let toggle = |s: &gui::Scenario| {
            let node = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("toggle"))
                .expect("toggle");
            (node.id, node.bounds(gui::inspect::OUTSIDE).height)
        };
        let (id, height) = toggle(&scene);
        assert_eq!(height, 36.0);
        let counts = gui::component::stats();
        scene.act("Lyra", || crate::use_design().set(super::LYRA));
        let frame = scene.frame("Lyra").expect("Lyra frame");
        assert!(frame.setups.is_empty());
        assert_eq!(counts, gui::component::stats());
        assert_eq!(toggle(&scene), (id, 32.0));

        let glyph = |s: &gui::Scenario| {
            let node = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("small-glyph"))
                .expect("small toggle glyph");
            (node.id, node.bounds(gui::inspect::OUTSIDE).width)
        };
        let (glyph_id, width) = glyph(&scene);
        assert_eq!(width, 16.0);
        scene.act("Nova", || crate::use_design().set(crate::design::NOVA));
        scene.settle().expect("Nova frame");
        assert_eq!(glyph(&scene), (glyph_id, 14.0));
        assert_eq!(counts, gui::component::stats());
    }
}
