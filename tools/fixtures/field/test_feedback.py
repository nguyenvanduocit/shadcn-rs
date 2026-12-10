"""An encoded-only draw contributes no UI redraw work to either explanation."""
from pathlib import Path
import sys
import unittest

FIXTURES = Path(__file__).resolve().parent
sys.path.insert(0, str(FIXTURES.parents[1]))
from field_profile import Store, findings, explain_text


class Feedback(unittest.TestCase):
    def test_encoded_only_frame(self):
        session = next(iter(Store.load([FIXTURES / "a-logs.json"]).sessions.values()))
        self.assertTrue(any(f["kind"] == "steady-redraw" for f in findings(session)))
        for record in session.records.values():
            record["counts"].update(layout_ran=0, chunks_recorded=0, encoded=1, damage_px=0)
        with self.subTest("findings"):
            self.assertFalse(any(f["kind"] == "steady-redraw" for f in findings(session)))
        with self.subTest("zero damage"):
            self.assertIn(f"0 of {len(session.records)} sent frame records did work", explain_text(session))


if __name__ == "__main__":
    unittest.main()
