// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Coincidencia de búsqueda para la biblioteca local.
///
/// Ignora mayúsculas, acentos y signos, y exige que **todas** las palabras de la
/// consulta aparezcan en algún campo (en cualquier orden). Así "daft punk one more"
/// encuentra "One More Time" de "Daft Punk" y "cancion" encuentra "Canción".

const Map<String, String> _accentMap = {
  'á': 'a', 'à': 'a', 'ä': 'a', 'â': 'a', 'ã': 'a', 'å': 'a',
  'é': 'e', 'è': 'e', 'ë': 'e', 'ê': 'e',
  'í': 'i', 'ì': 'i', 'ï': 'i', 'î': 'i',
  'ó': 'o', 'ò': 'o', 'ö': 'o', 'ô': 'o', 'õ': 'o',
  'ú': 'u', 'ù': 'u', 'ü': 'u', 'û': 'u',
  'ñ': 'n', 'ç': 'c',
};

/// Minúsculas, sin acentos y con todo signo reemplazado por un espacio.
String normalizeSearchText(String input) {
  final buf = StringBuffer();
  for (final rune in input.toLowerCase().runes) {
    final ch = String.fromCharCode(rune);
    final mapped = _accentMap[ch] ?? ch;
    final isWordChar = RegExp(r'[a-z0-9Ѐ-ӿ぀-ヿ一-鿿]').hasMatch(mapped);
    buf.write(isWordChar ? mapped : ' ');
  }
  return buf.toString().split(RegExp(r'\s+')).where((s) => s.isNotEmpty).join(' ');
}

/// Palabras normalizadas de una consulta (vacío si no tiene contenido útil).
List<String> searchTokens(String query) {
  final n = normalizeSearchText(query);
  return n.isEmpty ? const [] : n.split(' ');
}

/// `true` si todas las palabras de [query] aparecen en alguno de [fields].
/// Una consulta vacía coincide con todo.
bool matchesSearch(String query, Iterable<String> fields) {
  final tokens = searchTokens(query);
  if (tokens.isEmpty) return true;
  final haystack = normalizeSearchText(fields.join(' '));
  return tokens.every(haystack.contains);
}
