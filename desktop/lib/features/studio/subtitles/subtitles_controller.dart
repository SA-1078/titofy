// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/foundation.dart';

import '../../../core/services/api/python_ai_engine.dart';
import '../studio_poll.dart';

/// Qué se genera además del `.srt`.
enum SubtitleOutput { srt, pista, quemar }

/// Estado de un trabajo de subtitulado. Vive fuera del diálogo, así cerrarlo no lo pierde.
class SubtitlesController extends ChangeNotifier {
  String? videoPath;
  String model = 'small';
  String language = 'auto';
  SubtitleOutput output = SubtitleOutput.srt;
  bool voiceFilter = false;

  bool running = false;
  double progress = 0;
  String status = '';
  String? _taskId;

  /// `.srt` del último trabajo, para revisarlo y montarlo.
  String? srtPath;

  void update(VoidCallback change) {
    change();
    notifyListeners();
  }

  void selectVideo(String path) => update(() {
        videoPath = path;
        srtPath = null;
        status = '';
      });

  Map<String, dynamic> payload({String? reviewedSrt}) => {
        if (reviewedSrt != null) 'srt_path': reviewedSrt,
        'video_path': videoPath,
        'model': model,
        'language': language,
        'output': output.name,
        'voice_filter': voiceFilter,
      };

  Future<void> start(PythonAiEngine engine,
      {Duration interval = const Duration(seconds: 1), String? reviewedSrt}) async {
    if (running || videoPath == null) return;
    running = true;
    progress = 0;
    status = 'Iniciando...';
    notifyListeners();
    try {
      final id = await engine.tryStartTask(
          '/subtitles', payload(reviewedSrt: reviewedSrt), 'subtitles');
      if (id == null) throw Exception('El motor Python no está disponible');
      _taskId = id;
      final done = await pollStudioTask(
        fetch: () => engine.remote.status(id),
        isActive: () => running,
        interval: interval,
        timeout: const Duration(hours: 8),
        onProgress: (_, p) => update(() {
          progress = p / 100;
          status = 'Procesando... ${p.toInt()}%';
        }),
      );
      if (done != null) {
        status = describeResult(done['result']);
        final result = done['result'];
        if (result is Map && result['srt_path'] is String) srtPath = result['srt_path'] as String;
      }
    } catch (e) {
      status = e.toString().replaceFirst('Exception: ', '');
    } finally {
      running = false;
      _taskId = null;
      notifyListeners();
    }
  }

  Future<void> cancel(PythonAiEngine engine) async {
    final id = _taskId;
    if (id == null) return;
    update(() => status = 'Cancelando...');
    await engine.remote.cancelSubtitles(id);
  }

  static String describeResult(Object? result) {
    if (result is! Map) return 'Terminado';
    final lines = <String>[
      if (result['cues'] != null) '${result['cues']} subtítulos (idioma: ${result['language']})',
    ];
    if (result['srt_path'] != null) lines.add('Archivo: ${result['srt_path']}');
    if (result['video_path'] != null) lines.add('Video: ${result['video_path']}');
    return lines.join('\n');
  }
}
