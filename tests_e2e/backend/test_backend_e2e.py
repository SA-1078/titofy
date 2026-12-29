# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
Pruebas end-to-end del backend Python (fuera de `desktop/test` y de `backend/`).

Arrancan `backend/api_server.py` de verdad con `backend/.venv` y lo prueban por HTTP.
Se omiten si no existe el entorno virtual. Ejecutar desde la raíz del repo:

    backend/.venv/bin/python -m unittest discover -s tests_e2e/backend -v
"""

import json
import math
import os
import struct
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request
import wave

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
BACKEND = os.path.join(ROOT, "backend")
VENV_PY = os.path.join(BACKEND, ".venv", "Scripts" if os.name == "nt" else "bin",
                       "python.exe" if os.name == "nt" else "python")
BASE = "http://127.0.0.1:8642"


TOKEN = "e2e-test-token"


def _call(method, path, payload=None, timeout=120, token=TOKEN):
    data = json.dumps(payload).encode() if payload is not None else None
    headers = {"Content-Type": "application/json"}
    if token:
        headers["X-Titofy-Token"] = token
    req = urllib.request.Request(BASE + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode() or "{}")


def _write_tone(path, seconds=3, rate=16000):
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        frames = b"".join(
            struct.pack("<h", int(8000 * math.sin(2 * math.pi * 440 * i / rate)))
            for i in range(seconds * rate)
        )
        w.writeframes(frames)


@unittest.skipUnless(os.path.exists(VENV_PY), "backend/.venv no existe: se omiten las pruebas E2E")
class BackendE2E(unittest.TestCase):
    proc = None

    @classmethod
    def setUpClass(cls):
        cls.proc = subprocess.Popen([VENV_PY, "api_server.py"], cwd=BACKEND,
                                    env={**os.environ, "TITOFY_SERVER_TOKEN": TOKEN},
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(60):
            try:
                if _call("GET", "/health", timeout=2)[0] == 200:
                    return
            except Exception:
                time.sleep(0.5)
        cls.tearDownClass()
        raise RuntimeError("api_server.py no arrancó en 30 s")

    @classmethod
    def tearDownClass(cls):
        if cls.proc:
            cls.proc.terminate()
            try:
                cls.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                cls.proc.kill()

    def test_all_endpoints_are_registered_after_modularization(self):
        _, spec = _call("GET", "/openapi.json")
        expected = {"/align", "/config", "/health", "/lyrics/resolve", "/models", "/models/preload",
                    "/models/status/{model_name}", "/postprocess", "/shutdown", "/status/{task_id}",
                    "/tasks", "/transcribe", "/subtitles", "/subtitles/{task_id}/cancel", "/youtube/download", "/youtube/playlist", "/youtube/stream"}
        self.assertEqual(expected, set(spec["paths"]))

    def test_requests_without_valid_token_are_rejected_but_health_is_open(self):
        self.assertEqual(_call("GET", "/health", token=None)[0], 200)
        self.assertEqual(_call("GET", "/models", token=None)[0], 401)
        self.assertEqual(_call("GET", "/models", token="otro")[0], 401)
        self.assertEqual(_call("POST", "/shutdown", token=None)[0], 401)
        self.assertEqual(_call("GET", "/health")[0], 200)  # sigue vivo

    def test_health_responds_while_a_heavy_endpoint_is_running(self):
        import threading
        out = {}
        t = threading.Thread(target=lambda: out.update(r=_call("POST", "/youtube/playlist",
                                                              {"url": "https://www.youtube.com/watch?v=invalid_id_x"}, timeout=60)))
        t.start()
        t0 = time.time()
        self.assertEqual(_call("GET", "/health", timeout=5)[0], 200)
        self.assertLess(time.time() - t0, 3, "el event loop quedó bloqueado por un endpoint pesado")
        t.join()

    def test_subtitles_missing_video_and_silent_video(self):
        self.assertEqual(_call("POST", "/subtitles", {"video_path": "/no/existe.mp4"})[0], 404)
        self.assertEqual(_call("POST", "/subtitles/nada/cancel", {})[0], 404)
        with tempfile.TemporaryDirectory() as tmp:
            wav = os.path.join(tmp, "tono.wav")
            _write_tone(wav)
            _, task = _call("POST", "/subtitles", {"video_path": wav, "model": "small", "voice_filter": True})
            status = {}
            for _ in range(120):
                _, status = _call("GET", f"/status/{task['task_id']}")
                if status["status"] in ("done", "error"):
                    break
                time.sleep(1)
        self.assertEqual(status["status"], "error")
        self.assertIn("voz", status["error"])

    def test_health_and_models_shape(self):
        code, health = _call("GET", "/health")
        self.assertEqual((code, health["status"]), (200, "ok"))
        _, models = _call("GET", "/models")
        ids = {m["id"] for m in models["models"]}
        self.assertEqual({"base", "small", "turbo"}, ids)
        self.assertTrue(all(isinstance(m["downloaded"], bool) for m in models["models"]))

    def test_unknown_task_and_missing_audio_return_404(self):
        self.assertEqual(_call("GET", "/status/no-existe")[0], 404)
        code, _ = _call("POST", "/transcribe", {"audio_path": "/no/existe.mp3", "model": "small"})
        self.assertEqual(code, 404)

    def test_transcribe_task_runs_to_completion_without_gpu_crash(self):
        _, models = _call("GET", "/models")
        usable = [m["id"] for m in models["models"] if m["downloaded"]]
        if not usable:
            self.skipTest("ningún modelo de faster-whisper descargado")
        with tempfile.TemporaryDirectory() as tmp:
            wav, lrc = os.path.join(tmp, "tono.wav"), os.path.join(tmp, "tono.lrc")
            _write_tone(wav)
            code, task = _call("POST", "/transcribe",
                               {"audio_path": wav, "model": usable[0], "language": "es",
                                "output_path": lrc, "word_mode": False})
            self.assertEqual(code, 200)
            status = {}
            for _ in range(120):
                _, status = _call("GET", f"/status/{task['task_id']}")
                if status["status"] in ("done", "error"):
                    break
                time.sleep(1)
            self.assertEqual(status["status"], "done", status.get("error"))
            self.assertTrue(os.path.exists(lrc))

    def test_resolve_ai_only_returns_synced_lines_for_a_real_run(self):
        _, models = _call("GET", "/models")
        usable = [m["id"] for m in models["models"] if m["downloaded"]]
        if not usable:
            self.skipTest("ningún modelo de faster-whisper descargado")
        with tempfile.TemporaryDirectory() as tmp:
            wav = os.path.join(tmp, "tono.wav")
            _write_tone(wav)
            code, res = _call("POST", "/lyrics/resolve",
                              {"audio_path": wav, "mode": "ai_only", "model": usable[0],
                               "language": "es", "force": True}, timeout=300)
        self.assertIn(code, (200, 404))  # un tono puro puede no tener letra
        if code == 200:
            self.assertIn("lines", res)


if __name__ == "__main__":
    sys.exit(unittest.main())
