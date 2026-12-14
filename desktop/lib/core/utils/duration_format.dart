/// Formato de duraciones para la UI (barra de progreso, listas de pistas).

/// Formatea una duración como `m:ss`, o `h:mm:ss` cuando llega a la hora.
///
/// Una pista de 1 h 05 min se muestra como `1:05:00` (no como `5:00`).
/// Las duraciones negativas se tratan como cero.
String formatDuration(Duration d) {
  final total = d.isNegative ? Duration.zero : d;
  final hours = total.inHours;
  final minutes = total.inMinutes.remainder(60);
  final seconds = total.inSeconds.remainder(60).toString().padLeft(2, '0');
  if (hours > 0) {
    return '$hours:${minutes.toString().padLeft(2, '0')}:$seconds';
  }
  return '$minutes:$seconds';
}
