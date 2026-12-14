/**
 * spectrum-analyzer.js — Motor de análisis espectral en tiempo real (v2 — estable)
 *
 * Pipeline:  ffmpeg (decode) → PCM buffer → Hanning window → FFT → log-scale bands → dB → smooth
 *
 * Cambios arquitectónicos clave:
 *  - Anti-spike limiter (MAX_DELTA) para evitar saltos violentos
 *  - Clamp seguro [0,1] en toda la cadena
 *  - Bass boost controlado
 *  - Kill confirmado (taskkill /T antes de relanzar el stream)
 *  - Detección de stream muerto via timestamp de último dato
 */

const { spawn, execFileSync } = require("child_process");
const { EventEmitter } = require("events");
const ft = require("fourier-transform").default;
const { resolveFFmpeg } = require("../ffmpeg-resolver");
const { createLogger } = require("../logger");
const cfg = require("./config");

const log = createLogger("spectrum");

const {
  clamp01, createHanningWindow, createLogBandMap, groupIntoBands, applySmoothing, updatePeaks,
} = require("./spectrum-dsp");

class SpectrumAnalyzer extends EventEmitter {
  /**
   * @param {string} audioFile  — Ruta al archivo de audio
   * @param {object} systemEnv  — Variables de entorno con PATH extendido
   */
  constructor(audioFile, systemEnv) {
    super();
    this.audioFile = audioFile;
    this.systemEnv = systemEnv;
    this.process = null;
    this.buffer = Buffer.alloc(0);
    this.prevBands = null;        // Para suavizado frame-to-frame
    this.peakBands = null;        // Indicadores de pico
    this.peakHold = null;         // Contadores de hold por banda
    this._destroyed = false;
    this.lastDataTime = 0;        // Timestamp del último dato recibido

    // Pre-calcular ventana Hanning
    this._hanningWindow = this._createHanningWindow(cfg.FFT_SIZE);
    // Pre-calcular mapeo logarítmico de bins → bandas
    this._bandMap = null;         // Se genera al conocer el número real de bandas
  }

  /**
   * Calcula cuántas bandas usar según el ancho de la terminal.
   */
  getAdaptiveBands() {
    const termWidth = process.stdout.columns || 110;
    // En modo simetría, necesitamos el doble de espacio
    const availableWidth = termWidth - 6; // margen lateral
    let maxBands = cfg.SYMMETRIC
      ? Math.floor(availableWidth / 2)
      : availableWidth;

    // Cada barra ocupa 1 carácter + 0 de gap (compacto)
    return Math.max(16, Math.min(cfg.BANDS, maxBands));
  }

  /**
   * ¿El stream está vivo? (recibió datos recientemente)
   */
  isStreamAlive() {
    if (this.lastDataTime === 0) return false;
    return (Date.now() - this.lastDataTime) < cfg.STREAM_DEAD_MS;
  }

  /**
   * Inicia el stream de análisis FFT.
   * Spawna ffmpeg para decodificar el audio a PCM crudo.
   */
  start() {
    const ffmpegBin = resolveFFmpeg();
    if (!ffmpegBin) {
      log.error("ffmpeg no encontrado — no se puede analizar audio");
      return;
    }

    const args = [
      "-re",                      // ← CRÍTICO: forzar output en tiempo real
      "-i", this.audioFile,
      "-f", "s16le",              // Raw PCM 16-bit signed little-endian
      "-acodec", "pcm_s16le",
      "-ar", String(cfg.SAMPLE_RATE),
      "-ac", String(cfg.CHANNELS),
      "-loglevel", "quiet",
      "pipe:1",                   // Output a stdout
    ];

    this.process = spawn(ffmpegBin, args, {
      stdio: ["pipe", "pipe", "ignore"],
      env: this.systemEnv,
    });

    // Bytes necesarios por chunk FFT: FFT_SIZE samples × 2 bytes/sample (16-bit)
    const chunkBytes = cfg.FFT_SIZE * 2;

    this.process.stdout.on("data", (data) => {
      if (this._destroyed) return;

      this.lastDataTime = Date.now();

      // Acumular buffer
      this.buffer = Buffer.concat([this.buffer, data]);

      // Procesar todos los chunks completos disponibles
      while (this.buffer.length >= chunkBytes) {
        const chunk = this.buffer.subarray(0, chunkBytes);
        this.buffer = this.buffer.subarray(chunkBytes);
        this._processChunk(chunk);
      }
    });

    this.process.on("error", (err) => {
      log.error(`ffmpeg error: ${err.message}`);
    });

    this.process.on("close", () => {
      if (!this._destroyed) {
        this.emit("end");
      }
    });
  }

