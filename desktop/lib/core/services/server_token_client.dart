// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:io';
import 'package:http/http.dart' as http;

/// Cliente HTTP que añade `X-Titofy-Token` a cada petición hacia `titofy-server`.
///
/// El servidor exige el token (ver `rust/crates/titofy-server/src/auth.rs`). Se
/// lee de la variable de entorno `TITOFY_SERVER_TOKEN` o del archivo
/// `~/.titofy/server.token` que el servidor publica al arrancar.
class ServerTokenClient extends http.BaseClient {
  final http.Client _inner;

  ServerTokenClient([http.Client? inner]) : _inner = inner ?? http.Client();

  /// Token vigente o null si el servidor aún no lo ha publicado.
  static String? readToken() {
    final env = Platform.environment['TITOFY_SERVER_TOKEN']?.trim();
    if (env != null && env.isNotEmpty) return env;
    final home =
        Platform.environment['USERPROFILE'] ?? Platform.environment['HOME'];
    if (home == null || home.isEmpty) return null;
    try {
      final file = File('$home${Platform.pathSeparator}.titofy${Platform.pathSeparator}server.token');
      if (!file.existsSync()) return null;
      final t = file.readAsStringSync().trim();
      return t.isEmpty ? null : t;
    } catch (_) {
      return null;
    }
  }

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) {
    final token = readToken();
    if (token != null) request.headers['x-titofy-token'] = token;
    return _inner.send(request);
  }

  @override
  void close() => _inner.close();
}
