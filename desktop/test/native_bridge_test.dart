import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/audio_beat_analysis_service.dart';
import 'package:titofy/core/services/titofy_native_bridge.dart';
import 'package:titofy/features/visualizer/rhythm_visualizer_controller.dart';

void main() {
  test('TitofyNativeBridge loads libtitofy_ffi and returns health & models', () {
    final bridge = TitofyNativeBridge.tryInstance();
    expect(bridge, isNotNull, reason: 'libtitofy_ffi debe cargarse desde rust/target/release');

    final health = bridge!.healthSync();
    expect(health['status'], equals('ok'));
    expect(health['engine'], equals('rust_native'));
    expect(health['gpu_backend'], isIn(['vulkan', 'metal', 'cpu']));

    final modelsResp = bridge.listModelsSync();
    final models = modelsResp['models'] as List;
    expect(models.length, equals(3));
    expect(models.map((m) => m['id']), containsAll(['base', 'small', 'turbo']));
  });

  test('TitofyNativeBridge extracts 32-band musical STFT and drives smooth PLL clock', () async {
    const sampleTrack = '/home/santiago007/Música/Ay Casi Casi - WINIAYPA(MP3_160K).mp3';
    if (!File(sampleTrack).existsSync()) return;

    final bridge = TitofyNativeBridge.tryInstance()!;
    final meta = bridge.readMetadataSync(sampleTrack, includePicture: true);
    expect((meta['duration_ms'] as num).toInt(), greaterThan(200000));
    expect((meta['picture_base64'] as String?)?.isNotEmpty, isTrue);

    final raw = await TitofyNativeBridge.analyzeBeatsAsync(sampleTrack);
    final profile = AudioBeatProfile.fromJson(raw);
    expect(profile.energy.length, greaterThan(5000));
    expect(profile.beats.length, greaterThan(50));
    expect(profile.numBands, equals(32));
    expect(profile.hasSpectrum, isTrue);

    final bands = List<double>.filled(32, 0.0);
    expect(profile.sampleBandsAt(45.0, bands), isTrue);
    expect(bands.any((v) => v > 0.15), isTrue);

    // Verificar que el reloj PLL avanza suavemente en cada frame de 16 ms
    // aunque playbackPositionMs se quede estático durante 100 ms.
    final controller = RhythmVisualizerController();
    controller.updateFrame(true, 0.016, playbackPositionMs: 45000, audioProfile: profile);
    final t0 = controller.time;
    controller.updateFrame(true, 0.016, playbackPositionMs: 45000, audioProfile: profile);
    final t1 = controller.time;
    controller.updateFrame(true, 0.016, playbackPositionMs: 45000, audioProfile: profile);
    final t2 = controller.time;
    expect(t1 - t0, closeTo(0.016, 0.001));
    expect(t2 - t1, closeTo(0.016, 0.001));
    controller.dispose();
  });
}
