/**
 * spectrum-renderer.js — Renderizado ASCII del espectro arcoíris (v3 PRO)
 *
 * Mejoras PRO implementadas:
 *  - Mejora 3: Peaks más visibles (estilo Winamp/CAVA con decay gradual)
 *  - Mejora 5: Beat notorio con pulse suave (iluminar gradiente, no blanco puro)
 *  - Mejora 6: Fade de letras, warmup de siguiente línea, transiciones suaves
 *
 * Técnica de render: ANSI cursor control (sin console.clear).
 * Escribe todo el frame como un único string y hace flush atómico.
 */

const chalk = require("chalk");
const { formatTime } = require("../lrc-parser");
const cfg = require("./config");
const os = require("os");
const {
  buildGradientTable, truncate, clamp, resampleHeights, getCurrentLineIdx,
} = require("./spectrum-render-utils");
const { buildLyricSlots, resetLyricFade } = require("./spectrum-lyrics");

// ─── Geometry Cache ────────────────────────────────────────────────────
const isWindows = os.platform() === "win32";
let fixedWidth = null;
let fixedHeight = null;

function getTerminalSize() {
  let w = process.stdout.columns || 110;
  let h = process.stdout.rows || 30;

  if (isWindows) {
    if (!fixedWidth || w < fixedWidth - 5 || w > fixedWidth + 5) fixedWidth = w;
    if (!fixedHeight || h < fixedHeight - 3 || h > fixedHeight + 3) fixedHeight = h;
    return { width: fixedWidth, height: fixedHeight };
  }
  return { width: w, height: h };
}

// ─── Renderer State ────────────────────────────────────────────────────
let previousLineCount = 0;
let initialized = false;
let lastLayoutWidth = -1;
let lastLayoutHeight = -1;


function resetSpectrumRenderer() {
  initialized = false;
  previousLineCount = 0;
  lastLayoutWidth = -1;
  lastLayoutHeight = -1;
  fixedWidth = null;
  fixedHeight = null;
  resetLyricFade();
}

/**
 * Renderiza un frame completo del visualizador.
 */
