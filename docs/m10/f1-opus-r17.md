# F1 review r17 hunt — Opus (a132013360fad2b5b). FAIL 3 systemic, run (full code in task output).
Root (shared): engine-owned live objects keep interior state outside the registry, reachable via & in a check; writes go to no overlay; gui_tls::watch sees only registry slots. Guards are per method (Views::spawn checks forking(); Root::resolve doesn't) or per type (seal's dyn Any / Copied).
I1: Root::resolve in a check on a poisoned live root: poisoned.set(false), create (fork id), life.id.set(fork id) (component.rs:1609,1627-1631) → restore doesn't touch Root Cells → live resolve finds no instance (2072) → Element::Empty forever. poison() (1655-1681) writes same cells.
I2: impl ForkPointee for dyn Any (engine.rs:1065) + Rc<T: ForkPointee> (1124) → Rc<RefCell<Option<Root>>> as Rc<dyn Any>; ForkMap::get lends live (1766) → check takes live root.
I3: Copied<T: Copy> admits &'static Cell<u32> (engine.rs:1074-1077) → check sets live cell to 99.
Plausible: second I1 path via poison() in check; Views ownerless owned_by_window result ignored (view.rs:491-512), no debug panic; ColdFrame::drop teardown while unwinding.
NIT: Root moved between windows unmounts with creator window; inert() arms all correct; continuing disposal found no registry path.
