/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * menu-actions/lyrics-online.js — Obtencion de letras online (hibrido) y alineacion con audio local
 */

const fs = require("fs");
const chalk = require("chalk");
const ui = require("../theme");
const { getLrcPath, formatFileName } = require("../../config");
const { LyricSyncAPI } = require("../../api-client");
const { lrcLineCount, showLyricsPreview } = require("./common");
const { generateLrc } = require("./lyrics-local");

async function resolveHybridLyrics(audioPath, options = {}) {
  const lrcPath = getLrcPath(audioPath);
  const fileName = formatFileName(audioPath);
  let artist = null;
  let title = fileName;

  if (fileName.includes(" - ")) {
    const parts = fileName.split(" - ");
    artist = parts[0].trim();
    title = parts.slice(1).join(" - ").trim();
  }

  ui.header(options.force ? "Regenerando Letras (Modo Hibrido)" : "Obteniendo Letras (Modo Hibrido)");
  ui.box("Pista", [
    ui.kv("Pista", ui.clip(fileName, ui.width() - 18)),
    ui.kv("Estrategia", "Online (LRCLIB / Lyrics.ovh) → Whisper IA Local"),
  ]);

  console.log(chalk.cyan("  🔍 Buscando en proveedores online (LRCLIB / Lyrics.ovh)..."));

  const api = new LyricSyncAPI();
  const isApiReady = await api.ensureServerRunning();

  if (isApiReady) {
    try {
      const res = await api.resolveLyrics(artist, title, {
        audioPath,
        mode: "auto",
        language: "auto",
        outputPath: lrcPath,
        force: true,
        timeout: 60000,
      });

      if (res && res.lines && res.lines.length > 0 && fs.existsSync(lrcPath)) {
        const source = res.source || "online_synced";
        const lineCount = res.lines.length;

        if (source === "online_aligned" || (res.provider && res.provider.includes("calibrado"))) {
          ui.notice(
            "🎯 Letra oficial obtenida y calibrada con tu audio en tiempo real",
            `Fuente texto: ${res.provider || "LRCLIB"} · ${lineCount} líneas sincronizadas con Whisper IA`,
            "ok"
          );
        } else {
          ui.notice(
            "⚡ Letras sincronizadas obtenidas al instante",
            `Fuente: ${res.provider || "LRCLIB"} · ${lineCount} líneas sincronizadas`,
            "ok"
          );
        }

        showLyricsPreview(lrcPath, "aligned");
        return true;
      }

    } catch {
      // No encontrado online — continuar a Whisper local
    }
  }


  // ── No se encontró online: Avisar explícitamente y ejecutar Whisper con barra ──
  console.log(chalk.yellow("\n  ⚠️  No se encontraron letras en proveedores online para esta pista."));
  console.log(chalk.cyan("  🤖 Iniciando transcripción local con IA (Whisper)...\n"));

  const success = await generateLrc(audioPath, "small", "es");
  if (success) {
    ui.notice(
      "🤖 Transcripción IA completada",
      `Motor: Whisper local · ${lrcLineCount(lrcPath)} líneas sincronizadas`,
      "ok"
    );
  }
  return success;
}

async function alignOnlineLyricsWithLocalAudio(audioPath) {
  const lrcPath = getLrcPath(audioPath);
  const fileName = formatFileName(audioPath);
  let artist = null;
  let title = fileName;

  if (fileName.includes(" - ")) {
    const parts = fileName.split(" - ");
    artist = parts[0].trim();
    title = parts.slice(1).join(" - ").trim();
  }

  ui.header("Alineacion con Audio Local");
  ui.box("Pista", [
    ui.kv("Pista", ui.clip(fileName, ui.width() - 18)),
    ui.kv("Estrategia", "Descarga texto oficial y lo sincroniza con tu audio local exacto"),
  ]);

  console.log(chalk.cyan("  🔍 Obteniendo texto oficial y alineando con tu audio..."));

  const api = new LyricSyncAPI();
  const isApiReady = await api.ensureServerRunning();

  if (isApiReady) {
    try {
      const res = await api.resolveLyrics(artist, title, {
        audioPath,
        mode: "online_align",
        language: "es",
        outputPath: lrcPath,
        force: true,
        timeout: 60000,
      });

      if (res && res.lines && res.lines.length > 0 && fs.existsSync(lrcPath)) {
        ui.notice(
          "🎯 Letra oficial alineada milimetricamente con tu audio",
          `Fuente: ${res.provider || "Online"} · ${res.lines.length} lineas sincronizadas`,
          "ok"
        );
        showLyricsPreview(lrcPath, "aligned");
        return true;
      }
    } catch (err) {
      ui.notice("Aviso de alineacion", err.message, "warn");
    }
  }

  ui.notice("No se pudo alinear online", "Prueba con transcripcion directa de Whisper o archivo .txt", "warn");
  return false;
}

module.exports = { resolveHybridLyrics, alignOnlineLyricsWithLocalAudio };
