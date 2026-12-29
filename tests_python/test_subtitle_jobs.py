# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Trabajo de subtitulado con un transcriptor falso (sin modelo)."""

import os
import sys
import tempfile
import unittest
from types import SimpleNamespace

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from subtitles import jobs  # noqa: E402


def make_task():
    task = SimpleNamespace(task_id="t", status="queued", progress=0, result=None,
                           error=None, completed_at=None)
    jobs.register("t")
    return task


class JobsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.video = os.path.join(self.tmp.name, "v.mp4")

    def tearDown(self):
        self.tmp.cleanup()

    def test_done_writes_srt_next_to_video(self):
        def fake(video, model, lang, words, progress, voice):
            words.append((0.0, 1.0, "hola"))
            progress(5, 10)
            return "es"

        task = make_task()
        jobs.run_job(task, self.video, "small", None, True, "srt", fake)
        self.assertEqual((task.status, task.progress, task.result["cues"]), ("done", 100, 1))
        self.assertTrue(os.path.exists(os.path.join(self.tmp.name, "v.srt")))

    def test_cancel_keeps_partial_subtitles(self):
        def fake(video, model, lang, words, progress, voice):
            words.append((0.0, 1.0, "hola"))
            self.assertTrue(jobs.request_cancel("t"))
            progress(5, 10)
            self.fail("debió cancelarse")

        task = make_task()
        jobs.run_job(task, self.video, "small", None, True, "srt", fake)
        self.assertEqual((task.status, task.error), ("error", "Cancelado"))
        self.assertTrue(task.result["srt_path"].endswith("v.parcial.srt"))
        self.assertFalse(jobs.request_cancel("t"))

    def test_existing_srt_is_mounted_without_transcribing(self):
        calls = []
        original = jobs.attach, jobs.media_duration
        jobs.attach = lambda v, s, burn, on_time: calls.append((s, burn)) or "out.mp4"
        jobs.media_duration = lambda v: 10.0
        try:
            task = make_task()
            jobs.run_job(task, self.video, "small", None, True, "quemar",
                         lambda *a: self.fail("no debe transcribir"), "revisado.srt")
        finally:
            jobs.attach, jobs.media_duration = original
        self.assertEqual(calls, [("revisado.srt", True)])
        self.assertEqual(task.result["video_path"], "out.mp4")

    def test_invented_phrases_are_filtered_but_real_ones_stay(self):
        try:
            from subtitles.engine import is_fake
        except ImportError:
            self.skipTest("requiere las dependencias del motor (backend/.venv)")
        self.assertTrue(is_fake(" ¡Suscríbete al canal!"))
        self.assertTrue(is_fake("Música"))
        self.assertFalse(is_fake("Gracias."))
        self.assertFalse(is_fake("Pon la música más alta."))

    def test_no_voice_is_an_error(self):
        task = make_task()
        jobs.run_job(task, self.video, "small", None, True, "srt", lambda *a: "es")
        self.assertEqual(task.status, "error")


if __name__ == "__main__":
    unittest.main()
