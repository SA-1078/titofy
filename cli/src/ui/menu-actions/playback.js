/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * menu-actions/playback.js — Reproduccion e inspeccion de archivos .lrc
 */

const fs = require("fs");
const path = require("path");
const chalk = require("chalk");
const ui = require("../theme");
const { SYSTEM_ENV, getLrcPath, formatFileName } = require("../../config");
const { startPlayer } = require("../../player");
const { startAsciiPlayer } = require("../../ascii-player");
const { pause } = require("./common");

async function playSong(audioPath) {
  const lrcPath = getLrcPath(audioPath);

  if (!fs.existsSync(lrcPath)) {
    ui.notice("Faltan letras", "Genera o alinea letras antes de reproducir esta pista.", "warn");
    return;
  }

  ui.notice("Iniciando reproductor", path.basename(audioPath), "info");
  await startPlayer(audioPath, lrcPath, SYSTEM_ENV);
}

async function playSongVisualizer(audioPath) {
  const lrcPath = getLrcPath(audioPath);

  if (!fs.existsSync(lrcPath)) {
    ui.notice("Faltan letras", "Genera o alinea letras antes de usar el visualizador.", "warn");
    return;
  }

  await startAsciiPlayer(audioPath, lrcPath, SYSTEM_ENV);
}

async function inspectLrc(audioPath) {
  const lrcPath = getLrcPath(audioPath);
  if (!fs.existsSync(lrcPath)) {
    ui.notice("Faltan letras", "Aun no existe archivo .lrc para esta pista.", "warn");
    return;
  }

  const content = fs.readFileSync(lrcPath, "utf-8");
  const lines = content.split(/\r?\n/).filter(Boolean);

  ui.header("Inspeccion de letras");
  ui.box("Archivo LRC", [
    ui.kv("Pista", ui.clip(formatFileName(audioPath), ui.width() - 18)),
    ui.kv("Ruta", ui.clip(lrcPath, ui.width() - 16)),
    ui.kv("Lineas", String(lines.length)),
  ]);

  console.log(chalk.bold("  📜 Primeras lineas del archivo:"));
  console.log(chalk.gray("  " + "─".repeat(Math.min(ui.width(), 64))));
  lines.slice(0, 12).forEach((line) => {
    if (line.startsWith("[")) {
      console.log(`     ${chalk.cyan(line.slice(0, 10))} ${line.slice(10)}`);
    } else {
      console.log(`     ${line}`);
    }
  });
  console.log(chalk.gray("  " + "─".repeat(Math.min(ui.width(), 64))) + "\n");

  await pause();
}

module.exports = { playSong, playSongVisualizer, inspectLrc };
