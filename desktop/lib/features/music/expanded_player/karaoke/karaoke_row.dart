import 'package:flutter/material.dart';

/// Fila de karaoke sin `saveLayer` y sin re-layout:
/// - Escucha únicamente el `ValueNotifier<double> visualIndex` compartido.
/// - Solo se repinta si está dentro de ±4.2 filas del centro activo.
/// - Mantiene un único `FontWeight.w700` a `22 px` siempre montado (atlas GPU
///   caliente desde el primer cuadro, cero subida de glifos al activarse).
/// - Cero widgets `Opacity`: usa alfa directa en color/borde (cero `saveLayer`).
class ZeroJankKaraokeRow extends StatefulWidget {
  final int index;
  final String text;
  final ValueNotifier<double> visualIndex;
  final Color primaryColor;
  final Color textColor;
  final bool isDark;
  final VoidCallback onTap;

  const ZeroJankKaraokeRow({
    super.key,
    required this.index,
    required this.text,
    required this.visualIndex,
    required this.primaryColor,
    required this.textColor,
    required this.isDark,
    required this.onTap,
  });

  @override
  State<ZeroJankKaraokeRow> createState() => ZeroJankKaraokeRowState();
}

class ZeroJankKaraokeRowState extends State<ZeroJankKaraokeRow> {
  static const double _baseFontSize = 22.0;
  static const double _activeRadius = 4.2;

  late double _lastDist;

  @override
  void initState() {
    super.initState();
    _lastDist = (widget.index - widget.visualIndex.value).abs();
    widget.visualIndex.addListener(_onVisualIndexChanged);
  }

  @override
  void didUpdateWidget(covariant ZeroJankKaraokeRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.visualIndex, widget.visualIndex)) {
      oldWidget.visualIndex.removeListener(_onVisualIndexChanged);
      widget.visualIndex.addListener(_onVisualIndexChanged);
    }
    _lastDist = (widget.index - widget.visualIndex.value).abs();
  }

  @override
  void dispose() {
    widget.visualIndex.removeListener(_onVisualIndexChanged);
    super.dispose();
  }

  void _onVisualIndexChanged() {
    final dist = (widget.index - widget.visualIndex.value).abs();
    // Filas lejanas (>= 4.2) ya alcanzaron su estado estable y no repintan.
    if (dist >= _activeRadius && _lastDist >= _activeRadius) return;
    _lastDist = dist;
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final double dist = (widget.index - widget.visualIndex.value).abs();
    final double rawActive = (1.0 - dist).clamp(0.0, 1.0);
    // Smoothstep continuo para fundido sin saltos al entrar/salir del centro
    final double activeT = rawActive * rawActive * (3.0 - 2.0 * rawActive);
    final double farFactor = 1.0 - (dist / 4.0).clamp(0.0, 1.0);

    final double scale = 0.62 + farFactor * 0.17 + activeT * 0.29;
    final double baseAlpha =
        (widget.isDark ? 0.16 : 0.24) + farFactor * (widget.isDark ? 0.56 : 0.54);
    final Color effectiveTextColor = Color.lerp(
      widget.textColor.withValues(alpha: baseAlpha.clamp(0.0, 1.0)),
      widget.primaryColor,
      activeT,
    )!;

    final double pillFillAlpha = (widget.isDark ? 0.18 : 0.16) * activeT;
    final double pillBorderAlpha = 0.52 * activeT;

    return RepaintBoundary(
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: widget.onTap,
        child: Stack(
          alignment: Alignment.centerLeft,
          children: [
            // 1. Píldora siempre montada con alfa directa (0 saveLayer, 0 montaje en Frame 0)
            Positioned.fill(
              top: 5,
              bottom: 5,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: widget.primaryColor.withValues(alpha: pillFillAlpha),
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(
                    color: widget.primaryColor.withValues(
                      alpha: pillBorderAlpha,
                    ),
                    width: 1.5,
                  ),
                ),
              ),
            ),

            // 2. Icono siempre montado con alfa directa (0 saveLayer)
            Positioned(
              left: 14,
              child: Transform.scale(
                scale: 0.65 + 0.35 * activeT,
                child: Icon(
                  Icons.graphic_eq_rounded,
                  size: 18,
                  color: widget.primaryColor.withValues(alpha: activeT),
                ),
              ),
            ),

            // 3. Texto único con fuente y peso constantes (atlas GPU siempre caliente)
            // El ancho se compensa por el desplazamiento (28 px) y la escala
            // para que el texto activo nunca se salga del borde derecho.
            Positioned(
              left: 12,
              right: 0,
              child: LayoutBuilder(
                builder: (context, cons) {
                  final double avail =
                      ((cons.maxWidth - 52 - activeT * 28.0) / scale)
                          .clamp(0.0, double.infinity);
                  return Transform.translate(
                    offset: Offset(activeT * 28.0, 0.0),
                    child: Transform.scale(
                      scale: scale,
                      alignment: Alignment.centerLeft,
                      child: SizedBox(
                        width: avail,
                        child: Text(
                          widget.text,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: _baseFontSize,
                            fontWeight: FontWeight.w700,
                            color: effectiveTextColor,
                            height: 1.15,
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}
