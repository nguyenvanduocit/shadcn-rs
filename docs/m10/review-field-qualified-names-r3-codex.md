# FIELD-QUALIFIED-NAMES r3, Codex verify (copied by the orchestrator)

PASS. All four adapted repros passed in debug, in debug with `GUI_COLD_CHECK=1`, and in release (4 passed each).

| r2 finding | r3 | Evidence |
|---|---|---|
| 1. Codes changed with mount order | FIXED | With mount orders [A,B], [B,A], [A] and [B], each static body kept its code. Release A was always 14611455600769282891 and B always 15747829262430357059. The unlabelled fn-pointer router had one code; named routes had two stable codes. |
| 2. Two path spellings gave two sites with one code | FIXED | One site row in each build. Release: id 3, code 10342159064061384622, at `crates/gui/tests/../src/hash.rs:19:20`. |
| 3. Identical fns merged only in release | ACCEPTED (D395) | Debug and release both give one unlabelled site. `.named("A")` and `.named("B")` give two sites in both builds, and the codes are stable when the order is reversed. |
| 4. Boxed fn-pointer routes merged | ACCEPTED (D395) | Debug and release both give one site. Named, they give two stable codes. |

The numeric codes differ between debug and release, which fits D395's per-build guarantee. Both builds agree on which
mounts share a site.
