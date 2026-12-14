// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'rhythm_types.dart';
import 'rhythm_bars.dart';
import 'rhythm_clock.dart';
import 'rhythm_physics.dart';
import 'rhythm_sequencer.dart';
import '../../core/services/audio_beat_analysis_service.dart';

export 'rhythm_types.dart';

/// Controlador de simulación rítmica reactiva y dinámica.
///
/// Características avanzadas:
///  * Resortes amortiguados (posición + velocidad) para rebote natural.
///  * Secuenciador rítmico por flancos de semicorchea (independiente de framerate).
///  * Síncopas, notas fantasma y redobles de 4 compases.
///  * Onda de impacto viajando del centro hacia los extremos.
///  * Picos flotantes con gravedad y colorPhase dinámico.
class RhythmVisualizerController extends ChangeNotifier {
  RhythmVisualizerStyle _style = RhythmVisualizerStyle.symmetricBars;
  static const int numSymmetricBars = RhythmBars.numSymmetric;
  static const int numRadialBars = RhythmBars.numRadial;
  static const int _half = RhythmBars.half;
  double bpm = 126.0;

  // ── Estado de barras ───────────────────────────────────────────────────────
  final RhythmBars _bars = RhythmBars();
  final List<ShockwaveRipple> _shockwaves = [];

  // ── Pulsos suavizados (0..1) ───────────────────────────────────────────────
  double _bassPulse = 0.0;
  double _snarePulse = 0.0;
  double _hatPulse = 0.0;
  double _energy = 0.0;

  // ── Reloj y golpes ─────────────────────────────────────────────────────────
  double _internalTime = 0.0;
  int _lastStep = -1;
  double _kickT = -100.0, _kickVel = 0.0;
  double _snareT = -100.0, _snareVel = 0.0;
  double _hatT = -100.0, _hatVel = 0.0;
  double _lastAudioTime = -1.0;
  int _lastReportedPosMs = -1;
  int _audioBeatIndex = 0;
  AudioBeatProfile? _activeAudioProfile;

  // ── Animación de color / giro ──────────────────────────────────────────────
  double _colorPhase = 0.0; // 0..1 para desplazar el tono en el painter
  double _rotation = 0.0; // foco giratorio del modo radial
  Color _accent = const Color(0xFFFF4B72);
  bool _isIdleSettled = true;

  // ── Getters públicos ───────────────────────────────────────────────────────
  RhythmVisualizerStyle get style => _style;
  bool get isIdleSettled => _isIdleSettled;
  List<double> get symmetricBars => _bars.symmetricBars;
  List<double> get symmetricPeaks => _bars.symmetricPeaks;
  List<double> get radialBars => _bars.radialBars;
  List<ShockwaveRipple> get shockwaves => _shockwaves;
  double get bassPulse => _bassPulse;
  double get snarePulse => _snarePulse;
  double get hatPulse => _hatPulse;
  double get energy => _energy;
  double get colorPhase => _colorPhase;
  double get rotation => _rotation;
  double get time => _internalTime;
  double get _stepLen => 15.0 / bpm;

  void setStyle(RhythmVisualizerStyle newStyle) {
    if (_style == newStyle) return;
    _style = newStyle;
    notifyListeners();
  }

  void reset() {
    _internalTime = 0.0;
    _lastStep = -1;
    _kickT = _snareT = _hatT = -100.0;
    _lastAudioTime = -1.0;
    _lastReportedPosMs = -1;
    _audioBeatIndex = 0;
    _activeAudioProfile = null;
    _bassPulse = _snarePulse = _hatPulse = _energy = 0.0;
    _shockwaves.clear();
    _bars.reset();
    notifyListeners();
  }

