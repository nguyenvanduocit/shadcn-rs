use gui::IntoElement;

fn main() {
    let _ = shadcn::navigation_menu_item("one").into_element();
    let _ = shadcn::navigation_menu_trigger("One").into_element();
    let _ = shadcn::navigation_menu_content().into_element();
    let _ = shadcn::navigation_menu_link(false, |()| {}).into_element();
    let _ = shadcn::navigation_menu().child(shadcn::navigation_menu_trigger("One"));
    let _ = shadcn::navigation_menu().child(shadcn::navigation_menu_content());
}
