"""Exercise the public API freeze on the workspace and a minimal rustdoc fixture."""

import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import public_api


class PublicApiFixtures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        public_api.check_toolchain()
        public_api.renderer_path()

    def test_missing_tools_name_the_install_commands(self):
        with patch("public_api.shutil.which", return_value=None):
            with self.assertRaisesRegex(SystemExit, "rustup toolchain install " + public_api.NIGHTLY):
                public_api.check_toolchain()
            with patch("public_api.ROOT", public_api.ROOT / "target/absent-api-tool-fixture"):
                with self.assertRaisesRegex(SystemExit, "cargo install --locked cargo-public-api --version 0.53.0"):
                    public_api.renderer_path()

    def test_production_counters_are_absent(self):
        for crate, names in {
            "gui": ("Keyed<K, V>::work", "Registry<T>::visits", "TextDecorations::held",
                    "Node<S, L>::passes", "NodeCache::passes"),
            "primitives": ("Menu::sub_visits", "Carousel::prune_work", "Carousel::kept_slides",
                           "Menu::kept_rows", "Slider::kept_thumbs", "Splitter::kept_panel_nodes",
                           "Stepper::kept_steps", "Tabs<T>::kept_tabs", "Tree<N, K, M>::kept_focus"),
        }.items():
            snapshot = (public_api.ROOT / f"docs/api/{crate}.txt").read_text().splitlines()
            for name in names:
                with self.subTest(item=name):
                    self.assertFalse(any(name + "(" in line for line in snapshot))

    def test_new_literal_needs_a_reviewed_reason(self):
        listing = "shape struct probe::Position literal\nshape struct probe::Id opaque private_fields\n"
        self.assertEqual(public_api.unapproved_literals(listing, {}), {"probe::Position"})
        self.assertEqual(public_api.unapproved_literals(listing, {"probe::Position": "Cartesian coordinates"}), set())

    def test_shapes_follow_public_reexports(self):
        with tempfile.TemporaryDirectory(dir=public_api.ROOT / "target") as directory:
            work = Path(directory)
            source = work / "probe.rs"
            source.write_text("""
mod details {
    pub struct Raw(pub u32);
    pub struct Unnameable(pub u32);
    pub enum VariantsOnly { A, B }
    pub mod nested { pub enum Mode { On, Off } }
    pub mod typed { pub struct Position(pub u32); }
}
pub mod api {
    pub use crate::details::{Raw as Pixels, nested as modes};
    pub mod typed { pub use crate::details::typed::Position; }
    pub use typed::Position;
}
pub use api::*;
pub use details::VariantsOnly::*;
pub fn inferred() -> impl Sized { details::Unnameable(0) }
pub fn echoed(value: details::Unnameable) -> details::Unnameable { value }
""")
            subprocess.run(["rustdoc", "+" + public_api.NIGHTLY, "--crate-type=lib", "-Zunstable-options",
                            "--document-hidden-items", "--output-format=json", "-o", work, source], check=True)
            listing = public_api.signatures(work / "probe.json").splitlines()
            shapes = [line for line in listing if line.startswith("shape ")]
            self.assertTrue(any(line.endswith("::Pixels literal") for line in shapes), shapes)
            self.assertTrue(any(line.endswith("::modes::Mode exhaustive") for line in shapes), shapes)
            self.assertIn("shape struct probe::api::typed::Position literal", shapes)
            self.assertFalse(any("::details::" in line or "Unnameable" in line for line in shapes), shapes)
            self.assertNotIn("shape enum probe exhaustive", shapes)

    def test_release_shapes_cover_builders_and_closed_values(self):
        gui = (public_api.ROOT / "docs/api/gui.txt").read_text().splitlines()
        shadcn = (public_api.ROOT / "docs/api/shadcn.txt").read_text().splitlines()
        primitives = (public_api.ROOT / "docs/api/primitives.txt").read_text().splitlines()
        self.assertIn("shape struct shadcn::code_block::CodeBlockContentProps non_exhaustive", shadcn)
        self.assertIn("shape struct shadcn::code_block::CodeBlock opaque private_fields", shadcn)
        self.assertIn("shape enum shadcn::code_block::CodeBlockSize non_exhaustive", shadcn)
        self.assertIn("shape enum shadcn::theme::ColorRole non_exhaustive", shadcn)
        self.assertIn("shape enum shadcn::message_scroller::MessageScrollerDirection non_exhaustive", shadcn)
        self.assertIn("shape enum primitives::range_calendar::RangeEnd non_exhaustive", primitives)
        for path in ("range_calendar::DateRange", "time_field::Time", "date_field::DateEntry",
                     "date::system::SystemDate"):
            self.assertIn(f"shape struct primitives::{path} opaque private_fields", primitives)
        self.assertIn("shape struct gui::color::Color literal", gui)
        self.assertIn("shape struct gui::scene::PixelRect literal", gui)
        for name in ("Anchor", "Offset", "Place"):
            self.assertIn(f"shape struct gui::layout::engine::typed::{name} literal", gui)
        self.assertFalse(any(line.startswith(("pub type gui::layout::Node =",
                                              "pub struct gui::layout::Schedule",
                                              "pub fn gui::layout::LayoutTree::with_schedule(")) for line in gui))

    def test_constructibility_and_exhaustiveness(self):
        with tempfile.TemporaryDirectory(dir=public_api.ROOT / "target") as directory:
            work = Path(directory)
            source = work / "probe.rs"
            source.write_text("""
pub struct Position { pub x: i32, #[cfg(private_field)] private: () }
pub struct Pair(pub i32, #[cfg(tuple_private)] i32);
#[cfg_attr(open_struct, non_exhaustive)] pub struct Unit;
#[cfg_attr(open_enum, non_exhaustive)] pub enum Choice {
    #[cfg_attr(open_variant, non_exhaustive)] Point { x: i32 },
    Pair(i32), Empty,
}
""")
            def render(*flags):
                subprocess.run(["rustdoc", "+" + public_api.NIGHTLY, "--crate-type=lib", "-Zunstable-options",
                                "--document-hidden-items", "--output-format=json", "-o", work, *flags, source], check=True)
                return public_api.signatures(work / "probe.json")

            baseline = render()
            self.assertIn("shape struct probe::Position literal\n", baseline)
            self.assertIn("shape variant probe::Choice::Point exhaustive struct x:public\n", baseline)
            self.assertIn("shape variant probe::Choice::Pair exhaustive tuple 0:public\n", baseline)
            self.assertIn("shape variant probe::Choice::Empty exhaustive plain\n", baseline)
            expected = {
                "private_field": "shape struct probe::Position opaque private_fields",
                "tuple_private": "shape struct probe::Pair opaque private_fields",
                "open_struct": "shape struct probe::Unit non_exhaustive",
                "open_enum": "shape enum probe::Choice non_exhaustive",
                "open_variant": "shape variant probe::Choice::Point non_exhaustive struct x:public",
            }
            for change, contract in expected.items():
                with self.subTest(change=change):
                    updated = render("--cfg", change)
                    self.assertIn(contract, updated.splitlines())
                    self.assertTrue(updated != baseline, change)
            # Independently check the downstream operation represented by the snapshot.
            library = work / "libprobe.rmeta"
            for flags, constructible in (([], True), (["--cfg", "private_field"], False)):
                subprocess.run(["rustc", "+" + public_api.NIGHTLY, "--crate-type=lib", "--emit=metadata",
                                *flags, source, "-o", library], check=True, capture_output=True)
                client = subprocess.run(["rustc", "+" + public_api.NIGHTLY, "--crate-type=lib", "--edition=2024",
                                         "--emit=metadata", "--extern", f"probe={library}", "-o", work / "client.rmeta",
                                         "-"], input="pub fn p() -> probe::Position { probe::Position { x: 0 } }",
                                        text=True, capture_output=True)
                self.assertEqual(client.returncode == 0, constructible, client.stderr)

    def test_public_addition_and_test_only_function(self):
        with tempfile.TemporaryDirectory(dir=public_api.ROOT / "target") as directory:
            work = Path(directory)
            source = work / "probe.rs"
            source.write_text(
                'pub fn first() {}\n#[cfg(test)] pub fn test_helper() {}\n'
                '#[cfg(feature = "testing")] pub fn opt_in_helper() {}\n'
                '#[doc(hidden)] pub fn hidden_export() {}\n'
            )

            def render():
                subprocess.run([
                    "rustdoc", "+" + public_api.NIGHTLY, "--crate-type=lib", "-Zunstable-options",
                    "--output-format=json", "--document-hidden-items", "-o", str(work), str(source),
                ], check=True)
                return public_api.signatures(work / "probe.json")

            baseline = render()
            self.assertIn("pub fn probe::first()", baseline)
            self.assertNotIn("test_helper", baseline)
            self.assertNotIn("opt_in_helper", baseline)
            self.assertIn("pub fn probe::hidden_export()", baseline)
            self.assertEqual(baseline, render())
            snapshot = work / "probe.txt"
            snapshot.write_text(baseline)
            source.write_text(source.read_text() + "pub fn added() {}\n")
            self.assertFalse(public_api.matches(snapshot, render()))


class WorkspaceSnapshotTest(unittest.TestCase):
    def test_release_api_matches_reviewed_snapshots(self):
        subprocess.run(["python3", public_api.ROOT / "tools/public_api.py"], check=True)
