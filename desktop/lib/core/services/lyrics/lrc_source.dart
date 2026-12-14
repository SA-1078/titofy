/// Inferencia del origen de una letra `.lrc` a partir de su cabecera.
///
/// Solo se leen las etiquetas de procedencia de la cabecera (`[by:]`, `[re:]`,
/// `[tool:]`, `[src:]`, `[source:]`) y las líneas de comentario `#`, nunca el
/// texto de la letra: una canción que diga "whisper" o "calibrado" no debe
/// confundirse con una transcripción de IA o una letra alineada.
library;

/// Tipo de origen deducido de un `.lrc` guardado.
enum LrcSourceKind { hybrid, localAi, localFile }

final RegExp _firstTimestamp = RegExp(r'^\[\d+:\d+(?:\.\d+)?\]');
final RegExp _provenanceTag =
    RegExp(r'^\[(by|re|tool|src|source):', caseSensitive: false);

/// Devuelve el texto de procedencia de la cabecera de [content] (en minúsculas).
String lrcProvenanceHeader(String content) {
  final out = StringBuffer();
  for (final raw in content.split('\n')) {
    final line = raw.trim();
    if (line.isEmpty) continue;
    // La cabecera termina en la primera línea con marca de tiempo.
    if (_firstTimestamp.hasMatch(line)) break;
    if (line.startsWith('#') || _provenanceTag.hasMatch(line)) {
      out.writeln(line.toLowerCase());
    }
  }
  return out.toString();
}

/// Clasifica el origen de la letra según su cabecera.
LrcSourceKind inferLrcSource(String content) {
  final header = lrcProvenanceHeader(content);
  if (header.contains('online_aligned') ||
      header.contains('alineada con audio') ||
      header.contains('calibrado')) {
    return LrcSourceKind.hybrid;
  }
  if (header.contains('ai_generated') || header.contains('whisper')) {
    return LrcSourceKind.localAi;
  }
  return LrcSourceKind.localFile;
}
