// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Traduce un error crudo de mpv/media_kit a un mensaje comprensible para el usuario.
String friendlyPlaybackError(String raw) {
  final lower = raw.toLowerCase();
  if (lower.contains('audio device') || lower.contains('no sound')) {
    return 'No se pudo reproducir: Windows no tiene un dispositivo de audio de salida '
        'disponible. Conecta o habilita unos altavoces/auriculares e inténtalo de nuevo.';
  }
  if (lower.contains('failed to open') ||
      lower.contains('could not open') ||
      lower.contains('no such file')) {
    return 'No se pudo abrir el archivo de audio. Puede estar dañado o haber sido movido.';
  }
  if (lower.contains('unrecognized file format') || lower.contains('failed to recognize')) {
    return 'Formato de audio no reconocido.';
  }
  return 'Error de reproducción: $raw';
}
