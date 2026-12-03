//! Composed shadcn views. Install the shadcn theme in the parent scope before mounting them.

#![forbid(unsafe_code)]

mod datatable_drag_and_drop_04;
mod features_section_22;

pub use datatable_drag_and_drop_04::{Task, TaskPriority, TaskStatus, datatable_drag_and_drop_04};
pub use features_section_22::features_section_22;
