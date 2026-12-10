use super::*;

/// Unmount identities awaiting a matching mount this frame, plus detector history.
#[derive(Default)]
pub(super) struct WindowDetectors {
    pub(super) history: crate::profile::detect::History,
    removed: [(Site, u64); 32],
    // At most one retained logical row per slot. Controls reuse their buffers.
    rows: [Option<std::rc::Rc<dyn RetiredRows>>; 32],
    row_count: usize,
    len: usize,
    pub(super) finished: u32,
    remounts: u64,
}

pub(crate) trait RetiredRows {
    fn clear_rows(&self);
}

impl<T> RetiredRows for std::cell::RefCell<Vec<T>> {
    fn clear_rows(&self) {
        self.borrow_mut().clear();
    }
}

pub(crate) fn remember_row(save: &mut dyn FnMut() -> std::rc::Rc<dyn RetiredRows>) {
    on!(|f| {
        if let Ok(mut d) = f.detectors.try_borrow_mut() {
            let at = d.row_count;
            if let Some(slot) = d.rows.get_mut(at) {
                *slot = Some(save());
                d.row_count = at.saturating_add(1);
            }
        }
    });
}

impl WindowDetectors {
    fn forget_rows(&mut self) {
        for owner in self.rows.iter_mut().take(self.row_count).filter_map(Option::take) {
            owner.clear_rows();
        }
        self.row_count = 0;
    }

    pub(super) fn clear(&mut self) {
        self.forget_rows();
        let next = self.finished.wrapping_add(1);
        *self = Self::default();
        self.finished = next;
    }

    pub(super) fn finish(&mut self, r: &mut FrameRecord, entries: &[super::super::tally::Entry], area: u64) {
        r.set_count(Count::Remounts, self.remounts);
        let v = crate::profile::detect::frame_end(&self.history, r, entries, area);
        r.detectors = v.fired;
        self.history.push(r, v.met);
        self.finished = self.finished.wrapping_add(1);
        self.len = 0;
        self.remounts = 0;
        self.forget_rows();
    }
}

pub(crate) fn row_epoch() -> u32 {
    on!(|f| f.detectors.try_borrow().map_or(0, |d| d.finished)).unwrap_or(0)
}

pub(crate) fn mounted(site: Site, namespace: u64, cause: Cause) {
    on!(|f| {
        if let Ok(mut d) = f.detectors.try_borrow_mut() {
            let len = d.len;
            if let Some(keys) = d.removed.get_mut(..len)
                && let Some(at) = keys.iter().position(|k| *k == (site, namespace))
            {
                keys.swap(at, len.saturating_sub(1));
                d.len = len.saturating_sub(1);
                d.remounts = d.remounts.saturating_add(1);
                f.profiler
                    .count(Key::new(site, cause, Phase::Build, Op::Remount), 0, 1, 0);
            }
        }
    });
}

pub(crate) fn unmounted(site: Site, namespace: u64) {
    on!(|f| {
        if let Ok(mut d) = f.detectors.try_borrow_mut() {
            let len = d.len;
            if let Some(slot) = d.removed.get_mut(len) {
                *slot = (site, namespace);
                d.len = len.saturating_add(1);
            }
        }
        f.profiler
            .count(Key::new(site, f.cause.get(), Phase::Build, Op::Unmount), 0, 1, 0);
    });
}
