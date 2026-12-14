// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';
import 'native_library_loader.dart';

typedef _FnVoidToStrNative = Pointer<Utf8> Function();
typedef _FnVoidToStrDart = Pointer<Utf8> Function();

typedef _FnStrToStrNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _FnStrToStrDart = Pointer<Utf8> Function(Pointer<Utf8>);

typedef _FnMetaNative = Pointer<Utf8> Function(Pointer<Utf8>, Bool);
typedef _FnMetaDart = Pointer<Utf8> Function(Pointer<Utf8>, bool);

typedef _FnFreeNative = Void Function(Pointer<Utf8>);
typedef _FnFreeDart = void Function(Pointer<Utf8>);

/// Puente nativo `dart:ffi` hacia `titofy-ffi` (Rust + Whisper Vulkan/Metal + lofty + symphonia).
///
/// Funciona de forma idéntica en Linux (`.so`), Windows (`.dll`) y macOS (`.dylib`)
/// sin abrir puertos HTTP, sin procesos externos y sin dependencias de Python.
class TitofyNativeBridge {
  static TitofyNativeBridge? _instance;
  // Un fallo de carga se recuerda para no reintentar (y registrar) en cada consulta.
  static bool _loadFailed = false;

  final DynamicLibrary _lib;
  late final _FnFreeDart _freeString;
  late final _FnStrToStrDart _init;
  late final _FnVoidToStrDart _health;
  late final _FnVoidToStrDart _listModels;
  late final _FnStrToStrDart _preloadModel;
  late final _FnStrToStrDart _modelStatus;
  late final _FnStrToStrDart _resolveLyrics;
  late final _FnStrToStrDart _startTranscribe;
  late final _FnStrToStrDart _startAlign;
  late final _FnStrToStrDart _taskStatus;
  late final _FnStrToStrDart _postprocess;
  late final _FnStrToStrDart _youtubePlaylist;
  late final _FnStrToStrDart _youtubeStream;
  late final _FnStrToStrDart _youtubeSearch;
  late final _FnStrToStrDart _youtubeDownload;
  late final _FnMetaDart _readMetadata;
  late final _FnStrToStrDart _analyzeBeats;

  TitofyNativeBridge._(this._lib) {
    _freeString = _lib.lookupFunction<_FnFreeNative, _FnFreeDart>('titofy_free_string');
    _init = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_init');
    _health = _lib.lookupFunction<_FnVoidToStrNative, _FnVoidToStrDart>('titofy_health');
    _listModels = _lib.lookupFunction<_FnVoidToStrNative, _FnVoidToStrDart>('titofy_list_models');
    _preloadModel = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_preload_model');
    _modelStatus = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_model_status');
    _resolveLyrics = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_resolve_lyrics');
    _startTranscribe = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_start_transcribe');
    _startAlign = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_start_align');
    _taskStatus = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_task_status');
    _postprocess = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_postprocess');
    _youtubePlaylist = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_youtube_playlist');
    _youtubeStream = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_youtube_stream');
    _youtubeSearch = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_youtube_search');
    _youtubeDownload = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_youtube_download');
    _readMetadata = _lib.lookupFunction<_FnMetaNative, _FnMetaDart>('titofy_read_metadata');
    _analyzeBeats = _lib.lookupFunction<_FnStrToStrNative, _FnStrToStrDart>('titofy_analyze_beats');
  }

  /// Devuelve `true` si la librería nativa de Rust está disponible en el proceso actual.
  static bool get isAvailable => tryInstance() != null;

  /// Intenta abrir/reutilizar la librería nativa `titofy_ffi` sin lanzar excepción.
  static TitofyNativeBridge? tryInstance() {
    if (_instance != null) return _instance;
    if (_loadFailed) return null;
    try {
      final lib = _openNativeLibrary();
      _instance = TitofyNativeBridge._(lib);
      return _instance;
    } catch (e) {
      _loadFailed = true;
      debugPrint('[TitofyNativeBridge] Librería nativa no cargada: $e');
      return null;
    }
  }

  static DynamicLibrary _openNativeLibrary() {
    final os = Platform.operatingSystem;
    final candidates = NativeLibraryLoader.candidatePaths(
      exeDir: File(Platform.resolvedExecutable).parent.path,
      cwd: Directory.current.path,
      env: Platform.environment,
      os: os,
    );
    return NativeLibraryLoader.openFirst<DynamicLibrary>(
      candidates,
      NativeLibraryLoader.fileNameFor(os),
      DynamicLibrary.open,
    );
  }

  dynamic _decodeAndFree(Pointer<Utf8> outPtr) {
    try {
      final raw = outPtr.toDartString();
      final decoded = jsonDecode(raw) as Map<String, dynamic>;
      if (decoded['ok'] == true) {
        return decoded['data'];
      }
      throw Exception(decoded['error']?.toString() ?? 'Error desconocido en motor Rust');
    } finally {
      _freeString(outPtr);
    }
  }

  dynamic _callVoid(_FnVoidToStrDart fn) => _decodeAndFree(fn());

