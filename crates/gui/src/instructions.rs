//! Retired instructions, counted beside time (ADR-0023): a frame's time
//! moves 35% between runs of unchanged code on a laptop (ADR-0008), its
//! instructions a few tenths of a percent, so a bench compares by them when
//! both runs have them.
//!
//! What is counted depends on what the OS lets a process read without
//! privileges or `unsafe` in this workspace:
//! - **Linux**: the calling thread, user space only, through `perf_event_open`
//!   (`perf-event`). It needs `kernel.perf_event_paranoid` at 2 or below
//!   and a CPU whose counters the kernel exposes (a VM may not).
//! - **macOS, Apple silicon**: the calling thread (user and kernel on its
//!   behalf), from XNU's `thread_selfcounts`, which needs no root. Its one
//!   FFI declaration lives in `gui-display` (ADR-0029, site 21).
//! - **macOS, where that is refused** (Intel, a VM): the whole process (every
//!   thread), from `proc_pid_rusage`'s `ri_instructions` (`libproc`).
//! - elsewhere: not counted.

/// A source of retired-instruction counts; [`Instructions::read`] is the
/// count since it was made.
pub struct Instructions {
    inner: Inner,
    start: u64,
}

#[cfg(target_os = "linux")]
struct Inner(perf_event::Counter);

#[cfg(target_os = "macos")]
enum Inner {
    /// The thread that started it.
    Thread(std::thread::ThreadId),
    Process(i32),
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
struct Inner;

impl Instructions {
    /// Start counting; why not, when this OS or machine cannot.
    pub fn start() -> Result<Self, String> {
        let mut inner = Inner::open()?;
        let start = inner.read()?;
        Ok(Self { inner, start })
    }

    /// Instructions retired since [`Self::start`], `None` when the counter
    /// could not be read.
    pub fn read(&mut self) -> Option<u64> {
        self.inner.read().ok().map(|n| n.saturating_sub(self.start))
    }

    /// What the count covers.
    #[must_use]
    pub fn scope(&self) -> &'static str {
        self.inner.scope()
    }
}

