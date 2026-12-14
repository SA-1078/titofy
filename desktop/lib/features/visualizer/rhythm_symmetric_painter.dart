// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:math' as math;
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'rhythm_visualizer_controller.dart';

/// Pintor GPU de **Espectro Espejo Cristalino** (Modo Ritmo — Barras Neón).
///
/// Rediseñado desde cero:
///  - Barras finas con núcleo luminoso de cristal y puntas destellantes.
///  - Reflejo óptico difuminado tipo espejo bajo el eje horizontal central.
///  - Ondas de energía continuas impulsadas por las 32 bandas STFT reales.
///  - Paleta armónica curada a partir del color de acento (sin tonos lodosos).
///  - Renderizado completo en 1 sola llamada GPU (`FragmentShader`) con
///    fallback coherente en Canvas.
class RhythmSymmetricPainter extends CustomPainter {
  final List<double> bars;
  final List<double>? peaks;
  final double bassPulse;
  final double snarePulse;
  final double hatPulse;
  final double energy;
  final double colorPhase;
  final double time;
  final Color primaryColor;
  final bool isDark;
  final ui.FragmentShader? shader;
  final RhythmVisualizerController? controller;

  final Paint _shaderPaint = Paint();
  int? _cachedHueKey;
  Color? _cachedCore;
  Color? _cachedMid;
  Color? _cachedEdge;

  RhythmSymmetricPainter({
    required this.bars,
    required this.bassPulse,
    required this.energy,
    required this.primaryColor,
    required this.isDark,
    this.shader,
    this.peaks,
    this.snarePulse = 0.0,
    this.hatPulse = 0.0,
    this.colorPhase = 0.0,
    this.time = 0.0,
    super.repaint,
  }) : controller = null;

  RhythmSymmetricPainter.fromController({
    required RhythmVisualizerController value,
    required this.primaryColor,
    required this.isDark,
    this.shader,
  }) : bars = value.symmetricBars,
       peaks = value.symmetricPeaks,
       bassPulse = value.bassPulse,
       snarePulse = value.snarePulse,
       hatPulse = value.hatPulse,
       energy = value.energy,
       colorPhase = value.colorPhase,
       time = value.time,
       controller = value,
       super(repaint: value);

  /// Construye una tríada armónica de estudio sin derivar nunca hacia tonos
  /// oliva/fangosos (por ejemplo: ámbar -> coral -> magenta eléctrico;
  /// esmeralda -> cian -> azul zafiro; púrpura -> índigo -> cian).
  static (Color core, Color mid, Color edge) _buildHarmonicTriad(
    Color base,
    double breathDeg,
    bool isDark,
  ) {
    final hsl = HSLColor.fromColor(base);
    // Verdes/cianes giran hacia azul (+); cálidos/rosas/púrpuras giran hacia magenta/cian (-)
    final double dir = (hsl.hue >= 100.0 && hsl.hue <= 210.0) ? 1.0 : -1.0;

    Color shift(double deg, double satBoost, double lightOffset) {
      final double h = ((hsl.hue + deg) % 360.0 + 360.0) % 360.0;
      final double s = (hsl.saturation + satBoost).clamp(0.68, 1.0);
      final double targetL = isDark
          ? (hsl.lightness + lightOffset).clamp(0.48, 0.68)
          : (hsl.lightness + lightOffset - 0.04).clamp(0.40, 0.58);
      return HSLColor.fromAHSL(1.0, h, s, targetL).toColor();
    }

    final core = shift(breathDeg, 0.06, 0.02);
    final mid = shift(breathDeg + dir * 26.0, 0.08, 0.01);
    final edge = shift(breathDeg + dir * 58.0, 0.05, 0.03);
    return (core, mid, edge);
  }

  @override
  void paint(Canvas canvas, Size size) {
    final active = controller;
    final bars = active?.symmetricBars ?? this.bars;
    final peaks = active?.symmetricPeaks ?? this.peaks;
    final bassPulse = active?.bassPulse ?? this.bassPulse;
    final snarePulse = active?.snarePulse ?? this.snarePulse;
    final hatPulse = active?.hatPulse ?? this.hatPulse;
    final energy = active?.energy ?? this.energy;
    final colorPhase = active?.colorPhase ?? this.colorPhase;
    final time = active?.time ?? this.time;

    final double w = size.width;
    final double h = size.height;
    final int count = bars.length;
    if (w <= 0 || h <= 0 || count == 0) return;

    // Respiración tonal muy sutil (±7°) cuantizada a 1° para evitar HSL por frame
    final double breathDeg =
        math.sin(colorPhase * 2.0 * math.pi) * 7.0 + bassPulse * 3.0;
    final int hueKey = (breathDeg.round() * 2) + (isDark ? 1 : 0);
    if (_cachedHueKey != hueKey || _cachedCore == null) {
      _cachedHueKey = hueKey;
      final (core, mid, edge) = _buildHarmonicTriad(
        primaryColor,
        breathDeg.roundToDouble(),
        isDark,
      );
      _cachedCore = core;
      _cachedMid = mid;
      _cachedEdge = edge;
    }
    final Color core = _cachedCore!;
    final Color mid = _cachedMid!;
    final Color edge = _cachedEdge!;

    // ── Ruta principal GPU (FragmentShader GLSL: 1 sola llamada drawRect) ───
    final activeShader = shader;
    if (activeShader != null && count == 64) {
      final bool hasPeaks = peaks != null && peaks.length == count;
      activeShader
        ..setFloat(0, w)
        ..setFloat(1, h)
        ..setFloat(2, bassPulse)
        ..setFloat(3, snarePulse)
        ..setFloat(4, energy)
        ..setFloat(5, isDark ? 1.0 : 0.0)
        ..setFloat(6, time)
        ..setFloat(7, hatPulse)
        ..setFloat(8, 0.0)
        ..setFloat(9, 0.0)
        ..setFloat(10, core.r)
        ..setFloat(11, core.g)
        ..setFloat(12, core.b)
        ..setFloat(13, mid.r)
        ..setFloat(14, mid.g)
        ..setFloat(15, mid.b)
        ..setFloat(16, edge.r)
        ..setFloat(17, edge.g)
        ..setFloat(18, edge.b);

      for (int i = 0; i < 32; i++) {
        final double level = bars[32 + i];
        activeShader.setFloat(19 + i, level);
        activeShader.setFloat(51 + i, hasPeaks ? peaks[32 + i] : level);
      }

      _shaderPaint.shader = activeShader;
      canvas.drawRect(Rect.fromLTWH(0, 0, w, h), _shaderPaint);
      return;
    }

    // ── Fallback ligero en Canvas (mismo diseño centrado con espejo) ────────
    _paintCanvasFallback(
      canvas: canvas,
      w: w,
      h: h,
      bars: bars,
      bassPulse: bassPulse,
      energy: energy,
      core: core,
      mid: mid,
      edge: edge,
    );
  }

