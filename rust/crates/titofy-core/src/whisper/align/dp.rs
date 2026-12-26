// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Alineación global monótona (estilo Needleman-Wunsch semiglobal) entre los tokens de la
//! letra y las palabras que Whisper oyó. Sustituye al emparejamiento voraz por ventana:
//! ese anclaba versos cortos o repetidos ("Amor,", "eres mi vida") en una repetición
//! lejana, desplazando la letra por minutos. Aquí cada verso se ancla en el contexto de
//! toda la canción, así que las repeticiones (estribillos) quedan en su sitio.

const SCORE_EXACT: f32 = 2.0;
const SCORE_FUZZY: f32 = 1.0;
const SCORE_MISMATCH: f32 = -0.9;
/// Palabra oída que no está en la letra (relleno, alucinación): barata de saltar.
const GAP_HEARD_WORD: f32 = -0.3;
/// Token de la letra que Whisper no oyó: más caro, para no "inventar" huecos.
const GAP_LYRIC_TOKEN: f32 = -0.6;
/// Por encima de este tamaño de matriz (celdas) no se ejecuta (memoria acotada).
const MAX_CELLS: usize = 40_000_000;

fn pair_score(token: &str, heard: &str) -> f32 {
    if token == heard {
        return SCORE_EXACT;
    }
    if token.chars().count() >= 4
        && heard.chars().count() >= 3
        && (heard.contains(token) || token.contains(heard))
    {
        return SCORE_FUZZY;
    }
    SCORE_MISMATCH
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Diag,
    SkipLyric,
    SkipHeard,
    Start,
}

/// Para cada verso devuelve el instante (s) de su primera palabra emparejada, o `None`
/// si el verso no quedó suficientemente respaldado por el audio.
/// `None` global si la matriz excede `MAX_CELLS` (el llamador usa su método de respaldo).
pub(super) fn anchor_lines(
    line_tokens: &[Vec<String>],
    heard: &[String],
    heard_starts: &[f64],
) -> Option<Vec<Option<f64>>> {
    let flat: Vec<(usize, &str)> = line_tokens
        .iter()
        .enumerate()
        .flat_map(|(li, toks)| toks.iter().map(move |t| (li, t.as_str())))
        .collect();
    let n = flat.len();
    let m = heard.len();
    if n == 0 || m == 0 || (n + 1).saturating_mul(m + 1) > MAX_CELLS {
        return None;
    }

    let w = m + 1;
    let mut score = vec![0f32; (n + 1) * w];
    let mut step = vec![Step::Start; (n + 1) * w];
    for i in 1..=n {
        score[i * w] = i as f32 * GAP_LYRIC_TOKEN;
        step[i * w] = Step::SkipLyric;
    }
    for i in 1..=n {
        for j in 1..=m {
            let diag = score[(i - 1) * w + j - 1] + pair_score(flat[i - 1].1, &heard[j - 1]);
            let skip_lyric = score[(i - 1) * w + j] + GAP_LYRIC_TOKEN;
            let skip_heard = score[i * w + j - 1] + GAP_HEARD_WORD;
            let (best, s) = if diag >= skip_lyric && diag >= skip_heard {
                (diag, Step::Diag)
            } else if skip_heard >= skip_lyric {
                (skip_heard, Step::SkipHeard)
            } else {
                (skip_lyric, Step::SkipLyric)
            };
            score[i * w + j] = best;
            step[i * w + j] = s;
        }
    }

    // Final libre: las palabras oídas posteriores al último verso no penalizan.
    let mut j = (0..=m)
        .max_by(|a, b| score[n * w + a].total_cmp(&score[n * w + b]))
        .unwrap_or(m);
    let mut i = n;
    let mut matched: Vec<Option<usize>> = vec![None; n]; // token → índice de palabra oída
    while i > 0 {
        match step[i * w + j] {
            Step::Diag => {
                if pair_score(flat[i - 1].1, &heard[j - 1]) > 0.0 {
                    matched[i - 1] = Some(j - 1);
                }
                i -= 1;
                j -= 1;
            }
            Step::SkipLyric => i -= 1,
            Step::SkipHeard => j -= 1,
            Step::Start => break,
        }
    }

    let mut out = vec![None; line_tokens.len()];
    let mut cursor = 0usize;
    for (li, toks) in line_tokens.iter().enumerate() {
        let slice = &matched[cursor..cursor + toks.len()];
        cursor += toks.len();
        let hits = slice.iter().flatten().count();
        let needed = if toks.len() >= 3 { toks.len().div_ceil(2) } else { toks.len() };
        if hits >= needed.max(1) {
            out[li] = slice.iter().flatten().next().map(|&wi| heard_starts[wi]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
