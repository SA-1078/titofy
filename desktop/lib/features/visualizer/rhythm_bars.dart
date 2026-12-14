// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:math' as math;
import 'rhythm_physics.dart';

/// Estado y actualización de las barras del visualizador rítmico:
/// barras simétricas (64) y radiales (52), con sus velocidades de resorte,
/// objetivos y picos flotantes. El controlador le inyecta el reloj y las
/// envolventes de cada golpe en cada cuadro.
class RhythmBars {
  static const int numSymmetric = 64;
  static const int numRadial = 52;
  static const int half = numSymmetric ~/ 2;

  final List<double> symmetricBars = List.filled(numSymmetric, 0.05);
  final List<double> symmetricVel = List.filled(numSymmetric, 0.0);
  final List<double> symmetricPeaks = List.filled(numSymmetric, 0.05);
  final List<double> peakHold = List.filled(numSymmetric, 0.0);
  final List<double> peakVel = List.filled(numSymmetric, 0.0);
  final List<double> symTargets = List.filled(half, 0.0);
  final List<double> bandBuf = List.filled(half, 0.0);
  final List<double> symSeed = List.generate(
    numSymmetric,
    (i) => RhythmPhysics.hash(i + 1),
  );
  final List<double> radialBars = List.filled(numRadial, 0.05);
  final List<double> radialVel = List.filled(numRadial, 0.0);
  final List<double> radialTargets = List.filled(numRadial, 0.0);
  final List<double> radSeed = List.generate(
    numRadial,
    (i) => RhythmPhysics.hash(i + 500),
  );

  void reset() {
    bandBuf.fillRange(0, half, 0.0);
    symmetricBars.fillRange(0, numSymmetric, 0.05);
    symmetricVel.fillRange(0, numSymmetric, 0.0);
    symmetricPeaks.fillRange(0, numSymmetric, 0.05);
    peakHold.fillRange(0, numSymmetric, 0.0);
    peakVel.fillRange(0, numSymmetric, 0.0);
    radialBars.fillRange(0, numRadial, 0.05);
    radialVel.fillRange(0, numRadial, 0.0);
  }

  /// Mapeo espectral real (32 bandas STFT logarítmicas → 64 barras simétricas)
  /// con envolvente asimétrica estilo CAVA (ataque ultrarrápido, caída musical).
  void updateSymmetricFromSpectrum(
    double d, {
    required double internalTime,
    required double kickT,
    required double kickVel,
  }) {
    final double kickWave = RhythmPhysics.env(
      internalTime,
      kickT,
      kickVel,
      9.0,
      0.0,
    );

    for (int i = 0; i < half; i++) {
      final double p = i / (half - 1);
      final double band = bandBuf[i];
      // Empuje sutil de bombo en las bandas graves centrales (32..180 Hz)
      final double kickBoost = kickWave * (1.0 - p) * (1.0 - p) * 0.14;
      final double raw = 0.035 + band * 0.91 + kickBoost;
      symTargets[i] = math.min(1.0, math.max(0.035, raw));
    }

    for (int i = 0; i < half; i++) {
      final double a = symTargets[math.max(0, i - 1)];
      final double b = symTargets[math.min(half - 1, i + 1)];
      // Suavizado espacial ligero (72 % banda exacta, 28 % vecinas) para mantener
      // separación clara de notas musicales sin escalones bruscos.
      final double target = symTargets[i] * 0.72 + (a + b) * 0.14;

      final int leftIdx = half - 1 - i;
      final int rightIdx = half + i;
      final double cur = symmetricBars[leftIdx];
      // Ataque rápido (44/s ≈ 15 ms) y caída suave (10.5/s ≈ 95 ms)
      final double next = RhythmPhysics.follow(cur, target, d, 44.0, 10.5);
      symmetricBars[leftIdx] = next;
      symmetricBars[rightIdx] = next;
      symmetricVel[leftIdx] = 0.0;
      symmetricVel[rightIdx] = 0.0;
    }

    RhythmPhysics.updatePeaks(
      bars: symmetricBars,
      peaks: symmetricPeaks,
      peakHold: peakHold,
      peakVel: peakVel,
      count: numSymmetric,
      d: d,
    );
  }

  /// Mapeo espectral real de 32 bandas en espejo circular para Onda Radial 360°.
  void updateRadialFromSpectrum(double d, double bassPulse) {
    final int halfRad = numRadial ~/ 2;
    for (int i = 0; i < numRadial; i++) {
      final int mirror = i < halfRad ? i : (numRadial - 1 - i);
      final double pos = (mirror / math.max(1, halfRad - 1)) * (half - 1);
      final int b0 = pos.floor().clamp(0, half - 1);
      final int b1 = (b0 + 1).clamp(0, half - 1);
      final double frac = pos - b0;
      final double band = bandBuf[b0] * (1.0 - frac) + bandBuf[b1] * frac;
      final double target = math.min(
        1.0,
        math.max(0.04, 0.05 + band * 0.86 + bassPulse * 0.10),
      );
      radialBars[i] = RhythmPhysics.follow(radialBars[i], target, d, 40.0, 10.0);
      radialVel[i] = 0.0;
    }
  }

