//! D443 admission for the user dispatcher. Built-ins go straight to
//! View, which is private to the engine. There is no opt-out on a user run.
//! Only the engine supplies the answer slot. It remains stable until the
//! next pass, including when the vector grows (D441).
use super::{Identity, LayoutInput, NodeCache, Reads, Size};
use std::panic::Location;

const PLACED: u8 = u8::MAX;

/// Owned by the parent dispatcher. Children reset lazily in begin_pass.
#[derive(Default)]
pub struct Runs {
    pass: u64,
    sequence: u32,
}

/// Admission state for one call to a user layout.
pub struct Run {
    pub(in super::super) pass: u64,
    sequence: u32,
    layout: &'static str,
    fault: Option<Fault>,
}

/// Class 50, retained until the dispatcher discards this run.
#[derive(Debug)]
pub struct Fault {
    /// User layout type.
    pub layout: &'static str,
    /// Child index in the layout.
    pub child: usize,
    /// First proposal, represented by its projected entry.
    pub first: LayoutInput,
    /// Refused proposal.
    pub second: LayoutInput,
    /// The user's second call.
    pub site: &'static Location<'static>,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "class 50: {} asked child {} twice in one run. First {:?}, then {:?} at {}. Read content_widths first and ask at the final proposal.",
            self.layout, self.child, self.first, self.second, self.site
        )
    }
}

impl Runs {
    /// Begin the next sequential run without visiting any children.
    pub fn begin(&mut self, pass: u64, layout: &'static str) -> Run {
        if self.pass != pass {
            self.pass = pass;
            self.sequence = 0;
        }
        // A run consumes at least one execution of its parent per pass.
        self.sequence = self.sequence.saturating_add(1);
        Run {
            pass,
            sequence: self.sequence,
            layout,
            fault: None,
        }
    }
}

impl Run {
    /// Before touching the child or consulting its cache for this call.
    /// Output demand may escalate. It is the proposal that must agree.
    // Keep the common stamp check inline. Passing the entire proposal
    // out of line on every first ask alone exceeds the D443 budget.
    #[inline(always)]
    #[track_caller]
    pub fn check(
        &mut self,
        cache: &mut NodeCache,
        child: usize,
        p: &LayoutInput,
        floor: Size<f32>,
    ) -> Result<(), Size<f32>> {
        cache.begin_pass(self.pass);
        if self.fault.is_some() {
            return Err(p.known_dimensions.unwrap_or(floor));
        }
        if cache.asked_in == self.sequence {
            return self.repeated(cache, child, p, floor);
        }
        Ok(())
    }

    #[inline(never)]
    #[track_caller]
    fn repeated(
        &mut self,
        cache: &NodeCache,
        child: usize,
        p: &LayoutInput,
        floor: Size<f32>,
    ) -> Result<(), Size<f32>> {
        let prior = if cache.first == PLACED {
            cache.layout.as_ref().map(|(k, a)| (*k, a.input))
        } else {
            cache.sizes.get(usize::from(cache.first)).map(|(k, a)| (*k, a.input))
        };
        if let Some((id, first)) = prior {
            let candidate = LayoutInput {
                axis: first.axis,
                run_mode: first.run_mode,
                ..*p
            };
            if id.matches(Identity::new(&candidate, Reads::ALL).demand(id.wants_baselines)) {
                return Ok(());
            }
        }
        self.fault = Some(Fault {
            layout: self.layout,
            child,
            first: prior.map_or(*p, |(_, first)| first),
            second: *p,
            site: Location::caller(),
        });
        Err(p.known_dimensions.unwrap_or(floor))
    }

    /// Record the first answer, from either lookup or insertion. None
    /// names the placement entry. Later escalations keep the first mask.
    #[inline]
    pub fn answered(&self, cache: &mut NodeCache, at: Option<usize>) {
        if cache.asked_in != self.sequence {
            cache.asked_in = self.sequence;
            cache.first = match at {
                None => PLACED,
                Some(slot) if slot < usize::from(PLACED) => u8::try_from(slot).unwrap_or_default(),
                Some(slot) => Self::retain_overflow(cache, slot),
            };
        }
    }

    #[cold]
    fn retain_overflow(cache: &mut NodeCache, slot: usize) -> u8 {
        // D441 can temporarily exceed even 255 entries. Reserve index
        // zero by exchanging entries, without evicting either answer.
        if let Some((head, tail)) = cache.sizes.split_at_mut_checked(slot)
            && let (Some(first), Some(entry)) = (head.first_mut(), tail.first_mut())
        {
            std::mem::swap(first, entry);
            cache.mark(0);
        }
        0
    }

