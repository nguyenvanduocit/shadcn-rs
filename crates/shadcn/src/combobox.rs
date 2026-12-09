//! A button that opens a searchable command list. One choice closes the list.
//! A multiple choice toggles its value and keeps the list open.

use crate::command::{CommandContext, CommandItem, CommandList, CommandSection, Names, command_list};
use crate::focus::StateLook;
use crate::form::Prop;
use crate::motion::popper;
use crate::select::SelectModel;
use gui::prelude::*;
use gui::style::{BackgroundClip, Origin};
use gui::value::IntoValue;
use gui::{Bind, Color, Div, Element, Icon, Model, Positioning, Side, SideAlign, TextField, div, icon, text_input};
use primitives::combobox::{Combobox, ComboboxConfig};
use primitives::command::Command;
use primitives::listbox::{Bound, Options};
use std::{rc::Rc, sync::Arc};

/// Connects the trigger and searchable option list to selection and open-state bindings.
#[derive(Clone)]
pub struct ComboboxRoot<M: SelectModel> {
    value: Bind<M>,
    open: Bind<bool>,
    trigger: Option<Div>,
    list: ComboboxList,
    root: Div,
}

/// Connects a trigger and searchable list to a common selection model.
pub fn combobox<M: SelectModel>(trigger: impl Into<Div>, list: ComboboxList) -> ComboboxRoot<M> {
    ComboboxRoot {
        value: Bind::default(),
        open: Bind::default(),
        trigger: Some(trigger.into().named("combobox-trigger")),
        list,
        root: div().named("combobox").display(Display::Flex).inline(true),
    }
}

/// An editable combobox. The search field stays in the page as the list opens
/// and closes. A multiple selection shows one removable chip per value.
pub fn combobox_input<M: SelectModel>(list: ComboboxList) -> ComboboxRoot<M> {
    ComboboxRoot {
        value: Bind::default(),
        open: Bind::default(),
        trigger: None,
        list,
        root: div().named("combobox").display(Display::Flex).inline(true),
    }
}

impl<M: SelectModel> Fluent for ComboboxRoot<M> {}
impl<M: SelectModel> Styled for ComboboxRoot<M> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}
impl<M: SelectModel> ComboboxRoot<M> {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, value: impl Into<Model<M>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: M) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Binds whether the panel is open to the supplied model.
    pub fn open(mut self, value: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(value);
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<M>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl<M: SelectModel> IntoElement for ComboboxRoot<M> {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let field = TextField::new("");
            let inline = self.trigger.is_none();
            let value = Bound::new(gui::component::once::use_model(self.value));
            let combobox: Combobox<String, M> = Combobox::new(
                value,
                Bound::new(gui::component::once::use_model(self.open)),
                field,
                ComboboxConfig::REKA.open_on_click(inline).editable_selection(inline),
                move |value| {
                    if inline && !M::MULTIPLE {
                        value.first().cloned().unwrap_or_default()
                    } else {
                        String::new()
                    }
                },
            );
            let list = Command::new(
                field,
                move || combobox.term(),
                combobox.list(),
                move |item: &CommandItem| !item.null && combobox.holds(&item.value),
                move |item: CommandItem| {
                    if item.null {
                        combobox.clear_value();
                        combobox.close(!inline);
                        if inline {
                            field.focus.focus();
                        }
                        return;
                    }
                    combobox.choose_value(&item.value, !inline);
                    if inline {
                        field.focus.focus();
                    }
                    if M::MULTIPLE {
                        combobox.clear_search();
                    }
                },
            )
            .list_known_as(combobox.linked().content_ref());
            let on_list: crate::command::OnList = gui::Callback::new(move |model: primitives::command::CommandList| {
                let flat = model.flat;
                combobox.set_source(Rc::new(move || {
                    let rows: Rc<dyn Options<String>> = flat.get().into_rows();
                    rows
                }));
            });

            let ctx = CommandContext {
                cmd: list,
                search: field,
                on_list: Some(on_list),
            };
            let panel = self.list;
            let trigger = match self.trigger {
                Some(button) => combobox.button(button, move || combobox.is_open()),
                None => inline_field(combobox, value, field, list, panel.placeholder.clone()),
            };
            let opened = gui::component::show(
                move || combobox.is_open(),
                move || {
                    let panel = panel.clone();
                    let focus = field.focus;
                    gui::on_mounted(move || focus.focus());
                    let input = (!inline).then(|| search_box(field, list, panel.placeholder));
                    let viewport = panel.items.mount(combobox, ctx.clone());
                    let content = combobox
                        .popup(panel.root.child(input).child(viewport))
                        .on_key_down(move |ev| list.key(ev));
                    gui::deferred_at(
                        move || Positioning::Anchored {
                            side: Side::Bottom,
                            align: panel.align.get(),
                            offset: 4.0,
                            match_width: inline,
                            fit_height: false,
                        },
                        content,
                    )
                },
            );
            self.root.child(trigger).child(opened)
        })
        .into_element()
    }
}

