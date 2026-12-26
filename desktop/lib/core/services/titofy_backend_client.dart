// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Contrato abstracto del motor de backend de Titofy.
///
/// Permite mantener una única interfaz hacia la UI de Flutter ([ApiService])
/// mientras migramos progresivamente del backend HTTP Python al motor nativo
/// en Rust (`titofy-ffi` vía `flutter_rust_bridge`) sin romper ninguna vista.
abstract class TitofyBackendClient {
  /// Indica si el motor está listo para atender solicitudes.
  bool get isOnline;

  /// Último mensaje de error relevante para diagnóstico en Ajustes/Studio.
  String? get lastErrorMessage;

  /// Verifica el estado de salud del motor y modelos cargados en RAM.
  Future<Map<String, dynamic>?> checkHealth();

  /// Resuelve letras con el pipeline híbrido de 3 niveles.
  Future<Map<String, dynamic>?> resolveLyrics({
    String? artist,
    String? title,
    double? duration,
    String? audioPath,
    String mode = 'auto',
    String model = 'small',
    String language = 'auto',
    String? outputPath,
    bool force = false,
  });

  /// Extrae metadatos de una playlist o vídeo de YouTube / YouTube Music.
  Future<Map<String, dynamic>?> extractYouTubePlaylist(String url);

  /// Busca canciones en YouTube por texto libre (solo metadatos, no descarga).
  /// Devuelve las pistas (`id`, `title`, `artist`, `duration_ms`, `thumbnail`, `url`).
  Future<List<Map<String, dynamic>>> searchYouTube(String query, {int limit = 8});

  /// Obtiene la URL directa de streaming de audio para una pista de YouTube.
  Future<String?> getYouTubeStreamUrl(String videoId);

  /// Descarga el audio de una pista de YouTube a la carpeta local.
  Future<Map<String, dynamic>?> downloadYouTubeTrack({
    required String videoId,
    String? title,
    String? artist,
    String? targetFolder,
  });

  /// Inicia una transcripción Whisper local en segundo plano.
  Future<String?> transcribe({
    required String audioPath,
    String model = 'small',
    String language = 'es',
    String? outputPath,
    bool wordMode = false,
  });

  /// Inicia Forced Alignment local en segundo plano.
  Future<String?> align({
    required String audioPath,
    required String lyricsText,
    String model = 'base',
    String language = 'es',
    String? outputPath,
  });

  /// Consulta el estado de una tarea en curso.
  Future<Map<String, dynamic>?> status(String taskId);

  /// Post-procesa y limpia un archivo `.lrc` existente.
  Future<Map<String, dynamic>?> postprocess({
    required String lrcPath,
    int threshold = 85,
    String? outputPath,
  });

  /// Lista los modelos Whisper soportados y su estado de descarga local.
  Future<List<Map<String, dynamic>>> getModels();

  /// Descarga y precarga el modelo seleccionado en caché local.
  Future<bool> preloadModel(String model);
}
