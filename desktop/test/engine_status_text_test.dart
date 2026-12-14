import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/engine_status_text.dart';
import 'package:titofy/core/utils/dialog_controllers.dart';

void main() {
  test('motor nativo: texto sin referencias a FastAPI ni puerto', () {
    final d = engineDescription(isNative: true, isOnline: true, baseUrl: 'http://127.0.0.1:8642');
    expect(d, 'Motor Rust nativo');
    final m = engineStartingMessage(isNative: true, baseUrl: 'http://127.0.0.1:8642');
    expect(m.toLowerCase(), isNot(contains('fastapi')));
  });

  test('modo remoto: muestra la URL real configurada', () {
    final on = engineDescription(isNative: false, isOnline: true, baseUrl: 'http://10.0.0.5:9000');
    expect(on, contains('10.0.0.5:9000'));
    final off = engineDescription(isNative: false, isOnline: false, baseUrl: 'http://10.0.0.5:9000');
    expect(off, contains('sin conexión'));
    expect(on.toLowerCase(), isNot(contains('fastapi')));
    expect(engineStartingMessage(isNative: false, baseUrl: 'http://10.0.0.5:9000'), contains('10.0.0.5:9000'));
  });

  test('disposeControllersAfterDialog libera tras la espera de salida', () async {
    final ctrl = TextEditingController();
    final closed = Future<void>.value();
    disposeControllersAfterDialog(closed, [ctrl], grace: const Duration(milliseconds: 10));
    await Future<void>.delayed(const Duration(milliseconds: 80));
    expect(() => ctrl.addListener(() {}), throwsStateError);
  });
}
