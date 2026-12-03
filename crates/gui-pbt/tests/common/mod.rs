//! What every property shares.

/// Print one line with how many cases the run tested (seen with
/// `--nocapture`), then fail the test if the run failed.
pub fn done(report: &ephyra::Report) {
    eprintln!(
        "ephyra summary: {} tests, {} discarded, {} distinct failures, {:?}",
        report.tests,
        report.discarded,
        report.failures.len(),
        report.status
    );
    report.assert_passed();
}