  void updateSymmetric(
    double d, {
    required double internalTime,
    required double stepLen,
    required double energy,
    required double kickT,
    required double kickVel,
    required double snareT,
    required double snareVel,
    required double hatT,
    required double hatVel,
  }) {
    final double t = internalTime;
    final double swell =
        0.88 + 0.12 * math.sin(t / (stepLen * 16.0) * 2 * math.pi);
    final double hatE = RhythmPhysics.env(
      internalTime,
      hatT,
      hatVel,
      16.0,
      0.0,
    );

    for (int i = 0; i < half; i++) {
      final double p = i / (half - 1);
      final double seed = symSeed[i];

      final double kickE = RhythmPhysics.env(
        internalTime,
        kickT,
        kickVel,
        6.0,
        p * 0.075,
      );
      final double snareE = RhythmPhysics.env(
        internalTime,
        snareT,
        snareVel,
        7.5,
        p * 0.03,
      );
      final double bell = math.exp(-RhythmPhysics.pw(p - 0.55, 2.0) / 0.045);

      final double idle =
          0.06 +
          energy * 0.05 +
          (math.sin(t * (1.6 + seed * 2.4) + seed * 6.283 + p * 5.0) * 0.5 +
                  0.5) *
              (0.03 + energy * 0.09);

      final double target =
          (kickE * (0.20 + 0.70 * RhythmPhysics.pw(1.0 - p, 1.25)) +
              snareE * bell * 0.80 +
              hatE * (0.10 + 0.45 * p) * (0.5 + seed) +
              idle) *
          swell;

      symTargets[i] = math.min(1.0, math.max(0.04, target));
    }

    for (int i = 0; i < half; i++) {
      final double a = symTargets[math.max(0, i - 1)];
      final double b = symTargets[math.min(half - 1, i + 1)];
      final double smooth = symTargets[i] * 0.6 + (a + b) * 0.2;

      final int leftIdx = half - 1 - i;
      final int rightIdx = half + i;
      RhythmPhysics.stepSpring(
        symmetricBars,
        symmetricVel,
        leftIdx,
        smooth,
        d,
      );
      symmetricBars[rightIdx] = symmetricBars[leftIdx];
      symmetricVel[rightIdx] = symmetricVel[leftIdx];
    }

    RhythmPhysics.updatePeaks(
      bars: symmetricBars,
      peaks: symmetricPeaks,
      peakHold: peakHold,
      peakVel: peakVel,
      count: numSymmetric,
      d: d,
    );
  }

  void updateRadial(
    double d, {
    required double internalTime,
    required double rotation,
    required double energy,
    required double kickT,
    required double kickVel,
    required double snareT,
    required double snareVel,
    required double hatT,
    required double hatVel,
  }) {
    final double t = internalTime;
    final double kickE = RhythmPhysics.env(
      internalTime,
      kickT,
      kickVel,
      5.5,
      0.0,
    );
    final double snareE = RhythmPhysics.env(
      internalTime,
      snareT,
      snareVel,
      7.5,
      0.0,
    );
    final double hatE = RhythmPhysics.env(
      internalTime,
      hatT,
      hatVel,
      16.0,
      0.0,
    );

    for (int i = 0; i < numRadial; i++) {
      final double a = (i / numRadial) * 2 * math.pi;
      final double seed = radSeed[i];
      final double spot = RhythmPhysics.pw(
        math.max(0.0, math.cos(a - rotation * 1.7)),
        3.0,
      );

      final double target =
          kickE * 0.62 +
          snareE * (0.15 + 0.55 * spot) +
          hatE * 0.18 * (0.4 + seed) +
          (math.sin(a * 4.0 + t * 3.2) * 0.5 + 0.5) * (0.04 + energy * 0.12) +
          spot * energy * 0.08 +
          0.07;
      radialTargets[i] = math.min(1.0, math.max(0.04, target));
    }

    for (int i = 0; i < numRadial; i++) {
      final double a = radialTargets[(i - 1 + numRadial) % numRadial];
      final double b = radialTargets[(i + 1) % numRadial];
      final double smooth = radialTargets[i] * 0.6 + (a + b) * 0.2;
      RhythmPhysics.stepSpring(radialBars, radialVel, i, smooth, d);
    }
  }

  /// Relaja las barras hacia el reposo. Devuelve el movimiento acumulado.
  double updateIdle(double d) {
    double moved = 0.0;
    for (int i = 0; i < numSymmetric; i++) {
      moved += RhythmPhysics.stepSpring(symmetricBars, symmetricVel, i, 0.04, d);
    }
    for (int i = 0; i < numRadial; i++) {
      moved += RhythmPhysics.stepSpring(radialBars, radialVel, i, 0.03, d);
    }
    moved += RhythmPhysics.updatePeaks(
      bars: symmetricBars,
      peaks: symmetricPeaks,
      peakHold: peakHold,
      peakVel: peakVel,
      count: numSymmetric,
      d: d,
    );
    return moved;
  }
}
