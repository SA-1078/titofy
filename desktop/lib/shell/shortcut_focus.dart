import 'package:flutter/material.dart';

/// Indica si el foco actual pertenece a un control que ya usa teclado propio
/// (campo de texto, slider o menú). En ese caso los atajos globales de la app
/// (espacio, flechas, N, P, M) no deben consumir la tecla.
bool focusBlocksGlobalShortcuts(FocusNode? node) {
  if (node == null) return false;
  final label = node.debugLabel?.toLowerCase() ?? '';
  if (label.contains('editable') || label.contains('textfield')) return true;

  final ctx = node.context;
  if (ctx == null) return false;
  if (ctx.widget is EditableText) return true;

  var blocked = false;
  ctx.visitAncestorElements((element) {
    final w = element.widget;
    if (w is EditableText ||
        w is Slider ||
        w is RangeSlider ||
        w is PopupMenuItem ||
        w is DropdownMenuItem ||
        w is MenuItemButton ||
        w is SubmenuButton) {
      blocked = true;
      return false;
    }
    return true;
  });
  return blocked;
}
