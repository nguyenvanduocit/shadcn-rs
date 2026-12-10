//! Retired instructions of the calling thread, on Apple silicon.
//!
//! XNU's `thread_selfcounts` (`<sys/thread_selfcounts.h>`) hands an
//! unprivileged thread its own retired instructions and cycles (flavor
//! `THSC_CPI`). Intel Macs and macOS virtual machines refuse it, and the
//! caller then falls back to the whole process.

use std::ffi::c_int;

/// `THSC_CPI`: the flavor that writes `{ instructions, cycles }`.
const THSC_CPI: c_int = 1;

#[expect(
    unsafe_code,
    reason = "ADR-0029 site 21: thread_selfcounts's signature in sys/thread_selfcounts.h"
)]
// SAFETY: thread_selfcounts(kind, buffer, size) writes at most `size` bytes to
// `buffer` during the call and keeps neither. The exclusive reference to a
// `[u64; 2]` is aligned, writable, and `size` is passed as its exact length,
// which is what the CPI flavor writes (two `uint64_t`). The declaration is
// private; `thread_instructions` is its only caller and fixes `kind` to
// THSC_CPI (1) and `size` to 16, so no other pair reaches it. The symbol is
// exported by libsystem_kernel since macOS 11 (MacOSX11.0.sdk's
// libsystem_kernel.tbd) and Big Sur's XNU implements selector 1, so the
// binary loads and runs on every macOS this workspace supports.
unsafe extern "C" {
    safe fn thread_selfcounts(kind: c_int, buffer: &mut [u64; 2], size: usize) -> c_int;
}

/// Instructions the calling thread has retired so far (user and kernel on its
/// behalf), `None` where the OS refuses (Intel, a virtual machine) or reports
/// nothing.
#[must_use]
pub fn thread_instructions() -> Option<u64> {
    let mut counts = [0_u64; 2];
    let size = size_of_val(&counts);
    if thread_selfcounts(THSC_CPI, &mut counts, size) != 0 {
        return None;
    }
    // Intel Macs succeed with zeros.
    (counts[0] != 0).then_some(counts[0])
}
