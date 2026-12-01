# API round 1 — Codex

**FAIL.** Two IMPORTANT findings affect the first-release API freeze.

## 1. IMPORTANT — a public struct can lose its constructor without changing the snapshot

Systemic, failure classes 11 and 28. An app can construct a public struct whose fields are all public. Adding even one private field breaks every such literal. This matters for options structs such as `CodeBlockContentProps` at `crates/shadcn/src/code_block.rs:410`.

The snapshot generator gets the rustdoc JSON at `tools/public_api.py:48`. Its renderer emits the same public field and struct signatures for both shapes at lines 27–30. The byte comparison at lines 33–34 and 56 therefore accepts the breaking change. The fixture at `tools/test_public_api.py:39` checks an added function, which does change the listing.

Ran this fixture as `crates/gui/tests/poc_api_codex_r1.rs`:

```rust
pub struct Position {
    pub x: i32,
    #[cfg(proposed)]
    private: (),
}
```

Reproduction from the repository root, using the actual snapshot renderer and an independent downstream compiler check:

```python
import subprocess as sp
import sys
from pathlib import Path
sys.path.insert(0, "tools")
import public_api as p

out = Path("target/doc")
src = "crates/gui/tests/poc_api_codex_r1.rs"
surfaces = []
for flags in ([], ["--cfg", "proposed"]):
    sp.run(["rustdoc", "+" + p.NIGHTLY, "--crate-type=lib", "-Zunstable-options",
            "--document-hidden-items", "--output-format=json", "-o", out, *flags, src], check=True)
    surfaces.append(p.signatures(out / "poc_api_codex_r1.json"))
    meta = out / "libpoc_api_codex_r1.rmeta"
    sp.run(["rustc", "--crate-type=lib", "--emit=metadata", "-o", meta, *flags, src], check=True)
    r = sp.run(["rustc", "--edition=2024", "--crate-type=lib", "--emit=metadata",
                "-o", out / "libpoc_api_client.rmeta", "--extern", f"poc_api_codex_r1={meta}", "-"],
               input="pub fn origin() -> poc_api_codex_r1::Position { poc_api_codex_r1::Position { x: 0 } }",
               text=True, capture_output=True)
    print("client:", r.returncode, r.stderr.splitlines()[:1])
print("snapshots identical:", surfaces[0] == surfaces[1])
```

Expected different snapshot bytes when the downstream constructor disappears. Observed:

```text
client: 0 []
client: 1 ['error: cannot construct `Position` with struct literal syntax due to private fields']
snapshots identical: True
```

## 2. IMPORTANT — default builds export three test counters

Systemic, failure class 26. The holder and menu modules expose work counters without a testing gate. The only in-tree consumers are test assertions and the forwarding method between the two crates.

- `crates/gui/src/holder.rs:1194` exposes `Keyed::work`. Its callers at lines 1241, 1259 and 1763 are unit tests.
- `crates/gui/src/holder.rs:672` exposes `Registry::visits`. The tests at lines 1854 and 1864 and `crates/gui/tests/fork_r18.rs:101` use it. Its production caller at `crates/primitives/src/menu.rs:839` forwards it as `Menu::sub_visits` at line 835. Only `crates/primitives/tests/menus.rs:3185` and line 3187 call that method.

Ran two independent default-feature snapshot comparisons, then checked the verified release lists:

```python
from pathlib import Path
for crate, item in [('gui', 'Registry<T>::visits'), ('gui', 'Keyed<K, V>::work'),
                    ('primitives', 'Menu::sub_visits')]:
    lines = Path(f'docs/api/{crate}.txt').read_text().splitlines()
    print(crate, item, any(line.startswith('pub fn ') and item+'(' in line for line in lines))
```

Expected three absent exports. Observed:

```text
gui Registry<T>::visits True
gui Keyed<K, V>::work True
primitives Menu::sub_visits True
```

## Checks that passed

- Both offline workspace snapshot checks matched the same bytes. The standalone fixture detected an added public function and excluded the test-only and opt-in helpers. The workspace comparison is a unittest at `tools/test_public_api.py:12`. The pinned renderer and nightly installation commands are in `docs/api/README.md`. The ordinary gui build completed without warnings. The manifests enable testing through dev-dependencies, and the default snapshot excludes `gui::testing` and the named injection hooks. Cold-check, devtools probe and measurement APIs also have production uses.
- CodeBlock accepts source, language and a zero-based marker. In plain and cold release runs the append, new-line and middle-edit cases each retokenized and shaped one line, with zero setups and unmounts. Binding counts were 1, 3 and 1, matching the recorded ceilings. The tests compare surviving node IDs and the changed content. The independent whole-source colour oracle and truncation/regrowth scenario passed in both modes. A separate mounted block starting at 999 grew to two lines and displayed both labels with the source columns aligned within half a pixel in both modes. The Markdown demo uses block-index keys, bound paragraph spans and a fence keyed by language.
- Both getter-wrapper tests, the generated bare-control fault test, the presence stages scenarios and the typed/overlay trybuild suites passed plain and cold. The UI fixtures retain their primary error classes. These checks exercise classes 7, 8, 13, 18 and 27 alongside the independent comparison and ratchet checks.
- Strict default-feature docs for all three crates passed with missing docs and broken links denied. In each mode shadcn passed 69 headless examples and 16 compile-fail cases, with three ignored. Reviewed 22 new docs against their implementations: gui's two camera fields and six world-path builders, primitives' four paging steps, availability and four accessible names, and shadcn's badge variant type and its four variants. The descriptions match the coordinate transforms, emitted verbs, page destinations, accessibility bindings and theme colours.
- The scoreboard exited zero. It reports a historical gallery score of 85 against a floor of 96. The engineer recorded a focused CodeBlock verdict of 99. This review reran the CODE measure and the gutter scenario; it did not rerun the gallery. The release-profile measure build emitted dead-code warnings in gui, and the gui unit-test linker warned about compact unwind table size.

Both temporary Rust fixtures were deleted. No production source was edited.
