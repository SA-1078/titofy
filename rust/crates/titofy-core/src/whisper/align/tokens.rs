// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Utilidades de tokens y detección de texto vocal para el alineado.

pub(super) fn clean_token(token: &str) -> String {
    token
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// `true` si el segmento de Whisper parece voz cantada real: descarta etiquetas
/// musicales (`[Music]`, `♪`), alucinaciones típicas ("Subtítulos por...") y
/// texto trivialmente corto. Evita que un intro instrumental se tome como
/// "primera voz" al calibrar o alinear.
pub(super) fn is_vocal_text(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() >= 3
        && !crate::postprocess::hallucination::is_hallucination(t)
        && crate::postprocess::normalize_music_tags(t) != "(música)"
}
