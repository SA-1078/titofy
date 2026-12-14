import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/models/track.dart';
import 'package:titofy/core/utils/duration_format.dart';

void main() {
  test('menos de una hora usa m:ss', () {
    expect(formatDuration(const Duration(minutes: 3, seconds: 7)), '3:07');
    expect(formatDuration(Duration.zero), '0:00');
  });

  test('una hora cinco minutos no se muestra como 5:00', () {
    expect(formatDuration(const Duration(hours: 1, minutes: 5)), '1:05:00');
    expect(
      formatDuration(const Duration(hours: 2, minutes: 0, seconds: 9)),
      '2:00:09',
    );
  });

  test('una duración negativa se trata como cero', () {
    expect(formatDuration(const Duration(seconds: -5)), '0:00');
  });

  test('Track.durationFormatted usa el formato compartido', () {
    Track t(Duration d) => Track(
      path: 'a.mp3',
      title: 't',
      artist: 'a',
      album: 'b',
      duration: d,
    );
    expect(t(Duration.zero).durationFormatted, '--:--');
    expect(t(const Duration(minutes: 4, seconds: 2)).durationFormatted, '4:02');
    expect(t(const Duration(hours: 1, minutes: 5)).durationFormatted, '1:05:00');
  });
}
