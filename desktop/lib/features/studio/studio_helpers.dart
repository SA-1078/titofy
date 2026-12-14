import 'package:flutter/widgets.dart';
import 'package:provider/provider.dart';
import '../../core/services/api_service.dart';
import '../../core/services/notification_service.dart';

/// Extensiones de audio/video aceptadas por el selector de archivos.
const List<String> kStudioAudioExtensions = [
  'mp3', 'flac', 'wav', 'm4a', 'aac', 'ogg', 'opus', 'wma', 'mp4', 'mkv', 'webm', 'mov', 'avi',
];

/// Nombre legible de la pista para notificaciones.
String studioTrackName({
  required String title,
  required String artist,
  String? filePath,
}) {
  return (title.isNotEmpty && artist.isNotEmpty)
      ? '$artist - $title'
      : (title.isNotEmpty ? title : (filePath?.split('/').last ?? 'Canción'));
}

/// Extrae (artista, título) del nombre de un archivo; el artista es null si
/// el nombre no sigue el patrón "Artista - Título".
(String?, String) parseStudioFileName(String name) {
  final clean = name
      .replaceAll(RegExp(r'\.[a-zA-Z0-9]+$'), '')
      .replaceAll(RegExp(r'\(.*?\)|\[.*?\]'), '')
      .trim();
  if (clean.contains(' - ')) {
    final parts = clean.split(' - ');
    return (parts[0].trim(), parts.sublist(1).join(' - ').trim());
  }
  return (null, clean);
}

/// Consulta los modelos disponibles; null si la lista viene vacía.
Future<Map<String, Map<String, dynamic>>?> fetchStudioModelsInfo(ApiService api) async {
  final list = await api.getModels();
  if (list.isEmpty) return null;
  final map = <String, Map<String, dynamic>>{};
  for (final m in list) {
    map[m['id']?.toString() ?? ''] = m;
  }
  return map;
}

/// Registra una notificación ignorando cualquier fallo (el servicio puede no estar disponible).
void notifyStudio(
  BuildContext context, {
  required String title,
  required String message,
  required NotificationType type,
  String? filePath,
}) {
  try {
    context.read<NotificationService>().add(
      title: title,
      message: message,
      type: type,
      filePath: filePath,
    );
  } catch (_) {}
}

String resolveStudioDisplaySource(Map<String, dynamic> res) {
  final p = res['provider']?.toString() ?? '';
  final s = res['source']?.toString() ?? '';
  if (s == 'online_aligned' || p.contains('Alineada') || p.contains('calibrado')) {
    return p.isNotEmpty ? p : 'Fuente 1 · Alineada con Audio';
  } else if (s == 'ai_generated' || p.toLowerCase().contains('whisper')) {
    return 'Whisper IA (Transcripción)';
  } else if (p.contains('Fuente 1') || p.toLowerCase().contains('lrclib')) {
    return 'Fuente 1';
  } else if (p.contains('Fuente 2') || p.toLowerCase().contains('netease')) {
    return 'Fuente 2';
  } else if (p.contains('Fuente 3') || p.toLowerCase().contains('genius') || p.toLowerCase().contains('lyrist')) {
    return 'Fuente 3';
  }
  return p.isNotEmpty ? p : s;
}

String humanizeStudioError(dynamic error) {
  final str = error.toString().replaceFirst(RegExp(r'^Exception:\s*'), '');
  final lower = str.toLowerCase();
  if (lower.contains('socketexception') || lower.contains('refused') || lower.contains('8642')) {
    return 'No se pudo conectar con el motor local de IA (puerto 8642).';
  }
  if (lower.contains('timeout')) {
    return 'La operación tardó demasiado tiempo en responder. Prueba con un modelo más rápido (ej. "base").';
  }
  if (lower.contains('out of memory')) {
    return 'Memoria VRAM insuficiente. Selecciona un modelo más ligero o cambia a CPU.';
  }
  if (lower.contains('no se encontraron letras') || lower.contains('404')) {
    return 'No se encontraron letras en línea. Prueba con el modo IA Local.';
  }
  return str;
}
