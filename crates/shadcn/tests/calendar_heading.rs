use gui::Scenario;
use gui::prelude::*;
use shadcn::{CalendarLayout, calendar};

#[test]
fn calendar_month_chevron_focuses_its_select() -> Result<(), Box<dyn std::error::Error>> {
    chevron_focuses_field(CalendarLayout::MonthOnly)
}

#[test]
fn calendar_year_chevron_focuses_its_select() -> Result<(), Box<dyn std::error::Error>> {
    chevron_focuses_field(CalendarLayout::YearOnly)
}

fn chevron_focuses_field(layout: CalendarLayout) -> Result<(), Box<dyn std::error::Error>> {
    let mut s = Scenario::measuring(move || calendar().layout(layout).into_element(), 400, 400, 1.0)?;
    s.settle()?;
    let center = |name| {
        let b = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .ok_or(name)?
            .bounds(gui::inspect::OUTSIDE);
        Ok::<_, &'static str>((b.x + b.width / 2.0, b.y + b.height / 2.0))
    };
    let arrow = center("native-select-icon")?;
    let field = center("native-select")?;
    s.click(arrow.0, arrow.1);
    s.settle()?;
    let arrow_focus = s.read(gui::focus::focused);
    s.click(field.0, field.1);
    s.settle()?;
    let field_focus = s.read(gui::focus::focused);
    assert!(field_focus.is_some(), "field center {field:?} must focus");
    assert_eq!(
        arrow_focus, field_focus,
        "chevron at {arrow:?} must focus its field at {field:?}"
    );
    Ok(())
}

#[test]
fn extending_the_year_range_keeps_the_focused_calendar_heading() -> Result<(), Box<dyn std::error::Error>> {
    let today = shadcn::CalendarDate::new(2026, 6, 1).ok_or("start date")?;
    let next = shadcn::CalendarDate::new(2027, 12, 31).ok_or("end date")?;
    let limit = gui::Signal::new(today);
    let mut s = Scenario::measuring(
        move || {
            calendar()
                .today(today)
                .min(today)
                .max(limit)
                .layout(CalendarLayout::YearOnly)
                .into_element()
        },
        400,
        400,
        1.0,
    )?;
    s.settle()?;
    let field = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("native-select"))
        .ok_or("year select")?;
    let field_id = field.id;
    let b = field.bounds(gui::inspect::OUTSIDE);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle()?;
    let focus = s.read(gui::focus::focused).ok_or("focused year select")?;
    s.act("extend year range", || limit.set(next));
    s.settle()?;
    assert_eq!(
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("native-select"))
            .map(|n| n.id),
        Some(field_id)
    );
    assert_eq!(s.read(gui::focus::focused), Some(focus));
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.locate("2027")?;
    Ok(())
}
