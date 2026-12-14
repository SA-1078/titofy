import 'package:flutter/material.dart';

/// Disposición responsive de las zonas 02 (configuración) y 03 (procesamiento):
/// dos columnas 60/40 en pantallas anchas y apiladas en pantallas estrechas.
class StudioResponsiveRow extends StatelessWidget {
  final Widget strategy;
  final Widget control;

  const StudioResponsiveRow({
    super.key,
    required this.strategy,
    required this.control,
  });

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final isWide = constraints.maxWidth >= 780;

        if (!isWide) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              strategy,
              const SizedBox(height: 18),
              control,
            ],
          );
        }

        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Columna Izquierda: Configuración (aprox 60%)
            Expanded(
              flex: 6,
              child: strategy,
            ),
            const SizedBox(width: 18),
            // Columna Derecha: Procesamiento (aprox 40%)
            Expanded(
              flex: 4,
              child: control,
            ),
          ],
        );
      },
    );
  }
}
