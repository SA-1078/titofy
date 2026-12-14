/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * menu-actions/common.js — Utilidades compartidas de los menus de pista
 */

const fs = require("fs");
const chalk = require("chalk");
const { prompt } = require("../prompt");
const ui = require("../theme");
const { getLrcPath, formatFileName } = require("../../config");

async function pause(message = "Presiona Enter para volver") {
  try {
    return await prompt([{
      type: "input",
      name: "_",
      message: chalk.gray(message),
    }]);
  } catch (err) {
    if (err.name === "ExitPromptError" || err.message?.includes("force closed")) {
      process.stdout.write("\x1b[?25h\x1b[?7h\x1b[?1049l\x1b[0m\x1b[2J\x1b[3J\x1b[H");
      process.exit(0);
    }
  }
}

function lrcLineCount(lrcPath) {
  if (!fs.existsSync(lrcPath)) return 0;
  return fs.readFileSync(lrcPath, "utf-8")
    .split(/\r?\n/)
    .filter((line) => /^\[\d/.test(line))
    .length;
}

function showLyricsPreview(lrcPath, mode = "online", maxLines = 8) {
  if (!fs.existsSync(lrcPath)) return;
  const lines = fs.readFileSync(lrcPath, "utf-8")
    .split(/\r?\n/)
    .filter((l) => l.startsWith("[") && !l.startsWith("[ti") && !l.startsWith("[by") && !l.startsWith("[ar") && !l.startsWith("[al"));

  if (lines.length === 0) return;

  let titleLabel = "📋 Preview de letras obtenidas:";
  if (mode === "ai" || mode === "ai_generated") {
    titleLabel = "📋 Preview de letras generadas con IA:";
  } else if (mode === "aligned" || mode === "online_aligned") {
    titleLabel = "📋 Preview de letras alineadas:";
  } else if (mode === "online" || mode === "online_synced") {
    titleLabel = "📋 Preview de letras obtenidas online:";
  }

  console.log(`\n  ${titleLabel}`);
  console.log(chalk.gray("  " + "─".repeat(56)));
  lines.slice(0, maxLines).forEach((line) => {
    console.log(`     ${chalk.cyan(line.slice(0, 10))} ${line.slice(10)}`);
  });
  if (lines.length > maxLines) {
    console.log(chalk.gray(`     ... y ${lines.length - maxLines} líneas más`));
  }
  console.log(chalk.gray("  " + "─".repeat(56)) + "\n");
}

function renderTrackHeader(audioPath) {
  const lrcPath = getLrcPath(audioPath);
  const synced = fs.existsSync(lrcPath);
  const rows = [
    ui.kv("Pista", ui.clip(formatFileName(audioPath), ui.width() - 18)),
    ui.kv("Archivo", ui.clip(audioPath, ui.width() - 17)),
    synced
      ? `${ui.kv("Estado", `${ui.pill("SYNC", "ok")}  ${lrcLineCount(lrcPath)} lineas sincronizadas`)}`
      : `${ui.kv("Estado", `${ui.pill("PENDIENTE", "warn")}  faltan letras`)}`,
  ];

  ui.header("Acciones de pista");
  ui.box("Pista", rows);
}

module.exports = { pause, lrcLineCount, showLyricsPreview, renderTrackHeader };
