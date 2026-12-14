import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/features/visualizer/rhythm_clock.dart';

void main() {
  test('resta la latencia de salida a la posición reportada', () {
    expect(compensatedTrackSeconds(10000), closeTo(10.0 - kAudioOutputLatencySec, 1e-9));
    expect(compensatedTrackSeconds(5000, latencySec: 0.1), closeTo(4.9, 1e-9));
  });

  test('satura en 0 al inicio de la pista', () {
    expect(compensatedTrackSeconds(0), 0.0);
    expect(compensatedTrackSeconds(30, latencySec: 0.1), 0.0);
  });

  test('la latencia por defecto está en el rango 50-100 ms', () {
    expect(kAudioOutputLatencySec, inInclusiveRange(0.05, 0.1));
  });
}
