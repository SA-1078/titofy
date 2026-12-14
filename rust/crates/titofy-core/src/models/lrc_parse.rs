// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Parseo robusto de texto `.lrc` (funciones puras, sin dependencias de `LyricData`).
//!
//! Soporta: varias marcas por línea (`[00:12][00:30]texto`), fracciones `.xx` y `:xx`,
//! minutos de 1 a 3 dígitos, la etiqueta `[offset:±ms]` y descarta las líneas JSON
//! de créditos que devuelve NetEase (`{"t":0,"c":[{"tx":"作词: "}]}`).

use serde_json::Value;

/// Entrada de una línea ya interpretada: `start` en segundos (con `offset` aplicado).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LrcEntry {
    pub start: Option<f64>,
    pub text: String,
}

/// Resultado del parseo de un texto LRC completo.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct ParsedLrc {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub entries: Vec<LrcEntry>,
}

/// Lee una marca de tiempo al inicio de `s` (`[mm:ss]`, `[mm:ss.xx]`, `[mm:ss:xx]`).
/// Devuelve los segundos y el resto del texto tras el `]`.
fn take_time_tag(s: &str) -> Option<(f64, &str)> {
    let inner_end = s.strip_prefix('[')?.find(']')?;
    let inner = &s[1..1 + inner_end];
    let rest = &s[inner_end + 2..];

    let mut parts = inner.splitn(2, ':');
    let mins_s = parts.next()?;
    let secs_part = parts.next()?;
    if mins_s.is_empty() || mins_s.len() > 3 || !mins_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // `ss`, `ss.xx` o `ss:xx` (el separador de la fracción puede ser `.` o `:`).
    let (secs_s, frac_s) = match secs_part.find(['.', ':']) {
        Some(i) => (&secs_part[..i], Some(&secs_part[i + 1..])),
        None => (secs_part, None),
    };
    if secs_s.is_empty() || secs_s.len() > 2 || !secs_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut total = mins_s.parse::<f64>().ok()? * 60.0 + secs_s.parse::<f64>().ok()?;
    if let Some(frac) = frac_s {
        if frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        total += frac.parse::<f64>().ok()? / 10f64.powi(frac.len() as i32);
    }
    Some((total, rest))
}

/// Extrae todas las marcas de tiempo consecutivas del inicio de la línea.
/// Devuelve `None` si la línea no empieza con una marca de tiempo válida.
pub(crate) fn split_time_tags(line: &str) -> Option<(Vec<f64>, &str)> {
    let mut times = Vec::new();
    let mut rest = line.trim_start();
    while let Some((t, r)) = take_time_tag(rest) {
        times.push(t);
        rest = r.trim_start_matches([' ', '\t']);
    }
    if times.is_empty() {
        None
    } else {
        Some((times, rest))
    }
}

/// `true` si el texto es un objeto JSON de créditos (NetEase) y no una letra real.
pub(crate) fn is_credit_json(text: &str) -> bool {
    let t = text.trim();
    t.starts_with('{')
        && t.ends_with('}')
        && matches!(serde_json::from_str::<Value>(t), Ok(Value::Object(_)))
}

/// Etiqueta de metadatos `[clave:valor]` (solo letras en la clave).
fn parse_meta_tag(line: &str) -> Option<(String, String)> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (key, val) = inner.split_once(':')?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some((key.to_ascii_lowercase(), val.trim().to_string()))
}

/// Parsea un texto LRC completo. Las líneas con varias marcas se expanden, el
/// `[offset:]` (ms; positivo = adelantar la letra, estándar LRC) se aplica a todas
/// las marcas y las líneas con tiempo se devuelven ordenadas (las sin tiempo conservan
/// su posición relativa).
pub(crate) fn parse_lrc_text(lrc_text: &str) -> ParsedLrc {
    let mut out = ParsedLrc::default();
    let mut offset_ms: f64 = 0.0;

    for raw in lrc_text.lines() {
        let trimmed = raw.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            continue;
        }

        if let Some((times, text)) = split_time_tags(trimmed) {
            let text = text.trim();
            if is_credit_json(text) {
                continue;
            }
            for t in times {
                out.entries.push(LrcEntry {
                    start: Some(t),
                    text: text.to_string(),
                });
            }
            continue;
        }

        if let Some((tag, val)) = parse_meta_tag(trimmed) {
            match tag.as_str() {
                "ti" if out.title.is_none() => out.title = Some(val),
                "ar" if out.artist.is_none() => out.artist = Some(val),
                "al" if out.album.is_none() => out.album = Some(val),
                "offset" => offset_ms = val.parse::<f64>().unwrap_or(0.0),
                _ => {}
            }
            continue;
        }

        if is_credit_json(trimmed) {
            continue;
        }
        out.entries.push(LrcEntry {
            start: None,
            text: trimmed.to_string(),
        });
    }

    if offset_ms != 0.0 {
        for e in out.entries.iter_mut() {
            if let Some(s) = e.start.as_mut() {
                *s = (*s - offset_ms / 1000.0).max(0.0);
            }
        }
    }
    sort_timed_entries(&mut out.entries);
    out
}

/// Ordena por tiempo (estable) solo las entradas con marca, manteniendo las demás en su hueco.
fn sort_timed_entries(entries: &mut [LrcEntry]) {
    let slots: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].start.is_some())
        .collect();
    let mut timed: Vec<LrcEntry> = slots.iter().map(|&i| entries[i].clone()).collect();
    timed.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (slot, e) in slots.into_iter().zip(timed) {
        entries[slot] = e;
    }
}

#[cfg(test)]
mod tests;