function renderSpectrum(state) {
  const {
    bands = [],
    peaks = [],
    numBands = 0,
    beat = {},
    elapsed = 0,
    lyrics = [],
    songTitle = "LyricSync Visualizer",
    totalDuration = 0,
    playing = false,
    finished = false,
    volume = 100,
  } = state;

  const lineIdx = getCurrentLineIdx(lyrics, elapsed);
  const { width: termWidth, height: termHeight } = getTerminalSize();

  // Detección de resize
  if (lastLayoutWidth !== -1 && (termWidth !== lastLayoutWidth || termHeight !== lastLayoutHeight)) {
    initialized = false;
    previousLineCount = 0;
    process.stdout.write("\x1b[2J\x1b[3J\x1b[H");
  }
  lastLayoutWidth = termWidth;
  lastLayoutHeight = termHeight;

  const innerWidth = Math.max(60, Math.min(termWidth - 6, 140));
  // Reservar espacio para: header(4) + baseline(2) + progreso(2) + letras(9) + controles(3) = 20
  const maxHeight = Math.min(cfg.MAX_HEIGHT, Math.max(6, termHeight - 20));
  const effectiveHeight = maxHeight;

  // ─── Construir gradiente para este frame ───────────────────
  const gradient = buildGradientTable(effectiveHeight, beat.colorShift || 0);

  // ─── Beat intensity para pulse visual ──────────────────────
  const beatIntensity = clamp(beat.intensity || 0);

  // ─── Construir alturas flotantes del espectro ─────────────
  const bassLimit = Math.ceil(bands.length * 0.3);
  const bassPulse = beat.bassBeat ? (cfg.BEAT_HEIGHT_BOOST || 1.15) : 1;
  const barHeights = bands.map((v, i) => {
    const boosted = i < bassLimit ? v * bassPulse : v;
    return clamp(boosted) * effectiveHeight;
  });
  const peakHeights = peaks.map((v) => clamp(v) * effectiveHeight);

  // ─── Simetría perfecta (sin hueco central) ────────────────
  let displayBars = barHeights;
  let displayPeaks = peakHeights;
  if (cfg.SYMMETRIC && barHeights.length > 0) {
    const right = barHeights;
    const left = [...right].reverse();
    displayBars = [...left, ...right];
    const rightPeaks = peakHeights;
    const leftPeaks = [...rightPeaks].reverse();
    displayPeaks = [...leftPeaks, ...rightPeaks];
  }

  // Estirar el espectro para ocupar más ancho sin crecer en vertical.
  const maxSpectrumWidth = Math.max(20, termWidth - 8);
  const targetSpectrumWidth = Math.max(
    20,
    Math.min(maxSpectrumWidth, Math.round(innerWidth * 1.2))
  );
  displayBars = resampleHeights(displayBars, targetSpectrumWidth);
  displayPeaks = resampleHeights(displayPeaks, targetSpectrumWidth);

  // Centrar el espectro en la terminal
  const spectrumWidth = displayBars.length;
  const padLeft = Math.max(0, Math.floor((termWidth - spectrumWidth) / 2));
  const padding = " ".repeat(padLeft);

  const subBlocks = cfg.BAR_CHARS.SUB_BLOCKS || [" ", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
  const peakChar = cfg.BAR_CHARS.PEAK || "▀";

  // Helper: ¿es columna de bajos? (para pulse visual)
  const isBassColumn = (col) => cfg.SYMMETRIC
    ? col < bassLimit || col >= spectrumWidth - bassLimit
    : col < bassLimit;

  const lines = [];

  // ─── Header ────────────────────────────────────────────────
  const headerPad = Math.max(0, Math.floor((termWidth - innerWidth - 4) / 2));
  const hp = " ".repeat(headerPad);
  lines.push(hp + chalk.cyan("╔" + "═".repeat(innerWidth) + "╗"));
  lines.push(hp + chalk.cyan("║") + chalk.bold.white(`  🎵 ${truncate(songTitle, innerWidth - 6).padEnd(innerWidth - 3)}`) + chalk.cyan("║"));
  lines.push(hp + chalk.cyan("╚" + "═".repeat(innerWidth) + "╝"));
  lines.push("");

  // ─── Espectro (dibujado de arriba hacia abajo con Sub-Blocks Unicode) ─────────────
  for (let row = effectiveHeight - 1; row >= 0; row--) {
    let rowStr = padding;
    const color = gradient[row];

    for (let col = 0; col < spectrumWidth; col++) {
      const floatHeight = displayBars[col];
      const peakFloat = displayPeaks[col];

      const fullRowThreshold = row + 1;
      const rowFloor = row;

      if (floatHeight >= fullRowThreshold) {
        // ── Barra sólida de bloque entero ────────────────
        rowStr += chalk.rgb(color.r, color.g, color.b)(subBlocks[7]);
      } else if (floatHeight > rowFloor) {
        // ── Sub-block de alta resolución vertical (8 niveles) ──
        const frac = floatHeight - rowFloor;
        const subIndex = Math.min(7, Math.max(1, Math.floor(frac * 8)));
        rowStr += chalk.rgb(color.r, color.g, color.b)(subBlocks[subIndex]);
      } else if (peakFloat > floatHeight + 0.1 && Math.floor(peakFloat) === row) {
        // ── Peak Hold (marcador flotante blanco solo por encima de la barra) ─────────
        rowStr += chalk.bold.rgb(255, 255, 255)(peakChar);
      } else {
        rowStr += " ";
      }
    }

    lines.push(rowStr);
  }

  // ─── Línea base del espectro ───────────────────────────────
  const baseLine = padding + chalk.gray("▁".repeat(spectrumWidth));
  lines.push(baseLine);
  lines.push("");

  // ─── Barra de progreso ─────────────────────────────────────
  const timeInfoLength = 22;
  const barWidth = Math.max(10, innerWidth - timeInfoLength);
  const progress = Math.min(elapsed / (totalDuration || 1), 1);
  const filled = Math.round(progress * barWidth);
  const empty = barWidth - filled;
  const bar = chalk.cyan("█".repeat(filled)) + chalk.gray("░".repeat(empty));
  const statusIcon = finished ? "⏹" : playing ? "▶" : "⏸";
  const statusColor = finished ? chalk.gray : playing ? chalk.green : chalk.yellow;

  lines.push(`  ${statusColor(statusIcon)}  ${bar}  ${chalk.yellow(formatTime(elapsed))} / ${chalk.gray(formatTime(totalDuration))}`);
  lines.push("");

  // ─── Letras con fade/warmup (Mejora 6) ─────────────────────
  const volStr = `[Vol: ${String(volume).padStart(3)}%]`;
  const dashesCount = innerWidth + 2 - 12 - volStr.length - 1;
  lines.push(chalk.cyan("  ── Letras " + "─".repeat(Math.max(0, dashesCount)) + " ") + chalk.cyan.dim(volStr));
  lines.push("");

  const lyricSlots = buildLyricSlots({ lineIdx, lyrics, elapsed, finished, innerWidth });
  for (const slot of lyricSlots) lines.push(slot);

  lines.push("");
  lines.push(chalk.cyan("  " + "─".repeat(innerWidth + 2)));

  // ─── Controles ─────────────────────────────────────────────
  if (finished) {
    lines.push(chalk.bold.green("  ✅ ¡Canción terminada!"));
    lines.push(chalk.gray("     👉 Pulsa [Enter] o [Espacio] para volver al menú principal..."));
  } else {
    const footerStr = playing
      ? `[Espacio] Pausar   [← →] ±10 seg   [↑ ↓] Volumen   [Q/Esc] Salir`
      : `[Espacio] Reanudar   [← →] ±10 seg   [↑ ↓] Volumen   [Q/Esc] Salir`;
    lines.push(chalk.gray("  " + footerStr));
    lines.push("");
  }

  // ─── Rellenar hasta altura segura ──────────────────────────
  const maxSafeHeight = Math.max(5, termHeight - 1);
  if (lines.length > maxSafeHeight) {
    lines.length = maxSafeHeight;
  }

  // ─── Flush atómico (1 solo write) ──────────────────────────
  let output = "";

  if (!initialized) {
    output += "\n".repeat(lines.length);
    output += `\x1b[${lines.length}A\x1b[1G`;
    initialized = true;
  } else if (previousLineCount > 0) {
    output += `\x1b[${previousLineCount}A\x1b[1G`;
  }

  for (const line of lines) {
    output += line + "\x1b[K\n";
  }

  output += "\x1b[J\r\x1b[1G";
  process.stdout.write(output);

  previousLineCount = lines.length;
  return lineIdx;
}

module.exports = { renderSpectrum, resetSpectrumRenderer, getCurrentLineIdx };
