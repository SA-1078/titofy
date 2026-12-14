import 'package:flutter/foundation.dart';
import 'package:sqlite3/sqlite3.dart';

/// Sentencia compartida de insercion/actualizacion de pistas preservando
/// favorito y contador de reproducciones.
const String kUpsertTrackSql = '''
INSERT INTO tracks (path, title, artist, album, duration_ms, is_favorite, play_count, added_at)
VALUES (?, ?, ?, ?, ?, 0, 0, ?)
ON CONFLICT(path) DO UPDATE SET
  title = excluded.title,
  artist = excluded.artist,
  album = excluded.album,
  duration_ms = excluded.duration_ms;
''';

/// Acceso SQL a pistas, favoritos e historial de reproduccion.
class TrackRepository {
  final Database _db;
  TrackRepository(this._db);

  /// Carga todas las pistas registradas en la base de datos
  List<Map<String, dynamic>> getAllRaw() {
    final ResultSet results = _db.select('SELECT * FROM tracks ORDER BY artist COLLATE NOCASE, title COLLATE NOCASE;');
    return results.map((row) => Map<String, dynamic>.from(row)).toList();
  }

  void upsert({
    required String path,
    required String title,
    required String artist,
    required String album,
    required int durationMs,
  }) {
    final now = DateTime.now().millisecondsSinceEpoch;
    _db.execute(kUpsertTrackSql, [path, title, artist, album, durationMs, now]);
  }

  /// Insercion por lotes en una sola transaccion
  void upsertBatch(List<Map<String, dynamic>> trackMaps) {
    final now = DateTime.now().millisecondsSinceEpoch;

    _db.execute('BEGIN TRANSACTION;');
    try {
      final stmt = _db.prepare(kUpsertTrackSql);

      for (final m in trackMaps) {
        stmt.execute([
          m['path'],
          m['title'],
          m['artist'],
          m['album'],
          m['duration_ms'] ?? 0,
          now,
        ]);
      }
      stmt.dispose();
      _db.execute('COMMIT;');
    } catch (e) {
      _db.execute('ROLLBACK;');
      debugPrint('[DatabaseService] Error en upsertBatchTracksRaw: $e');
    }
  }

  /// Reemplaza la ruta remota por la fisica. Devuelve true si se confirmo la transaccion.
  bool updateLocalPath({
    required String oldRemotePath,
    required String newLocalPath,
    int? durationMs,
    String? title,
    String? artist,
    String? album,
  }) {
    _db.execute('BEGIN TRANSACTION;');
    try {
      final now = DateTime.now().millisecondsSinceEpoch;
      final existing = _db.select('SELECT * FROM tracks WHERE path = ? LIMIT 1;', [oldRemotePath]);
      if (existing.isNotEmpty) {
        final row = existing.first;
        _db.execute('''
          INSERT OR REPLACE INTO tracks (path, title, artist, album, duration_ms, is_favorite, play_count, last_played_at, added_at)
          VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?);
        ''', [
          newLocalPath,
          title ?? row['title'],
          artist ?? row['artist'],
          album ?? row['album'],
          durationMs ?? row['duration_ms'],
          row['is_favorite'] ?? 0,
          row['play_count'] ?? 0,
          row['last_played_at'],
          row['added_at'] ?? now,
        ]);
      } else {
        _db.execute('''
          INSERT OR REPLACE INTO tracks (path, title, artist, album, duration_ms, is_favorite, play_count, added_at)
          VALUES (?, ?, ?, ?, ?, 0, 0, ?);
        ''', [
          newLocalPath,
          title ?? 'Pista descargada',
          artist ?? 'Desconocido',
          album ?? 'Descargas',
          durationMs ?? 0,
          now,
        ]);
      }

      _db.execute('''
        UPDATE OR IGNORE playlist_tracks SET track_path = ? WHERE track_path = ?;
      ''', [newLocalPath, oldRemotePath]);

      _db.execute('DELETE FROM playlist_tracks WHERE track_path = ?;', [oldRemotePath]);
      _db.execute('DELETE FROM tracks WHERE path = ?;', [oldRemotePath]);

      _db.execute('COMMIT;');
      return true;
    } catch (e) {
      _db.execute('ROLLBACK;');
      debugPrint('[DatabaseService] Error al actualizar ruta local de pista: $e');
      return false;
    }
  }

  // ── Favoritos ──────────────────────────────────────────────────────────────

  Set<String> loadFavoritePaths() {
    final rows = _db.select('SELECT path FROM tracks WHERE is_favorite = 1;');
    return rows.map((r) => r['path'] as String).toSet();
  }

  void setFavorite(String path, bool isFav) {
    _db.execute(
      'UPDATE tracks SET is_favorite = ? WHERE path = ?;',
      [isFav ? 1 : 0, path],
    );
  }

  List<String> favoritePathsOrdered() {
    final rows = _db.select('SELECT path FROM tracks WHERE is_favorite = 1 ORDER BY title COLLATE NOCASE;');
    return rows.map((r) => r['path'] as String).toList();
  }

  // ── Historial ──────────────────────────────────────────────────────────────

  void recordPlayback(String path) {
    final now = DateTime.now().millisecondsSinceEpoch;

    _db.execute('''
      UPDATE tracks
      SET play_count = play_count + 1, last_played_at = ?
      WHERE path = ?;
    ''', [now, path]);

    _db.execute('''
      INSERT INTO playback_history (track_path, played_at)
      VALUES (?, ?);
    ''', [path, now]);

    // El historial no crece sin límite: se conservan solo las últimas filas.
    _db.execute(
      'DELETE FROM playback_history WHERE id <= ? - $maxHistoryRows;',
      [_db.lastInsertRowId],
    );
  }

  /// Máximo de filas que se conservan en `playback_history`.
  static const int maxHistoryRows = 5000;

  List<String> recentlyPlayedPaths(int limit) {
    final rows = _db.select('''
      SELECT path FROM tracks
      WHERE last_played_at IS NOT NULL
      ORDER BY last_played_at DESC
      LIMIT ?;
    ''', [limit]);
    return rows.map((r) => r['path'] as String).toList();
  }
}
