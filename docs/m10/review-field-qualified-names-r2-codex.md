# FIELD-QUALIFIED-NAMES r2, Codex verify (copied by the orchestrator)

FAIL. All five of the Codex r1 repros are FIXED under D392/D393, and the release `field_obs_measure` gives
`field_alloc` 0 in all 5 cases. Four NEW IMPORTANT findings, all reproduced.

## r1 verification
| r1 repro | Result | Evidence |
|---|---|---|
| Two trait methods named `card` | FIXED | ids 3 and 4, two codes |
| A label holding `>` collides with a nested path | FIXED | Python printed `app>parent>Row` twice, but the code paths differ and `aggregate_stacks` gives 2 rows |
| A known generic key allocates or folds at the cap | FIXED | `Site(2)`/`Site(3)`; a repeat returns `Site(2)` below and at the 16,384 cap; a new key folds; 0 allocations |
| A dropped session keeps names | FIXED | `100 dropped: 0 bytes` |
| A const-generic `'>'` | FIXED | two codes |

**Also held:**
- A hide/show remount keeps one row.
- A fn and its import alias through one wrapper give one row.
- A `#[track_caller]` wrapper called at two columns records both locations.
- `SiteName::at()` scrubs an absolute path to `crates/gui/tests/…:44:13`.

## NEW IMPORTANT
1. **One build gives different routes the same code across sessions.**
   - `ord` is set in first-mount order (site.rs:423), and `code` hashes it (site.rs:162). Python aggregates by code
     (field_profile.py:1117).
   - Two `fn() -> Element` routes went through one constructor. In an A-only session and a B-only session, both got
     code `7357677223753390468`. `[A, B]` and `[B, A]` swap which body each code means.
   - The Claude reviewer found this too.
2. **Two sites under one parent can get one code after path scrubbing, in one session.**
   - The `ord` map compares the raw `Location` (site.rs:423), but `code()` hashes the scrubbed file (field.rs:160).
   - The same caller fixture was included through a relative and an absolute `#[path]` and forwarded through
     `#[track_caller]`. Both raw locations got `ord` 0, so sites 3 and 4 both emit code `719466049806703115`.
3. **Two separately defined but identical functions merge into one site in release.**
   - `fn identical_a/identical_b() -> Element { text("same") }` get the same address in an optimised binary, so their
     keys are equal (once.rs:70, site.rs:70).
   - Release gives site ids `[3]`; debug gives `[3, 4]`.
4. **Boxed fn pointers merge routes with different output.**
   - The public constructor accepts `Box<fn() -> Element>`, and the `fn_address` downcast gives 0 for that type
     (once.rs:21).
   - So at one caller, boxed A and B routes (rendering "alpha" and "beta") have equal keys. This reproduces in debug
     and release: one body row, name `Box`, one code.
   - The same holds for any type-erased body, for example `Box<dyn Fn() -> E>`.
