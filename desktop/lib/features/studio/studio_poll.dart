import 'dart:async';

/// Tiempo máximo razonable de espera de una tarea de IA (transcripción/alineación).
const Duration kStudioTaskTimeout = Duration(minutes: 15);

/// La tarea no terminó dentro del tiempo máximo de espera.
class StudioTaskTimeout implements Exception {
  final Duration after;
  const StudioTaskTimeout(this.after);

  @override
  String toString() =>
      'Timeout: la tarea de IA no terminó tras ${after.inMinutes} min. '
      'Prueba con un modelo más ligero o un audio más corto.';
}

/// Consulta periódicamente el estado de una tarea hasta que termina.
///
/// - Devuelve el último estado (`status == 'done'`) al completarse.
/// - Lanza [Exception] si la tarea informa `error`, y [StudioTaskTimeout] si
///   pasa [timeout] sin terminar (antes se rendía a los 60 s sin avisar).
/// - Devuelve `null` si [isActive] pasa a falso (cancelada o pantalla cerrada).
Future<Map<String, dynamic>?> pollStudioTask({
  required Future<Map<String, dynamic>?> Function() fetch,
  required void Function(String status, double progress) onProgress,
  required bool Function() isActive,
  Duration interval = const Duration(seconds: 1),
  Duration timeout = kStudioTaskTimeout,
}) async {
  final clock = Stopwatch()..start();
  while (clock.elapsed < timeout) {
    await Future<void>.delayed(interval);
    if (!isActive()) return null;
    final data = await fetch();
    if (!isActive()) return null;
    if (data == null) continue;

    final status = (data['status'] ?? '').toString();
    final progress = (data['progress'] as num?)?.toDouble() ?? 50.0;
    onProgress(status, progress);

    if (status == 'done') return data;
    if (status == 'error') {
      throw Exception(data['error'] ?? 'Fallo desconocido en la tarea');
    }
  }
  throw StudioTaskTimeout(timeout);
}

/// Extrae las líneas de letra y la fuente del estado final de una tarea.
/// Devuelve `null` si el estado no trae líneas.
({List<dynamic> lines, Map<String, dynamic> response})? studioTaskResult(
  Map<String, dynamic> status,
) {
  final result = status['result'];
  if (result is! Map) return null;
  final response = Map<String, dynamic>.from(result);
  final lines = response['lines'];
  if (lines is! List || lines.isEmpty) return null;
  return (lines: lines, response: response);
}

/// Ruta del `.lrc` que la tarea escribió (`result.output_path`), si la informa.
String? studioTaskOutputPath(Map<String, dynamic> status) {
  final result = status['result'];
  final path = result is Map ? result['output_path'] : null;
  return path is String && path.isNotEmpty ? path : null;
}
