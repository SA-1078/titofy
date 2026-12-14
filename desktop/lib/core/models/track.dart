import 'dart:io';
import 'dart:typed_data';
import '../utils/duration_format.dart';

/// Modelo de pista musical real con metadatos y estado de favoritos
class Track {
  final String path;
  final String title;
  final String artist;
  final String album;
  final Duration duration;
  final Uint8List? artwork;
  bool isFavorite;

  Track({
    required this.path,
    required this.title,
    required this.artist,
    required this.album,
    required this.duration,
    this.artwork,
    this.isFavorite = false,
  });

  String get durationFormatted {
    if (duration == Duration.zero) return '--:--';
    return formatDuration(duration);
  }

  /// Indica si la pista es una referencia remota (ej: YouTube) sin archivo local garantizado
  bool get isRemote => path.startsWith('youtube:');

  /// Identificador del servicio remoto (ej: video_id)
  String? get remoteId => isRemote ? path.substring(8) : null;

  /// Indica si existe un archivo físico de audio accesible en disco
  bool get hasLocalAudio => !isRemote && File(path).existsSync();
}
