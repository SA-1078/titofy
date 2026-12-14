// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

import 'titofy_backend_client.dart';
import 'titofy_native_bridge.dart';

/// Servicio principal de conexión con el motor nativo Rust de Titofy (`titofy-ffi`).
///
/// Ejecuta Whisper (Vulkan/Metal/CPU), resolución híbrida de letras, metadatos `lofty`,
/// análisis acústico de beats y YouTube directamente en memoria sin Python ni puertos TCP.
/// Conserva soporte opcional hacia `titofy-server` HTTP si falta la librería dinámica local.
class ApiService extends ChangeNotifier implements TitofyBackendClient {
  static const String defaultUrl = 'http://127.0.0.1:8642';
  String _baseUrl = defaultUrl;
  final http.Client _client = http.Client();
  TitofyNativeBridge? _native;

  bool _isOnline = false;
  final bool _isStartingBackend = false;
  Map<String, dynamic>? _lastHealth;
  Timer? _healthTimer;
  String? _lastErrorMessage;

  @override
  bool get isOnline => _isOnline;
  bool get isStartingBackend => _isStartingBackend;
  bool get isNativeEngine => _native != null;
  Map<String, dynamic>? get lastHealth => _lastHealth;
  String get baseUrl => _baseUrl;
  @override
  String? get lastErrorMessage => _lastErrorMessage;

  ApiService({String? baseUrl}) {
    if (baseUrl != null) _baseUrl = baseUrl;
    _initBackend();
  }

  Future<void> _initBackend() async {
    _native = TitofyNativeBridge.tryInstance();
    if (_native != null) {
      await _configureNativeCacheDirs();
      await checkHealth();
      return;
    }

    await checkHealth();
    _healthTimer = Timer.periodic(const Duration(seconds: 5), (_) => checkHealth());
  }

  Future<void> _configureNativeCacheDirs() async {
    if (_native == null) return;
    final dirs = <String>[];
    try {
      final support = await getApplicationSupportDirectory();
      final appLrc = p.join(support.path, 'lrc');
      Directory(appLrc).createSync(recursive: true);
      dirs.add(appLrc);
    } catch (_) {}

    final sysLrc = p.join(Directory.systemTemp.path, 'titofy', 'lrc');
    try {
      Directory(sysLrc).createSync(recursive: true);
      dirs.add(sysLrc);
    } catch (_) {}

    for (final rel in ['cli/lrc', '../cli/lrc']) {
      final d = Directory(rel);
      if (d.existsSync()) {
        dirs.add(d.absolute.path);
      }
    }

    try {
      _native!.initSync(dirs);
    } catch (e) {
      debugPrint('[ApiService] Aviso inicializando directorios nativos: $e');
    }
  }

  void updateBaseUrl(String newUrl) {
    _baseUrl = newUrl;
    checkHealth();
  }

  // ── /health ───────────────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> checkHealth() async {
    if (_native != null) {
      try {
        final data = _native!.healthSync();
        _isOnline = data['status'] == 'ok';
        _lastHealth = data;
        _lastErrorMessage = null;
        notifyListeners();
        return data;
      } catch (e) {
        _isOnline = false;
        _lastErrorMessage = e.toString();
        notifyListeners();
        return null;
      }
    }

