use gui::IntoElement;

fn main() {
    let _ = shadcn::context_menu_item("A", shadcn::MenuItem::default()).into_element();
    let _ = shadcn::context_menu_checkbox_item("A", false).into_element();
    let _ = shadcn::context_menu_radio_item("A", "a", false).into_element();
    let _ = shadcn::context_menu_sub().into_element();
    let _ = shadcn::context_menu_sub_trigger("A", shadcn::MenuItem::default()).into_element();
    let _ = shadcn::context_menu_sub_content().into_element();
}
