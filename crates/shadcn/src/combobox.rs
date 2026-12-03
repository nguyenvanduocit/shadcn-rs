//! A button that opens a searchable command list. One choice closes the list.
//! A multiple choice toggles its value and keeps the list open.

use crate::command::{CommandContext, CommandItem, CommandList, CommandSection, Names, command_list};
use crate::focus::StateLook;
use crate::form::Prop;
use crate::motion::popper;
use crate::select::SelectModel;
use gui::prelude::*;
use gui::style::Origin;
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
    trigger: Div,
    list: ComboboxList,
    root: Div,
}

/// Connects a trigger and searchable list to a common selection model.
pub fn combobox<M: SelectModel>(trigger: impl Into<Div>, list: ComboboxList) -> ComboboxRoot<M> {
    ComboboxRoot {
        value: Bind::default(),
        open: Bind::default(),
        trigger: trigger.into().named("combobox-trigger"),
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
            let combobox: Combobox<String, M> = Combobox::new(
                Bound::new(gui::component::once::use_model(self.value)),
                Bound::new(gui::component::once::use_model(self.open)),
                field,
                ComboboxConfig::REKA,
                |_| String::new(),
            );
            let list = Command::new(
                field,
                move || combobox.term(),
                combobox.list(),
                move |item: &CommandItem| !item.null && combobox.holds(&item.value),
                move |item: CommandItem| {
                    if item.null {
                        combobox.clear_value();
                        combobox.close(true);
                        return;
                    }
                    combobox.choose_value(&item.value, true);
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
            let opened = gui::component::show(
                move || combobox.is_open(),
                move || {
                    let panel = panel.clone();
                    let focus = field.focus;
                    gui::on_mounted(move || focus.focus());
                    let input = search_box(field, list, panel.placeholder);
                    let viewport = panel.items.mount(combobox, ctx.clone());
                    let content = combobox
                        .popup(panel.root.child(input).child(viewport))
                        .on_key_down(move |ev| list.key(ev));
                    gui::deferred_at(
                        move || Positioning::Anchored {
                            side: Side::Bottom,
                            align: panel.align.get(),
                            offset: 4.0,
                            match_width: false,
                            fit_height: false,
                        },
                        content,
                    )
                },
            );
            self.root
                .child(combobox.button(self.trigger, move || combobox.is_open()))
                .child(opened)
        })
        .into_element()
    }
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
    heading_style: crate::command::GroupHeading::Combobox,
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