#[cfg(target_os = "linux")]
impl Inner {
    fn scope(&self) -> &'static str {
        "this thread, user space"
    }

    fn open() -> Result<Self, String> {
        let mut builder = perf_event::Builder::new().kind(perf_event::events::Hardware::INSTRUCTIONS);
        builder.exclude_kernel(true).exclude_hv(true);
        let mut counter = builder.build().map_err(|e| {
            format!("perf_event_open: {e} (kernel.perf_event_paranoid above 2, or no hardware counters in this VM)")
        })?;
        counter.enable().map_err(|e| format!("perf_event enable: {e}"))?;
        Ok(Self(counter))
    }

    fn read(&mut self) -> Result<u64, String> {
        self.0.read().map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
impl Inner {
    fn open() -> Result<Self, String> {
        if gui_display::thread_instructions().is_some() {
            return Ok(Self::Thread(std::thread::current().id()));
        }
        let pid = i32::try_from(std::process::id()).map_err(|e| e.to_string())?;
        Ok(Self::Process(pid))
    }

    fn scope(&self) -> &'static str {
        match self {
            Self::Thread(_) => "this thread, user and kernel",
            Self::Process(_) => "the whole process (per-thread counts refused: Intel or a VM)",
        }
    }

    fn read(&mut self) -> Result<u64, String> {
        match self {
            Self::Thread(owner) => {
                // The counter is the calling thread's, so a read elsewhere
                // would be another thread's count against this baseline.
                if std::thread::current().id() != *owner {
                    return Err("read on another thread than the one it started on".to_owned());
                }
                gui_display::thread_instructions().ok_or_else(|| "thread_selfcounts".to_owned())
            }
            Self::Process(pid) => libproc::pid_rusage::pidrusage::<libproc::pid_rusage::RUsageInfoV4>(*pid)
                .map(|r| r.ri_instructions)
                .map_err(|e| format!("proc_pid_rusage: {e}")),
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
impl Inner {
    fn scope(&self) -> &'static str {
        "nothing"
    }

    fn open() -> Result<Self, String> {
        Err("retired instructions are counted on Linux and macOS only".to_owned())
    }

    fn read(&mut self) -> Result<u64, String> {
        Err("not counted".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(n: u64) -> u64 {
        (0..n).fold(0_u64, |x, i| std::hint::black_box(x.wrapping_add(i ^ (x >> 3))))
    }

    /// A counter that moved to another thread reads nothing, and says why,
    /// rather than a count of the new thread against the old baseline.
    #[test]
    fn moving_a_counter_preserves_its_baseline() {
        std::hint::black_box(work(1_000_000));
        let Ok(mut counter) = Instructions::start() else { return };
        if !counter.scope().starts_with("this thread") {
            return;
        }
        std::hint::black_box(work(1_000_000));
        let before = counter.read();
        assert!(before.is_some_and(|n| n > 1_000_000), "{before:?}");
        let (after, why) = std::thread::spawn(move || {
            let after = counter.read();
            (after, counter.inner.read().err().unwrap_or_default())
        })
        .join()
        .expect("reader finished");
        assert_eq!(after, None, "a read on another thread is not a number");
        assert!(why.contains("another thread than the one it started on"), "{why}");
    }

    /// A thread spinning beside the caller does not move the caller's count
    /// (GPUI's `calling_thread_instructions_exclude_other_threads`). Only
    /// where the scope is a thread; the process-wide fallback cannot.
    #[test]
    fn other_threads_do_not_move_the_calling_threads_count() {
        let Ok(mut c) = Instructions::start() else {
            return;
        };
        #[cfg(target_os = "macos")]
        let expected = gui_display::thread_instructions().is_some();
        #[cfg(not(target_os = "macos"))]
        let expected = c.scope().starts_with("this thread");
        if !expected {
            eprintln!("process-wide here ({}): thread exclusion not testable", c.scope());
            return;
        }
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let spinner = std::thread::spawn(move || {
            let mut x = 0_u64;
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                x = std::hint::black_box(work(10_000).wrapping_add(x));
            }
            x
        });
        let before = c.read().expect("read on the starting thread");
        std::thread::sleep(std::time::Duration::from_millis(100));
        let idle = c.read().expect("read on the starting thread").saturating_sub(before);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let spun = spinner.join().expect("spinner finished");
        assert!(spun != 0, "the spinner did not run");
        assert!(
            idle < 1_000_000,
            "a sleeping caller counted {idle} while another thread spun"
        );
    }

    /// The scope is named, and on Apple silicon it is the thread.
    #[test]
    #[cfg(target_os = "macos")]
    fn macos_counts_the_thread_where_the_os_allows() {
        let Ok(c) = Instructions::start() else { return };
        if gui_display::thread_instructions().is_some() {
            assert!(c.scope().starts_with("this thread"), "{}", c.scope());
        }
    }

    /// Where the counter can be read, ten times the work is about ten times
    /// the instructions, and the same work about the same count.
    #[test]
    fn instructions_follow_the_work() {
        let Ok(mut c) = Instructions::start() else {
            eprintln!(
                "instructions not counted here: {}",
                Instructions::start().err().unwrap_or_default()
            );
            return;
        };
        let mut take = |n| {
            let before = c.read().unwrap_or(0);
            std::hint::black_box(work(n));
            c.read().unwrap_or(0).saturating_sub(before)
        };
        let small = take(1_000_000);
        let again = take(1_000_000);
        let large = take(10_000_000);
        assert!(small > 1_000_000, "{small} for a million steps");
        assert!(large > small);
        if c.scope().starts_with("the whole process") {
            // Other tests run beside this one in the same process.
            return;
        }
        let ratio = crate::convert::u64_to_f64(large) / crate::convert::u64_to_f64(small.max(1));
        assert!((8.0..12.0).contains(&ratio), "{large} / {small} = {ratio}");
        let drift = crate::convert::u64_to_f64(small.abs_diff(again)) / crate::convert::u64_to_f64(small);
        assert!(drift < 0.05, "the same work counted {small} then {again}");
    }
}
