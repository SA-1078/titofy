/// Cálculos puros de búsqueda (seek) para barras de progreso.

/// Posición correspondiente a una fracción `0..1` de la duración, en milisegundos
/// (así el cabezal no salta a segundos enteros).
Duration positionForFraction(Duration duration, double fraction) {
  if (duration <= Duration.zero) return Duration.zero;
  final f = fraction.isNaN ? 0.0 : fraction.clamp(0.0, 1.0);
  return Duration(milliseconds: (duration.inMilliseconds * f).round());
}

/// Valor de un slider en milisegundos para la posición actual, acotado a `[0, maxMs]`.
double sliderValueMs(Duration position, double maxMs) {
  return position.inMilliseconds.toDouble().clamp(0.0, maxMs);
}

/// Máximo del slider en milisegundos (mínimo 1 para evitar un rango vacío).
double sliderMaxMs(Duration duration) {
  final ms = duration.inMilliseconds.toDouble();
  return ms > 0 ? ms : 1.0;
}
