//! The shell: the  the header, the page the route names, the
//! command palette and the toaster.

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::{Div, Element, Icon, KeyEvent, SideAlign, Signal, div, icon, text};
use shadcn::theme::ThemeSpec;
use shadcn::{
    ButtonSize, ButtonVariant, MenuItem, Orientation, SidebarCx, SidebarMenuButtonProps, SidebarMenuButtonSize,
    SidebarPart, SidebarProps, VEGA, breadcrumb, breadcrumb_page, button, dropdown_menu, dropdown_menu_content,
    dropdown_menu_item, dropdown_menu_label, dropdown_menu_separator, dropdown_menu_trigger, install, kbd, kbd_group,
    separator, sidebar_group, sidebar_group_content, sidebar_header, sidebar_menu, sidebar_provider, toast, toaster,
};

use crate::{dashboard, data, form, palette};

/// A page of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Dashboard,
    Form,
    Data,
    Inbox,
    Assistant,
    Analytics,
    Settings,
    Onboarding,
}

impl Route {
    pub const ALL: [Self; 8] = [
        Self::Dashboard,
        Self::Form,
        Self::Data,
        Self::Inbox,
        Self::Assistant,
        Self::Analytics,
        Self::Settings,
        Self::Onboarding,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Form => "Form",
            Self::Data => "Data",
            Self::Inbox => "Inbox",
            Self::Assistant => "Assistant",
            Self::Analytics => "Analytics",
            Self::Settings => "Settings",
            Self::Onboarding => "Onboarding",
        }
    }

    /// The name of its sidebar button, for tests.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "nav-dashboard",
            Self::Form => "nav-form",
            Self::Data => "nav-data",
            Self::Inbox => "nav-inbox",
            Self::Assistant => "nav-assistant",
            Self::Analytics => "nav-analytics",
            Self::Settings => "nav-settings",
            Self::Onboarding => "nav-onboarding",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Dashboard => Icon::House,
            Self::Form => Icon::FilePen,
            Self::Data => Icon::Table,
            Self::Inbox => Icon::Inbox,
            Self::Assistant => Icon::Sparkles,
            Self::Analytics => Icon::Layers,
            Self::Settings => Icon::User,
            Self::Onboarding => Icon::FileText,
        }
    }
}

/// Where the user is, and whether the palette is open: made once by the
/// shell, handed to what navigates.
#[derive(Clone, Copy)]
pub struct Nav {
    pub route: Signal<Route>,
    pub palette: Signal<bool>,
}

impl Nav {
    pub fn go(self, route: Route) {
        if self.route.get_untracked() != route {
            self.route.set(route);
        }
    }

    fn toggle_palette(self) {
        let open = self.palette.get_untracked();
        self.palette.set(!open);
    }
}

/// ⌘K on macOS, Ctrl+K elsewhere.
fn is_palette_key(e: &KeyEvent) -> bool {
    e.modifiers.primary() && matches!(&e.key, gui::Key::Character(c) if c.eq_ignore_ascii_case("k"))
}

/// The app: the root a window (or a scenario) builds.
pub fn app() -> Element {
    with_customers(data::ROWS)
}

pub fn with_customers(rows: u32) -> Element {
    once::component(move || body(rows)).named("app-shell").into_element()
}

fn body(rows: u32) -> Element {
    install(ThemeSpec::default().theme(), VEGA);
    let nav = Nav {
        route: Signal::labeled("route", Route::Dashboard),
        palette: Signal::labeled("palette open", false),
    };
    let t = shadcn::use_theme();
    div()
        .named("app")
        .size(pct(100.0))
        .background(move || t.colors().background)
        .text_color(move || t.colors().foreground)
        .on_key_down(move |e| {
            let hit = is_palette_key(e);
            if hit {
                nav.toggle_palette();
            }
            hit
        })
        .child(sidebar_provider(
            gui::Bind::default_value(true),
            SidebarProps::default(),
            move |cx| {
                cx.layout(
                    |d| d,
                    [
                        side(cx, nav),
                        cx.inset(|d| {
                            d.min_height(0.0).child(header(cx, nav)).child(
                                div()
                                    .named("page")
                                    .flex(Flex::grow(1.0))
                                    .min_height(0.0)
                                    .position(Position::Relative)
                                    .child(dynamic_view(move || nav.route.get(), move |r| page(*r, rows))),
                            )
                        }),
                    ],
                )
            },
        ))
        .child(palette::palette(nav))
        .child(toaster())
        .into_element()
}