  void _paintCanvasFallback({
    required Canvas canvas,
    required double w,
    required double h,
    required List<double> bars,
    required double bassPulse,
    required double energy,
    required Color core,
    required Color mid,
    required Color edge,
  }) {
    final double axisY = h * 0.54;
    final double maxUp = h * 0.34;
    final double maxDown = h * 0.195;
    final double marginX = math.max(24.0, w * 0.06);
    final double spanW = math.max(120.0, w - marginX * 2.0);
    final int count = bars.length;
    final double stepW = spanW / count;
    final double barW = (stepW * 0.46).clamp(2.2, 7.5);
    final Radius r = Radius.circular(barW * 0.5);

    final Path upPath = Path();
    final Path downPath = Path();
    for (int i = 0; i < count; i++) {
      final double cx = marginX + (i + 0.5) * stepW;
      final double x = cx - barW * 0.5;
      final double distCenter = ((i - count * 0.5).abs() / (count * 0.5)).clamp(
        0.0,
        1.0,
      );
      final double wing = 0.82 + 0.18 * (1.0 - distCenter * distCenter);
      final double level = bars[i].clamp(0.02, 1.0);
      final double barH = math.max(5.0, level * maxUp * wing);
      final double reflH = math.min(maxDown, barH * 0.58);

      upPath.addRRect(
        RRect.fromRectAndCorners(
          Rect.fromLTWH(x, axisY - barH, barW, barH),
          topLeft: r,
          topRight: r,
        ),
      );
      downPath.addRRect(
        RRect.fromRectAndCorners(
          Rect.fromLTWH(x, axisY, barW, reflH),
          bottomLeft: r,
          bottomRight: r,
        ),
      );
    }

    final barShader = ui.Gradient.linear(
      Offset(marginX, 0),
      Offset(marginX + spanW, 0),
      [edge, mid, core, mid, edge],
      const [0.0, 0.25, 0.5, 0.75, 1.0],
    );

    canvas.drawPath(
      upPath,
      Paint()
        ..style = PaintingStyle.fill
        ..shader = barShader,
    );

    canvas.drawPath(
      downPath,
      Paint()
        ..style = PaintingStyle.fill
        ..shader = ui.Gradient.linear(
          Offset(0, axisY),
          Offset(0, axisY + maxDown),
          [
            core.withValues(alpha: isDark ? 0.36 : 0.24),
            edge.withValues(alpha: 0.0),
          ],
        ),
    );

    canvas.drawLine(
      Offset(marginX, axisY),
      Offset(marginX + spanW, axisY),
      Paint()
        ..strokeWidth = 1.2 + bassPulse * 0.8
        ..shader = ui.Gradient.linear(
          Offset(marginX, axisY),
          Offset(marginX + spanW, axisY),
          [
            edge.withValues(alpha: 0.0),
            core.withValues(alpha: (0.45 + energy * 0.4).clamp(0.0, 0.9)),
            edge.withValues(alpha: 0.0),
          ],
          const [0.0, 0.5, 1.0],
        ),
    );
  }

  @override
  bool shouldRepaint(covariant RhythmSymmetricPainter oldDelegate) {
    // Un cambio de color, tema o shader debe repintar siempre, incluso en
    // pausa (con el controlador quieto y sin notificaciones).
    if (oldDelegate.primaryColor != primaryColor ||
        oldDelegate.isDark != isDark ||
        !identical(shader, oldDelegate.shader)) {
      return true;
    }
    // Con el mismo controlador, los datos se repintan vía `repaint`.
    if (controller != null && identical(controller, oldDelegate.controller)) {
      return false;
    }
    return oldDelegate.snarePulse != snarePulse ||
        oldDelegate.hatPulse != hatPulse ||
        oldDelegate.time != time ||
        oldDelegate.bars != bars ||
        oldDelegate.peaks != peaks ||
        oldDelegate.bassPulse != bassPulse ||
        oldDelegate.energy != energy ||
        oldDelegate.colorPhase != colorPhase;
  }
}
