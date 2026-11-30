use gui::div;

fn main() {
    let mut escaped = None;
    let card = shadcn::card(|card| {
        card.section(|section| {
            escaped = Some(section.fill(div(), |card| card.content(|part| part.child("escaped"))));
            div()
        })
    });
    let _ = div().child(card).child(shadcn::kbd_group().child(escaped));
}
