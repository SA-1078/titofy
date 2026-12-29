// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/features/studio/subtitles/srt_document.dart';

void main() {
  const srt = '1\n00:00:01,000 --> 00:00:02,000\nhola\nmundo\n\n'
      '2\n00:00:03,000 --> 00:00:04,000\nadiós\n\n';

  test('leer y escribir no cambia el archivo', () {
    final cues = parseSrt(srt.replaceAll('\n', '\r\n'));
    expect(cues.map((c) => c.text), ['hola\nmundo', 'adiós']);
    expect(buildSrt(cues), srt);
  });

  test('vaciar un subtítulo lo elimina y renumera', () {
    final cues = parseSrt(srt)..first.text = '  ';
    expect(buildSrt(cues), startsWith('1\n00:00:03,000'));
  });

  test('valida el formato de tiempo', () {
    expect(isValidSrtTime('00:00:01,000 --> 00:00:02,000'), isTrue);
    expect(isValidSrtTime('0:01 --> 0:02'), isFalse);
  });
}
