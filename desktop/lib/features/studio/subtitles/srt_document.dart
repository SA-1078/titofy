// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Un subtítulo editable: rango de tiempo (`00:00:01,000 --> 00:00:02,500`) y texto.
class SrtCue {
  String time;
  String text;
  SrtCue(this.time, this.text);
}

final _timeLine = RegExp(r'^\d{2}:\d{2}:\d{2},\d{3} --> \d{2}:\d{2}:\d{2},\d{3}$');

bool isValidSrtTime(String value) => _timeLine.hasMatch(value.trim());

/// Lee un `.srt`; los bloques sin línea de tiempo se ignoran.
List<SrtCue> parseSrt(String content) {
  final cues = <SrtCue>[];
  for (final block in content.replaceAll('\r\n', '\n').split(RegExp(r'\n\s*\n'))) {
    final lines = block.trim().split('\n');
    final i = lines.indexWhere(isValidSrtTime);
    if (i >= 0) cues.add(SrtCue(lines[i].trim(), lines.sublist(i + 1).join('\n')));
  }
  return cues;
}

/// Vuelve a numerar; un subtítulo vaciado se elimina.
String buildSrt(List<SrtCue> cues) {
  final out = StringBuffer();
  var n = 0;
  for (final c in cues) {
    // Una línea en blanco dentro del texto partiría el bloque
    final text = c.text.trim().replaceAll(RegExp(r'\n\s*\n+'), '\n');
    if (text.isNotEmpty) out.write('${++n}\n${c.time.trim()}\n$text\n\n');
  }
  return out.toString();
}
