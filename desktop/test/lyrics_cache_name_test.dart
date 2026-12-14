import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/lyrics/lyrics_cache_manager.dart';

void main() {
  group('LyricsCacheManager.cacheFileName', () {
    test('mismo nombre en carpetas distintas no comparte cachÃ©', () {
      final a = LyricsCacheManager.cacheFileName('/music/a/01 - Intro.mp3');
      final b = LyricsCacheManager.cacheFileName(r'C:\Music\b\01 - Intro.mp3');
      expect(a, isNot(b));
    });

    test('coincide con lrc_cache_file_name de Rust (valores de referencia)', () {
      expect(
        LyricsCacheManager.cacheFileName('/music/a/01 - Intro.mp3'),
        '01 - Intro-43f780a4.lrc',
      );
      expect(
        LyricsCacheManager.cacheFileName(r'C:\Music\b\01 - Intro.mp3'),
        '01 - Intro-7b181690.lrc',
      );
    });

    test('reemplaza caracteres invÃ¡lidos en Windows', () {
      final n = LyricsCacheManager.cacheFileName('youtube:abc123');
      expect(n.startsWith('youtube_abc123-'), isTrue);
      expect(n.contains(':'), isFalse);
    });
  });
}
