// E2E del motor híbrido: arranca el servidor Python REAL desde Dart (PythonAiEngine)
// y recorre transcripción/letras/modelos. Se omite sin `backend/.venv`.
// Ejecutar desde desktop/:  flutter test --no-pub test_e2e
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/api/python_ai_engine.dart';

Uint8List _toneWav({int seconds = 3, int rate = 16000}) {
  final n = seconds * rate;
  final data = ByteData(44 + n * 2);
  void tag(int off, String s) {
    for (var i = 0; i < s.length; i++) {
      data.setUint8(off + i, s.codeUnitAt(i));
    }
  }

  tag(0, 'RIFF');
  data.setUint32(4, 36 + n * 2, Endian.little);
  tag(8, 'WAVEfmt ');
  data.setUint32(16, 16, Endian.little);
  data.setUint16(20, 1, Endian.little);
  data.setUint16(22, 1, Endian.little);
  data.setUint32(24, rate, Endian.little);
  data.setUint32(28, rate * 2, Endian.little);
  data.setUint16(32, 2, Endian.little);
  data.setUint16(34, 16, Endian.little);
  tag(36, 'data');
  data.setUint32(40, n * 2, Endian.little);
  for (var i = 0; i < n; i++) {
    data.setInt16(44 + i * 2, (8000 * math.sin(2 * math.pi * 440 * i / rate)).round(), Endian.little);
  }
  return data.buffer.asUint8List();
}

void main() {
  final backend = PythonAiEngine.findBackendDir();
  final hasVenv = backend != null &&
      File('${backend.path}/.venv/${Platform.isWindows ? 'Scripts/python.exe' : 'bin/python'}').existsSync();

  group('PythonAiEngine con servidor real', () {
    late PythonAiEngine engine;
    late Directory tmp;
    late String wav;

    setUpAll(() async {
      engine = PythonAiEngine();
      tmp = Directory.systemTemp.createTempSync('titofy_e2e');
      wav = '${tmp.path}/tono.wav';
      File(wav).writeAsBytesSync(_toneWav());
      expect(await engine.start(), isTrue, reason: 'el servidor Python debe arrancar');
    });

    tearDownAll(() {
      engine.stop();
      tmp.deleteSync(recursive: true);
    });

    test('arranca y responde /health', () async {
      expect(engine.isReady, isTrue);
      expect((await engine.remote.health())?['status'], 'ok');
    });

    test('lista los modelos y deja elegir entre los descargados', () async {
      final models = await engine.remote.getModels();
      expect(models.map((m) => m['id']).toSet(), {'base', 'small', 'turbo'});
      expect(models.every((m) => m['downloaded'] is bool), isTrue);
    });

    test('tarea de transcripción: se registra, es suya y termina en done', () async {
      final models = await engine.remote.getModels();
      final usable = models.where((m) => m['downloaded'] == true).map((m) => '${m['id']}');
      if (usable.isEmpty) {
        markTestSkipped('sin modelos de faster-whisper descargados');
        return;
      }
      final id = await engine.tryStartTask('/transcribe', {
        'audio_path': wav,
        'model': usable.first,
        'language': 'es',
        'word_mode': false,
      }, 'transcribe');
      expect(id, isNotNull);
      expect(engine.owns(id!), isTrue);
      Map<String, dynamic>? st;
      for (var i = 0; i < 120; i++) {
        st = await engine.remote.status(id);
        if (st != null && (st['status'] == 'done' || st['status'] == 'error')) break;
        await Future<void>.delayed(const Duration(seconds: 1));
      }
      expect(st?['status'], 'done', reason: '${st?['error']}');
    });

    test('tryResolve atiende los modos de IA sin lanzar excepción', () async {
      final r = await engine.tryResolve({
        'audio_path': wav,
        'mode': 'ai_only',
        'model': 'small',
        'language': 'es',
        'force': true,
      });
      expect(r.handled, isTrue);
    });

    test('al detener el motor ya no se considera listo', () async {
      final solo = PythonAiEngine();
      solo.markDown();
      expect(solo.isReady, isFalse);
      expect(await solo.tryStartTask('/transcribe', {}, 'transcribe'), isNull);
    });
  }, skip: hasVenv ? false : 'backend/.venv no existe: se omite el E2E');
}