fn inline_field<M: SelectModel>(
    combo: Combobox<String, M>,
    value: Bound<M>,
    field: TextField,
    list: Command,
    placeholder: Prop<String>,
) -> Div {
    let theme = crate::use_theme();
    let design = crate::use_design();
    let input = list
        .field(
            text_input(&field)
                .named("combobox-editor")
                .text_size(move || theme.text(design.text().field).size)
                .line_height(move || theme.text(design.text().field).line_height)
                .placeholder(placeholder)
                .placeholder_color(move || theme.colors().muted_foreground)
                .min_width(24.0)
                .flex(Flex::grow(1.0))
                .on_key_down(move |event| {
                    (!combo.is_open() || (M::MULTIPLE && event.is(gui::NamedKey::Backspace))) && combo.key(event, false)
                }),
        )
        .aria_expanded(move || combo.is_open())
        .controls(move || {
            if combo.is_open() {
                vec![combo.linked().content_ref()]
            } else {
                Vec::new()
            }
        })
        .on_click(move |_| combo.show());
    let look = crate::input::FieldLook::new();
    let control = look
        .state(
            look.surface(div()),
            move || field.focus.is_focused() && (M::MULTIPLE || gui::focus::focus_visible()),
            || false,
        )
        .named("combobox-trigger")
        .display(Display::Flex)
        .align_items(Align::Center)
        .width(pct(100.0))
        .min_height(move || design.size().default_size)
        .padding_x(move || {
            if M::MULTIPLE && !value.get().is_empty() {
                design.combobox().chips_inset
            } else {
                design.field().padding[0]
            }
        })
        .gap(4.0)
        .when(M::MULTIPLE, |d| {
            let d = d.background_clip(BackgroundClip::PaddingBox);
            d.flex_wrap(true).child(gui::component::each(
                move || value.get().values(),
                Clone::clone,
                move |row| {
                    let label = row.key();
                    let remove = label.clone();
                    let button = crate::button(crate::ButtonVariant::Ghost, crate::ButtonSize::IconXs);
                    let interaction = button.interaction();
                    let button = button
                        .named("combobox-chip-remove")
                        .opacity(move || if interaction.hovered() { 1.0 } else { 0.5 })
                        .aria_label(Some(format!("Remove {label}")))
                        .child(icon(Icon::X).size(12.0))
                        .on_click(move |_| {
                            let mut next = value.get_untracked();
                            next.release(&remove);
                            value.set(next);
                            field.focus.focus();
                        });
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .background(move || theme.ink(design.colors().chip))
                        .radius(move || theme.corner(design.corners().control.xs))
                        .height(move || design.combobox().chip_height)
                        .padding_left(move || design.combobox().chip_padding_start)
                        .text_size(12.0)
                        .font_weight(500)
                        .child(label)
                        .child(button)
                },
            ))
        })
        .child(input)
        .when(!M::MULTIPLE, |d| {
            d.gap(move || design.input_group().control_beside)
                .padding_right(move || design.input_group().inline_x + design.input_group().pull_button)
                .child(
                    combo.trigger(
                        crate::input_group_button(crate::ButtonVariant::Ghost, crate::InputGroupButtonSize::IconXs)
                            .child(
                                icon(Icon::ChevronDown)
                                    .size(16.0)
                                    .text_color(move || theme.colors().muted_foreground),
                            ),
                        move || combo.is_open(),
                        Some(String::from("Show options")),
                    ),
                )
        });
    combo.linked().trigger(control, move || combo.is_open())
}

/// Configures the anchored popup containing search and selectable items.
#[derive(Clone)]
pub struct ComboboxList {
    root: Div,
    align: Prop<SideAlign>,
    placeholder: Prop<String>,
    items: ComboboxItems,
}

