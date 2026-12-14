#!/usr/bin/env node
/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * generate-lrc.js — Titofy CLI
 * Genera un archivo .lrc sincronizado a partir de un archivo de audio
 * usando Whisper local (100% offline, sin API key).
 *
 * Uso:
 *   node generate-lrc.js <audio>
 *   node generate-lrc.js song.mp3 --language es
 *   node generate-lrc.js song.mp3 --model small --language es
 *   node generate-lrc.js song.mp3 --words          (timestamp por palabra)
 *
 * Modelos:
 *   turbo  → súper rápido, precisión extrema (large-v3)  ← lo mejor
 *   small  → buen balance calidad/velocidad  ← el bueno
 *   base   → rápido, baja precisión  ← el rápido
 */

const { spawn } = require("child_process");
const path = require("path");
const fs = require("fs");
const { resolveTitofyServer } = require("./src/rust-engine-resolver");
// ─── Parsear argumentos ────────────────────────────────────────────────────────
const args = process.argv.slice(2);

if (args.length === 0 || args.includes("--help") || args.includes("-h")) {
  console.log(`
🎵 Titofy CLI — Generador de letras offline con Whisper

Uso:
  node generate-lrc.js <audio> [opciones]

Opciones:
  --output  -o  <archivo.lrc>   Nombre del archivo de salida
  --model   -m  <modelo>        Modelo Whisper a usar (default: small)
  --language -l <codigo>        Forzar idioma: es, en, pt, fr... (default: auto)
  --words                       Timestamps por PALABRA (más preciso)
  --force                       Regenerar aunque ya exista el .lrc

Modelos:
  turbo  → Súper rápido, precisión extrema (large-v3)  ← lo mejor de lo mejor
  small  → Buen balance calidad/velocidad  ← el bueno
  base   → Rápido, menor precisión  ← el rápido

Ejemplos:
  node generate-lrc.js song.mp3
  node generate-lrc.js song.mp3 --language es
  node generate-lrc.js song.mp3 --model turbo --language es
  node generate-lrc.js song.mp3 --words --language es
  node generate-lrc.js "C:\\Music\\cancion.mp3" --output letras.lrc
`);
  process.exit(0);
}

const audioFile = args[0];

function optionIndex(...names) {
  const indexes = names.map((name) => args.indexOf(name)).filter((idx) => idx !== -1);
  return indexes.length ? Math.min(...indexes) : -1;
}

const outputIndex = optionIndex("--output", "-o");
const outputWasExplicit = outputIndex !== -1 && args[outputIndex + 1];
const lrcDir = path.join(__dirname, "lrc");
const defaultOutputFile = path.join(lrcDir, path.basename(audioFile, path.extname(audioFile)) + ".lrc");
const outputFile = outputWasExplicit
  ? path.resolve(args[outputIndex + 1])
  : defaultOutputFile;

const modelIndex = args.indexOf("--model") !== -1 ? args.indexOf("--model") : args.indexOf("-m");
const model = modelIndex !== -1 && args[modelIndex + 1] ? args[modelIndex + 1] : "small";

const langIndex = args.indexOf("--language") !== -1 ? args.indexOf("--language") : args.indexOf("-l");
const language = langIndex !== -1 && args[langIndex + 1] ? args[langIndex + 1] : null;

const wordMode = args.includes("--words");
const force = args.includes("--force");

// ─── Validar archivo de entrada ───────────────────────────────────────────────
if (!fs.existsSync(audioFile)) {
  console.error(`❌ No se encontró el archivo: ${audioFile}`);
  process.exit(1);
}

if (!fs.existsSync(lrcDir)) {
  fs.mkdirSync(lrcDir, { recursive: true });
}

// ─── Resolver binario nativo Rust ─────────────────────────────────────────────
const rustArgs = ["transcribe", audioFile, "--output", outputFile, "--model", model];
if (language) rustArgs.push("--language", language);
if (wordMode) rustArgs.push("--words");
if (force) rustArgs.push("--force");

const env = { ...process.env };
const serverBin = resolveTitofyServer(env);

if (!serverBin) {
  console.error("❌ No se encontró el binario nativo 'titofy-server'.");
  console.error("   Compílalo con: cd rust && cargo build --release -p titofy-server --features vulkan");
  process.exit(1);
}

const existingLrc = fs.existsSync(outputFile)
  ? outputFile
  : (!outputWasExplicit && fs.existsSync(defaultOutputFile) ? defaultOutputFile : null);

if (existingLrc && !force) {
  console.log("");
  console.log(`✅ Ya existe el archivo LRC: ${path.relative(__dirname, existingLrc)}`);
  console.log("   Saltando Whisper y abriendo el reproductor directamente.");
  console.log("   Usa --force si quieres regenerar la letra.");
  console.log("");

  const playerArgs = [
    path.join(__dirname, "index.js"),
    "--audio", path.resolve(audioFile),
    "--lrc", existingLrc,
  ];

  const player = spawn(process.execPath, playerArgs, { stdio: "inherit", env });
  player.on("error", (err) => {
    console.error(`❌ Error al abrir el reproductor: ${err.message}`);
    process.exit(1);
  });
  player.on("close", (code) => process.exit(code || 0));
  return;
}

const proc = spawn(serverBin, rustArgs, { stdio: "inherit", env });

proc.on("error", (err) => {
  console.error(`❌ Error al ejecutar titofy-server: ${err.message}`);
  process.exit(1);
});

proc.on("close", (code) => {
  if (code !== 0) {
    console.error(`\n❌ titofy-server terminó con código de error: ${code}`);
    process.exit(code);
  }
});