    try {
      final res = await _client
          .get(Uri.parse('$_baseUrl/health'))
          .timeout(const Duration(milliseconds: 2500));
      if (res.statusCode == 200) {
        final data = jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
        _isOnline = data['status'] == 'ok';
        _lastHealth = data;
        notifyListeners();
        return data;
      }
    } catch (_) {
      _isOnline = false;
      notifyListeners();
    }
    return null;
  }

  /// Refresca el estado del motor nativo Rust (o comprueba servidor HTTP remoto).
  Future<bool> restartBackend() async {
    _native ??= TitofyNativeBridge.tryInstance();
    if (_native != null) {
      await _configureNativeCacheDirs();
    }
    return (await checkHealth()) != null;
  }

  /// Garantiza que el motor nativo Rust esté disponible.
  Future<bool> ensureServerRunning() async {
    _native ??= TitofyNativeBridge.tryInstance();
    if (_native != null) {
      return (await checkHealth()) != null;
    }
    return (await checkHealth()) != null;
  }

  // ── /lyrics/resolve ───────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> resolveLyrics({
    String? artist,
    String? title,
    double? duration,
    String? audioPath,
    String mode = 'auto',
    String model = 'small',
    String language = 'auto',
    String? outputPath,
    bool force = false,
  }) async {
    final payload = {
      'artist': artist,
      'title': title,
      'duration': duration,
      'audio_path': audioPath,
      'mode': mode,
      'model': model,
      'language': language,
      'output_path': outputPath,
      'force': force,
    };

    if (_native != null) {
      try {
        return await TitofyNativeBridge.resolveLyricsAsync(payload);
      } catch (e) {
        debugPrint('[ApiService/Rust] Error en resolveLyrics: $e');
        rethrow;
      }
    }

    final res = await _client
        .post(
          Uri.parse('$_baseUrl/lyrics/resolve'),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode(payload),
        )
        .timeout(const Duration(minutes: 5));

    if (res.statusCode == 200) {
      return jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
    }
    throw Exception(_extractHttpError(res, 'Error resolviendo letras'));
  }

  // ── /youtube/playlist ─────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> extractYouTubePlaylist(String url) async {
    if (_native != null) {
      return TitofyNativeBridge.youtubePlaylistAsync(url.trim());
    }
    final res = await _client
        .post(
          Uri.parse('$_baseUrl/youtube/playlist'),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode({'url': url.trim()}),
        )
        .timeout(const Duration(seconds: 40));

    if (res.statusCode == 200) {
      return jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
    }
    throw Exception(_extractHttpError(res, 'Error al procesar el enlace de YouTube'));
  }

  // ── /youtube/stream ───────────────────────────────────────────────────────
  @override
  Future<String?> getYouTubeStreamUrl(String videoId) async {
    final cleanId = videoId.replaceFirst('youtube:', '').trim();
    if (_native != null) {
      final data = await TitofyNativeBridge.youtubeStreamAsync(cleanId);
      return data['stream_url'] as String?;
    }
    final res = await _client
        .post(
          Uri.parse('$_baseUrl/youtube/stream'),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode({'video_id': cleanId}),
        )
        .timeout(const Duration(seconds: 25));

    if (res.statusCode == 200) {
      final data = jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
      return data['stream_url'] as String?;
    }
    throw Exception(_extractHttpError(res, 'Error al obtener flujo de audio'));
  }

  // ── /youtube/download ─────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> downloadYouTubeTrack({
    required String videoId,
    String? title,
    String? artist,
    String? targetFolder,
  }) async {
    final cleanId = videoId.replaceFirst('youtube:', '').trim();
    final payload = {
      'video_id': cleanId,
      'title': title,
      'artist': artist,
      'target_folder': targetFolder,
    };
    if (_native != null) {
      return TitofyNativeBridge.youtubeDownloadAsync(payload);
    }
    final res = await _client
        .post(
          Uri.parse('$_baseUrl/youtube/download'),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode(payload),
        )
        .timeout(const Duration(minutes: 5));

    if (res.statusCode == 200) {
      return jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
    }
    throw Exception(_extractHttpError(res, 'Error al descargar audio'));
  }

  // ── /transcribe ───────────────────────────────────────────────────────────
  @override
  Future<String?> transcribe({
    required String audioPath,
    String model = 'small',
    String language = 'es',
    String? outputPath,
    bool wordMode = true,
  }) async {
    final payload = {
      'audio_path': audioPath,
      'model': model,
      'language': language,
      'output_path': outputPath,
      'word_mode': wordMode,
    };
    if (_native != null) {
      try {
        final data = _native!.startTranscribeSync(payload);
        return data['task_id'] as String?;
      } catch (e) {
        _lastErrorMessage = e.toString();
        notifyListeners();
        return null;
      }
    }

    try {
      final res = await _client
          .post(
            Uri.parse('$_baseUrl/transcribe'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode(payload),
          )
          .timeout(const Duration(seconds: 15));
      if (res.statusCode == 200) {
        final data = jsonDecode(utf8.decode(res.bodyBytes));
        return data['task_id'] as String?;
      }
    } catch (e) {
      debugPrint('[ApiService] Error en transcribe: $e');
    }
    return null;
  }

  // ── /align ────────────────────────────────────────────────────────────────
  @override
  Future<String?> align({
    required String audioPath,
    required String lyricsText,
    String model = 'base',
    String language = 'es',
    String? outputPath,
  }) async {
    final payload = {
      'audio_path': audioPath,
      'lyrics_text': lyricsText,
      'model': model,
      'language': language,
      'output_path': outputPath,
    };
    if (_native != null) {
      try {
        final data = _native!.startAlignSync(payload);
        return data['task_id'] as String?;
      } catch (e) {
        _lastErrorMessage = e.toString();
        notifyListeners();
        return null;
      }
    }

    try {
      final res = await _client
          .post(
            Uri.parse('$_baseUrl/align'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode(payload),
          )
          .timeout(const Duration(seconds: 15));
      if (res.statusCode == 200) {
        final data = jsonDecode(utf8.decode(res.bodyBytes));
        return data['task_id'] as String?;
      }
    } catch (e) {
      debugPrint('[ApiService] Error en align: $e');
    }
    return null;
  }

  // ── /status/{id} ──────────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> status(String taskId) async {
    if (_native != null) {
      try {
        return _native!.taskStatusSync(taskId);
      } catch (_) {
        return null;
      }
    }
    try {
      final res = await _client
          .get(Uri.parse('$_baseUrl/status/$taskId'))
          .timeout(const Duration(seconds: 5));
      if (res.statusCode == 200) {
        return jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
      }
    } catch (_) {}
    return null;
  }

  // ── /postprocess ──────────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> postprocess({
    required String lrcPath,
    int threshold = 85,
    String? outputPath,
  }) async {
    final payload = {
      'lrc_path': lrcPath,
      'threshold': threshold,
      'output_path': outputPath,
    };
    if (_native != null) {
      try {
        return await TitofyNativeBridge.postprocessAsync(payload);
      } catch (_) {
        return null;
      }
    }
    try {
      final res = await _client
          .post(
            Uri.parse('$_baseUrl/postprocess'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode(payload),
          )
          .timeout(const Duration(seconds: 10));
      if (res.statusCode == 200) {
        return jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
      }
    } catch (_) {}
    return null;
  }

  // ── /models ───────────────────────────────────────────────────────────────
  @override
  Future<List<Map<String, dynamic>>> getModels() async {
    if (_native != null) {
      try {
        final data = _native!.listModelsSync();
        final list = data['models'] as List<dynamic>?;
        if (list != null) {
          return list.map((e) => Map<String, dynamic>.from(e as Map)).toList();
        }
      } catch (_) {}
      return [];
    }
    try {
      final res = await _client
          .get(Uri.parse('$_baseUrl/models'))
          .timeout(const Duration(seconds: 4));
      if (res.statusCode == 200) {
        final data = jsonDecode(utf8.decode(res.bodyBytes));
        final list = data['models'] as List<dynamic>?;
        if (list != null) {
          return list.map((e) => Map<String, dynamic>.from(e as Map)).toList();
        }
      }
    } catch (_) {}
    return [];
  }

  // ── /models/preload ───────────────────────────────────────────────────────
  @override
  Future<bool> preloadModel(String model) async {
    if (_native != null) {
      try {
        final init = _native!.preloadModelSync(model);
        if (init['status'] == 'ready') {
          await checkHealth();
          return true;
        }
        for (int i = 0; i < 600; i++) {
          await Future.delayed(const Duration(milliseconds: 750));
          final st = _native!.modelStatusSync(model);
          if (st['status'] == 'ready') {
            await checkHealth();
            return true;
          }
          if (st['status'] == 'error') {
            _lastErrorMessage = st['error']?.toString() ?? 'Error al descargar el modelo';
            notifyListeners();
            return false;
          }
        }
        return false;
      } catch (e) {
        _lastErrorMessage = e.toString();
        notifyListeners();
        return false;
      }
    }

    try {
      final res = await _client
          .post(
            Uri.parse('$_baseUrl/models/preload'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode({'model': model}),
          )
          .timeout(const Duration(seconds: 15));
      if (res.statusCode != 200) return false;
      final body = jsonDecode(utf8.decode(res.bodyBytes));
      if (body['status'] == 'ready') return true;

      for (int i = 0; i < 300; i++) {
        await Future.delayed(const Duration(seconds: 3));
        try {
          final statusRes = await _client
              .get(Uri.parse('$_baseUrl/models/status/$model'))
              .timeout(const Duration(seconds: 5));
          if (statusRes.statusCode == 200) {
            final st = jsonDecode(utf8.decode(statusRes.bodyBytes));
            if (st['status'] == 'ready') return true;
            if (st['status'] == 'error') {
              _lastErrorMessage = st['error']?.toString() ?? 'Error al descargar el modelo';
              notifyListeners();
              return false;
            }
          }
        } catch (_) {}
      }
      return false;
    } catch (e) {
      _lastErrorMessage = e.toString();
      notifyListeners();
      return false;
    }
  }

  String _extractHttpError(http.Response res, String fallback) {
    try {
      final decoded = jsonDecode(utf8.decode(res.bodyBytes));
      if (decoded is Map && decoded['detail'] != null) {
        return decoded['detail'].toString();
      }
    } catch (_) {}
    return '$fallback (${res.statusCode})';
  }

  @override
  void dispose() {
    _healthTimer?.cancel();
    _client.close();
    super.dispose();
  }
}