    /// The dispatcher must consume the verdict before publishing any
    /// placements. On failure P2 hides the children and reports once.
    #[must_use = "discard all placements if the run faulted"]
    pub fn finish(self) -> Option<Fault> {
        self.fault
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use taffy::{AvailableSpace, LayoutOutput, RequestedAxis, RunMode};

    fn proposal(width: f32, height: Option<f32>) -> LayoutInput {
        LayoutInput {
            run_mode: RunMode::ComputeSize,
            axis: RequestedAxis::Both,
            known_dimensions: Size {
                width: Some(width),
                height,
            },
            available_space: Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::MaxContent,
            },
            ..LayoutInput::HIDDEN
        }
    }

    // This is the user edge at depth one. The fault has to precede both
    // the child call and the lookup, even when both answers are warm.
    #[test]
    fn solver_second_question_is_refused() {
        for warm in [false, true] {
            for layout in [false, true] {
                for block in [false, true] {
                    let mut cache = NodeCache::default();
                    let first = proposal(120., None);
                    let mut second = if block {
                        proposal(120., Some(88.))
                    } else {
                        proposal(121., None)
                    };
                    let out = LayoutOutput::from_outer_size(Size {
                        width: 120.,
                        height: 87.,
                    });
                    if warm {
                        cache.put(&second, &out, false, Reads::ALL);
                    }
                    cache.put(&first, &out, false, Reads::ALL);
                    if layout {
                        second.run_mode = RunMode::PerformLayout;
                    }
                    let mut passes = Runs::default();
                    let mut run = passes.begin(1, "Solver");
                    let floor = Size { width: 1., height: 5. };
                    let mut calls = 0;
                    for p in [first, second] {
                        match run.check(&mut cache, 3, &p, floor) {
                            Ok(()) => {
                                calls += 1;
                                run.answered(&mut cache, Some(usize::from(warm)));
                            }
                            Err(size) => assert_eq!(
                                size,
                                Size {
                                    width: if block { 120. } else { 121. },
                                    height: if block { 88. } else { 5. }
                                }
                            ),
                        }
                    }
                    assert_eq!(calls, 1);
                    let fault = run.finish().expect("the run cannot publish");
                    assert_eq!(
                        (fault.layout, fault.child, fault.first, fault.second),
                        ("Solver", 3, first, second)
                    );
                    assert_eq!(fault.site.file(), file!());
                    assert!(fault.site.line() > 0);
                }
            }
        }
    }

    #[test]
    fn one_projection_allows_escalation_and_new_runs() {
        let mut cache = NodeCache::default();
        let mut passes = Runs::default();
        let mut first = proposal(20., None);
        first.axis = RequestedAxis::Horizontal;
        cache.put(
            &first,
            &LayoutOutput::from_outer_size(Size::ZERO),
            false,
            Reads::default(),
        );
        let mut run = passes.begin(1, "Wrap");
        for mut p in [first, proposal(20., Some(5.)), proposal(20., Some(88.))] {
            if p.known_dimensions.height == Some(88.) {
                p.run_mode = RunMode::PerformLayout;
            }
            assert!(run.check(&mut cache, 0, &p, Size::ZERO).is_ok());
            run.answered(&mut cache, Some(0));
        }
        assert!(run.finish().is_none());
        for pass in [1, 2] {
            let mut next = passes.begin(pass, "Wrap");
            assert!(next.check(&mut cache, 0, &proposal(30., None), Size::ZERO).is_ok());
            assert!(next.finish().is_none());
        }
    }

    #[test]
    fn content_widths_uses_the_pair_and_leaves_admission_free() {
        use super::super::super::{Measure, MeasureReads, Measured, Node, Stats};
        struct Word;
        impl Measure for Word {
            type Cx = ();
            fn reads(&self) -> MeasureReads {
                MeasureReads::WIDTH_ONLY
            }
            fn measure(&self, _: &mut (), _: Size<Option<f32>>, space: Size<AvailableSpace>) -> Measured {
                Measured::size(Size {
                    width: if space.width == AvailableSpace::MinContent {
                        24.
                    } else {
                        60.
                    },
                    height: 20.,
                })
            }
        }
        let mut children = [Node::new(taffy::Style::<String>::default(), Some(Word))];
        let mut stats = Stats::default();
        let mut run = Runs::default().begin(3, "Flow");
        for _ in 0..4 {
            assert_eq!(run.content_widths(&mut children, 0, &mut (), &mut stats), (24., 60.));
        }
        assert_eq!(stats.misses, 1);
        assert_eq!(children[0].intrinsic_entries(), 1);
        assert!(
            run.check(&mut children[0].cache, 0, &proposal(36., None), Size::ZERO)
                .is_ok()
        );
        assert!(run.finish().is_none());
    }

