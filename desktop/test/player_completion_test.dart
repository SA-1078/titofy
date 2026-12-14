import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/player_completion.dart';

void main() {
  test('avanza cuando la pista terminó tras reproducirse', () {
    expect(shouldAdvanceOnCompleted(completed: true, hasPlayed: true), isTrue);
  });

  test('no avanza si "terminó" sin haber reproducido nada (fallo al abrir)', () {
    expect(shouldAdvanceOnCompleted(completed: true, hasPlayed: false), isFalse);
  });

  test('no avanza mientras no esté completada', () {
    expect(shouldAdvanceOnCompleted(completed: false, hasPlayed: true), isFalse);
    expect(shouldAdvanceOnCompleted(completed: false, hasPlayed: false), isFalse);
  });
}
