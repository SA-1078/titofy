/**
 * spectrum-dsp.js — Funciones DSP del analizador espectral:
 * ventana Hanning, mapeo logaritmico de bandas, agrupacion, suavizado y picos.
 * Las funciones con estado reciben el analizador (`state`) como primer argumento.
 */

const cfg = require("./config");

function clamp01(value) {
  return Math.max(0, Math.min(1, value));
}

/**
 * Crea ventana Hanning para reducir spectral leakage.
 */
function createHanningWindow(size) {
  const window = new Float64Array(size);
  for (let i = 0; i < size; i++) {
    window[i] = 0.5 * (1 - Math.cos((2 * Math.PI * i) / (size - 1)));
  }
  return window;
}

/**
 * Crea un mapeo logarítmico de bins FFT → bandas visuales.
 */
function createLogBandMap(numBins, numBands) {
  const map = [];
  const minFreq = 30;     // 30 Hz graves (siempre a la izquierda)
  const maxFreq = 16000;  // 16 kHz agudos (siempre a la derecha)
  const nyquist = cfg.SAMPLE_RATE / 2;

  for (let i = 0; i < numBands; i++) {
    const tLow = Math.pow(i / numBands, 0.85);
    const tHigh = Math.pow((i + 1) / numBands, 0.85);

    const freqLow = minFreq * Math.pow(maxFreq / minFreq, tLow);
    const freqHigh = minFreq * Math.pow(maxFreq / minFreq, tHigh);

    let binLow = Math.floor((freqLow / nyquist) * numBins);
    let binHigh = Math.floor((freqHigh / nyquist) * numBins);

    binLow = Math.max(0, Math.min(numBins - 1, binLow));
    binHigh = Math.max(binLow, Math.min(numBins - 1, binHigh));

    map.push({ binLow, binHigh, freqLow, freqHigh });
  }

  map.numBands = numBands;
  return map;
}

/**
 * Agrupa bins FFT en bandas: 75% MAX + 25% AVG en graves (punch + forma orgánica) y MEAN en medios/agudos.
 */
function groupIntoBands(magnitudes, bandMap) {
  const bands = new Float64Array(bandMap.numBands);
  const bassLimit = Math.floor(bandMap.numBands * (cfg.BASS_BARS_RATIO || 0.30));

  for (let i = 0; i < bandMap.numBands; i++) {
    const { binLow, binHigh } = bandMap[i];
    const isBass = i < bassLimit;

    if (isBass) {
      // Graves: Combina 75% MAX (punch) + 25% AVG (forma orgánica)
      let maxVal = 0;
      let sum = 0;
      let count = 0;
      for (let b = binLow; b <= binHigh; b++) {
        if (b < magnitudes.length) {
          const val = magnitudes[b];
          if (val > maxVal) maxVal = val;
          sum += val;
          count++;
        }
      }
      const avgVal = count > 0 ? sum / count : 0;
      const maxW = cfg.BASS_MAX_WEIGHT || 0.75;
      const avgW = cfg.BASS_AVG_WEIGHT || 0.25;
      bands[i] = maxVal * maxW + avgVal * avgW;
    } else {
      // Medios y agudos: promedio (mean)
      let sum = 0;
      let count = 0;
      for (let b = binLow; b <= binHigh; b++) {
        if (b < magnitudes.length) {
          sum += magnitudes[b];
          count++;
        }
      }
      bands[i] = count > 0 ? sum / count : 0;
    }
  }

  return bands;
}

/**
 * Aplica física de audio diferenciada + Difusión Lateral en graves:
 *  - Graves: caída rápida (BASS_DECAY = 0.68) + difusión horizontal (BASS_DIFFUSION = 0.22).
 *  - Medios y agudos: movimiento fluido de ola (ATTACK = 0.97, DECAY = 0.72).
 */
function applySmoothing(state, current, numBands, bassLimit) {
  if (!state.prevBands || state.prevBands.length !== numBands) {
    state.prevBands = new Float64Array(numBands);
  }

  const result = new Float64Array(numBands);

  const bassAttack = cfg.BASS_ATTACK || 0.90;
  const bassDecay = cfg.BASS_DECAY || 0.68;
  const restAttack = cfg.ATTACK_RATE || 0.97;
  const restDecay = cfg.DECAY || 0.72;

  // 1. Attack / Decay vertical por banda
  for (let i = 0; i < numBands; i++) {
    const prev = state.prevBands[i];
    const curr = current[i];
    const isBass = i < bassLimit;

    const attack = isBass ? bassAttack : restAttack;
    const decay = isBass ? bassDecay : restDecay;

    if (curr > prev) {
      result[i] = curr * attack + prev * (1 - attack);
    } else {
      result[i] = prev * decay + curr * (1 - decay);
    }

    result[i] = clamp01(result[i]);
    state.prevBands[i] = result[i];
  }

  // 2. Difusión lateral (suavizado horizontal) SOLO en la zona de graves
  const diffusion = cfg.BASS_DIFFUSION || 0.22;
  for (let i = 1; i < bassLimit - 1; i++) {
    const left = state.prevBands[i - 1];
    const right = state.prevBands[i + 1];
    const center = state.prevBands[i];

    const diffVal = center * (1 - diffusion) + (left + right) * 0.5 * diffusion;
    result[i] = clamp01(diffVal);
    state.prevBands[i] = result[i];
  }

  return Array.from(result);
}

/**
 * Actualiza indicadores de pico con Peak Hold diferenciado (4 frames en graves vs 8 en medios/agudos).
 */
function updatePeaks(state, bands, numBands, bassLimit) {
  if (!state.peakBands || state.peakBands.length !== numBands) {
    state.peakBands = new Float64Array(numBands);
    state.peakHold = new Int32Array(numBands);
  }

  const peakHoldBass = cfg.PEAK_HOLD_BASS_FRAMES || 4;
  const peakHoldRest = cfg.PEAK_HOLD_FRAMES || 8;
  const peakDecay = cfg.PEAK_DECAY || 0.88;

  for (let i = 0; i < numBands; i++) {
    const current = bands[i];
    const isBass = i < bassLimit;
    const holdFrames = isBass ? peakHoldBass : peakHoldRest;

    if (current >= state.peakBands[i]) {
      state.peakBands[i] = current;
      state.peakHold[i] = holdFrames;
    } else if (state.peakHold[i] > 0) {
      state.peakHold[i]--;
    } else {
      state.peakBands[i] = Math.max(current, state.peakBands[i] * peakDecay);
    }
  }
}

module.exports = {
  clamp01,
  createHanningWindow,
  createLogBandMap,
  groupIntoBands,
  applySmoothing,
  updatePeaks,
};
