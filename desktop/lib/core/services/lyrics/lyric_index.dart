import '../../models/lyric_line.dart';

/// Índice de la línea activa para una posición de reproducción: la última cuya
/// marca de tiempo ya pasó, o -1 si aún no empieza ninguna (o no hay letra).
int lyricIndexForPosition(List<LyricLine> lines, Duration position) {
  var index = -1;
  for (var i = 0; i < lines.length; i++) {
    if (position >= lines[i].time) {
      index = i;
    } else {
      break;
    }
  }
  return index;
}
