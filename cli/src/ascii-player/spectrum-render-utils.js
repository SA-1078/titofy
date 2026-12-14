/**
 * spectrum-render-utils.js — Helpers puros del renderizador del espectro
 * (gradiente, interpolacion, truncado, busqueda de linea de letra).
 */

const chalk = require("chalk");
const cfg = require("./config");

// ─── Gradient System ───────────────────────────────────────────────────

function buildGradientTable(numRows, colorShift = 0) {
  const stops = cfg.GRADIENT_STOPS;
  const numStops = stops.length;
  const table = [];

  for (let row = 0; row < numRows; row++) {
    const t = numRows > 1 ? row / (numRows - 1) : 0;
    const shiftedT = (t + colorShift / numStops) % 1;
    const scaledIdx = shiftedT * (numStops - 1);
    const idx = Math.floor(scaledIdx);
    const frac = scaledIdx - idx;

    const c1 = stops[Math.min(idx, numStops - 1)];
    const c2 = stops[Math.min(idx + 1, numStops - 1)];

    table.push({
      r: Math.round(c1.r + (c2.r - c1.r) * frac),
      g: Math.round(c1.g + (c2.g - c1.g) * frac),
      b: Math.round(c1.b + (c2.b - c1.b) * frac),
    });
  }

  return table;
}

function truncate(str, max) {
  return str.length > max ? str.substring(0, max - 1) + "…" : str;
}

function clamp(value, min = 0, max = 1) {
  return Math.max(min, Math.min(max, value));
}

function easeOutCubic(t) {
  const x = clamp(t);
  return 1 - Math.pow(1 - x, 3);
}

function mix(a, b, t) {
  return Math.round(a + (b - a) * clamp(t));
}

function mixFloat(a, b, t) {
  return a + (b - a) * clamp(t);
}

function resampleHeights(values, targetLength) {
  if (!values.length || targetLength <= 0) return [];
  if (values.length === targetLength) return values;
  if (targetLength === 1) return [values[0]];

  const result = [];
  const scale = (values.length - 1) / (targetLength - 1);

  for (let i = 0; i < targetLength; i++) {
    const pos = i * scale;
    const left = Math.floor(pos);
    const right = Math.min(values.length - 1, left + 1);
    const t = pos - left;
    result.push(mixFloat(values[left], values[right], t));
  }

  return result;
}

function renderProgressLine(prefix, text, maxTextWidth, progress, activeColor, restColor, bold = true) {
  const clipped = truncate(text, maxTextWidth);
  const split = Math.max(0, Math.min(clipped.length, Math.round(clipped.length * clamp(progress))));
  const active = clipped.slice(0, split);
  const rest = clipped.slice(split);
  const colorActive = bold ? chalk.bold.rgb(activeColor.r, activeColor.g, activeColor.b) : chalk.rgb(activeColor.r, activeColor.g, activeColor.b);
  const colorRest = chalk.rgb(restColor.r, restColor.g, restColor.b);
  return prefix + colorActive(active) + colorRest(rest);
}

function getCurrentLineIdx(lyrics, elapsed) {
  let low = 0;
  let high = lyrics.length - 1;
  let idx = -1;

  while (low <= high) {
    const mid = Math.floor((low + high) / 2);
    if (elapsed >= lyrics[mid].time) {
      idx = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }

  return idx;
}

/**
 * Brighten a color by a factor (for beat pulses).
 * More subtle than pure white — preserves the gradient feel.
 */
function brighten(color, amount) {
  return {
    r: Math.min(255, color.r + amount),
    g: Math.min(255, color.g + amount),
    b: Math.min(255, color.b + amount),
  };
}

module.exports = {
  buildGradientTable,
  truncate,
  clamp,
  easeOutCubic,
  mix,
  mixFloat,
  resampleHeights,
  renderProgressLine,
  getCurrentLineIdx,
  brighten,
};
