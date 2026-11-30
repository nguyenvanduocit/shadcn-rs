use gui::IntoElement;

fn main() {
    let _ = shadcn::menubar_item("A", shadcn::MenuItem::default()).into_element();
    let _ = shadcn::menubar_checkbox_item("A", false).into_element();
    let _ = shadcn::menubar_radio_item("A", "a", false).into_element();
    let _ = shadcn::menubar_sub().into_element();
    let _ = shadcn::menubar_sub_trigger("A", shadcn::MenuItem::default()).into_element();
    let _ = shadcn::menubar_sub_content().into_element();
}