  dynamic _callStr(_FnStrToStrDart fn, String arg) {
    final ptr = arg.toNativeUtf8();
    try {
      return _decodeAndFree(fn(ptr));
    } finally {
      calloc.free(ptr);
    }
  }

  // ── Llamadas rápidas (no bloqueantes) ─────────────────────────────────────

  Map<String, dynamic> initSync(List<String> cacheDirs) =>
      Map<String, dynamic>.from(_callStr(_init, jsonEncode(cacheDirs)) as Map);

  /// Versión síncrona: enumera GPUs en el hilo que la llama. Desde la UI usar [healthAsync].
  Map<String, dynamic> healthSync() =>
      Map<String, dynamic>.from(_callVoid(_health) as Map);

  Map<String, dynamic> listModelsSync() =>
      Map<String, dynamic>.from(_callVoid(_listModels) as Map);

  Map<String, dynamic> preloadModelSync(String modelId) =>
      Map<String, dynamic>.from(_callStr(_preloadModel, modelId) as Map);

  Map<String, dynamic> modelStatusSync(String modelId) =>
      Map<String, dynamic>.from(_callStr(_modelStatus, modelId) as Map);

  Map<String, dynamic> startTranscribeSync(Map<String, dynamic> payload) =>
      Map<String, dynamic>.from(_callStr(_startTranscribe, jsonEncode(payload)) as Map);

  Map<String, dynamic> startAlignSync(Map<String, dynamic> payload) =>
      Map<String, dynamic>.from(_callStr(_startAlign, jsonEncode(payload)) as Map);

  Map<String, dynamic> taskStatusSync(String taskId) =>
      Map<String, dynamic>.from(_callStr(_taskStatus, taskId) as Map);

  /// Versión síncrona: serializa la carátula en base64 en el hilo que la llama.
  /// Desde la UI usar [readMetadataAsync].
  Map<String, dynamic> readMetadataSync(String audioPath, {bool includePicture = true}) {
    final ptr = audioPath.toNativeUtf8();
    try {
      return Map<String, dynamic>.from(
        _decodeAndFree(_readMetadata(ptr, includePicture)) as Map,
      );
    } finally {
      calloc.free(ptr);
    }
  }

  Map<String, dynamic> analyzeBeatsSync(String audioPath) =>
      Map<String, dynamic>.from(_callStr(_analyzeBeats, audioPath) as Map);

  Map<String, dynamic> postprocessSync(Map<String, dynamic> payload) =>
      Map<String, dynamic>.from(_callStr(_postprocess, jsonEncode(payload)) as Map);

  // ── Llamadas pesadas / de red ejecutadas en Isolate para mantener 144 FPS ──

  static Future<Map<String, dynamic>> resolveLyricsAsync(Map<String, dynamic> payload) {
    final jsonBody = jsonEncode(payload);
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return Map<String, dynamic>.from(
        bridge._callStr(bridge._resolveLyrics, jsonBody) as Map,
      );
    });
  }

  static Future<Map<String, dynamic>> youtubePlaylistAsync(String url) {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return Map<String, dynamic>.from(
        bridge._callStr(bridge._youtubePlaylist, url) as Map,
      );
    });
  }

  static Future<Map<String, dynamic>> youtubeSearchAsync(String query, int limit) {
    final jsonBody = jsonEncode({'query': query, 'limit': limit});
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return Map<String, dynamic>.from(
        bridge._callStr(bridge._youtubeSearch, jsonBody) as Map,
      );
    });
  }

  static Future<Map<String, dynamic>> youtubeStreamAsync(String videoId) {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return Map<String, dynamic>.from(
        bridge._callStr(bridge._youtubeStream, videoId) as Map,
      );
    });
  }

  static Future<Map<String, dynamic>> youtubeDownloadAsync(Map<String, dynamic> payload) {
    final jsonBody = jsonEncode(payload);
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return Map<String, dynamic>.from(
        bridge._callStr(bridge._youtubeDownload, jsonBody) as Map,
      );
    });
  }

  /// Salud del motor (enumera GPUs) fuera del hilo de UI.
  static Future<Map<String, dynamic>> healthAsync() {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return bridge.healthSync();
    });
  }

  /// Lectura de metadatos (y carátula en base64) fuera del hilo de UI.
  static Future<Map<String, dynamic>> readMetadataAsync(String audioPath, {bool includePicture = true}) {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return bridge.readMetadataSync(audioPath, includePicture: includePicture);
    });
  }

  static Future<Map<String, dynamic>> analyzeBeatsAsync(String audioPath) {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return bridge.analyzeBeatsSync(audioPath);
    });
  }

  static Future<Map<String, dynamic>> postprocessAsync(Map<String, dynamic> payload) {
    return Isolate.run(() {
      final bridge = TitofyNativeBridge.tryInstance();
      if (bridge == null) throw Exception('Motor nativo Rust no disponible');
      return bridge.postprocessSync(payload);
    });
  }
}