/// The page `route` names, a run-once body of its own: navigating away
/// disposes it, coming back builds it fresh.
fn page(route: Route, rows: u32) -> Element {
    match route {
        Route::Dashboard => once::component(dashboard::body).into_element(),
        Route::Form => once::component(form::body).into_element(),
        Route::Data => once::component(move || data::body(rows)).into_element(),
        Route::Inbox => once::component(crate::workplace::inbox).into_element(),
        Route::Assistant => once::component(crate::workplace::assistant).into_element(),
        Route::Analytics => once::component(crate::workplace::analytics).into_element(),
        Route::Settings => once::component(crate::workplace::settings).into_element(),
        Route::Onboarding => once::component(crate::workplace::onboarding).into_element(),
    }
}

/// A page's frame: its title over `content`, filling the page area and
/// scrolling when taller.
pub fn frame(title: &str, description: &str, content: impl IntoElement) -> Div {
    let t = shadcn::use_theme();
    div()
        .position(Position::Absolute)
        .inset(0.0)
        .overflow_y(Overflow::Scroll)
        .overflow_x(Overflow::Hidden)
        .padding(24.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(
                    text(title)
                        .text_size(24.0)
                        .line_height(32.0)
                        .font_weight(600)
                        .tracking(-0.025),
                )
                .child(text(description).text_color(move || t.colors().muted_foreground)),
        )
        .child(content)
}

fn side<'s>(cx: SidebarCx<'s>, nav: Nav) -> SidebarPart<'s> {
    let t = shadcn::use_theme();
    let brand = sidebar_menu().child(
        cx.menu_item().child(
            cx.menu_button(SidebarMenuButtonProps::default().size(SidebarMenuButtonSize::Lg))
                .child(
                    div()
                        .size(32.0)
                        .flex_shrink(0.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .radius(8.0)
                        .background(move || t.colors().sidebar_primary)
                        .text_color(move || t.colors().sidebar_primary_foreground)
                        .child(icon(Icon::Layers)),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(text("Acme Inc").font_weight(600))
                        .child(
                            text("shadcn-rs sample")
                                .text_size(12.0)
                                .line_height(16.0)
                                .text_color(move || t.colors().muted_foreground),
                        ),
                ),
        ),
    );
    let workspace = menu(cx, nav, &Route::ALL[..6]);
    let administration = menu(cx, nav, &Route::ALL[6..]);
    cx.panel(|d| {
        d.child(sidebar_header().child(brand)).child(
            cx.content()
                .child(
                    sidebar_group()
                        .child(cx.group_label().child("Application"))
                        .child(sidebar_group_content().child(workspace)),
                )
                .child(
                    sidebar_group()
                        .child(cx.group_label().child("Administration"))
                        .child(sidebar_group_content().child(administration)),
                ),
        )
    })
}

fn menu(cx: SidebarCx<'_>, nav: Nav, routes: &[Route]) -> Div {
    sidebar_menu().children(routes.iter().copied().map(|route| {
        let active = gui::Computed::new(move || nav.route.get() == route);
        cx.menu_item().child(
            cx.menu_button(SidebarMenuButtonProps::default().is_active(move || active.get()))
                .named(route.id())
                .on_click(move |_| nav.go(route))
                .child(icon(route.icon()))
                .child(text(route.title())),
        )
    }))
}

