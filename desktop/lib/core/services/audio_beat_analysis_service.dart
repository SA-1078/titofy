import 'dart:convert';
import 'dart:io';
import 'dart:isolate';
import 'dart:math' as math;
import 'dart:typed_data';
import 'package:flutter/foundation.dart' show visibleForTesting;

import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'titofy_native_bridge.dart';

/// Evento percusivo detectado durante el análisis previo de una pista.
class AudioBeatEvent {
  final double time;
  final double strength;

  const AudioBeatEvent({required this.time, required this.strength});

  Map<String, dynamic> toJson() => {'t': time, 's': strength};

  factory AudioBeatEvent.fromJson(Map<String, dynamic> json) => AudioBeatEvent(
    time: (json['t'] as num).toDouble(),
    strength: (json['s'] as num).toDouble(),
  );
}

/// Perfil temporal y espectral compacto usado por los visualizadores GPU.
/// Incluye energía global, sub-bandas y matriz STFT logarítmica de 32 bandas
/// (cuantizada en `Uint8List` para cero copias por frame).
class AudioBeatProfile {
  final double frameDuration;
  final List<double> energy;
  final List<double> lowEnergy;
  final List<double> midEnergy;
  final List<double> highEnergy;
  final List<AudioBeatEvent> beats;
  final int numBands;
  final Uint8List? bandsFlat;

  const AudioBeatProfile({
    required this.frameDuration,
    required this.energy,
    required this.lowEnergy,
    this.midEnergy = const [],
    this.highEnergy = const [],
    required this.beats,
    this.numBands = 0,
    this.bandsFlat,
  });

  double get duration => energy.length * frameDuration;

  int get spectrumFrameCount =>
      numBands > 0 && bandsFlat != null ? bandsFlat!.length ~/ numBands : 0;

  bool get hasSpectrum => numBands > 0 && spectrumFrameCount > 0;

  double _sample(List<double> values, double time) {
    if (values.isEmpty) return 0.0;
    final position = (time / frameDuration).clamp(0.0, values.length - 1.0);
    final index = position.floor();
    final next = (index + 1).clamp(0, values.length - 1);
    final fraction = position - index;
    return values[index] + (values[next] - values[index]) * fraction;
  }

  double energyAt(double time) => _sample(energy, time);
  double lowEnergyAt(double time) => _sample(lowEnergy, time);
  double midEnergyAt(double time) =>
      midEnergy.isNotEmpty ? _sample(midEnergy, time) : energyAt(time) * 0.75;
  double highEnergyAt(double time) =>
      highEnergy.isNotEmpty ? _sample(highEnergy, time) : energyAt(time) * 0.45;

  /// Escribe las `numBands` bandas espectrales interpoladas linealmente en [out]
  /// (valores en `0.0..1.0`) sin asignar memoria en el hilo UI.
  bool sampleBandsAt(double time, List<double> out) {
    final flat = bandsFlat;
    final bands = numBands;
    if (flat == null || bands <= 0 || out.length < bands) return false;
    final frameCount = flat.length ~/ bands;
    if (frameCount <= 0) return false;

    final position = (time / frameDuration).clamp(0.0, frameCount - 1.0);
    final index = position.floor();
    final next = (index + 1) < frameCount ? index + 1 : frameCount - 1;
    final fraction = position - index;
    final inv = 1.0 - fraction;
    final base0 = index * bands;
    final base1 = next * bands;
    const scale = 1.0 / 255.0;

    for (var b = 0; b < bands; b++) {
      final v0 = flat[base0 + b];
      final v1 = flat[base1 + b];
      out[b] = (v0 * inv + v1 * fraction) * scale;
    }
    return true;
  }

  Iterable<AudioBeatEvent> eventsBetween(double from, double to) sync* {
    for (final event in beats) {
      if (event.time > from && event.time <= to) yield event;
    }
  }

  Map<String, dynamic> toJson() => {
    'frameDuration': frameDuration,
    'energy': energy,
    'lowEnergy': lowEnergy,
    'midEnergy': midEnergy,
    'highEnergy': highEnergy,
    'beats': beats.map((event) => event.toJson()).toList(),
    'numBands': numBands,
    'bandsB64': bandsFlat != null ? base64Encode(bandsFlat!) : '',
  };

