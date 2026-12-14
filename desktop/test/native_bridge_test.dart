import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/audio_beat_analysis_service.dart';
import 'package:titofy/core/services/titofy_native_bridge.dart';
import 'package:titofy/features/visualizer/rhythm_visualizer_controller.dart';

/// Escribe un WAV mono de 16 bits con un "bombo" cada medio segundo y ruido de
/// platillo entre golpes, para tener audio real y determinista sin depender de
/// ninguna ruta del equipo del desarrollador.
File _writeSyntheticWav(Directory dir, {int seconds = 12, int sampleRate = 22050}) {
  final n = seconds * sampleRate;
  final rng = math.Random(7);
  final data = ByteData(44 + n * 2);
  void ascii(int off, String s) {
    for (var i = 0; i < s.length; i++) {
      data.setUint8(off + i, s.codeUnitAt(i));
    }
  }

  ascii(0, 'RIFF');
  data.setUint32(4, 36 + n * 2, Endian.little);
  ascii(8, 'WAVE');
  ascii(12, 'fmt ');
  data.setUint32(16, 16, Endian.little);
  data.setUint16(20, 1, Endian.little); // PCM
  data.setUint16(22, 1, Endian.little); // mono
  data.setUint32(24, sampleRate, Endian.little);
  data.setUint32(28, sampleRate * 2, Endian.little);
  data.setUint16(32, 2, Endian.little);
  data.setUint16(34, 16, Endian.little);
  ascii(36, 'data');
  data.setUint32(40, n * 2, Endian.little);
  for (var i = 0; i < n; i++) {
    final t = i / sampleRate;
    final inBeat = t % 0.5;
    final kick = math.sin(2 * math.pi * 60 * inBeat) * math.exp(-inBeat * 14);
    final hat = (rng.nextDouble() * 2 - 1) * 0.15 * math.exp(-inBeat * 40);
    final v = ((kick * 0.8 + hat) * 32000).round().clamp(-32768, 32767);
    data.setInt16(44 + i * 2, v, Endian.little);
  }
  final file = File('${dir.path}${Platform.pathSeparator}titofy_synthetic_beat.wav');
  file.writeAsBytesSync(data.buffer.asUint8List());
  return file;
}

void main() {
  // La librería nativa se compila aparte (`cargo build --release` en rust/).
  // Si no está disponible, estas pruebas se omiten con un motivo claro.
  final bridge = TitofyNativeBridge.tryInstance();
  final String? skipReason = bridge == null
      ? 'libtitofy_ffi no encontrada: compílala con `cargo build --release` en rust/ '
          'o define TITOFY_FFI_LIB'
      : null;

  test('TitofyNativeBridge carga libtitofy_ffi y devuelve health y modelos', () {
    final health = bridge!.healthSync();
    expect(health['status'], equals('ok'));
    expect(health['engine'], equals('rust_native'));
    expect(health['gpu_backend'], isIn(['vulkan', 'metal', 'cpu']));

    final modelsResp = bridge.listModelsSync();
    final models = modelsResp['models'] as List;
    expect(models.length, equals(3));
    expect(models.map((m) => m['id']), containsAll(['base', 'small', 'turbo']));
  }, skip: skipReason);

  test('healthAsync y readMetadataAsync corren fuera del hilo de UI', () async {
    final health = await TitofyNativeBridge.healthAsync();
    expect(health['status'], equals('ok'));
    expect(health['engine'], equals('rust_native'));
    // Un archivo inexistente devuelve error del motor (excepción), sin colgar la UI.
    await expectLater(
      TitofyNativeBridge.readMetadataAsync('Z:/no/existe.mp3', includePicture: false),
      throwsA(anything),
    );
  }, skip: skipReason);

  test('analiza un WAV temporal real (STFT de 32 bandas) y el reloj PLL avanza suave', () async {
    final tmp = Directory.systemTemp.createTempSync('titofy_native_test_');
    addTearDown(() => tmp.deleteSync(recursive: true));
    final wav = _writeSyntheticWav(tmp);
    expect(wav.existsSync(), isTrue);

    final meta = bridge!.readMetadataSync(wav.path, includePicture: false);
    expect((meta['duration_ms'] as num).toInt(), inInclusiveRange(11000, 13000));

    final raw = await TitofyNativeBridge.analyzeBeatsAsync(wav.path);
    final profile = AudioBeatProfile.fromJson(raw);
    expect(profile.energy, isNotEmpty);
    expect(profile.beats, isNotEmpty, reason: 'el WAV tiene un bombo cada 0,5 s');
    expect(profile.numBands, equals(32));
    expect(profile.hasSpectrum, isTrue);

    final bands = List<double>.filled(32, 0.0);
    expect(profile.sampleBandsAt(6.0, bands), isTrue);
    expect(bands.any((v) => v > 0.0), isTrue);

    // El reloj PLL avanza suavemente en cada frame de 16 ms aunque
    // playbackPositionMs se quede estático durante 100 ms.
    final controller = RhythmVisualizerController();
    addTearDown(controller.dispose);
    controller.updateFrame(true, 0.016, playbackPositionMs: 6000, audioProfile: profile);
    final t0 = controller.time;
    controller.updateFrame(true, 0.016, playbackPositionMs: 6000, audioProfile: profile);
    final t1 = controller.time;
    controller.updateFrame(true, 0.016, playbackPositionMs: 6000, audioProfile: profile);
    final t2 = controller.time;
    expect(t1 - t0, closeTo(0.016, 0.001));
    expect(t2 - t1, closeTo(0.016, 0.001));
  }, skip: skipReason);
}
