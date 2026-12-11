# CHECK-SLIM r1: findings (Codex FAIL; the reviewer could not write its report, copied here)

K1 [IMPORTANT] Root-only triggers are skipped: with `Cargo.toml` (or Cargo.lock, rust-toolchain.toml,
   .cargo/config.toml) the only changed path, `$crates` is empty and the guard at tools/check.sh:157 skips the whole
   workspace check before `chatcn_reason` runs. Fix: when `chatcn_reason` fires, run the workspace check (with
   chatcn) even if no crate is touched; add a fixture test that drives the step decision, not only the helper.
K2 [IMPORTANT] A rename hides a removed chatcn file: `git diff --name-only` lists only the destination
   (check.sh:106), so moving a chatcn module out of crates/chatcn/ fires no trigger. Fix: `--no-renames` (or
   `--name-status` and both ends) wherever changed paths are listed.
K3 Filenames with spaces defeat the content triggers (check.sh:49, :53): word splitting. Fix: NUL-separated lists
   (`git diff -z`, `while IFS= read -r -d ''`) or arrays; a fixture with a space in the name.
K4 Same word-split in the stamp (check.sh:67): two `deleted` entries for one file with a space → a stale PASS can be
   reused. Fix with the same list handling; fixture.
K5 Agent keys that target-dir maps to the same dir (`review.a`, `review_a`) share the stamp. Fix: put the raw
   SHADCN_RS_AGENT key in the stamp hash.
