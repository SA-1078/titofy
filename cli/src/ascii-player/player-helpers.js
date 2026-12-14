/**
 * player-helpers.js — Helpers del orquestador del reproductor ASCII
 * (duracion exacta, seek del analyzer, restauracion de terminal, timers auxiliares).
 */

const { execSync, spawn } = require("child_process");
const { resolveFFmpeg, resolveFFprobe } = require("../ffmpeg-resolver");
const { resetSpectrumRenderer } = require("./spectrum-renderer");
const cfg = require("./config");

function getExactAudioDuration(filePath, systemEnv) {
  const ffprobeBin = resolveFFprobe();
  if (!ffprobeBin) return null;

  try {
    const raw = execSync(
      `"${ffprobeBin}" -v error -show_entries format=duration -of default=noprint_wrappers=1:nokey=1 "${filePath}"`,
      { env: systemEnv, encoding: "utf-8" }
    ).trim();
    const duration = parseFloat(raw);
    return isNaN(duration) ? null : duration;
  } catch {
    return null;
  }
}

/**
 * Lanza ffmpeg con -ss desde `position` y conecta su salida PCM al analyzer.
 */
function spawnSeekedAnalyzer(analyzer, audioFile, position, systemEnv) {
  const ffmpegBin = resolveFFmpeg();
  if (!ffmpegBin) return;

  const args = [
    "-re",
    "-ss", String(position.toFixed(2)),
    "-i", audioFile,
    "-f", "s16le",
    "-acodec", "pcm_s16le",
    "-ar", String(cfg.SAMPLE_RATE),
    "-ac", String(cfg.CHANNELS),
    "-loglevel", "quiet",
    "pipe:1",
  ];

  analyzer.process = spawn(ffmpegBin, args, {
    stdio: ["pipe", "pipe", "ignore"],
    env: systemEnv,
  });

  const chunkBytes = cfg.FFT_SIZE * 2;

  analyzer.process.stdout.on("data", (data) => {
    if (analyzer._destroyed) return;
    analyzer.lastDataTime = Date.now();
    analyzer.buffer = Buffer.concat([analyzer.buffer, data]);
    while (analyzer.buffer.length >= chunkBytes) {
      const chunk = analyzer.buffer.subarray(0, chunkBytes);
      analyzer.buffer = analyzer.buffer.subarray(chunkBytes);
      analyzer._processChunk(chunk);
    }
  });

  analyzer.process.on("error", () => { });
  analyzer.process.on("close", () => {
    if (!analyzer._destroyed) analyzer.emit("end");
  });
}

/** Beat "congelado" (sin pulsos) conservando el colorShift actual. */
function frozenBeat(beat) {
  return {
    bassBeat: false, midBeat: false, trebleBeat: false,
    intensity: 0, colorShift: beat.colorShift || 0,
  };
}

/** Restaura la terminal al salir del buffer alternativo. */
function restoreTerminal() {
  process.stdout.write(
    "\x1b[?25h"  +  // mostrar cursor
    "\x1b[?7h"   +  // restaurar line-wrap
    "\x1b[0m"    +  // resetear colores
    "\x1b[?1049l"   // salir del buffer alternativo → restaura pantalla previa
  );
}

/** Crea el handler de resize con debounce de 100ms. */
function createResizeHandler(state, doRender) {
  let resizeTimeout = null;
  return () => {
    if (state.exiting) return;
    if (resizeTimeout) clearTimeout(resizeTimeout);
    resizeTimeout = setTimeout(() => {
      resetSpectrumRenderer();
      process.stdout.write("\x1b[2J\x1b[3J\x1b[H");
      doRender();
    }, 100);
  };
}

/** Sin audio: marca la pista como terminada al alcanzar la duracion total. */
function startAutoEndCheck(state, getElapsed, totalDuration, doRender) {
  const autoEndCheck = setInterval(() => {
    if (state.exiting) { clearInterval(autoEndCheck); return; }
    if (getElapsed() >= totalDuration && !state.finished) {
      state.finished = true;
      state.playing = false;
      doRender();
      clearInterval(autoEndCheck);
    }
  }, 1000);
}

/** Tick lento de UI (500ms) usado cuando esta pausado o sin audio. */
function createUiTick(state, doRender) {
  let interval = null;
  const stop = () => {
    if (interval) {
      clearInterval(interval);
      interval = null;
    }
  };
  const start = () => {
    stop();
    interval = setInterval(() => {
      if (state.exiting) return;
      doRender();
    }, 500);
  };
  return { start, stop };
}

/**
 * Stream watchdog: si el stream de FFmpeg muere, congela el frame
 * en vez de renderizar vacio. `getAnalyzer` devuelve el analyzer actual.
 */
function createStreamWatchdog(state, getAnalyzer, log) {
  let watchdog = null;
  const stop = () => {
    if (watchdog) {
      clearInterval(watchdog);
      watchdog = null;
    }
  };
  const start = () => {
    stop();
    watchdog = setInterval(() => {
      if (state.exiting || !state.playing) return;
      const analyzer = getAnalyzer();
      if (analyzer && !analyzer.isStreamAlive()) {
        // Stream muerto — NO renderizar, mantener ultimo frame valido
        log.info("Stream watchdog: sin datos, congelando frame");
      }
    }, cfg.STREAM_DEAD_MS);
  };
  return { start, stop };
}

module.exports = {
  createUiTick,
  createStreamWatchdog,
  getExactAudioDuration,
  spawnSeekedAnalyzer,
  frozenBeat,
  restoreTerminal,
  createResizeHandler,
  startAutoEndCheck,
};