    #[test]
    fn placement_and_overflow_entries_retain_the_first_mask() {
        for placement in [false, true] {
            let mut cache = NodeCache::default();
            let mut run = Runs::default().begin(4, "Doubler");
            let mut p = proposal(256., None);
            let out = LayoutOutput::from_outer_size(Size::ZERO);
            if placement {
                p.run_mode = RunMode::PerformLayout;
            }
            assert!(run.check(&mut cache, 1, &p, Size::ZERO).is_ok());
            if !placement {
                for w in 0..256u16 {
                    cache.put(&proposal(f32::from(w), None), &out, false, Reads::ALL);
                }
            }
            cache.put(&p, &out, false, Reads(Reads::LIMIT));
            run.answered(&mut cache, (!placement).then_some(256));
            let mut other = proposal(256., Some(100.));
            assert!(run.check(&mut cache, 1, &other, Size::ZERO).is_ok());
            other.available_space.height = AvailableSpace::Definite(101.);
            assert!(run.check(&mut cache, 1, &other, Size::ZERO).is_err());
            assert!(run.finish().is_some());
        }
    }

    #[test]
    fn stamp_footprint() {
        // NodeCache was 368 bytes with the test-only fields before K2, at
        // most 376 after it, and 408 (+32) since a node holds its table
        // grids (D468 A1, 1a9b45bb: `grid`, `last_grid`, the `grids` Vec).
        assert!(size_of::<NodeCache>() <= 408, "{}", size_of::<NodeCache>());
    }

    #[inline(never)]
    fn workload<const RULE: bool>(children: &mut [NodeCache], questions: usize, pass: u64) -> u64 {
        let mut runs = Runs::default();
        let mut run = runs.begin(pass, "Many");
        let p = proposal(120., None);
        let mut accepted = 0u64;
        for (i, node) in children.iter_mut().enumerate().take(questions) {
            // A cold pass. Both arms execute the same first size query.
            if RULE {
                if run.check(node, i, &p, Size::ZERO).is_err() {
                    break;
                }
            } else {
                node.begin_pass(pass);
            }
            let output = LayoutOutput::from_outer_size(p.known_dimensions.unwrap_or(Size::ZERO));
            node.put(&p, &output, false, Reads::ALL);
            if RULE {
                run.answered(node, Some(0));
            }
            accepted = accepted.saturating_add(1);
        }
        assert!(run.finish().is_none());
        std::hint::black_box(accepted)
    }

    fn measure<const RULE: bool>(n: usize, k: usize) -> u64 {
        let mut nodes = vec![NodeCache::default(); n];
        // Pre-allocate exactly the same storage for the two cold runs.
        for node in nodes.iter_mut().take(k) {
            node.sizes.reserve_exact(1);
        }
        let mut counter = crate::instructions::Instructions::start().expect("instruction counter");
        let (calls, allocs) = crate::heap::allocations(|| workload::<RULE>(&mut nodes, k, 1));
        let instr = counter.read().expect("retired instructions");
        assert_eq!(usize::try_from(calls).ok(), Some(k));
        assert_eq!(allocs, 0);
        std::hint::black_box(&nodes);
        instr
    }

    #[test]
    #[ignore = "deterministic USER-LAYOUT-MEASURE harness, release, one thread"]
    fn user_layout_measure() {
        // Initialise per-thread measurement and cache precision state
        // outside the cold tree, just as on a worker's subsequent frames.
        let mut warm = [NodeCache::default()];
        workload::<true>(&mut warm, 1, 1);
        fn median<const RULE: bool>(n: usize, k: usize) -> u64 {
            let mut runs = std::array::from_fn::<_, 7, _>(|_| measure::<RULE>(n, k));
            runs.sort_unstable();
            runs[3]
        }
        let off = median::<false>(10_000, 10_000);
        let on = median::<true>(10_000, 10_000);
        let a = median::<true>(1_000, 16);
        let b = median::<true>(100_000, 16);
        println!(
            "USER-LAYOUT-MEASURE cold 10000: alloc 0 questions 10000 instr {on} unchecked {off} small {a} large {b} node_bytes {}",
            size_of::<NodeCache>()
        );
        assert!(on.saturating_sub(off) <= 250_000);
        assert!(a.abs_diff(b).saturating_mul(100) <= a);
    }
}