  factory AudioBeatProfile.fromJson(Map<String, dynamic> json) {
    final numBands = (json['numBands'] as num?)?.toInt() ?? 0;
    final bandsB64 = json['bandsB64'] as String?;
    Uint8List? bandsFlat;
    if (numBands > 0 && bandsB64 != null && bandsB64.isNotEmpty) {
      try {
        bandsFlat = base64Decode(bandsB64);
      } catch (_) {
        bandsFlat = null;
      }
    }
    List<double> parseDoubles(dynamic raw) {
      if (raw is! List) return const [];
      return raw.map((v) => (v as num).toDouble()).toList();
    }

    return AudioBeatProfile(
      frameDuration: (json['frameDuration'] as num).toDouble(),
      energy: parseDoubles(json['energy']),
      lowEnergy: parseDoubles(json['lowEnergy']),
      midEnergy: parseDoubles(json['midEnergy']),
      highEnergy: parseDoubles(json['highEnergy']),
      beats: (json['beats'] as List? ?? const [])
          .map(
            (v) =>
                AudioBeatEvent.fromJson(Map<String, dynamic>.from(v as Map)),
          )
          .toList(),
      numBands: bandsFlat != null ? numBands : 0,
      bandsFlat: bandsFlat,
    );
  }
}

class AudioBeatAnalysisService {
  static const _sampleRate = 2000;
  static const _frameSamples = 40; // 20 ms

  Future<AudioBeatProfile?> analyze(String audioPath) async {
    final file = File(audioPath);
    if (!file.existsSync()) return null;

    // 1. Vía principal: motor nativo Rust (`symphonia` en memoria, sin proceso ffmpeg)
    if (TitofyNativeBridge.isAvailable) {
      try {
        final raw = await TitofyNativeBridge.analyzeBeatsAsync(audioPath);
        return AudioBeatProfile.fromJson(raw);
      } catch (_) {
        // Continuar al fallback ffmpeg solo si el formato no fuera soportado
      }
    }

    final stat = await file.stat();
    final cacheFile = await _cacheFile(audioPath, stat);
    try {
      if (await cacheFile.exists()) {
        return AudioBeatProfile.fromJson(
          jsonDecode(await cacheFile.readAsString()) as Map<String, dynamic>,
        );
      }
    } catch (_) {
      // Una caché corrupta se regenera sin afectar la reproducción.
    }

    final ffmpeg = await _resolveFfmpeg();
    if (ffmpeg == null) return null;

    try {
      final process = await Process.start(ffmpeg, [
        '-v',
        'error',
        '-i',
        audioPath,
        '-vn',
        '-ac',
        '1',
        '-ar',
        '$_sampleRate',
        '-f',
        'f32le',
        'pipe:1',
      ]);
      // stderr se vacía en paralelo: si ffmpeg escribe mucho y nadie lo lee,
      // el proceso se bloquea y stdout nunca termina.
      final stderrDone = process.stderr.drain<void>();
      final bytes = await process.stdout.fold<List<int>>(<int>[], (all, chunk) {
        all.addAll(chunk);
        return all;
      });
      await stderrDone;
      final exitCode = await process.exitCode;
      if (exitCode != 0 || bytes.isEmpty) return null;

      final profile = await Isolate.run(
        () => profileFromPcm(
          Uint8List.fromList(bytes),
          _sampleRate,
          _frameSamples,
        ),
      );
      await cacheFile.parent.create(recursive: true);
      await cacheFile.writeAsString(jsonEncode(profile.toJson()));
      return profile;
    } catch (_) {
      return null;
    }
  }

  Future<File> _cacheFile(String audioPath, FileStat stat) async {
    final root = await getApplicationSupportDirectory();
    final key = _stableHash(
      '$audioPath|${stat.size}|${stat.modified.millisecondsSinceEpoch}',
    );
    return File(p.join(root.path, 'audio_analysis', '$key.json'));
  }

