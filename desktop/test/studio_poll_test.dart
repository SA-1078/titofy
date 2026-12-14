import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/features/studio/studio_poll.dart';

void main() {
  const fast = Duration(milliseconds: 1);

  test('devuelve el estado final cuando la tarea termina', () async {
    var n = 0;
    final seen = <String>[];
    final res = await pollStudioTask(
      fetch: () async {
        n++;
        return n < 3
            ? {'status': 'running', 'progress': 10 * n}
            : {'status': 'done', 'progress': 100, 'result': {'lines': []}};
      },
      onProgress: (st, p) => seen.add('$st:${p.toInt()}'),
      isActive: () => true,
      interval: fast,
    );
    expect(res?['status'], 'done');
    expect(seen, ['running:10', 'running:20', 'done:100']);
  });

  test('sigue esperando más allá de los 60 sondeos antiguos', () async {
    var n = 0;
    final res = await pollStudioTask(
      fetch: () async {
        n++;
        return {'status': n > 100 ? 'done' : 'running', 'progress': 1};
      },
      onProgress: (_, __) {},
      isActive: () => true,
      interval: Duration.zero,
    );
    expect(res?['status'], 'done');
    expect(n, 101);
  });

  test('lanza un timeout claro en vez de rendirse en silencio', () async {
    await expectLater(
      pollStudioTask(
        fetch: () async => {'status': 'running', 'progress': 5},
        onProgress: (_, __) {},
        isActive: () => true,
        interval: fast,
        timeout: const Duration(milliseconds: 30),
      ),
      throwsA(isA<StudioTaskTimeout>()),
    );
    expect(
      const StudioTaskTimeout(Duration(minutes: 15)).toString(),
      contains('Timeout'),
    );
  });

  test('propaga el error de la tarea', () async {
    await expectLater(
      pollStudioTask(
        fetch: () async => {'status': 'error', 'error': 'sin VRAM'},
        onProgress: (_, __) {},
        isActive: () => true,
        interval: fast,
      ),
      throwsA(predicate((e) => e.toString().contains('sin VRAM'))),
    );
  });

  test('devuelve null si se cancela', () async {
    var active = true;
    final res = await pollStudioTask(
      fetch: () async {
        active = false;
        return {'status': 'running'};
      },
      onProgress: (_, __) {},
      isActive: () => active,
      interval: fast,
    );
    expect(res, isNull);
  });

  test('studioTaskResult extrae las líneas del estado done', () {
    final r = studioTaskResult({
      'status': 'done',
      'result': {
        'lines': [
          {'start': 1.0, 'text': 'hola'},
        ],
        'source': 'ai_generated',
      },
    });
    expect(r?.lines.length, 1);
    expect(r?.response['source'], 'ai_generated');
    expect(studioTaskResult({'status': 'done'}), isNull);
    expect(
      studioTaskResult({
        'result': {'lines': []},
      }),
      isNull,
    );
  });
}