  /**
   * Procesa un chunk de PCM crudo: int16 → float → Hanning → FFT → bandas.
   */
  _processChunk(chunk) {
    const numBands = this.getAdaptiveBands();

    // 1. Convertir Int16 → Float64 normalizado [-1, 1]
    const samples = new Float64Array(cfg.FFT_SIZE);
    for (let i = 0; i < cfg.FFT_SIZE; i++) {
      samples[i] = chunk.readInt16LE(i * 2) / 32768;
    }

    // 2. Aplicar ventana Hanning (reduce spectral leakage)
    for (let i = 0; i < cfg.FFT_SIZE; i++) {
      samples[i] *= this._hanningWindow[i];
    }

    // 3. FFT → magnitudes (solo mitad positiva: FFT_SIZE / 2 bins)
    const magnitudes = ft(samples);

    // 4. Agrupar en bandas logarítmicas
    if (!this._bandMap || this._bandMap.numBands !== numBands) {
      this._bandMap = this._createLogBandMap(magnitudes.length, numBands);
    }
    const rawBands = this._groupIntoBands(magnitudes, this._bandMap);

    // 5. Convertir a dB con epsilon, normalizar a rango dinámico [-48dB, -8dB] y procesar de forma diferenciada
    const bassLimit = Math.floor(numBands * (cfg.BASS_BARS_RATIO || 0.25));
    const eps = 1e-6;

    const normalizedBands = rawBands.map((val, i) => {
      const isBass = i < bassLimit;

      // Convertir magnitud a dB
      const db = 20 * Math.log10(val + eps);

      // Normalizar por rango dinámico [-48 dB, -8 dB]
      let norm = (db - cfg.MIN_DB) / (cfg.MAX_DB - cfg.MIN_DB);
      norm = clamp01(norm);

      if (isBass) {
        // === GRAVES ===
        norm *= cfg.BASS_GAIN || 1.05;
        norm = Math.pow(norm, cfg.BASS_POWER || 1.25);
        norm = Math.min(norm, cfg.BASS_MAX_CEILING || 0.92);
      } else {
        // === MEDIOS Y AGUDOS ===
        const bandRatio = (i - bassLimit) / Math.max(1, numBands - bassLimit);
        norm *= 1 + bandRatio * (cfg.HIGH_BAND_BOOST || 0.35);
      }

      return clamp01(norm);
    });

    // 6. Suavizado diferenciado + Attack/Decay
    const smoothed = this._applySmoothing(normalizedBands, numBands, bassLimit);

    // 7. Actualizar picos diferenciados
    this._updatePeaks(smoothed, numBands, bassLimit);

    // 8. Emitir datos del espectro
    this.emit("spectrum", {
      bands: smoothed,
      peaks: this.peakBands ? Array.from(this.peakBands) : smoothed,
      numBands,
      rawMagnitudes: magnitudes,
    });
  }
  /**
   * Crea ventana Hanning para reducir spectral leakage.
   */
  _createHanningWindow(size) {
    return createHanningWindow(size);
  }

  /**
   * Crea un mapeo logarítmico de bins FFT → bandas visuales.
   */
  _createLogBandMap(numBins, numBands) {
    return createLogBandMap(numBins, numBands);
  }

  /**
   * Agrupa bins FFT en bandas (graves: 75% MAX + 25% AVG; medios/agudos: MEAN).
   */
  _groupIntoBands(magnitudes, bandMap) {
    return groupIntoBands(magnitudes, bandMap);
  }

  /**
   * Attack/Decay diferenciado + difusión lateral en graves.
   */
  _applySmoothing(current, numBands, bassLimit) {
    return applySmoothing(this, current, numBands, bassLimit);
  }

  /**
   * Actualiza indicadores de pico con Peak Hold diferenciado.
   */
  _updatePeaks(bands, numBands, bassLimit) {
    updatePeaks(this, bands, numBands, bassLimit);
  }

  /**
   * Obtiene los rangos de bins para bass/mid/treble (para beat detection).
   */
  getFrequencyRanges(numBins) {
    const binForHz = (hz) => Math.floor(hz * numBins * 2 / cfg.SAMPLE_RATE);
    return {
      bass: { low: binForHz(cfg.BASS_RANGE_HZ[0]), high: binForHz(cfg.BASS_RANGE_HZ[1]) },
      mid: { low: binForHz(cfg.MID_RANGE_HZ[0]), high: binForHz(cfg.MID_RANGE_HZ[1]) },
      treble: { low: binForHz(cfg.TREBLE_RANGE_HZ[0]), high: binForHz(cfg.TREBLE_RANGE_HZ[1]) },
    };
  }

  /**
   * Mata el proceso ffmpeg y limpia recursos.
   * Kill confirmado: evita acumular procesos ffmpeg al hacer seek o pausar.
   */
  destroy() {
    this._destroyed = true;
    if (this.process) {
      this.process.removeAllListeners();
      if (this.process.stdout) this.process.stdout.removeAllListeners();
      const pid = this.process.pid;

      // En Windows, taskkill /T espera a que muera todo el arbol de ffmpeg.
      if (pid) {
        try {
          execFileSync("taskkill", ["/F", "/T", "/PID", pid.toString()], {
            stdio: "ignore",
            timeout: 1500,
            windowsHide: true,
          });
        } catch { }
      }

      try { this.process.kill("SIGKILL"); } catch { }

      this.process = null;
    }
    this.buffer = Buffer.alloc(0);
    this.prevBands = null;
    this.peakBands = null;
    this.peakHold = null;
    this.lastDataTime = 0;
    this.removeAllListeners();
  }
}

module.exports = SpectrumAnalyzer;
