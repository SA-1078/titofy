import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/features/visualizer/rhythm_radial_painter.dart';
import 'package:titofy/features/visualizer/rhythm_symmetric_painter.dart';
import 'package:titofy/features/visualizer/rhythm_visualizer_controller.dart';

void main() {
  group('RhythmSymmetricPainter.shouldRepaint', () {
    late RhythmVisualizerController ctrl;
    setUp(() => ctrl = RhythmVisualizerController());
    tearDown(() => ctrl.dispose());

    RhythmSymmetricPainter make(Color c, bool dark) =>
        RhythmSymmetricPainter.fromController(
          value: ctrl,
          primaryColor: c,
          isDark: dark,
        );

    test('mismo controlador y mismos parámetros: no repinta', () {
      expect(
        make(Colors.red, true).shouldRepaint(make(Colors.red, true)),
        isFalse,
      );
    });

    test('cambiar el color de acento repinta aunque el controlador esté quieto',
        () {
      expect(
        make(Colors.blue, true).shouldRepaint(make(Colors.red, true)),
        isTrue,
      );
    });

    test('cambiar el tema repinta', () {
      expect(
        make(Colors.red, false).shouldRepaint(make(Colors.red, true)),
        isTrue,
      );
    });
  });

  group('RhythmRadialPainter.shouldRepaint', () {
    late RhythmVisualizerController ctrl;
    setUp(() => ctrl = RhythmVisualizerController());
    tearDown(() => ctrl.dispose());

    RhythmRadialPainter make(Color c, bool dark, double r) =>
        RhythmRadialPainter.fromController(
          value: ctrl,
          primaryColor: c,
          centerRadius: r,
          isDark: dark,
        );

    test('mismos parámetros: no repinta', () {
      expect(
        make(Colors.red, true, 80).shouldRepaint(make(Colors.red, true, 80)),
        isFalse,
      );
    });

    test('cambiar color, tema o radio repinta', () {
      final old = make(Colors.red, true, 80);
      expect(make(Colors.blue, true, 80).shouldRepaint(old), isTrue);
      expect(make(Colors.red, false, 80).shouldRepaint(old), isTrue);
      expect(make(Colors.red, true, 90).shouldRepaint(old), isTrue);
    });
  });
}
