# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Ejecutar desde la raíz: python3 -m unittest discover -s tests_python"""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from subtitles.cues import MAX_LINE, build_cues  # noqa: E402
from subtitles.video import output_path, soft_command  # noqa: E402
from subtitles.writers import timestamp, write_srt  # noqa: E402


def words(text, step=0.4, start=0.0):
    return [(start + i * step, start + i * step + 0.3, w) for i, w in enumerate(text.split())]


class CuesTest(unittest.TestCase):
    def test_long_speech_is_split_in_two_short_lines_max(self):
        cues = build_cues(words("esto es una frase bastante larga " * 10))
        self.assertGreater(len(cues), 1)
        for cue in cues:
            lines = cue.text.split("\n")
            self.assertLessEqual(len(lines), 2)
            self.assertTrue(all(len(line) <= MAX_LINE for line in lines), cue.text)
            self.assertLessEqual(cue.end - cue.start, 6.6)

    def test_pause_starts_a_new_cue_and_short_cue_does_not_overlap(self):
        cues = build_cues([(0.0, 0.2, "Hola."), (5.0, 5.4, "Adiós.")])
        self.assertEqual([c.text for c in cues], ["Hola.", "Adiós."])
        self.assertEqual(cues[0].end, 1.0)
        near = build_cues([(0.0, 0.1, "a" * 80), (0.5, 0.9, "bbbbb")])
        self.assertLessEqual(near[0].end, near[1].start)

    def test_empty(self):
        self.assertEqual(build_cues([]), [])


class OutputTest(unittest.TestCase):
    def test_timestamp_past_two_hours(self):
        self.assertEqual(timestamp(2 * 3600 + 30 * 60 + 5.25), "02:30:05,250")

    def test_srt_file_and_names_never_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            srt = os.path.join(tmp, "v.srt")
            write_srt(srt, build_cues(words("uno dos")))
            with open(srt, encoding="utf-8") as f:
                self.assertIn("1\n00:00:00,000 --> ", f.read())
            video = os.path.join(tmp, "v.avi")
            first = output_path(video, "subtitulado")
            self.assertTrue(first.endswith("v.subtitulado.mkv"))
            open(first, "w").close()
            self.assertNotEqual(output_path(video, "subtitulado"), first)

    def test_subtitle_codec_depends_on_container(self):
        self.assertIn("mov_text", soft_command("a.mp4", "a.srt", "b.mp4"))
        self.assertNotIn("mov_text", soft_command("a.mkv", "a.srt", "b.mkv"))


if __name__ == "__main__":
    unittest.main()
