/**
 * spectrum-lyrics.js — Seccion de letras del visualizador (5 slots con fade/warmup).
 * Mantiene el estado de transicion entre lineas.
 */

const chalk = require("chalk");
const cfg = require("./config");
const { truncate, clamp, easeOutCubic, mix, renderProgressLine } = require("./spectrum-render-utils");

// Estado de fade para letras (interpolación entre líneas)
let prevLineIdx = -1;
let fromLineIdx = -1;
let lineChangeTimeMs = 0;

function resetLyricFade() {
  prevLineIdx = -1;
  fromLineIdx = -1;
  lineChangeTimeMs = 0;
}

function buildLyricSlots({ lineIdx, lyrics, elapsed, finished, innerWidth }) {
  // Detectar cambio de línea para fade timing
  const nowMs = Date.now();
  if (lineIdx !== prevLineIdx) {
    fromLineIdx = Math.abs(lineIdx - prevLineIdx) === 1 ? prevLineIdx : -1;
    lineChangeTimeMs = nowMs;
    prevLineIdx = lineIdx;
  }

  // 5 slots fijos para letras — transiciones tipo Spotify
  const lyricSlots = ["", "", "", "", ""];
  if (finished) {
    lyricSlots[2] = chalk.rgb(95, 95, 95).italic(`      (Fin de la canción)`);
  } else if (lineIdx >= 0) {
    const easeOut = easeOutCubic;
    // Transición dura lo configurado o 600ms
    const transitionDuration = cfg.LYRIC_TRANSITION_MS || 600;
    const transition = lineChangeTimeMs
      ? easeOut((nowMs - lineChangeTimeMs) / transitionDuration)
      : 1;

    const inLineTransition = fromLineIdx >= 0 && fromLineIdx !== lineIdx && transition < 1;
    const maxLyricWidth = innerWidth - 8;

    const isFirstHalf = inLineTransition && transition < 0.5;
    const baseIdx = isFirstHalf ? lineIdx - 1 : lineIdx;

    const texts = [
      (baseIdx > 1) ? lyrics[baseIdx - 2].text : "",
      (baseIdx > 0) ? lyrics[baseIdx - 1].text : "",
      lyrics[baseIdx].text,
      (baseIdx < lyrics.length - 1) ? lyrics[baseIdx + 1].text : "",
      (baseIdx < lyrics.length - 2) ? lyrics[baseIdx + 2].text : "",
    ];

    const activeColorBase = { r: 57, g: 255, b: 20 }; // Verde neón
    const restColorBase = { r: 95, g: 95, b: 95 };     // Gris opaco

    const getProgressOf = (idx) => {
      if (idx < 0 || idx >= lyrics.length) return 0;
      const nextTime = lyrics[idx + 1] ? lyrics[idx + 1].time : lyrics[idx].time + 3;
      const duration = nextTime - lyrics[idx].time;
      return clamp((elapsed - lyrics[idx].time) / (duration || 1));
    };

    if (inLineTransition) {
      const factorActive = transition;
      const factorOldActive = 1 - transition;

      const colorNewActive = {
        r: mix(restColorBase.r, activeColorBase.r, factorActive),
        g: mix(restColorBase.g, activeColorBase.g, factorActive),
        b: mix(restColorBase.b, activeColorBase.b, factorActive),
      };

      const colorOldActive = {
        r: mix(restColorBase.r, activeColorBase.r, factorOldActive),
        g: mix(restColorBase.g, activeColorBase.g, factorOldActive),
        b: mix(restColorBase.b, activeColorBase.b, factorOldActive),
      };

      if (isFirstHalf) {
        lyricSlots[0] = texts[0] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[0], maxLyricWidth)}`) : "";
        lyricSlots[1] = texts[1] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[1], maxLyricWidth)}`) : "";

        const prog2 = getProgressOf(lineIdx - 1);
        lyricSlots[2] = renderProgressLine("  ♪   ", texts[2], maxLyricWidth, prog2, colorOldActive, restColorBase);

        const prog3 = getProgressOf(lineIdx);
        lyricSlots[3] = texts[3] ? renderProgressLine("      ", texts[3], maxLyricWidth, prog3, colorNewActive, restColorBase, false) : "";

        lyricSlots[4] = texts[4] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[4], maxLyricWidth)}`) : "";
      } else {
        lyricSlots[0] = texts[0] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[0], maxLyricWidth)}`) : "";

        const prog1 = getProgressOf(lineIdx - 1);
        lyricSlots[1] = texts[1] ? renderProgressLine("      ", texts[1], maxLyricWidth, prog1, colorOldActive, restColorBase, false) : "";

        const prog2 = getProgressOf(lineIdx);
        lyricSlots[2] = renderProgressLine("  ♪   ", texts[2], maxLyricWidth, prog2, colorNewActive, restColorBase);

        lyricSlots[3] = texts[3] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[3], maxLyricWidth)}`) : "";
        lyricSlots[4] = texts[4] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[4], maxLyricWidth)}`) : "";
      }
    } else {
      lyricSlots[0] = texts[0] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[0], maxLyricWidth)}`) : "";
      lyricSlots[1] = texts[1] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[1], maxLyricWidth)}`) : "";

      const prog2 = getProgressOf(lineIdx);
      lyricSlots[2] = renderProgressLine("  ♪   ", texts[2], maxLyricWidth, prog2, activeColorBase, restColorBase);

      lyricSlots[3] = texts[3] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[3], maxLyricWidth)}`) : "";
      lyricSlots[4] = texts[4] ? chalk.rgb(restColorBase.r, restColorBase.g, restColorBase.b)(`      ${truncate(texts[4], maxLyricWidth)}`) : "";
    }
  } else {
    lyricSlots[2] = chalk.rgb(95, 95, 95).italic(`  ♪   Esperando que comience la letra...`);
  }
  return lyricSlots;
}

module.exports = { buildLyricSlots, resetLyricFade };
