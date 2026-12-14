import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/audio_beat_analysis_service.dart';

void main() {
  test('profileFromPcm detecta pulsos fuertes sobre silencio', () {
    const rate = 2000;
    const frame = 40;
    final samples = Float32List(rate * 4); // 4 s de silencio
    // Pulso cada 0,5 s: 100 ms de señal alterna a amplitud 0,8.
    for (var s = 0.5; s < 3.8; s += 0.5) {
      final start = (s * rate).round();
      for (var i = 0; i < 200; i++) {
        samples[start + i] = i.isEven ? 0.8 : -0.8;
      }
    }
    final profile = profileFromPcm(samples.buffer.asUint8List(), rate, frame);
    expect(profile.frameDuration, closeTo(0.02, 1e-9));
    expect(profile.energy.length, 200);
    expect(profile.beats, isNotEmpty);
    for (final b in profile.beats) {
      expect(b.strength, inInclusiveRange(0.35, 1.0));
    }
  });

  test('profileFromPcm con señal muy débil no se infla (sqrt exacta)', () {
    const rate = 2000;
    final samples = Float32List(rate)..fillRange(0, rate, 0.001);
    final profile = profileFromPcm(samples.buffer.asUint8List(), rate, 40);
    // Señal constante: sin variaciones ni beats.
    expect(profile.beats, isEmpty);
  });
}
