import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/utils/search_match.dart';

void main() {
  group('normalizeSearchText', () {
    test('quita acentos, mayúsculas y signos', () {
      expect(normalizeSearchText('  ¡Canción, Número 1!  '), 'cancion numero 1');
      expect(normalizeSearchText('AC/DC - Back In Black'), 'ac dc back in black');
    });
  });

  group('matchesSearch', () {
    const fields = ['One More Time', 'Daft Punk', 'Discovery'];

    test('consulta vacía coincide con todo', () {
      expect(matchesSearch('   ', fields), isTrue);
    });

    test('palabras en cualquier orden y entre campos distintos', () {
      expect(matchesSearch('daft punk one more', fields), isTrue);
      expect(matchesSearch('time daft', fields), isTrue);
    });

    test('ignora acentos en ambos lados', () {
      expect(matchesSearch('cancion', ['Canción del mar']), isTrue);
      expect(matchesSearch('canción', ['Cancion del mar']), isTrue);
      expect(matchesSearch('espana', ['España']), isTrue);
    });

    test('todas las palabras deben aparecer', () {
      expect(matchesSearch('daft thriller', fields), isFalse);
    });

    test('una consulta solo de signos no filtra', () {
      expect(matchesSearch('???', fields), isTrue);
    });
  });
}
