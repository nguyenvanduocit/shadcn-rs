You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family reviews the same change in parallel.

## STRICTLY READ-ONLY
- Do not edit files or change git state.
- You may run `cargo test -p shadcn` or narrow tests, and `cargo build`.
- Never run `cargo clean`. Never delete under `target/`.
- Other agents are editing `crates/gui/src/value.rs`, `layout/`, `gpu/`, `window.rs`, `clock.rs`, `motion.rs`, `paint.rs` and `app.rs`. Ignore churn there.

## The change (task V4: binary size)
1. Root `Cargo.toml`: a new `[profile.dist]` that inherits release, with thin LTO, `codegen-units = 1` and `strip`.
2. `crates/gui/src/text/fonts.rs`: `const INTER` is now `static INTER`, so the font bytes are embedded once (they were twice).
3. irosashi (the syntax highlighter):
   - `crates/shadcn/Cargo.toml`: `default-features = false`, plus a `serde_json` build-dependency.
   - `crates/shadcn/build.rs` is new. It runs `cargo metadata --offline` to locate the irosashi package, then writes `include_bytes!` for 22 grammars and 2 themes.
   - `crates/shadcn/src/code_block/highlighter.rs`: `build_highlighter()` loads those grammars and themes.
   - `crates/shadcn/src/code_block/highlighter/tests.rs`: golden hashes per language, captured on the full bundle.

The implementer reports:
- The release docs binary went from 59.08 MB to 50.72 MB.
- `cargo test -p shadcn` passes.
- `verdict/run.sh code-block` exits 1 while no demo is below its baseline. The implementer did not investigate this.

See `git diff` and the untracked files listed above.

## Look at, at least
- **The build script.** Is it robust?
  - It shells out to `cargo metadata` from `build.rs`: the `CARGO` env var, `--offline`, vendored or registry sources, `cargo package` and publish, a path to `../../Cargo.lock` that won't exist when published, rerun-if-changed correctness, and build time.
  - Is there a better design? For example: vendoring the JSON into `crates/shadcn/assets/`; irosashi exposing selected assets through features; or `DEP_` metadata.
  - Rank the alternatives by robustness.
- **Highlighting coverage.** Do the golden tests really prove it is unchanged for the listed languages? Does anything in the app highlight a language that was dropped? Check the docs examples' code fences and `ALIASES`.
- **`static` vs `const`.** Is the change correct, and is it applied wherever else the font is used? Geist Mono was left as `const`.
- **The `dist` profile.** Is it sane? Is it wired into anything (CI, scripts), or does it need to be?
- **`run.sh` exit 1.** Is it pre-existing or caused by this change? Read `crates/shadcn/verdict/run.sh` and `compare.mjs`. Do not rerun the full verdict unless it is cheap.

## Classify
Tag every finding as systemic, architectural, long-term or minor. Name the root cause for systemic and architectural findings.

## Final answer
PASS or FAIL, then findings ranked important / nit / out-of-scope, each with file:line and a concrete failure scenario. Be concise.

