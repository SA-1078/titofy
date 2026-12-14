import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/features/visualizer/spectrum_controller.dart';

void main() {
  test('en pausa y asentado no se llama a notifyListeners en cada frame', () {
    final c = SpectrumController();
    var notifications = 0;
    c.addListener(() => notifications++);

    // Reproduce un rato para que haya energía y luego pausa hasta asentar.
    for (var i = 0; i < 30; i++) {
      c.updateFrame(true, 0.016);
    }
    var guard = 0;
    while (!c.isSettled && guard++ < 2000) {
      c.updateFrame(false, 0.016);
    }
    expect(c.isSettled, isTrue);

    final before = notifications;
    for (var i = 0; i < 100; i++) {
      c.updateFrame(false, 0.016);
    }
    expect(notifications, before, reason: 'sin cambios no debe notificar');
  });

  test('al reanudar tras asentarse vuelve a notificar', () {
    final c = SpectrumController();
    var notifications = 0;
    c.addListener(() => notifications++);
    for (var i = 0; i < 2000 && !c.isSettled; i++) {
      c.updateFrame(false, 0.016);
    }
    final before = notifications;
    c.updateFrame(true, 0.016);
    expect(notifications, before + 1);
  });

  test('mientras decae en pausa sí notifica', () {
    final c = SpectrumController();
    for (var i = 0; i < 30; i++) {
      c.updateFrame(true, 0.016);
    }
    var notifications = 0;
    c.addListener(() => notifications++);
    c.updateFrame(false, 0.016);
    expect(notifications, 1);
  });
}
