// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/api/python_ai_engine.dart';
import 'package:titofy/features/studio/subtitles/subtitles_controller.dart';

void main() {
  test('el pedido lleva las opciones elegidas', () {
    final c = SubtitlesController()
      ..videoPath = '/v.mp4'
      ..language = 'en'
      ..output = SubtitleOutput.quemar
      ..voiceFilter = false;
    expect(c.payload(), {
      'video_path': '/v.mp4',
      'model': 'small',
      'language': 'en',
      'output': 'quemar',
      'voice_filter': false,
    });
  });

  test('sin motor Python informa el motivo y queda libre', () async {
    final c = SubtitlesController()..videoPath = '/v.mp4';
    await c.start(PythonAiEngine());
    expect(c.running, isFalse);
    expect(c.status, 'El motor Python no está disponible');
  });

  test('describe el resultado', () {
    final text = SubtitlesController.describeResult(
        {'cues': 3, 'language': 'es', 'srt_path': '/v.srt'});
    expect(text, '3 subtítulos (idioma: es)\nArchivo: /v.srt');
  });
}
