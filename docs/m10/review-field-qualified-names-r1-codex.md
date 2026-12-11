# FIELD-QUALIFIED-NAMES r1, Codex review (copied by the orchestrator)

FAIL — five IMPORTANT findings, all reproduced.
- The Rust repros called the production `Sites` from `crates/gui/tests/poc_fqn_codex.rs`, with real
  `type_name_of_val` output and `gui::heap::COUNTING`. They exited 101 plain and with `GUI_COLD_CHECK=1`.
- The Python repro called the production report aggregator.
- The repro file was deleted.

## 1. [IMPORTANT] Two traits implementing one method name on one type share a site
`canonical_pieces` passes the qualified self through `self_type`, which drops the trait (site.rs:301).
`field::kind_of` reads the same pieces (field.rs:1282), so it loses the difference too.

```rust
trait A { fn card(); }  trait B { fn card(); }  struct Panel;
impl A for Panel { fn card() {} }  impl B for Panel { fn card() {} }
let sa = s.intern_as(Site::ROOT, ty(&<Panel as A>::card), None);
let sb = s.intern_as(Site::ROOT, ty(&<Panel as B>::card), None);
```

Output: `<…Panel as …A>::card / <…Panel as …B>::card => Site(2) / Site(2)`.

## 2. [IMPORTANT] A label containing `>` merges two sites in field reports
`segment` copies the label as written (site.rs:280). The wire keeps parent ids, but `Names.site()` joins segments
with `>` (field_profile.py:594), and `aggregate_stacks()` groups by that string (:1056). So a flat component
labelled `demo::parent>Row` gets the same report key as a `Row` under `demo::parent`.

```python
n = Names(); n.merge({"sites": [(2,0,"app"),(3,2,"demo::parent"),(4,3,"Row@demo::card"),(5,2,"demo::parent>Row@demo::card")]})
s = dict(why=0, phase=2, op=0, count=1, unchanged=0, self_ns=1, max_ns=1)
rows = aggregate_stacks([SimpleNamespace(id=1, names=n, stacks=[dict(s, site=i) for i in (4, 5)])])
assert len(rows) == 2
```

Output: `[(('app>demo::parent>Row@demo::card', 'Unknown', 'Build', 'Setup'), 2)]`, then AssertionError.

## 3. [IMPORTANT] A known generic site allocates below the cap and folds at the cap
`intern_as` looks up the raw `(ty, label)` before it checks the canonical site (site.rs:143).
- Below the cap, an instantiation not seen before takes `new_segment`.
- At the cap, it takes `fold(parent)` without looking for the site the session already knows.

```rust
fn item<T>() {}
let first = s.intern_as(Site::ROOT, ty(&item::<u8>), None);
// item::<u16> → same Site(3) but 3 allocations
// after MAX_SITES pads, item::<u32> → Site(16387) (folded), not Site(3)
```

Output: `generic: Site(3) / Site(3), 3 allocations`; `after cap: Site(3) / Site(16387)`.

## 4. [IMPORTANT] A dropped session keeps its built names forever
`new_segment` calls `Box::leak` (site.rs:187). Dropping `Sites` frees the cache but not the string, and the next
session allocates the same string again.

```rust
for _ in 0..100 { let mut session = Sites::new(); session.intern_as(Site::ROOT, "app::card", Some("Card")); }
```

Output: `100 dropped sessions: 1400 bytes retained`, which is exactly 100 copies of `Card@app::card`.

## 5. [IMPORTANT] A const-generic char splits one component into two canonical paths
`closing` takes the `>` inside a printed char literal for the closing generic delimiter (site.rs:325). So
`canonical_pieces` puts the trailing `'>` into the name, and that brings the report path separator in with no user
label at all.

```rust
fn glyph<const C: char>() {}
site::canonical(ty(&glyph::<'>'>))  // → "…glyph'>"
site::canonical(ty(&glyph::<'x'>))  // → "…glyph"
```
