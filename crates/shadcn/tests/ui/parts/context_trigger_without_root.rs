use gui::IntoElement;

fn main() {
    let _ = shadcn::context_menu_trigger(gui::div()).into_element();
}
