// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import 'api/api_http_remote.dart';
import 'api/model_wait.dart';
import 'api/native_cache_dirs.dart';
import 'api/python_ai_engine.dart';
import 'server_token_client.dart';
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
  final http.Client _client = ServerTokenClient();
  late final ApiHttpRemote _http = ApiHttpRemote(_client, () => _baseUrl);
  TitofyNativeBridge? _native;
  final PythonAiEngine _py = PythonAiEngine(); // motor de IA opcional (híbrido)
  PythonAiEngine get python => _py;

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
    unawaited(_py.start().then((_) => notifyListeners()));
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
    final dirs = await collectNativeCacheDirs();
    try {
      _native!.initSync(dirs);
    } catch (e) {
      debugPrint('[ApiService] titofy_init falló; se usa la caché por defecto del motor: $e');
    }
  }

  void updateBaseUrl(String newUrl) {
    _baseUrl = newUrl;
    checkHealth();
  }

  void _setError(String message) {
    _lastErrorMessage = message;
    notifyListeners();
  }

  // ── /health ───────────────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> checkHealth() async {
    if (_native != null) {
      try {
        final data = await TitofyNativeBridge.healthAsync(); // fuera del hilo de UI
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
      final data = await _http.health();
      if (data != null) {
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

    if (const {'ai_only', 'hybrid', 'online_align'}.contains(mode)) {
      final r = await _py.tryResolve(payload);
      if (r.handled) return r.data;
    }
    if (_native != null) {
      try {
        return await TitofyNativeBridge.resolveLyricsAsync(payload);
      } catch (e) {
        // "Sin letra" no es un fallo: devolver null permite a los llamadores
        // continuar con el fallback (p. ej. Whisper local en el diálogo híbrido).
        if (e.toString().contains('No se encontraron letras')) return null;
        debugPrint('[ApiService/Rust] Error en resolveLyrics: $e');
        rethrow;
      }
    }
    return _http.resolveLyrics(payload);
  }

  // ── /youtube/playlist ─────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> extractYouTubePlaylist(String url) async {
    if (_native != null) {
      return TitofyNativeBridge.youtubePlaylistAsync(url.trim());
    }
    return _http.extractYouTubePlaylist(url);
  }

  // ── /youtube/search ───────────────────────────────────────────────────────
  @override
  Future<List<Map<String, dynamic>>> searchYouTube(String query, {int limit = 8}) async {
    final q = query.trim();
    if (q.isEmpty) return const [];
    final data = _native != null
        ? await TitofyNativeBridge.youtubeSearchAsync(q, limit)
        : await _http.searchYouTube(q, limit);
    final raw = data?['tracks'];
    if (raw is! List) return const [];
    return raw.map((e) => Map<String, dynamic>.from(e as Map)).toList();
  }

  // ── /youtube/stream ───────────────────────────────────────────────────────
  @override
  Future<String?> getYouTubeStreamUrl(String videoId) async {
    final cleanId = videoId.replaceFirst('youtube:', '').trim();
    if (_native != null) {
      final data = await TitofyNativeBridge.youtubeStreamAsync(cleanId);
      return data['stream_url'] as String?;
    }
    return _http.getYouTubeStreamUrl(cleanId);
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
    return _http.downloadYouTubeTrack(payload);
  }

  // ── /transcribe ───────────────────────────────────────────────────────────
  @override
  Future<String?> transcribe({
    required String audioPath,
    String model = 'small',
    String language = 'es',
    String? outputPath,
    bool wordMode = false,
  }) async {
    final payload = {
      'audio_path': audioPath,
      'model': model,
      'language': language,
      'output_path': outputPath,
      'word_mode': wordMode,
    };
    final pyId = await _py.tryStartTask('/transcribe', payload, 'transcribe');
    if (pyId != null) return pyId;
    if (_native != null) {
      try {
        final data = _native!.startTranscribeSync(payload);
        return data['task_id'] as String?;
      } catch (e) {
        _setError(e.toString());
        return null;
      }
    }
    return _http.startTask('/transcribe', payload, 'transcribe');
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
    final pyId = await _py.tryStartTask('/align', payload, 'align');
    if (pyId != null) return pyId;
    if (_native != null) {
      try {
        final data = _native!.startAlignSync(payload);
        return data['task_id'] as String?;
      } catch (e) {
        _setError(e.toString());
        return null;
      }
    }
    return _http.startTask('/align', payload, 'align');
  }

  // ── /status/{id} ──────────────────────────────────────────────────────────
  @override
  Future<Map<String, dynamic>?> status(String taskId) async {
    if (_py.owns(taskId)) return _py.remote.status(taskId);
    if (_native != null) {
      try {
        return _native!.taskStatusSync(taskId);
      } catch (_) {
        return null;
      }
    }
    return _http.status(taskId);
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
    return _http.postprocess(payload);
  }

  // ── /models ───────────────────────────────────────────────────────────────
  @override
  Future<List<Map<String, dynamic>>> getModels() async {
    if (_py.isReady) return _py.remote.getModels();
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
    return _http.getModels();
  }

  // ── /models/preload ───────────────────────────────────────────────────────
  @override
  Future<bool> preloadModel(String model) async {
    if (_py.isReady) return _py.remote.preloadModel(model, _setError);
    if (_native != null) {
      try {
        final init = _native!.preloadModelSync(model);
        if (init['status'] == 'ready') {
          await checkHealth();
          return true;
        }
        // Sin tope total: espera mientras la descarga avance (modelos grandes, redes lentas).
        final ready = await waitForModelReady(
          fetchStatus: () async {
            try {
              return _native!.modelStatusSync(model);
            } catch (_) {
              return null;
            }
          },
          onError: _setError,
        );
        if (ready) await checkHealth();
        return ready;
      } catch (e) {
        _setError(e.toString());
        return false;
      }
    }
    return _http.preloadModel(model, _setError);
  }

  @override
  void dispose() {
    _healthTimer?.cancel();
    _py.stop();
    _client.close();
    super.dispose();
  }
}