/// Pairs the searchable option list with a filter input using the supplied placeholder.
pub fn combobox_list<M>(placeholder: impl IntoValue<String, M>, items: ComboboxItems) -> ComboboxList {
    let t = crate::use_theme();
    let root = popper(div(), Origin::Anchor)
        .named("combobox-list")
        .width(200.0)
        .radius(8.0)
        .border(1.0)
        .border_color(move || t.colors().border)
        .background(move || t.colors().popover)
        .text_color(move || t.colors().popover_foreground)
        .overflow(Overflow::Hidden)
        .shadow([
            Shadow::default()
                .x(0.0)
                .y(4.0)
                .blur(6.0)
                .spread(-1.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(2.0)
                .blur(4.0)
                .spread(-2.0)
                .color(Color::BLACK.opacity(0.1)),
        ]);

    ComboboxList {
        root,
        align: Prop::fixed(SideAlign::Center),
        placeholder: Prop(placeholder.into_value()),
        items,
    }
}
impl ComboboxList {
    /// Aligns the panel along the chosen side of its anchor.
    pub fn align<M>(mut self, align: impl IntoValue<SideAlign, M>) -> Self {
        self.align = Prop(align.into_value());
        self
    }
}
impl Fluent for ComboboxList {}
impl Styled for ComboboxList {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

fn search_box(field: TextField, list: Command, placeholder: Prop<String>) -> Div {
    let t = crate::use_theme();
    let input = text_input(&field)
        .named("command-input")
        .placeholder(placeholder)
        .placeholder_color(move || t.colors().muted_foreground)
        .selection_color(move || t.colors().primary.opacity(0.35))
        .height(40.0)
        .width(pct(100.0))
        .radius(8.0)
        .padding_y(12.0)
        .text_size(14.0)
        .line_height(20.0)
        .with_interaction(|d, i| d.cursor_disabled(i).dim_disabled(i, 0.5));
    gui::row(|lay| {
        lay.hug(icon(Icon::Search).flex_shrink(0.0).opacity(0.5));
        lay.fill(1.0, list.field(input));
    })
    .named("combobox-input")
    .height(36.0)
    .align_items(Align::Center)
    .gap(8.0)
    .border_bottom(1.0)
    .border_color(move || t.colors().border)
    .padding_x(12.0)
}
const COMBOBOX_NAMES: Names = Names {
    list: "combobox-viewport",
    group: "combobox-group",
    heading: "combobox-group-heading",
    kind: crate::command::ListKind::Combobox,
    item: "combobox-item",
    separator: "combobox-separator",
    empty: "combobox-empty",
};

type Sections = Arc<Vec<CommandSection>>;
type DrawRow = Rc<dyn Fn(&CommandItem, Div, Element) -> Div>;

/// Supplies the entries shown in the searchable list.
#[derive(Clone)]
pub struct ComboboxItems {
    sections: Prop<Sections>,
    footer: Prop<Sections>,
    row: DrawRow,
    max_height: Prop<f32>,
}

/// Draw one visible option with its selection indicator.
/// Use [`CommandItem::key`] to give duplicate values distinct identities that
/// follow their declarations across groups. The callback gets a snapshot when
/// the body mounts. The supplied row tracks availability.
pub fn combobox_items<M>(
    sections: impl IntoValue<Sections, M>,
    row: impl Fn(&CommandItem, Div, Element) -> Div + 'static,
) -> ComboboxItems {
    ComboboxItems {
        sections: Prop(sections.into_value()),
        footer: Prop::fixed(Arc::default()),
        row: Rc::new(row),
        max_height: Prop::fixed(300.0),
    }
}
impl ComboboxItems {
    /// Limits the popup height in logical pixels.
    pub fn max_h_px<M>(mut self, height: impl IntoValue<f32, M>) -> Self {
        self.max_height = Prop(height.into_value());
        self
    }
    /// Binds the footer sections shown below the command list.
    pub fn footer<M>(mut self, footer: impl IntoValue<Sections, M>) -> Self {
        self.footer = Prop(footer.into_value());
        self
    }

    fn mount<M: SelectModel>(self, combo: Combobox<String, M>, ctx: CommandContext) -> Element {
        let draw = self.row;
        let t = crate::use_theme();
        let list = command_list(Arc::<Vec<CommandSection>>::default(), move |item, row| {
            let value = item.value.clone();
            let indicator = gui::component::show(
                move || combo.holds(&value),
                move || {
                    div()
                        .named("combobox-item-indicator")
                        .margin_left(Length::Auto)
                        .display(Display::Flex)
                        .child(icon(Icon::Check).text_color(move || t.colors().muted_foreground))
                },
            )
            .into_element();
            draw(item, row, indicator)
        })
        .names(COMBOBOX_NAMES);
        let make = move || {
            list.clone()
                .with_sections(self.sections.get())
                .footer(self.footer.get())
                .max_h_px(self.max_height.get())
        };
        let props = gui::Signal::new(gui::untracked(&make));
        gui::watch(make, move |p, _| props.set(p.clone()));
        CommandList::mount(props, ctx, None)
    }
}
