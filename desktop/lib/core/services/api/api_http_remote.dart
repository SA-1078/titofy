import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import 'model_wait.dart';

/// Cliente HTTP hacia `titofy-server`, usado cuando no hay motor nativo local.
class ApiHttpRemote {
  final http.Client _client;
  final String Function() _baseUrl;

  ApiHttpRemote(this._client, this._baseUrl);

  static const _json = {'Content-Type': 'application/json'};

  Map<String, dynamic> _decodeMap(http.Response res) =>
      jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;

  Future<http.Response> _post(String path, Object payload, Duration timeout) {
    return _client
        .post(
          Uri.parse('${_baseUrl()}$path'),
          headers: _json,
          body: jsonEncode(payload),
        )
        .timeout(timeout);
  }

  /// null si el servidor no responde 200.
  Future<Map<String, dynamic>?> health() async {
    final res = await _client
        .get(Uri.parse('${_baseUrl()}/health'))
        .timeout(const Duration(milliseconds: 2500));
    if (res.statusCode == 200) return _decodeMap(res);
    return null;
  }

  Future<Map<String, dynamic>?> resolveLyrics(Map<String, dynamic> payload) async {
    final res = await _post('/lyrics/resolve', payload, const Duration(minutes: 5));
    if (res.statusCode == 200) return _decodeMap(res);
    throw Exception(_extractHttpError(res, 'Error resolviendo letras'));
  }

  Future<Map<String, dynamic>?> extractYouTubePlaylist(String url) async {
    final res = await _post('/youtube/playlist', {'url': url.trim()}, const Duration(seconds: 40));
    if (res.statusCode == 200) return _decodeMap(res);
    throw Exception(_extractHttpError(res, 'Error al procesar el enlace de YouTube'));
  }

  Future<Map<String, dynamic>?> searchYouTube(String query, int limit) async {
    final res = await _post('/youtube/search', {'query': query.trim(), 'limit': limit}, const Duration(seconds: 40));
    if (res.statusCode == 200) return _decodeMap(res);
    throw Exception(_extractHttpError(res, 'Error al buscar en YouTube'));
  }

  Future<String?> getYouTubeStreamUrl(String cleanId) async {
    final res = await _post('/youtube/stream', {'video_id': cleanId}, const Duration(seconds: 25));
    if (res.statusCode == 200) {
      return _decodeMap(res)['stream_url'] as String?;
    }
    throw Exception(_extractHttpError(res, 'Error al obtener flujo de audio'));
  }

  Future<Map<String, dynamic>?> downloadYouTubeTrack(Map<String, dynamic> payload) async {
    final res = await _post('/youtube/download', payload, const Duration(minutes: 5));
    if (res.statusCode == 200) return _decodeMap(res);
    throw Exception(_extractHttpError(res, 'Error al descargar audio'));
  }

  Future<void> cancelSubtitles(String taskId) async {
    await _post('/subtitles/$taskId/cancel', const <String, dynamic>{}, const Duration(seconds: 10));
  }

  Future<String?> startTask(String path, Map<String, dynamic> payload, String label) async {
    try {
      final res = await _post(path, payload, const Duration(seconds: 15));
      if (res.statusCode == 200) {
        final data = jsonDecode(utf8.decode(res.bodyBytes));
        return data['task_id'] as String?;
      }
    } catch (e) {
      debugPrint('[ApiService] Error en $label: $e');
    }
    return null;
  }

  Future<Map<String, dynamic>?> status(String taskId) async {
    try {
      final res = await _client
          .get(Uri.parse('${_baseUrl()}/status/$taskId'))
          .timeout(const Duration(seconds: 5));
      if (res.statusCode == 200) return _decodeMap(res);
    } catch (_) {}
    return null;
  }

  Future<Map<String, dynamic>?> postprocess(Map<String, dynamic> payload) async {
    try {
      final res = await _post('/postprocess', payload, const Duration(seconds: 10));
      if (res.statusCode == 200) return _decodeMap(res);
    } catch (_) {}
    return null;
  }

  Future<List<Map<String, dynamic>>> getModels() async {
    try {
      final res = await _client
          .get(Uri.parse('${_baseUrl()}/models'))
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

  /// Precarga un modelo y espera a que quede listo. [onError] recibe el mensaje de fallo.
  Future<bool> preloadModel(String model, void Function(String message) onError) async {
    try {
      final res = await _post('/models/preload', {'model': model}, const Duration(seconds: 15));
      if (res.statusCode != 200) return false;
      final body = jsonDecode(utf8.decode(res.bodyBytes));
      if (body['status'] == 'ready') return true;

      // Sin tope total: espera mientras el servidor siga avanzando en la descarga.
      return await waitForModelReady(
        pollEvery: const Duration(seconds: 3),
        onError: onError,
        fetchStatus: () async {
          try {
            final statusRes = await _client
                .get(Uri.parse('${_baseUrl()}/models/status/$model'))
                .timeout(const Duration(seconds: 5));
            if (statusRes.statusCode == 200) {
              return Map<String, dynamic>.from(
                jsonDecode(utf8.decode(statusRes.bodyBytes)) as Map,
              );
            }
          } catch (_) {}
          return null;
        },
      );
    } catch (e) {
      onError(e.toString());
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
}
