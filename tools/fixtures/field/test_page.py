"""A named component page retains its identity and is selectable by its printed label."""
from pathlib import Path
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
import sys
import unittest
from unittest.mock import patch

FIXTURES = Path(__file__).resolve().parent
sys.path.insert(0, str(FIXTURES.parents[1]))
import field
from field_profile import (Store, aggregate_stacks, select_pages, samples_from_profiles,
                           samples_from_records, timeline_rows, timeline_text)


class QualifiedPage(unittest.TestCase):
    def session(self, *identities):
        session = next(iter(Store.load([FIXTURES / "a-logs.json"]).sessions.values()))
        session.names.pages.update(enumerate(identities, 1))
        return session

    def frame_line(self, session, name):
        frame = next(r for r in timeline_rows(session) if r["kind"] == "frame" and r["page"] == name)
        return next(line for line in timeline_text(session, [frame]).splitlines() if " FRAME " in line)

    def test_literal_and_site_labels_containing_at(self):
        for night in ["Ops::Queue%40night", "App>Ops::Queue%40night@b"]:
            with self.subTest(night=night):
                day = "App>Ops::Queue@a"
                session = self.session(night, day)
                for label, identity in [("Ops::Queue", day), ("Ops::Queue@night", night)]:
                    selected = samples_from_profiles([session], label)
                    self.assertEqual({tags["page"] for _, _, tags in selected}, {identity})
                    self.assertEqual(selected, samples_from_profiles([session], identity))
                    self.assertIn(f" {label} causes ", self.frame_line(session, identity))

    def test_duplicate_label_warns_and_identifies_each_frame(self):
        pages = ["App>Watcher@a", "App>Other>Watcher@b"]
        session = self.session(*pages)
        err = StringIO()
        with redirect_stderr(err):
            samples = samples_from_profiles([session], "Watcher")
        self.assertEqual({tags["page"] for _, _, tags in samples}, set(pages))
        self.assertIn("warning", err.getvalue().lower())
        store = Store()
        store.sessions[session.id] = session
        with patch.object(field, "store_of", return_value=store), redirect_stderr(StringIO()) as warning, \
                redirect_stdout(StringIO()) as output:
            field.main(["rank", "--page", "Watcher", "--json", "--limit", "1000"])
        self.assertEqual(warning.getvalue(), err.getvalue())
        self.assertEqual({p for row in json.loads(output.getvalue()) for p in row["pages"]}, set(pages))
        for page in pages:
            self.assertIn(page, err.getvalue())
            self.assertIn(page, self.frame_line(session, page))
            with redirect_stderr(StringIO()) as quiet:
                samples = samples_from_profiles([session], page)
            self.assertFalse(quiet.getvalue())
            self.assertEqual({tags["page"] for _, _, tags in samples}, {page})

    def test_parent_punctuation_does_not_consume_a_child(self):
        for name in ["App>a<b@x>Watcher@y", "App>Step->Watcher@y"]:
            with self.subTest(name=name):
                session = self.session(name)
                samples = samples_from_profiles([session], "Watcher")
                self.assertEqual({tags["page"] for _, _, tags in samples}, {name})
                self.assertIn(" Watcher causes ", self.frame_line(session, name))

    def test_label_fits_the_wire_even_when_its_escaped_form_does_not(self):
        session = self.session()
        label = "@>" * 120
        identity = "page-@0123456789abcdef…"
        session.names.merge({"pages": [[1, identity, label]]})
        samples = samples_from_profiles([session], label)
        self.assertEqual({tags["page"] for _, _, tags in samples}, {identity})
        self.assertIn(f" {label} causes ", self.frame_line(session, identity))

    def test_watcher_label_selects_frames_and_samples(self):
        session = next(iter(Store.load([FIXTURES / "a-logs.json"]).sessions.values()))
        segment = "Watcher@app::panel::{{closure}}"
        name = "App>" + segment
        session.names.pages[1] = name
        for select in (lambda page: {key: a.count for key, a in aggregate_stacks([session], page).items()},
                       lambda page: samples_from_profiles([session], page),
                       lambda page: samples_from_records(session, session.records.values(), page=page)):
            expected = select(name)
            self.assertTrue(expected)
            self.assertEqual(select(segment), expected)
            self.assertEqual(select("Watcher"), expected)
            self.assertFalse(select("Watch"))
        self.assertFalse(select_pages([session], "App"))

    def test_timeline_prints_the_page_label(self):
        session = next(iter(Store.load([FIXTURES / "a-logs.json"]).sessions.values()))
        session.names.pages[1] = "App>Watcher@app::panel::{{closure}}"
        frames = [r for r in timeline_rows(session) if r["kind"] == "frame" and r["page"] == session.names.page(1)]
        self.assertTrue(frames)
        for frame in frames:
            report = timeline_text(session, [frame])
            self.assertIn(f"FRAME   {frame['frame']} Watcher causes ", report)
            self.assertNotIn("Watcher@", report)
