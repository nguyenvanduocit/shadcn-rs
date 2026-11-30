use gui::Scenario;
use gui::prelude::*;
use shadcn::{CalendarLayout, calendar};

#[test]
fn calendar_month_chevron_focuses_its_select() {
    chevron_focuses_field(CalendarLayout::MonthOnly);
}

#[test]
fn calendar_year_chevron_focuses_its_select() {
    chevron_focuses_field(CalendarLayout::YearOnly);
}

fn chevron_focuses_field(layout: CalendarLayout) {
    let mut s = Scenario::measuring(move || calendar().layout(layout).into_element(), 400, 400, 1.0).unwrap();
    s.settle().unwrap();
    let center = |name| {
        let b = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .unwrap()
            .bounds(gui::inspect::OUTSIDE);
        (b.x + b.width / 2.0, b.y + b.height / 2.0)
    };
    let arrow = center("native-select-icon");
    let field = center("native-select");
    s.click(arrow.0, arrow.1);
    s.settle().unwrap();
    let arrow_focus = s.read(gui::focus::focused);
    s.click(field.0, field.1);
    s.settle().unwrap();
    let field_focus = s.read(gui::focus::focused);
    assert!(field_focus.is_some(), "field center {field:?} must focus");
    assert_eq!(
        arrow_focus, field_focus,
        "chevron at {arrow:?} must focus its field at {field:?}"
    );
}
