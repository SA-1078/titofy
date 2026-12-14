import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/utils/seek_math.dart';

void main() {
  test('positionForFraction conserva milisegundos', () {
    const d = Duration(seconds: 200, milliseconds: 500);
    expect(positionForFraction(d, 0.5), const Duration(milliseconds: 100250));
    expect(positionForFraction(d, 1.0), d);
  });

  test('positionForFraction acota y tolera duración cero o NaN', () {
    const d = Duration(seconds: 10);
    expect(positionForFraction(d, -1), Duration.zero);
    expect(positionForFraction(d, 2), d);
    expect(positionForFraction(d, double.nan), Duration.zero);
    expect(positionForFraction(Duration.zero, 0.5), Duration.zero);
  });

  test('el slider usa milisegundos, no segundos enteros', () {
    const d = Duration(seconds: 10, milliseconds: 900);
    final max = sliderMaxMs(d);
    expect(max, 10900);
    expect(sliderValueMs(const Duration(milliseconds: 1500), max), 1500);
    expect(sliderValueMs(const Duration(seconds: 99), max), 10900);
  });

  test('sliderMaxMs nunca es cero', () {
    expect(sliderMaxMs(Duration.zero), 1.0);
  });
}
