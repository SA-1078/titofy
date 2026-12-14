import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/models/lyric_line.dart';
import 'package:titofy/core/services/lyrics/lyric_index.dart';

void main() {
  final lines = [
    const LyricLine(time: Duration(seconds: 5), text: 'a'),
    const LyricLine(time: Duration(seconds: 10), text: 'b'),
    const LyricLine(time: Duration(seconds: 20), text: 'c'),
  ];

  test('antes de la primera línea el índice es -1', () {
    expect(lyricIndexForPosition(lines, const Duration(seconds: 1)), -1);
  });

  test('devuelve la última línea cuya marca ya pasó', () {
    expect(lyricIndexForPosition(lines, const Duration(seconds: 5)), 0);
    expect(lyricIndexForPosition(lines, const Duration(seconds: 15)), 1);
    expect(lyricIndexForPosition(lines, const Duration(minutes: 5)), 2);
  });

  test('sin líneas devuelve -1', () {
    expect(lyricIndexForPosition(const [], const Duration(seconds: 9)), -1);
  });
}
