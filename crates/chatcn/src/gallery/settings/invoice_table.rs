//! Gallery for invoice-table.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{Invoice, InvoiceStatus, InvoiceTableProps, invoice_table};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    invoice_table(InvoiceTableProps::default().invoices(vec![
            Invoice::default()
                .id("i1".into())
                .number("INV-001".into())
                .date("2026-12-01".into())
                .amount(30.0)
                .status(InvoiceStatus::PastDue),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Invoice-table", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "invoice-table-filter")?;
    s.frame("changed")?;
    Ok(())
}
