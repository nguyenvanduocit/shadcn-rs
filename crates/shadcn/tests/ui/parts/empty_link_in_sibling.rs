use gui::{div, span, text};

fn main() {
    let mut escaped = None;
    let empty = shadcn::empty(|empty| {
        empty.content(|content| {
            content.description_with_link("Help", "Contact", |link| {
                escaped = Some(link);
                span("replacement")
            })
        })
    });
    let _ = div().child(empty).child(text("Sibling").span(escaped.unwrap()));
}
