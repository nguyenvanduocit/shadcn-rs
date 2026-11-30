use shadcn::{AccordionOptions, SectionItem, accordion};

fn main() {
    let _ = accordion(gui::Bind::default_value(None), AccordionOptions::default(), |root| {
        vec![root.item(SectionItem::new(String::from("one")), |item| {
            vec![root.item(SectionItem::new(String::from("two")), |_| vec![item.trigger("One")])]
        })]
    });
}
