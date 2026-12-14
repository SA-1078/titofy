import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/api/model_wait.dart';

void main() {
  late DateTime clock;
  Future<void> fakeDelay(Duration d) async => clock = clock.add(d);

  setUp(() => clock = DateTime(2026));

  test('sigue esperando más de 7,5 min mientras la descarga avanza', () async {
    var polls = 0;
    final ready = await waitForModelReady(
      delay: fakeDelay,
      now: () => clock,
      onError: (m) => fail('no debe fallar: $m'),
      fetchStatus: () async {
        polls++;
        // 2000 consultas de 750 ms = 25 min simulados, siempre con bytes nuevos.
        if (polls >= 2000) return {'status': 'ready'};
        return {'status': 'downloading', 'downloaded_bytes': polls * 1000, 'progress': polls / 20.0};
      },
    );
    expect(ready, isTrue);
    expect(clock.difference(DateTime(2026)), greaterThan(const Duration(minutes: 8)));
  });

  test('se rinde cuando el progreso lleva 6 min sin cambiar', () async {
    String? error;
    final ready = await waitForModelReady(
      delay: fakeDelay,
      now: () => clock,
      onError: (m) => error = m,
      fetchStatus: () async => {'status': 'downloading', 'downloaded_bytes': 5, 'progress': 1.0},
    );
    expect(ready, isFalse);
    expect(error, contains('no avanza'));
  });

  test('propaga el error de Rust y devuelve false', () async {
    String? error;
    final ready = await waitForModelReady(
      delay: fakeDelay,
      now: () => clock,
      onError: (m) => error = m,
      fetchStatus: () async => {'status': 'error', 'error': 'SHA-256 no coincide'},
    );
    expect(ready, isFalse);
    expect(error, 'SHA-256 no coincide');
  });

  test('una consulta fallida (null) cuenta como sin progreso', () async {
    String? error;
    final ready = await waitForModelReady(
      delay: fakeDelay,
      now: () => clock,
      onError: (m) => error = m,
      fetchStatus: () async => null,
    );
    expect(ready, isFalse);
    expect(error, isNotNull);
  });
}
