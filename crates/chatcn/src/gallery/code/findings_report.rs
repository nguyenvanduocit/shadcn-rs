//! Findings report: a review of a billing service with four findings, the critical one open; then scanning,
//! fixed with its diff, a failed fix, a clean scan, loading and a broken scan.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::code::{Finding, FindingKind, FindingStatus, FindingsReportProps, ScanStatus, Severity, findings_report};
use crate::gallery::{click_named, example, page_frame};

fn findings() -> Vec<Finding> {
    vec![
        Finding::new("sqli", "Invoice lookup builds SQL from the query string", Severity::Critical, "src/invoices/repo.ts", 42)
            .kind(FindingKind::Security)
            .code(Some("export async function byId(id: string) {\n  return db.query(\n    `SELECT * FROM invoices WHERE id = ${id}`,\n  );\n}".to_owned()))
            .code_start(40)
            .repro(Some("curl 'localhost:3000/api/invoices?id=1%20OR%201%3D1'".to_owned())),
        Finding::new("double", "A retried webhook refunds twice", Severity::High, "src/webhooks/refund.ts", 88),
        Finding::new("n1", "Customer list runs one query per row", Severity::Medium, "src/customers/list.ts", 17)
            .kind(FindingKind::Performance),
        Finding::new("log", "Card last four written to logs", Severity::Low, "src/payments/log.ts", 9).kind(FindingKind::Security),
    ]
}

const FIX: &str = "--- a/src/invoices/repo.ts\n+++ b/src/invoices/repo.ts\n@@ -40,5 +40,5 @@\n export async function byId(id: string) {\n   return db.query(\n-    `SELECT * FROM invoices WHERE id = ${id}`,\n+    'SELECT * FROM invoices WHERE id = $1', [id],\n   );\n }\n";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = findings_report(FindingsReportProps::new("Review of billing-service", findings()))
            .default_open_id("sqli")
            .on_fix(|_| {})
            .on_dismiss(|_, _| {})
            .on_open_file(|_, _| {});
        let mut fixed = findings();
        if let Some(f) = fixed.first_mut() {
            f.status = FindingStatus::Fixed;
            f.fix_patch = Some(FIX.to_owned());
        }
        if let Some(f) = fixed.get_mut(1) {
            f.status = FindingStatus::FixFailed;
            f.fix_error = Some(
                "The refund tests failed after the change. Run pnpm test refunds and share the output.".to_owned(),
            );
        }
        let col = |e: Element| div().width(420.0).child(e);
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(16.0)
            .align_items(Align::Start)
            .child(col(findings_report(
                FindingsReportProps::new("Scanning", findings().into_iter().take(2).collect())
                    .status(ScanStatus::Scanning)
                    .scanned(Some((14, 40))),
            )
            .into_element()))
            .child(col(findings_report(FindingsReportProps::new("Fixes", fixed))
                .default_open_id("sqli")
                .default_filter(crate::code::FindingsFilter::default().resolved(true))
                .on_fix(|_| {})
                .on_reopen(|_| {})
                .into_element()))
            .child(col(
                findings_report(FindingsReportProps::new("Clean", Vec::new())).into_element()
            ))
            .child(col(findings_report(
                FindingsReportProps::new("Loading", Vec::new()).status(ScanStatus::Loading),
            )
            .into_element()))
            .child(col(findings_report(
                FindingsReportProps::new("Broken", Vec::new())
                    .status(ScanStatus::Error)
                    .error(Some(
                        "The scanner could not clone the repository. Check the deploy key, then try again.".to_owned(),
                    )),
            )
            .on_retry(|| {})
            .into_element()));
        page_frame(
            "Findings report",
            "Bug and security findings by severity, with the line, a repro and fix or dismiss.",
            [
                example("Findings report", div().width(640.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Filter to Critical, then fold the open finding.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "findings-report-filter")?;
    s.frame("critical only")?;
    click_named(s, "finding-row")?;
    s.frame("folded")?;
    Ok(())
}