  Future<String?> _resolveFfmpeg() async {
    final names = Platform.isWindows ? ['ffmpeg.exe', 'ffmpeg'] : ['ffmpeg'];
    final exeDir = File(Platform.resolvedExecutable).parent.path;
    final candidates = <String>[
      ...names.map((name) => p.join(exeDir, name)),
      ...names.map((name) => p.join(exeDir, 'bin', name)),
      ...names.map((name) => p.join(exeDir, 'backend', 'bin', name)),
      ...names.map(
        (name) => p.join(Directory.current.path, 'backend', 'bin', name),
      ),
      ...names.map((name) => p.join(Directory.current.path, 'bin', name)),
    ];
    for (final candidate in candidates) {
      if (File(candidate).existsSync()) return candidate;
    }

    final pathName = Platform.environment['FFMPEG_PATH'];
    if (pathName != null && File(pathName).existsSync()) return pathName;
    try {
      final probe = await Process.run(
        Platform.isWindows ? 'where' : 'which',
        names,
      );
      if (probe.exitCode == 0) {
        final resolved = probe.stdout
            .toString()
            .trim()
            .split(RegExp(r'\r?\n'))
            .first;
        if (resolved.isNotEmpty) return resolved;
      }
    } catch (_) {}
    return null;
  }

  static int _stableHash(String value) {
    var hash = 2166136261;
    for (final unit in value.codeUnits) {
      hash ^= unit;
      hash = (hash * 16777619) & 0x7fffffff;
    }
    return hash;
  }
}

/// Calcula el perfil de energía y beats a partir de PCM f32le mono.
@visibleForTesting
AudioBeatProfile profileFromPcm(
  Uint8List bytes,
  int sampleRate,
  int frameSamples,
) {
  final data = bytes.buffer.asFloat32List(
    bytes.offsetInBytes,
    bytes.lengthInBytes ~/ 4,
  );
  final frameDuration = frameSamples / sampleRate;
  final rawEnergy = <double>[];
  final rawLow = <double>[];

  for (
    var offset = 0;
    offset + frameSamples <= data.length;
    offset += frameSamples
  ) {
    var sum = 0.0;
    var lowSum = 0.0;
    for (var i = 0; i < frameSamples; i++) {
      final sample = data[offset + i].abs();
      sum += sample * sample;
      if (i > 0) {
        final diff = (data[offset + i] - data[offset + i - 1]).abs();
        lowSum += diff;
      }
    }
    final rms = math.sqrt(sum / frameSamples);
    // RMS + envolvente de transitorios: barato y suficiente para pulsos visuales.
    final transient = math.sqrt(lowSum / frameSamples);
    rawEnergy.add(rms);
    rawLow.add(rms * 0.72 + transient * 0.28);
  }

  final energy = _normalize(rawEnergy);
  final lowEnergy = _normalize(rawLow);
  final beats = <AudioBeatEvent>[];
  for (var i = 2; i < energy.length - 2; i++) {
    final local = energy[i];
    final average =
        (energy[i - 2] + energy[i - 1] + energy[i + 1] + energy[i + 2]) / 4.0;
    final flux = energy[i] - energy[i - 1];
    final previousBeat = beats.isEmpty ? -1.0 : beats.last.time;
    final time = i * frameDuration;
    if (local > 0.48 &&
        local > average * 1.16 &&
        flux > 0.025 &&
        time - previousBeat >= 0.18) {
      beats.add(AudioBeatEvent(time: time, strength: local.clamp(0.35, 1.0)));
    }
  }
  return AudioBeatProfile(
    frameDuration: frameDuration,
    energy: energy,
    lowEnergy: lowEnergy,
    beats: beats,
  );
}

List<double> _normalize(List<double> values) {
  if (values.isEmpty) return values;
  final sorted = [...values]..sort();
  final floor = sorted[(sorted.length * 0.08).floor()];
  final ceiling = sorted[(sorted.length * 0.96).floor()];
  final range = (ceiling - floor).abs() < 0.00001 ? 1.0 : ceiling - floor;
  return values
      .map((value) => ((value - floor) / range).clamp(0.0, 1.0))
      .toList();
}
