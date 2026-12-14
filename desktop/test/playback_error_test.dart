import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/playback_error.dart';

void main() {
  test('error de dispositivo de audio se explica en español', () {
    final m = friendlyPlaybackError('Could not open/initialize audio device -> no sound.');
    expect(m, contains('dispositivo de audio'));
  });

  test('archivo que no abre', () {
    expect(friendlyPlaybackError('Failed to open file.m4a'), contains('archivo de audio'));
  });

  test('formato desconocido', () {
    expect(friendlyPlaybackError('Failed to recognize file format.'), contains('Formato'));
  });

  test('error desconocido conserva el texto original', () {
    expect(friendlyPlaybackError('algo raro'), contains('algo raro'));
  });
}
