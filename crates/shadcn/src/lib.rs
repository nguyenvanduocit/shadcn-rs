#![warn(missing_docs)]

//! shadcn/ui for `gui`, a native GUI in Rust: every component of shadcn-vue's
//! `new-york-v4` registry, styled as there and themed by [`theme::Theme`].
//! See `README.md` for how a component is ported.

#[cfg(doctest)]
#[path = "../tests/ui/typed_part_errors.rs"]
mod typed_part_errors;

// Generate by-value setters beside the public fields they configure.
macro_rules! setters {
    ($($field:ident: $ty:ty),+ $(,)?) => {
        $(setters!(@method [] $field: $ty);)+
    };
    (const $($field:ident: $ty:ty),+ $(,)?) => {
        $(setters!(@method [const] $field: $ty);)+
    };
    (@method [$($qual:tt)*] $field:ident: $ty:ty) => {
        #[doc = concat!("Set [`", stringify!($field), "`](Self::", stringify!($field), ").")]
        #[must_use]
        pub $($qual)* fn $field(mut self, value: $ty) -> Self {
            self.$field = value;
            self
        }
    };
}

/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = accordion(gui::Bind::default_value(Some("item-1".to_owned())), AccordionOptions::default(), |root| {
///     vec![root.item(SectionItem::new("item-1".to_owned()), |item| {
///         vec![item.trigger("Product Information"), item.content("Key features include advanced processing capabilities.")]
///     })]
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod accordion;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = alert(AlertVariant::Default, Some(gui::Icon::Popcorn), |alert| {
///     alert.title("This Alert has a title and an icon. No description.")
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod alert;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = alert_dialog("Are you absolutely sure?", |panel| {
///     panel.footer(|footer| footer.cancel("Cancel"))
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod alert_dialog;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = aspect_ratio(16.0 / 9.0, gui::div());
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod aspect_ratio;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = attachment(AttachmentProps::default()).content("report.pdf", Some("PDF")).build();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod attachment;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = avatar(|parts| parts.fallback("CN"));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod avatar;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = badge(BadgeVariant::Secondary).child("Secondary");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod badge;
pub mod base_parts;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = breadcrumb(|cx| cx.list().child(cx.item().child(breadcrumb_page("Breadcrumb"))));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod breadcrumb;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = bubble(BubbleProps::default(), "How do I debounce a search input in Vue?");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod bubble;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = button(ButtonVariant::Outline, ButtonSize::Default).child("Button");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod button;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = button_group(Orientation::Horizontal, [button(ButtonVariant::Outline, ButtonSize::Icon)
///     .child(gui::icon(gui::Icon::ArrowLeft))]);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod button_group;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = calendar();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod calendar;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = card(|card| card.header(|header| header.title("Login to your account")
///     .description("Enter your email below to login to your account")));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod card;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = carousel(gui::Bind::default_value(0), CarouselProps::default(), |cx| {
///     cx.region(|d| d.max_width(448.0), [cx.previous(), cx.next()])
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod carousel;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = chart_container(|lay| {
///     lay.hug(chart_legend_content(&[ChartSeries::new(
///         "Desktop".to_owned(), use_theme().color(theme::ColorRole::Chart1),
///     )]));
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod chart;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = checkbox().model(gui::Signal::new(false));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod checkbox;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = code_block(CodeBlockProps::default(), CodeBlockContentProps::default(),
///     "pnpm dlx shadcn-vue@latest add code-block").language("bash");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod code_block;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = collapsible(gui::Bind::default_value(false), CollapsibleOptions::default(), |cx| {
///     cx.column([cx.trigger(button(ButtonVariant::Ghost, ButtonSize::Icon)), cx.content("@peduarte/react")])
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod collapsible;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = combobox::<Option<String>>(gui::div().child("Select framework..."), combobox_list("Search framework...",
///     combobox_items(std::sync::Arc::new(Vec::<CommandSection>::new()), |item, row, indicator| {
///         row.child(item.value.clone()).child(indicator)
///     }),
/// ));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod combobox;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = command();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod command;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = context_menu().child(context_menu_trigger(gui::div().child("Right click here")));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod context_menu;
pub mod design;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = dialog("Edit profile", |panel| panel.description("Make changes to your profile here."));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod dialog;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = drawer(DrawerDirection::Down, "Move Goal", |panel| panel.description("Set your daily activity goal."));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod drawer;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = dropdown_menu().child(dropdown_menu_trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Open")));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod dropdown_menu;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = empty(|empty| empty.header(|header| header.title("No Projects Yet")));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod empty;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = field(FieldOrientation::Vertical, false);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod field;
pub mod focus;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = form_description("This is your public display name.");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod form;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = hover_card(button(ButtonVariant::Link, ButtonSize::Default).child("@nuxt"), |panel| panel.child("@nuxt"));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod hover_card;
pub mod icons;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = input().placeholder("Email");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod input;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = input_group(input_group_input(&gui::TextField::new("")).placeholder("Search..."));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod input_group;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = input_otp();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod input_otp;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = item(ItemVariant::Outline, ItemSize::Default, |item| {
///     item.content(|c| c.title("Basic Item").description("A simple item with title and description."))
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod item;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = kbd_group().children(["⌘", "⇧", "⌥", "⌃"].map(|key| kbd().child(key)));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod kbd;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = label("Accept terms and conditions");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod label;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = marker(MarkerVariant::Separator, spinner(), |content| content.child("Loading"));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod marker;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = menubar();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod menubar;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = message(MessageProps::default(), |root| root.content(|content| content.child("How do I debounce a search input in Vue?")));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod message;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = message_scroller();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod message_scroller;
mod motion;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = native_select(vec![native_select_option("todo", "Todo"), native_select_option("done", "Done")]);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod native_select;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = navigation_menu().viewport(false);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod navigation_menu;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = number_field("Quantity", |parts| {
///     parts.input();
///     parts.decrement();
///     parts.increment();
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod number_field;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = pagination(gui::Bind::default_value(1), PaginationOptions::default().total(30).items_per_page(10), |p| { p.previous(); p.next(); });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod pagination;
pub mod part;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = pin_input().kind(PinKind::Number);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod pin_input;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = popover(button(ButtonVariant::Outline, ButtonSize::Default).child("Open popover"), |panel| {
///     panel.width(320.0).child("Dimensions")
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod popover;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = progress(gui::Signal::labeled("progress", 13.0_f32)).width(Length::Fraction(0.6));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod progress;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = questionnaire(vec![QuestionnaireItem::new("direction", &["tool-calls", "approvals", "handoffs"])
///     .required(true).with_input()]).default_item("direction");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod questionnaire;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = radio_group().max_width(384.0);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod radio_group;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = range_calendar();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod range_calendar;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = resizable_panel_group(gui::Bind::default_value(vec![25.0, 75.0]), ResizableOptions::default(), |cx| {
///     cx.group(|d| d, [cx.panel(0, PanelConstraints::default(), gui::text("Two")),
///         cx.handle(0, false, false), cx.panel(1, PanelConstraints::default(), gui::text("Three"))])
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod resizable;
#[cfg(not(target_arch = "wasm32"))]
mod run;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = scroll_area();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod scroll_area;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = select(gui::Bind::<Vec<String>>::default(), |cx| vec![cx.value("Select a fruit")]).width(180.0);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod select;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = separator(Orientation::Horizontal).margin_y(16.0);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod separator;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = sheet(SheetSide::Right, "Edit profile", |panel| panel.description("Make changes to your profile here."));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod sheet;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = gui::text("Loading").shimmer(Shimmer::default());
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod shimmer;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = sidebar_menu_button(SidebarMenuButtonProps::default()).child("Projects");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod sidebar;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = skeleton().height(48.0).width(48.0).radius(9999.0);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod skeleton;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = slider(Orientation::Horizontal).default_value(vec![25.0, 50.0]);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod slider;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = toaster();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.act("notify", || { toast(Toast::new(ToastKind::Default, "Event has been created")); });
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod sonner;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = spinner().size(24.0);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod spinner;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = stepper(gui::Bind::default_value(1), StepperOptions::default(), |cx| {
///     cx.group([cx.item(1, StepOptions::default(), |d| d, |parts| {
///         parts.trigger(gui::div().child("Step 1"));
///     })])
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod stepper;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = switch().model(gui::Signal::new(false));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod switch;
pub mod syntax;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = table().child(table_body([table_row(false).child(table_cell("Paid"))]));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod table;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = tabs(gui::Bind::default_value("account".to_owned()), |cx| {
///     vec![cx.list(|list| vec![list.trigger("account", "Account"), list.trigger("password", "Password")])]
/// });
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod tabs;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = tags_input(tags_input_input().placeholder("Add a tag"));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod tags_input;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = gui::div().child(input()).child(text_menu_bar());
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod text_menu;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = textarea().placeholder("Type your message here.");
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod textarea;
pub mod theme;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = toggle(ToggleVariant::Outline, ToggleSize::Default).child(gui::icon(gui::Icon::Bold));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod toggle;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = toggle_group().size(ToggleSize::Sm);
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod toggle_group;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = tooltip(button(ButtonVariant::Outline, ButtonSize::Default).child("Hover"), gui::text("Add to library"));
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod tooltip;
/// ```rust
/// # use gui::prelude::*;
/// # use shadcn::*;
/// # let mut scene = gui::Scenario::measuring(|| {
/// let view = trace();
/// # view
/// # }, 480, 320, 1.0).expect("headless example");
/// # scene.frame("example").expect("mount and draw");
/// ```
pub mod trace;

pub use accordion::*;
pub use alert::*;
pub use alert_dialog::*;
pub use aspect_ratio::*;
pub use attachment::*;
pub use avatar::*;
pub use badge::*;
pub use breadcrumb::*;
pub use bubble::*;
pub use button::*;
pub use button_group::*;
pub use calendar::*;
pub use card::*;
pub use carousel::*;
pub use chart::*;
pub use checkbox::*;
pub use code_block::*;
pub use collapsible::*;
pub use combobox::*;
pub use command::*;
pub use context_menu::*;
pub use design::{Design, DesignHandle, VEGA, use_design, with_design};
pub use dialog::*;
pub use drawer::*;
pub use dropdown_menu::*;
pub use empty::*;
pub use field::*;
pub use form::*;
pub use hover_card::*;
pub use icons::{IconRole, IconSet};
pub use input::*;
pub use input_group::*;
pub use input_otp::*;
pub use item::*;
pub use kbd::*;
pub use label::*;
pub use marker::*;
pub use menubar::*;
pub use message::*;
pub use message_scroller::*;
pub use native_select::*;
pub use navigation_menu::*;
pub use number_field::*;
pub use pagination::*;
pub use pin_input::*;
pub use popover::*;
pub use progress::*;
pub use questionnaire::*;
pub use radio_group::*;
pub use range_calendar::*;
pub use resizable::*;
#[cfg(not(target_arch = "wasm32"))]
pub use run::{run, run_with, telemetry};
pub use scroll_area::*;
pub use select::*;
pub use separator::*;
pub use sheet::*;
pub use shimmer::*;
pub use sidebar::*;
pub use skeleton::*;
pub use slider::*;
pub use sonner::*;
pub use spinner::*;
pub use stepper::*;
pub use switch::*;
pub use table::*;
pub use tabs::*;
pub use tags_input::*;
pub use text_menu::text_menu_bar;
pub use textarea::*;
pub use theme::{Colors, Scheme, Theme, ThemeHandle, ThemeMode, install, theme, use_theme, with_theme};
pub use toggle::*;
pub use toggle_group::*;
pub use tooltip::*;
pub use trace::*;

#[cfg(target_arch = "wasm32")]
pub use gui::web;
