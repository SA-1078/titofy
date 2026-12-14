/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * menu-actions/lyrics-local.js — Generacion (Whisper) y alineacion forzada local via titofy-server
 */

const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");
const { prompt } = require("../prompt");
const ui = require("../theme");
const { SYSTEM_ENV, getLrcPath, formatFileName } = require("../../config");
const { resolveTitofyServer } = require("../../rust-engine-resolver");
const { showLyricsPreview } = require("./common");

async function generateLrc(audioPath, model = "small", language = "auto") {
  const lrcPath = getLrcPath(audioPath);
  const serverBin = resolveTitofyServer(SYSTEM_ENV);

  if (!serverBin) {
    ui.notice("Motor Rust no disponible", "Compila el motor nativo con: cd rust && cargo build --release -p titofy-server", "danger");
    return false;
  }

  const success = await new Promise((resolve) => {
    const proc = spawn(
      serverBin,
      ["transcribe", audioPath, "--output", lrcPath, "--model", model, "--language", language, "--force"],
      { stdio: "inherit", env: SYSTEM_ENV }
    );

    proc.on("close", (code) => {
      resolve(code === 0);
    });

    proc.on("error", () => {
      ui.notice("Motor Rust no disponible", "No se pudo ejecutar titofy-server.", "danger");
      resolve(false);
    });
  });

  if (success && fs.existsSync(lrcPath)) {
    showLyricsPreview(lrcPath, "ai");
  }

  return success;
}

async function alignLyrics(audioPath) {
  const lrcPath = getLrcPath(audioPath);

  ui.header("Alineacion forzada");
  ui.box("Pista", [
    ui.kv("Pista", ui.clip(formatFileName(audioPath), ui.width() - 18)),
    ui.kv("Salida", `lrc/${path.basename(lrcPath)}`),
  ]);

  const { lyricsSource } = await prompt([{
    type: "list",
    name: "lyricsSource",
    message: "Fuente de letras",
    choices: [
      ui.actionChoice("Archivo de texto", "Usar un .txt existente", "file", "info"),
      ui.actionChoice("Pegar en terminal", "Termina con FIN en una linea", "input", "info"),
      ui.separator(),
      ui.actionChoice("Volver", "Regresar al menu de pista", "back", "muted"),
    ],
    pageSize: 6,
  }]);

  if (lyricsSource === "back") return;

  let lyricsText = "";

  if (lyricsSource === "file") {
    const { txtPath } = await prompt([{
      type: "input",
      name: "txtPath",
      message: "Ruta del .txt con letras",
    }]);

    const cleanPath = txtPath.trim().replace(/^"|"$/g, "");
    if (!fs.existsSync(cleanPath)) {
      ui.notice("Archivo no encontrado", cleanPath, "danger");
      return;
    }
    lyricsText = fs.readFileSync(cleanPath, "utf-8");
  } else {
    ui.notice("Pegar letras", "Escribe una linea por vez. Usa FIN para terminar.", "info");
    const lines = [];
    while (true) {
      const { line } = await prompt([{
        type: "input",
        name: "line",
        message: ">",
      }]);
      if (line.trim().toUpperCase() === "FIN") break;
      lines.push(line);
    }
    lyricsText = lines.join("\n");
  }

  if (!lyricsText.trim()) {
    ui.notice("Cancelado", "El texto de letras esta vacio.", "warn");
    return;
  }

  ui.notice("Alineacion", `Sincronizando ${lyricsText.split(/\r?\n/).length} linea(s)...`, "info");

  const tempTxt = path.join(__dirname, "..", "..", "..", "_temp_lyrics.txt");
  fs.writeFileSync(tempTxt, lyricsText, "utf-8");
  const serverBin = resolveTitofyServer(SYSTEM_ENV);

  if (!serverBin) {
    try { fs.unlinkSync(tempTxt); } catch { }
    ui.notice("Motor Rust no disponible", "Compila el motor nativo con: cd rust && cargo build --release -p titofy-server", "danger");
    return false;
  }

  return new Promise((resolve) => {
    const proc = spawn(
      serverBin,
      ["align", audioPath, "--lyrics", tempTxt, "--output", lrcPath, "--language", "es"],
      { stdio: "inherit", env: SYSTEM_ENV }
    );

    proc.on("close", (code) => {
      try { fs.unlinkSync(tempTxt); } catch { }

      if (code === 0) {
        ui.notice("Alineacion completada", `Guardado en lrc/${path.basename(lrcPath)}`, "ok");
      } else {
        ui.notice("Alineacion fallida", `titofy-server salio con codigo ${code}.`, "danger");
      }
      resolve(code === 0);
    });

    proc.on("error", () => {
      try { fs.unlinkSync(tempTxt); } catch { }
      ui.notice("Motor Rust no disponible", "No se pudo ejecutar titofy-server.", "danger");
      resolve(false);
    });
  });
}

module.exports = { generateLrc, alignLyrics };
