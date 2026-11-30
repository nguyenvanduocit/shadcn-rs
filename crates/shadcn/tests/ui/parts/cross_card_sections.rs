use gui::div;

fn main() {
    let _ = shadcn::card(|card| {
        card.section(|outer| {
            let mut filled = outer.fill(div(), |parts| parts.content(|body| body.child("outer")));
            let _ = shadcn::card(|card| {
                card.section(|inner| {
                    let mut other = inner.fill(div(), |parts| parts);
                    std::mem::swap(&mut filled, &mut other);
                    other
                })
            });
            filled
        })
    });
}
