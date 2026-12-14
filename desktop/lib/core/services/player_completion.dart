// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Decide si un evento `completed` del reproductor debe avanzar a la siguiente pista.
///
/// Si mpv no logra abrir un archivo emite `completed` al instante, sin haber
/// reproducido nada. Tratarlo como "fin de canción" provoca un bucle infinito
/// (con una sola pista reabre la misma una y otra vez). Solo se avanza si la
/// pista llegó a avanzar su posición ([hasPlayed]).
bool shouldAdvanceOnCompleted({required bool completed, required bool hasPlayed}) {
  return completed && hasPlayed;
}
