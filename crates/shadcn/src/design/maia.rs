//! Maia values from shadcn-vue at d1bf1b3.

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
use crate::theme::RadiusStep::{Lg, Sm, Xl, Xl2, Xl3, Xl4};
use crate::theme::{Ink, ShadowStep, StateTones, TextStep, Tone};

const MEDIUM: u16 = 500;
const NORMAL: u16 = 400;

const RING_10: Tone = Tone::of(Ink::Alpha(Foreground, 0.1));

const RING_5: Tone = Tone::of(Ink::Alpha(Foreground, 0.05));

const fn solid(step: TextStep, weight: u16) -> TextRole {
    TextRole {
        leading: Leading::None,
        ..TextRole::step(step, weight)
    }
}

/// Maia, from the pinned shadcn-vue style sheet.
pub const MAIA: Design = Design {
    name: "maia",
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
        inset: 12.0,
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
        control: BySize::all(Corner::Step(Xl4)),
        control_in_group: BySize::all(Corner::Step(Xl4)),
        field: Corner::Step(Xl4),
        item: Corner::Step(Xl),
        popup: Corner::Step(Xl2),
        modal: Corner::Step(Xl4),
        indicator: Corner::Step(Xl4),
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
        title: solid(TextStep::Base, MEDIUM),
        title_large: TextRole::step(TextStep::Lg, MEDIUM),
        label: solid(TextStep::Sm, MEDIUM),
        group_label: TextRole::step(TextStep::Xs, NORMAL),
    },
    focus: Focus {
        ring: 3.0,
        ring_alpha: 0.5,
    },
    elevation: Elevation {
        popup: Level {
            ring: RING_5,
            shadow: ShadowStep::Xl2,
        },
        submenu: Level {
            ring: RING_5,
            shadow: ShadowStep::Xl2,
        },
        modal: Level {
            ring: RING_5,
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
        fill: Tone::of(Ink::Alpha(Input, 0.3)),
        hover_fill: Tone {
            light: Ink::Alpha(Input, 0.3),
            dark: Ink::Alpha(Input, 0.5),
        },
        disabled_fill: Tone::of(Ink::Alpha(Input, 0.3)),
        padding: [12.0, 4.0],
        multiline_padding: [12.0, 12.0],
    },
    density: Density {
        menu: MenuDensity {
            content: 4.0,
            item: [12.0, 8.0],
        },
    },
    motion: Motion {
        duration: Duration::from_millis(150),
        field: FieldTransition::AllColors,
    },
    colors: ColorUse {
        outline: StateTones {
            rest: Tone::of(Ink::Alpha(Input, 0.3)),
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
        label: super::LabelParts {
            inline: solid(TextStep::Sm, MEDIUM),
        },
        input: super::InputParts { file_button_inset: 4.0 },
        toast: super::ToastParts {
            corner: Corner::Step(Xl2),
        },
        progress: super::ProgressParts { height: 12.0 },
        chart: super::ChartParts {
            tooltip: Corner::Step(Lg),
        },
        calendar: super::CalendarParts {
            padding: 12.0,
            caption_padding: [12.0, 8.0],
            caption_height: 32.0,
        },
        textarea: super::TextareaParts {
            corner: Corner::Step(Xl),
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
        number_field: super::NumberFieldParts {
            shadow: ShadowStep::None,
        },
        button: super::ButtonParts { icon_sm_glyph: 16.0 },
        item: super::ItemParts {
            padding: [16.0, 14.0],
            corner: Corner::Step(Xl2),
            small_padding: 12.0,
            small_gap: 14.0,
            xs: super::ItemSizeParts {
                inset_y: 10.0,
                gap: 10.0,
                content_gap: 2.0,
                description_size: TextStep::Sm,
            },
            title: TextRole {
                leading: Leading::Snug,
                ..TextRole::step(TextStep::Sm, MEDIUM)
            },
            description_leading: Leading::Step,
            image_corner: Corner::Step(Lg),
        },
        message: super::MessageParts {
            caption: TextRole::step(TextStep::Xs, 500),
            gap: 8.0,
            content_gap: 10.0,
        },
        bubble: super::BubbleParts {
            reaction_ring: 3.0,
            corner: Corner::Step(Xl3),
            padding: [14.0, 10.0],
        },
        attachment: super::AttachmentParts {
            corner: Corner::Step(Xl2),
            media_corner: Corner::Step(Xl),
            insets: super::AttachmentInsets {
                default_size: 8.0,
                sm: 6.0,
                xs: 4.0,
            },
        },
        pagination: super::PaginationParts { step_inset: 8.0 },
        accordion: AccordionParts {
            content_bottom: 16.0,
            frame: AccordionFrame::Boxed {
                corner: Corner::Step(Xl2),
                padding: 16.0,
                open: Tone::of(Ink::Alpha(Muted, 0.5)),
            },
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
                shadow: ShadowStep::None,
            },
            corner: Corner::Step(Xl2),
            body: Some(TextRole::step(TextStep::Sm, NORMAL)),
            title: TextRole::step(TextStep::Base, MEDIUM),
            header_gap: 8.0,
            footer: Footer::Plain,
        },
        choice_card: ChoiceCardParts {
            checked_fill: Tone {
                light: Ink::Alpha(Primary, 0.05),
                dark: Ink::Alpha(Primary, 0.1),
            },
            corner: Corner::Step(Xl),
            padding: 16.0,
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
            corner: Corner::Px(6.0),
            radio_checked: RadioChecked::Filled(8.0),
        },
        close: CloseParts {
            dialog: 16.0,
            filled: false,
        },
        code_block: CodeBlockParts {
            corner_small: Corner::Step(Lg),
            action_inset: 12.0,
            action_inset_small: 8.0,
            corner: Corner::Step(Xl),
            inset: 16.0,
            inset_small: 12.0,
            title_glyph: 16.0,
            title_glyph_small: 14.0,
        },
        combobox: super::ComboboxParts {
            chips_inset: 6.0,
            chip_padding_start: 8.0,
            chip_height: 22.0,
        },
        command: CommandParts {
            separator_margin: [0.0, 4.0],
            item_in_dialog: Corner::Step(Xl2),
            input_height: 36.0,
            corner: Corner::Step(Xl4),
            input_start: 12.0,
            item_padding: [12.0, 8.0],
            heading_text: TextRole::step(TextStep::Xs, MEDIUM),
            heading_padding: [12.0, 8.0],
            combobox_label_padding: [14.0, 10.0],
            item: Corner::Step(Lg),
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
                corner: Corner::Step(Xl4),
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
        hover_card: HoverCardParts {
            corner: Corner::Step(Xl2),
            width: 288.0,
        },
        input_group: InputGroupParts {
            block_edge: 12.0,
            addon_y: 8.0,
            kbd_corner: Corner::Step(Xl4),
            addon_key: super::AddonKey {
                fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::MutedForeground, 0.1)),
                padding_x: 6.0,
            },
            button_xs: ControlBox {
                height: 24.0,
                padding_x: 6.0,
                corner: Corner::Step(Xl4),
            },
            icon_sm_size: 32.0,
            icon_xs_corner: Corner::Step(Xl4),
            button_sm: None,
            block_x: 12.0,
            textarea_y: 8.0,
            inline_x: 12.0,
            pull_button: -4.0,
            pull_kbd: -2.4,
            control_beside: 6.0,
        },
        kbd: KbdParts {
            tooltip_corner: Corner::Step(Xl4),
            corner: Corner::Step(Sm),
            height: 20.0,
            padding_x: 4.0,
            text: TextSize::Step(TextStep::Xs),
        },
        menu: MenuParts {
            separator: Tone::of(Ink::Alpha(crate::theme::ColorRole::Border, 0.5)),
            min_width: 192.0,
            frame: MenuFrame::Padded,
        },
        menubar: MenubarParts {
            gap: 0.0,
            padding: 4.0,
            corner: Corner::Step(Xl4),
            height: 36.0,
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            trigger_padding: [8.0, 3.0],
            trigger_corner: Corner::Step(Xl),
        },
        nav: NavParts {
            link_padding: [12.0; 2],
            link_gap: 6.0,
            trigger_padding: [18.0, 10.0],
            trigger_text: TextRole::step(TextStep::Sm, MEDIUM),
            viewport: Corner::Step(Xl2),
            padding: 10.0,
            padding_right: 12.0,
            shadow: ShadowStep::Xl2,
        },
        toggle: super::ToggleParts {
            small_text: TextRole::step(TextStep::Sm, MEDIUM),
            small_glyph: 16.0,
            padding: super::TogglePadding::new(12.0, 12.0, 16.0),
            joined_padding: 12.0,
        },
        otp: OtpParts {
            slots: OtpSlots::Joined,
            separator_glyph: 16.0,
        },
        popover: super::PopoverParts {
            corner: Corner::Step(Xl2),
        },
        questionnaire: super::QuestionnaireParts {
            corner: Corner::Step(Xl4),
            item_gap: 20.0,
            choices_gap: 12.0,
            choice_gap: 12.0,
            padding: [16.0, 14.0],
            title: TextRole::step(TextStep::Base, 600),
            shortcut_corner: Corner::Full,
            shortcut_size: 20.0,
            action_gap: 8.0,
            shadow: ShadowStep::None,
            rest: Tone::of(Ink::Clear),
            hover: Tone::of(Ink::Alpha(Input, 0.4)),
            checked: Tone::of(Ink::Alpha(Primary, 0.1)),
            checked_border: Tone::of(Ink::Alpha(Primary, 0.4)),
            shortcut_fill: Tone::of(Ink::Alpha(crate::theme::ColorRole::Background, 0.8)),
        },
        select: SelectParts {
            min_width: 144.0,
            small_corner: Corner::Step(Xl4),
            label_y: 10.0,
            item_gap: 10.0,
            trigger_x: SelectPadding::AsField,
            trigger_end: 12.0,
            native_end: 32.0,
            native_icon_end: 14.0,
        },
        sidebar: SidebarParts {
            group_label: TextRole::step(TextStep::Xs, MEDIUM),
            row_padding_x: 12.0,
            menu_button_sm: 32.0,
            menu_button_lg: 56.0,
            content_gap: 8.0,
            menu_gap: 4.0,
            focus_ring: 2.0,
            adornment_top: [4.0, 8.0, 10.0],
            menu_button: 36.0,
            menu_button_corner: Corner::Step(Lg),
        },
        slider: SliderParts {
            track_fill: Tone::role(Muted),
            thumb_fill: Tone::of(Ink::Fixed(Color::WHITE)),
            thumb_border: Tone::role(Primary),
            thumb_border_width: 1.0,
            thumb_shadow: ShadowStep::Sm,
            track: 12.0,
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
        table: TableParts { head: 48.0 },
        tabs: TabsParts {
            trigger_padding: [8.0, 4.0],
            list_corner: Corner::Step(Xl4),
            list_padding: 3.0,
            active_shadow: ShadowStep::None,
            list_height: 36.0,
            trigger: Corner::Step(Xl),
        },
        trace: super::TraceParts {
            body_leading: Some(Leading::Relaxed),
            gap: 12.0,
            body_top: 10.0,
            body_padding: 16.0,
            icon: 16.0,
            corner: Corner::Step(Lg),
        },
        tooltip: TooltipParts {
            side_shift: 1.5,
            corner: Corner::Step(Xl2),
            arrow: Corner::Px(2.0),
        },
    },
};

#[cfg(test)]
mod tests {
    use gui::prelude::*;

    use super::MAIA;

    #[test]
    fn mounted_trace_updates_the_distance_between_steps() {
        let mut scene = gui::Scenario::measuring(
            || {
                crate::trace()
                    .child(crate::trace_line(None).child("First"))
                    .child(crate::trace_line(None).child("Next"))
            },
            240,
            100,
            1.0,
        )
        .expect("trace scene");
        let design = crate::use_design();
        let steps = |scene: &gui::Scenario| {
            let mut rows = scene.last().nodes.iter().filter(|n| n.name == Some("trace-line"));
            let first = rows.next().expect("first step");
            let next = rows.next().expect("next step");
            let rect = first.bounds(gui::inspect::OUTSIDE);
            (
                first.id,
                next.id,
                next.bounds(gui::inspect::OUTSIDE).y - rect.y - rect.height,
            )
        };
        scene.act("vega", || design.set(crate::VEGA));
        scene.settle().expect("vega");
        let (first, next, gap) = steps(&scene);
        assert_eq!(gap, 8.0);
        scene.act("maia", || design.set(MAIA));
        scene.settle().expect("maia");
        assert_eq!(steps(&scene), (first, next, 12.0));
    }

    #[test]
    fn styled_empty_description_keeps_its_width_when_the_text_role_changes() -> Result<(), gui::ScenarioError> {
        let words = "New notifications from your team will appear here.";
        let mut scene = gui::Scenario::measuring(
            move || {
                gui::column(|lay| {
                    lay.hug(crate::empty(|parts| parts.header(|header| header.description(words))));
                    lay.hug(crate::empty(|parts| {
                        parts.header(|header| {
                            header.description_with(words, |text| {
                                text.named("narrow-description")
                                    .max_width(100.0)
                                    .text_wrap(WrapStyle::Pretty)
                            })
                        })
                    }));
                })
                .into_element()
            },
            500,
            440,
            1.0,
        )?;
        let design = crate::use_design();
        let bounds = |s: &gui::Scenario, name| {
            let n = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .expect("description");
            (n.id, n.bounds(gui::inspect::OUTSIDE))
        };
        scene.act("Vega body text", || design.set(crate::VEGA));
        scene.settle()?;
        let (id, vega) = bounds(&scene, "narrow-description");
        assert!(vega.width <= 100.0);
        assert!(bounds(&scene, "empty-description").1.width > 100.0);
        scene.act("Lyra body text", || design.set(crate::design::LYRA));
        scene.settle()?;
        let (after, lyra) = bounds(&scene, "narrow-description");
        assert_eq!(id, after);
        assert!(lyra.width <= 100.0);
        assert!(lyra.height < vega.height);
        Ok(())
    }

    #[test]
    fn mounted_xs_item_tracks_the_design() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                crate::item(crate::ItemVariant::Outline, crate::ItemSize::Xs, |parts| {
                    parts
                        .media(crate::ItemMediaVariant::Image, |media| media)
                        .content(|content| content.title("Title").description("Description"))
                })
                .into_element()
            },
            240,
            100,
            1.0,
        )?;
        let design = crate::use_design();
        for (style, inset, row_gap, content_gap) in [(crate::VEGA, 10.0, 8.0, 0.0), (MAIA, 12.0, 10.0, 2.0)] {
            scene.act("select design", || design.set(style));
            scene.settle()?;
            let bounds = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|node| node.name == Some(name))
                    .expect("item part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let item = bounds("item");
            let image = bounds("item-media");
            let content = bounds("item-content");
            let title = bounds("item-title");
            let description = bounds("item-description");
            assert_eq!((image.width, image.height), (24.0, 24.0));
            assert_eq!(image.x - item.x, inset + 1.0);
            assert_eq!(content.x - image.x - image.width, row_gap);
            assert_eq!(description.y - title.y - title.height, content_gap);
        }
        Ok(())
    }

    #[test]
    fn mounted_table_parts_and_bubble_follow_maia_spacing() {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::column(|lay| {
                    lay.hug(crate::table_head(gui::div().named("heading-content").size(8.0)));
                    lay.hug(crate::table_cell(gui::div().named("cell-content").size(8.0)));
                    lay.hug(crate::bubble(crate::BubbleProps::default(), "Reply"));
                })
                .into_element()
            },
            240,
            160,
            1.0,
        )
        .expect("scene");
        let design = crate::use_design();
        let node = |scene: &gui::Scenario, name| {
            let n = scene.last().nodes.iter().find(|n| n.name == Some(name)).expect("part");
            (n.id, n.bounds(gui::inspect::OUTSIDE))
        };
        scene.act("vega", || design.set(crate::VEGA));
        scene.settle().expect("vega");
        let (head, old_head) = node(&scene, "table-head");
        let (cell, old_cell) = node(&scene, "table-cell");
        let (content, old_content) = node(&scene, "cell-content");
        let (bubble, old_bubble) = node(&scene, "bubble-content");
        assert_eq!(old_head.height, 40.0);
        assert_eq!(node(&scene, "heading-content").1.x - old_head.x, 8.0);
        assert_eq!((old_content.x - old_cell.x, old_content.y - old_cell.y), (8.0, 8.0));
        scene.act("maia", || design.set(MAIA));
        scene.settle().expect("maia");
        let (head_after, new_head) = node(&scene, "table-head");
        let (cell_after, new_cell) = node(&scene, "table-cell");
        let (content_after, new_content) = node(&scene, "cell-content");
        let (bubble_after, new_bubble) = node(&scene, "bubble-content");
        assert_eq!(
            (head, cell, content, bubble),
            (head_after, cell_after, content_after, bubble_after)
        );
        assert_eq!(new_head.height, 48.0);
        assert_eq!(node(&scene, "heading-content").1.x - new_head.x, 12.0);
        assert_eq!((new_content.x - new_cell.x, new_content.y - new_cell.y), (12.0, 12.0));
        assert_eq!(new_bubble.height, old_bubble.height + 4.0);
        assert_eq!(new_bubble.width, old_bubble.width + 4.0);
    }

    #[test]
    fn switching_from_vega_to_maia_updates_toggle_padding_without_rendering() {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(
                        crate::toggle(crate::ToggleVariant::Default, crate::ToggleSize::Default).child("Show details"),
                    )
                    .into_element()
            },
            240,
            100,
            1.0,
        )
        .expect("toggle scene");
        let design = crate::use_design();
        scene.act("vega", || design.set(crate::VEGA));
        scene.settle().expect("vega mounted");
        let toggle = |scene: &gui::Scenario| {
            let node = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("toggle"))
                .expect("toggle");
            (node.id, node.bounds(gui::inspect::OUTSIDE).width)
        };
        let (id, width) = toggle(&scene);
        let before = gui::component::stats();
        scene.act("maia", || design.set(MAIA));
        scene.settle().expect("maia painted");
        assert_eq!(before, gui::component::stats());
        assert_eq!(toggle(&scene), (id, width + 4.0));
    }
}
