/// Compensación de latencia del reloj del visualizador de ritmo.
///
/// `PlayerService.position` llega a ~10 Hz y refleja lo que el reproductor ya
/// entregó al dispositivo de salida, no lo que el usuario ya está oyendo:
/// entre el búfer del motor de audio y el DAC hay una latencia de salida. Sin
/// compensar, los beats y el espectro se pintan por delante del sonido.
///
/// Entre dos actualizaciones de posición el controlador avanza su reloj con el
/// `dt` de cada frame (reloj monotónico del `Ticker`), con enganche de fase
/// (PLL) al llegar la siguiente posición; esta constante se resta a la posición
/// reportada antes de enganchar.
library;

/// Latencia de salida de audio asumida (segundos): ~60 ms es un valor típico
/// de WASAPI compartido / CoreAudio / PulseAudio; cubre el rango de 50-100 ms.
const double kAudioOutputLatencySec = 0.06;

/// Tiempo de pista (segundos) que corresponde al sonido que se oye ahora, a
/// partir de la posición reportada [positionMs].
///
/// Nunca devuelve un valor negativo: al inicio de la pista la compensación se
/// satura en 0.
double compensatedTrackSeconds(
  int positionMs, {
  double latencySec = kAudioOutputLatencySec,
}) {
  final sec = positionMs / 1000.0 - latencySec;
  return sec < 0.0 ? 0.0 : sec;
}
