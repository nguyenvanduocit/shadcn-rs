//! Windowed page links and navigation controls.

use crate::button::{ButtonSize, ButtonVariant, button};
use gui::component::once;
use gui::layout::lay::kind::Row;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Div, Icon, Lay, div, icon, text};
pub use primitives::pagination::PaginationOptions;
use primitives::pagination::{Entry, Pagination, Step};

/// The controls of this pagination in display order.
pub struct PaginationCx<'a> {
    state: Pagination,
    lay: &'a mut Lay<Row>,
}

/// Binds the page controls to a page number and reactive pagination options.
pub fn pagination<M>(
    page: impl Into<Bind<usize>>,
    options: impl IntoValue<PaginationOptions, M>,
    controls: impl Fn(&mut PaginationCx<'_>) + 'static,
) -> Div {
    let page = page.into();
    let options = options.into_value();
    let controls = std::rc::Rc::new(controls);
    let design = crate::use_design();
    div()
        .named("pagination")
        .role(gui::Role::Navigation)
        .margin_x(Length::Auto)
        .display(Display::Flex)
        .width(pct(100.0))
        .justify_content(Justify::Center)
        .child(once::component(move || {
            let state = Pagination::new(once::use_model(page), move || match &options {
                Value::Fixed(value) => *value,
                Value::Bound(read) => read(),
            });
            gui::row(|lay| controls(&mut PaginationCx { state, lay }))
                .named("pagination-content")
                .align_items(Align::Center)
                .gap(move || design.pagination().gap)
        }))
}

impl PaginationCx<'_> {
    /// Inserts controls for the current visible page range.
    pub fn pages(&mut self) {
        let state = self.state;
        self.lay.each(
            move || {
                let mut gaps = 0_u8;
                state
                    .entries()
                    .into_iter()
                    .map(|entry| {
                        if entry == Entry::Ellipsis {
                            gaps = gaps.saturating_add(1);
                            (entry, gaps)
                        } else {
                            (entry, 0)
                        }
                    })
                    .collect()
            },
            |entry| *entry,
            move |lay, row| match row.key().0 {
                Entry::Page(n) => {
                    let button = button(
                        move || {
                            if state.is_current(n) {
                                ButtonVariant::Outline
                            } else {
                                ButtonVariant::Ghost
                            }
                        },
                        ButtonSize::Icon,
                    )
                    .named("pagination-item")
                    .child(n.to_string())
                    .into_div();
                    lay.hug(state.page_button(button, n));
                }
                Entry::Ellipsis => {
                    lay.hug(ellipsis());
                }
            },
        );
    }

    /// Inserts an ellipsis for omitted page links.
    pub fn ellipsis(&mut self) {
        self.lay.hug(ellipsis());
    }

    fn step(&mut self, to: Step, button: crate::button::Button) {
        self.lay.hug(self.state.step_button(button.into_div(), to));
    }

    /// Back one page; disabled on the first.
    pub fn previous(&mut self) {
        let design = crate::use_design();
        let root = button(ButtonVariant::Ghost, ButtonSize::Default)
            .named("pagination-previous")
            .padding_left(move || design.pagination_step_inset())
            .child(icon(Icon::ChevronLeft))
            .child(text("Previous"));
        self.step(Step::Previous, root)
    }

    /// On one page; disabled on the last.
    pub fn next(&mut self) {
        let design = crate::use_design();
        let root = button(ButtonVariant::Ghost, ButtonSize::Default)
            .named("pagination-next")
            .padding_right(move || design.pagination_step_inset())
            .child(text("Next"))
            .child(icon(Icon::ChevronRight));
        self.step(Step::Next, root)
    }

    /// To the first page; disabled on it.
    pub fn first(&mut self) {
        let root = button(ButtonVariant::Ghost, ButtonSize::Default)
            .named("pagination-first")
            .child(icon(Icon::ChevronLeft))
            .child(text("First"));
        self.step(Step::First, root)
    }

    /// To the last page; disabled on it.
    pub fn last(&mut self) {
        let root = button(ButtonVariant::Ghost, ButtonSize::Default)
            .named("pagination-last")
            .child(text("Last"))
            .child(icon(Icon::ChevronRight));
        self.step(Step::Last, root)
    }
}

fn ellipsis() -> Div {
    let design = crate::use_design();
    div()
        .named("pagination-ellipsis")
        .display(Display::Flex)
        .size(move || design.size().default_size)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(icon(Icon::Ellipsis))
}