fn header(cx: SidebarCx<'_>, nav: Nav) -> Div {
    let t = shadcn::use_theme();
    let crumb = breadcrumb_page(move || nav.route.get().title());
    let crumbs = breadcrumb(move |cx| {
        cx.list()
            .child(cx.item().child(text("Acme")))
            .child(cx.separator())
            .child(cx.item().child(crumb))
    });
    let search = button(ButtonVariant::Outline, ButtonSize::Sm)
        .named("search")
        .width(240.0)
        .justify_content(Justify::Start)
        .font_weight(400)
        .text_color(move || t.colors().muted_foreground)
        .on_click(move |_| nav.palette.set(true))
        .child(icon(Icon::Search))
        .child(text("Search..."))
        .child(
            kbd_group()
                .margin_left(Length::Auto)
                .child(kbd().child(if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" }))
                .child(kbd().child("K")),
        );
    div()
        .named("app-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(56.0)
        .flex_shrink(0.0)
        .padding_x(16.0)
        .border_bottom(1.0)
        .border_color(move || t.colors().border)
        .child(cx.trigger().margin_left(-4.0))
        .child(separator(Orientation::Vertical).height(16.0).margin_right(8.0))
        .child(crumbs)
        .child(
            div()
                .margin_left(Length::Auto)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    shadcn::sheet(shadcn::SheetSide::Right, "Notifications", |p| {
                        p.description("Recent activity by department").child(notifications())
                    })
                    .trigger(button(ButtonVariant::Ghost, ButtonSize::Sm).child("Notifications")),
                )
                .child(search)
                .child(account(nav)),
        )
}

/// The account menu: a dropdown under the header's button.
fn account(nav: Nav) -> impl IntoElement {
    dropdown_menu()
        .child(dropdown_menu_trigger(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .child(icon(Icon::User))
                .child("Account")
                .into_div()
                .gap(8.0)
                .named("account"),
        ))
        .child(
            dropdown_menu_content()
                .align(SideAlign::End)
                .width(200.0)
                .child(dropdown_menu_label("My Account", false))
                .child(dropdown_menu_separator())
                .child(
                    dropdown_menu_item("Profile", MenuItem::default())
                        .on_select(move |_| nav.go(Route::Form))
                        .child(icon(Icon::User))
                        .child("Profile"),
                )
                .child(
                    dropdown_menu_item("Billing", MenuItem::default())
                        .on_select(|_| {
                            toast::info("Billing is up to date");
                        })
                        .child(icon(Icon::CreditCard))
                        .child("Billing"),
                )
                .child(dropdown_menu_separator())
                .child(
                    dropdown_menu_item("Log out", MenuItem::default())
                        .on_select(|_| {
                            toast("Signed out");
                        })
                        .child(icon(Icon::LogOut))
                        .child("Log out"),
                ),
        )
}

fn notifications() -> Div {
    use shadcn::{ItemSize, ItemVariant, PaginationOptions, item, pagination};
    const UPDATES: [(&str, &str); 6] = [
        ("June revenue report is ready", "Finance · 2 hours ago"),
        ("Release window confirmed", "Operations · 3 hours ago"),
        ("Partner packet received", "Customer success · Yesterday"),
        ("Invoice 1042 settled", "Billing · Yesterday"),
        ("Three workspace invitations accepted", "People · Monday"),
        ("May ledger archived", "Finance · Monday"),
    ];
    let page = Signal::new(1usize);
    let rows = dynamic_view(
        move || page.get(),
        |p| {
            div().children(UPDATES.iter().skip(p.saturating_sub(1).saturating_mul(2)).take(2).map(
                |&(title, detail)| {
                    item(ItemVariant::Default, ItemSize::Sm, |i| {
                        i.content(|c| c.title(title).description(detail))
                    })
                },
            ))
        },
    );
    div().padding(16.0).child(rows).child(pagination(
        page,
        PaginationOptions::default().total(6).items_per_page(2),
        |p| {
            p.previous();
            p.pages();
            p.next();
        },
    ))
}
