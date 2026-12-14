/**
 * Titofy — Copyright (C) 2026 Titofy
 * Licensed under GNU General Public License v3.0 or later.
 *
 * menu-actions.js — Acciones Individuales de Pista y Flujos de la CLI
 */

const chalk = require("chalk");
const { prompt } = require("./prompt");
const ui = require("./theme");
const { exitAltScreen, enterAltScreen, customList } = require("./alt-screen");
const { chooseModel, confirmSlowModel } = require("./model-selector");
const { batchGenerateMenu } = require("./batch-ui");

const { hasLrc, formatFileName } = require("../config");

const { pause, renderTrackHeader } = require("./menu-actions/common");
const { generateLrc, alignLyrics } = require("./menu-actions/lyrics-local");
const { resolveHybridLyrics } = require("./menu-actions/lyrics-online");
const { playSong, playSongVisualizer, inspectLrc } = require("./menu-actions/playback");

async function regenerateLyricsMenu(audioPath) {
  ui.header("Regenerar Letras");
  ui.box("Pista", [
    ui.kv("Pista", ui.clip(formatFileName(audioPath), ui.width() - 18)),
    ui.kv("Accion", "Reemplazar la letra actual con un nuevo procesamiento"),
  ]);

  const { method } = await prompt([{
    type: "list",
    name: "method",
    message: "Selecciona el metodo de regeneracion",
    choices: [
      ui.actionChoice("1. Automatico (Hibrido: Online + Calibracion IA)", "Busca texto oficial y lo calibra con tu audio local (Recomendado)", "resolve", "ok"),
      ui.actionChoice("2. Solo IA local (Whisper)", "Transcribir audio offline forzando Whisper desde cero", "gen", "info"),
      ui.actionChoice("3. Forced Alignment (.txt local)", "Sincronizar una letra desde archivo .txt", "align", "info"),
      ui.separator(),
      ui.actionChoice("Volver", "Cancelar y regresar al menu de pista", "back", "muted"),
    ],
    pageSize: 6,
  }]);

  if (method === "back" || !method) return;

  if (method === "resolve") {
    await resolveHybridLyrics(audioPath, { force: true });
    await pause();
  } else if (method === "gen") {
    const model = await chooseModel();
    if (model !== "__back__") {
      const ok = await confirmSlowModel(model, 1);
      if (ok) {
        ui.header("Generando letras");
        ui.notice("Iniciando Whisper local", `Modelo: ${model}`, "info");
        const okGen = await generateLrc(audioPath, model);
        if (okGen) {
          ui.notice("Transcribir completado", "El archivo .lrc se actualizo correctamente.", "ok");
        }
        await pause();
      }
    }
  } else if (method === "align") {
    await alignLyrics(audioPath);
    await pause();
  }
}



async function trackMenu(audioPath) {
  while (true) {
    const synced = hasLrc(audioPath);

    const choices = [];

    if (synced) {
      // Pista con letras sincronizadas: Opciones principales de reproductor
      choices.push(ui.actionChoice("Visualizador ASCII (Espectro PRO)", "Reproducir con visualizador animado de frecuencias", "play_viz", "ok"));
      choices.push(ui.actionChoice("Reproductor clasico", "Reproducir audio con sincronizacion de letras clasica", "play", "info"));
      choices.push(ui.actionChoice("Ver contenido del .lrc", "Inspeccionar marcas de tiempo y texto", "inspect", "info"));
      choices.push(ui.separator("Mantenimiento"));
      choices.push(ui.actionChoice("Regenerar letras", "Elegir metodo: Automatico (Online+IA), Solo Whisper o .txt", "regenerate", "muted"));
    } else {
      // Pista pendiente de letras
      choices.push(ui.actionChoice("Obtener letras (Modo Hibrido: Online + IA)", "Busca online (LRCLIB), alinea o genera con Whisper", "resolve", "ok"));
      choices.push(ui.actionChoice("Generar solo con IA local (Whisper)", "Transcribir audio offline sin consultar internet", "gen", "info"));
      choices.push(ui.actionChoice("Forced Alignment (Alinear .txt)", "Sincronizar una letra de texto que ya tengas", "align", "info"));
    }

    choices.push(ui.separator());
    choices.push(ui.actionChoice("Volver al menu", "Regresar a la biblioteca", "back", "muted"));

    const action = await customList(
      () => renderTrackHeader(audioPath),
      choices,
      "Selecciona una accion"
    );

    if (action === "back" || action === null || action === undefined) return;

    exitAltScreen();

    if (action === "play_viz") {
      await playSongVisualizer(audioPath);
    } else if (action === "play") {
      await playSong(audioPath);
    } else if (action === "inspect") {
      await inspectLrc(audioPath);
    } else if (action === "resolve") {
      await resolveHybridLyrics(audioPath);
      await pause();
    } else if (action === "regenerate") {
      await regenerateLyricsMenu(audioPath);
    } else if (action === "gen") {
      const model = await chooseModel();
      if (model !== "__back__") {
        const ok = await confirmSlowModel(model, 1);
        if (ok) {
          ui.header("Generando letras");
          ui.notice("Iniciando Whisper local", `Modelo: ${model}`, "info");
          const okGen = await generateLrc(audioPath, model);
          if (okGen) {
            ui.notice("Transcribir completado", "El archivo .lrc se creo correctamente.", "ok");
          }
          await pause();
        }
      }
    } else if (action === "align") {
      await alignLyrics(audioPath);
      await pause();
    }

    enterAltScreen();
  }
}

// Alias de compatibilidad: menu-core.js importa songActionMenu
const songActionMenu = trackMenu;

module.exports = {
  trackMenu,
  songActionMenu,
  regenerateLyricsMenu,
  batchGenerateMenu,
  pause,
  chooseModel,
  confirmSlowModel,
  generateLrc,
  resolveHybridLyrics,
  alignLyrics,
  playSong,
  playSongVisualizer,
};
