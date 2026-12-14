// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

/// Espera a que un modelo quede listo sin un tope de tiempo total: sigue mientras la
/// descarga avance y se rinde solo si el progreso lleva [stallLimit] sin cambiar. Así
/// un modelo grande en una conexión lenta no se da por fallido mientras Rust descarga.
///
/// [fetchStatus] devuelve el estado (`ready`, `error`, `downloading`...) o `null` si la
/// consulta falló. Devuelve `true` si el modelo está listo.
Future<bool> waitForModelReady({
  required Future<Map<String, dynamic>?> Function() fetchStatus,
  required void Function(String message) onError,
  Duration pollEvery = const Duration(milliseconds: 750),
  Duration stallLimit = const Duration(minutes: 6),
  Future<void> Function(Duration)? delay,
  DateTime Function()? now,
}) async {
  final wait = delay ?? (Duration d) => Future<void>.delayed(d);
  final clock = now ?? DateTime.now;
  String? lastKey;
  var lastChange = clock();
  while (true) {
    await wait(pollEvery);
    final st = await fetchStatus();
    if (st != null) {
      final status = st['status'];
      if (status == 'ready') return true;
      if (status == 'error') {
        onError(st['error']?.toString() ?? 'Error al descargar el modelo');
        return false;
      }
      final key = '$status|${st['downloaded_bytes']}|${st['progress']}';
      if (key != lastKey) {
        lastKey = key;
        lastChange = clock();
      }
    }
    if (clock().difference(lastChange) >= stallLimit) {
      onError('La descarga del modelo no avanza. Revisa tu conexión e inténtalo de nuevo.');
      return false;
    }
  }
}
