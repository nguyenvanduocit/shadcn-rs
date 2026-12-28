# Public API snapshots

One file per crate (`gui.txt`, `primitives.txt`, `shadcn.txt`), generated from rustdoc JSON by a script in `tools/`. A change to a snapshot is a deliberate API change, committed together with the code (R8, `docs/release-standard.md`).

The snapshot uses the default library features. It includes public items hidden from the HTML manual. Tests and the opt-in `testing` features have their own build configurations.

The `shape` lines record literal construction, private fields and exhaustiveness, including each enum variant's fields. Each type has one importable path. A type defined in a private module uses its public re-export path. Every externally constructible, exhaustive struct needs a reviewed entry and reason in `tools/api_closed_values.tsv`, including tuple and unit structs. Regeneration enforces the same rule as comparison.

```sh
rustup toolchain install nightly-2026-09-07
cargo install --locked cargo-public-api --version 0.53.0
python3 tools/public_api.py
```

Run `python3 tools/public_api.py --write` after an approved API change. Review the three text diffs. The fixture and the workspace comparison run with `python3 -m unittest discover -s tools -p test_public_api.py`.

At RELEASE, `tools/release-check.sh` runs the comparison, the fixtures and the typed-part compiler diagnostics offline. `python3 tools/score.py --release` also checks the snapshots and exits unsuccessfully on a mismatch. Install the pinned tools and cache workspace dependencies before running either gate offline.