  void updateFrame(
    bool isPlaying,
    double dt, {
    int? playbackPositionMs,
    Color? accentColor,
    AudioBeatProfile? audioProfile,
  }) {
    final double d = math.min(math.max(dt, 0.0), 0.05);
    if (d <= 0.0) return;
    if (accentColor != null) _accent = accentColor;

    if (!isPlaying) {
      _lastReportedPosMs = -1;
      _updateIdle(d);
      return;
    }
    _isIdleSettled = false;

    bool hasRealSpectrum = false;
    if (audioProfile != null && playbackPositionMs != null) {
      if (!identical(_activeAudioProfile, audioProfile)) {
        _activeAudioProfile = audioProfile;
        _audioBeatIndex = 0;
        _lastAudioTime = -1.0;
        _lastReportedPosMs = -1;
      }
      _advanceAudioClock(d, playbackPositionMs);
      final double t = _internalTime;
      _processAudioBeats(audioProfile, t);
      _updateAudioEnvelopes(audioProfile, d, t);
      if (audioProfile.hasSpectrum && audioProfile.numBands == _half) {
        hasRealSpectrum = audioProfile.sampleBandsAt(t, _bars.bandBuf);
      }
    } else {
      _advanceClock(d, playbackPositionMs);
      _processSteps();
      _updateEnvelopes(d);
    }

    if (hasRealSpectrum) {
      _bars.updateSymmetricFromSpectrum(
        d,
        internalTime: _internalTime,
        kickT: _kickT,
        kickVel: _kickVel,
      );
      _bars.updateRadialFromSpectrum(d, _bassPulse);
    } else {
      _bars.updateSymmetric(
        d,
        internalTime: _internalTime,
        stepLen: _stepLen,
        energy: _energy,
        kickT: _kickT,
        kickVel: _kickVel,
        snareT: _snareT,
        snareVel: _snareVel,
        hatT: _hatT,
        hatVel: _hatVel,
      );
      _bars.updateRadial(
        d,
        internalTime: _internalTime,
        rotation: _rotation,
        energy: _energy,
        kickT: _kickT,
        kickVel: _kickVel,
        snareT: _snareT,
        snareVel: _snareVel,
        hatT: _hatT,
        hatVel: _hatVel,
      );
    }
    _shockwaves.removeWhere((w) => !w.update(d));

    _colorPhase = (_colorPhase + d * (0.018 + _bassPulse * 0.05)) % 1.0;
    _rotation = (_rotation + d * (0.25 + _energy * 0.85)) % (2 * math.pi);

    notifyListeners();
  }

  /// Reloj continuo con enganche de fase (PLL):
  /// avanza cada frame con `dt` a 60–240 Hz sin congelarse entre actualizaciones
  /// de `PlayerService.position` (10 Hz), corrigiendo suavemente la deriva.
  void _advanceAudioClock(double d, int playbackPositionMs) {
    _internalTime += d;
    if (playbackPositionMs < 0) return;

    if (playbackPositionMs != _lastReportedPosMs) {
      _lastReportedPosMs = playbackPositionMs;
      // Posición compensada por la latencia de salida de audio (ver rhythm_clock).
      final double trackSec = compensatedTrackSeconds(playbackPositionMs);
      final double drift = trackSec - _internalTime;
      if (_lastAudioTime < 0.0 || drift.abs() > 0.28) {
        // Cambio de canción, inicio o seek manual: enganche inmediato.
        _internalTime = trackSec;
        _kickT = _snareT = _hatT = -100.0;
        _kickVel = _snareVel = _hatVel = 0.0;
        _audioBeatIndex = 0;
        _lastAudioTime = math.max(0.0, trackSec - 0.02);
      } else {
        // Corrección suave de fase sin saltos visibles.
        _internalTime += drift * 0.35;
      }
    }
  }

  void _processAudioBeats(AudioBeatProfile profile, double trackSec) {
    final from = _lastAudioTime < 0.0 ? trackSec - 0.06 : _lastAudioTime;
    while (_audioBeatIndex < profile.beats.length &&
        profile.beats[_audioBeatIndex].time <= from) {
      _audioBeatIndex++;
    }
    while (_audioBeatIndex < profile.beats.length &&
        profile.beats[_audioBeatIndex].time <= trackSec) {
      final event = profile.beats[_audioBeatIndex++];
      _kickT = event.time;
      _kickVel = event.strength;
      _snareT = event.time;
      _snareVel = event.strength * 0.72;
      _hatT = event.time;
      _hatVel = event.strength * 0.45;
      if (event.strength >= 0.70 && _shockwaves.length < 5) {
        _shockwaves.add(
          ShockwaveRipple(
            radius: 80.0,
            maxRadius: 360.0,
            opacity: 0.85 * event.strength,
            color: _accent,
          ),
        );
      }
    }
    _lastAudioTime = trackSec;
  }

