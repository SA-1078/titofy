import 'package:flutter/widgets.dart';

/// Duración de espera tras cerrar un diálogo antes de liberar sus controladores:
/// la animación de salida todavía usa los `TextField` y liberarlos antes
/// provocaría "used after being disposed".
const Duration kDialogExitGrace = Duration(milliseconds: 500);

/// Libera [controllers] cuando [dialogClosed] termina (y pasó la animación de
/// salida). Útil para diálogos abiertos con `showDialog` desde una función.
void disposeControllersAfterDialog(
  Future<void> dialogClosed,
  List<TextEditingController> controllers, {
  Duration grace = kDialogExitGrace,
}) {
  dialogClosed.whenComplete(() {
    Future<void>.delayed(grace, () {
      for (final c in controllers) {
        c.dispose();
      }
    });
  });
}
