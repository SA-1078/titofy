// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../server_token_client.dart';
import 'api_http_remote.dart';

/// Motor de IA opcional en Python (faster-whisper, el `backend/` de 2.4.1).
///
/// Modo híbrido: si existe `backend/.venv`, se lanza `api_server.py` en segundo plano y
/// [ApiService] le delega transcripción, alineación y letras con IA; el resto sigue en
/// Rust. Si no hay entorno Python o el servidor no responde, todo cae al motor Rust.
class PythonAiEngine {
  static const _port = 8642;
  final String baseUrl = 'http://127.0.0.1:$_port';
  late final http.Client _client = ServerTokenClient();
  late final ApiHttpRemote remote = ApiHttpRemote(_client, () => baseUrl);
  Process? _process;
  bool _ready = false;
  final Set<String> _taskIds = {};

  bool get isReady => _ready;

  /// `true` si la tarea la lanzó este motor (para consultar su estado aquí).
  bool owns(String taskId) => _taskIds.contains(taskId);

  /// Carpeta `backend/` con `api_server.py`: `TITOFY_BACKEND_DIR`, o subiendo desde el
  /// ejecutable y el directorio actual.
  static Directory? findBackendDir() {
    final env = Platform.environment['TITOFY_BACKEND_DIR'];
    final starts = <String>[
      if (env != null && env.isNotEmpty) env,
      File(Platform.resolvedExecutable).parent.path,
      Directory.current.path,
    ];
    for (final start in starts) {
      var dir = Directory(start);
      for (var i = 0; i < 9; i++) {
        for (final cand in [dir, Directory('${dir.path}${Platform.pathSeparator}backend')]) {
          if (File('${cand.path}${Platform.pathSeparator}api_server.py').existsSync()) return cand;
        }
        final parent = dir.parent;
        if (parent.path == dir.path) break;
        dir = parent;
      }
    }
    return null;
  }

  /// Intérprete de Python: `TITOFY_PYTHON`, el embebido del instalador de Windows
  /// (`backend/python/python.exe`, con sus paquetes en `backend/site-packages`) o `backend/.venv`.
  static File? _venvPython(Directory backend) {
    final override = Platform.environment['TITOFY_PYTHON'];
    if (override != null && File(override).existsSync()) return File(override);
    final sep = Platform.pathSeparator;
    final candidates = Platform.isWindows
        ? ['python${sep}python.exe', '.venv${sep}Scripts${sep}python.exe']
        : ['.venv${sep}bin${sep}python'];
    for (final rel in candidates) {
      final f = File('${backend.path}$sep$rel');
      if (f.existsSync()) return f;
    }
    return null;
  }

  Future<bool> _healthy() async {
    try {
      return (await remote.health()) != null;
    } catch (_) {
      return false;
    }
  }

  /// Arranca (o reutiliza) el servidor Python. No lanza: devuelve `false` si no es posible.
  Future<bool> start() async {
    if (_ready) return true;
    if (await _healthy()) return _ready = true;
    final backend = findBackendDir();
    final python = backend == null ? null : _venvPython(backend);
    if (backend == null || python == null) {
      debugPrint('[PythonAI] Sin intérprete Python (backend/.venv o backend/python): se usa solo el motor Rust.');
      return false;
    }
    try {
      _process = await Process.start(
        python.path,
        ['api_server.py', '--parent-pid', '$pid'],
        workingDirectory: backend.path,
      );
      unawaited(_process!.stdout.drain<void>());
      unawaited(_process!.stderr.drain<void>());
    } catch (e) {
      debugPrint('[PythonAI] No se pudo lanzar el servidor: $e');
      return false;
    }
    for (var i = 0; i < 80; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 500));
      if (await _healthy()) {
        debugPrint('[PythonAI] Motor Python listo en $baseUrl');
        return _ready = true;
      }
    }
    debugPrint('[PythonAI] El servidor no respondió a tiempo; se usa Rust.');
    return false;
  }

  static bool isConnectionError(Object e) =>
      e is SocketException || e is http.ClientException || e is TimeoutException;

  /// Lanza una tarea en Python; `null` si no está listo o falló (el llamador usa Rust).
  Future<String?> tryStartTask(String path, Map<String, dynamic> payload, String label) async {
    if (!_ready) return null;
    try {
      final id = await remote.startTask(path, payload, label);
      if (id != null) _taskIds.add(id);
      return id;
    } catch (e) {
      if (isConnectionError(e)) markDown();
      debugPrint('[PythonAI] $path falló, se usa el motor Rust: $e');
      return null;
    }
  }

  /// Resuelve letras con IA en Python. `handled=false` → usar Rust (motor no disponible
  /// o caído). "Sin letra" devuelve `handled=true` con resultado `null`.
  Future<({bool handled, Map<String, dynamic>? data})> tryResolve(Map<String, dynamic> payload) async {
    if (!_ready) return (handled: false, data: null);
    try {
      return (handled: true, data: await remote.resolveLyrics(payload));
    } catch (e) {
      if (isConnectionError(e)) {
        markDown();
        return (handled: false, data: null);
      }
      if (e.toString().contains('No se encontr')) return (handled: true, data: null);
      rethrow;
    }
  }

  /// Marca el motor como caído (p. ej. error de conexión) para que se use Rust.
  void markDown() => _ready = false;

  void stop() {
    _ready = false;
    _process?.kill();
    _client.close();
  }
}