  void _updateAudioEnvelopes(AudioBeatProfile profile, double d, double time) {
    final k = RhythmPhysics.env(time, _kickT, _kickVel, 6.5, 0.0);
    final s = RhythmPhysics.env(time, _snareT, _snareVel, 8.5, 0.0);
    final h = RhythmPhysics.env(time, _hatT, _hatVel, 18.0, 0.0);
    final low = profile.lowEnergyAt(time);
    final mid = profile.midEnergyAt(time);
    final high = profile.highEnergyAt(time);
    final global = profile.energyAt(time);

    _bassPulse = RhythmPhysics.follow(
      _bassPulse,
      math.max(k, low),
      d,
      48.0,
      9.5,
    );
    _snarePulse = RhythmPhysics.follow(
      _snarePulse,
      math.max(s * 0.85, mid),
      d,
      44.0,
      10.5,
    );
    _hatPulse = RhythmPhysics.follow(
      _hatPulse,
      math.max(h * 0.7, high),
      d,
      54.0,
      15.0,
    );
    final target = math.max(global, math.max(low * 0.9, k * 0.85));
    _energy = RhythmPhysics.follow(_energy, target, d, 14.0, 3.2);
  }

  void _advanceClock(double d, int? posMs) {
    _internalTime += d;
    if (posMs != null && posMs >= 0) {
      final double trackSec = posMs / 1000.0;
      final double drift = trackSec - _internalTime;
      if (drift.abs() > 0.6) {
        _internalTime = trackSec;
        _lastStep = (_internalTime / _stepLen).floor();
        _kickT = _snareT = _hatT = -100.0;
      } else {
        _internalTime += drift * (1.0 - math.exp(-2.5 * d));
      }
    }
  }

  void _processSteps() {
    final int step = (_internalTime / _stepLen).floor();
    if (step == _lastStep) return;
    if (step < _lastStep) {
      _lastStep = step;
      return;
    }
    _lastStep = step;
    _triggerStep(step);
  }

  void _triggerStep(int step) {
    final (kick, snare, hat) = RhythmSequencer.triggerStep(step);

    if (kick > 0.0) {
      _kickT = _internalTime;
      _kickVel = kick;
      if (kick >= 0.9 && _shockwaves.length < 5) {
        _shockwaves.add(
          ShockwaveRipple(
            radius: 80.0,
            maxRadius: 360.0,
            opacity: 0.85 * kick,
            color: _accent,
          ),
        );
      }
    }
    if (snare > 0.0) {
      _snareT = _internalTime;
      _snareVel = snare;
    }
    if (hat > 0.0) {
      _hatT = _internalTime;
      _hatVel = hat;
    }
  }

  void _updateEnvelopes(double d) {
    final double k = RhythmPhysics.env(
      _internalTime,
      _kickT,
      _kickVel,
      6.0,
      0.0,
    );
    final double s = RhythmPhysics.env(
      _internalTime,
      _snareT,
      _snareVel,
      7.5,
      0.0,
    );
    final double h = RhythmPhysics.env(
      _internalTime,
      _hatT,
      _hatVel,
      16.0,
      0.0,
    );

    _bassPulse = RhythmPhysics.follow(_bassPulse, k, d, 45.0, 8.0);
    _snarePulse = RhythmPhysics.follow(_snarePulse, s, d, 40.0, 9.0);
    _hatPulse = RhythmPhysics.follow(_hatPulse, h, d, 50.0, 14.0);

    final double eTarget = math.min(1.0, 0.30 + 0.70 * math.max(k, s * 0.85));
    _energy = RhythmPhysics.follow(_energy, eTarget, d, 10.0, 2.2);
  }

  void _updateIdle(double d) {
    final double decay = 1.0 - math.exp(-5.0 * d);
    _bassPulse += (0.0 - _bassPulse) * decay;
    _snarePulse += (0.0 - _snarePulse) * decay;
    _hatPulse += (0.0 - _hatPulse) * decay;
    _energy += (0.0 - _energy) * decay;

    double moved = _bars.updateIdle(d);
    _shockwaves.removeWhere((w) => !w.update(d));

    if (moved < 0.0004 &&
        _shockwaves.isEmpty &&
        _bassPulse < 0.002 &&
        _energy < 0.002) {
      _isIdleSettled = true;
      return;
    }
    notifyListeners();
  }
}
