import 'package:flutter/foundation.dart';
import 'package:sqlite3/sqlite3.dart';
import '../../models/playlist_model.dart';
import 'track_repository.dart';

/// Acceso SQL a listas de reproduccion y su relacion con pistas.
class PlaylistRepository {
  final Database _db;
  PlaylistRepository(this._db);

  List<PlaylistModel> loadAll() {
    final rows = _db.select('''
      SELECT p.id, p.name, p.description, p.created_at, p.updated_at,
             COUNT(pt.track_path) AS track_count
      FROM playlists p
      LEFT JOIN playlist_tracks pt ON p.id = pt.playlist_id
      GROUP BY p.id
      ORDER BY p.name COLLATE NOCASE ASC;
    ''');

    return rows.map((r) {
      return PlaylistModel(
        id: r['id'] as int,
        name: r['name'] as String,
        description: r['description'] as String?,
        createdAt: r['created_at'] as int,
        updatedAt: r['updated_at'] as int,
        trackCount: r['track_count'] as int,
      );
    }).toList();
  }

  /// Inserta la lista y devuelve su id.
  int create(String name, String? description) {
    final now = DateTime.now().millisecondsSinceEpoch;
    _db.execute('''
      INSERT INTO playlists (name, description, created_at, updated_at)
      VALUES (?, ?, ?, ?);
    ''', [name.trim(), description?.trim(), now, now]);
    return _db.lastInsertRowId;
  }

  void rename(int id, String newName, String? newDesc) {
    final now = DateTime.now().millisecondsSinceEpoch;
    _db.execute('''
      UPDATE playlists
      SET name = ?, description = ?, updated_at = ?
      WHERE id = ?;
    ''', [newName.trim(), newDesc?.trim(), now, id]);
  }

  void delete(int id) {
    _db.execute('DELETE FROM playlists WHERE id = ?;', [id]);
  }

  bool addTrack(int playlistId, String trackPath) {
    final now = DateTime.now().millisecondsSinceEpoch;

    try {
      // Obtener posicion actual maxima
      final maxPosRow = _db.select(
        'SELECT COALESCE(MAX(position), -1) AS max_pos FROM playlist_tracks WHERE playlist_id = ?;',
        [playlistId],
      );
      final nextPos = (maxPosRow.first['max_pos'] as int) + 1;

      _db.execute('''
        INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_path, position, added_at)
        VALUES (?, ?, ?, ?);
      ''', [playlistId, trackPath, nextPos, now]);

      _db.execute(
        'UPDATE playlists SET updated_at = ? WHERE id = ?;',
        [now, playlistId],
      );
      return true;
    } catch (e) {
      debugPrint('[DatabaseService] Error al agregar track a playlist: $e');
      return false;
    }
  }

  void removeTrack(int playlistId, String trackPath) {
    _db.execute('''
      DELETE FROM playlist_tracks
      WHERE playlist_id = ? AND track_path = ?;
    ''', [playlistId, trackPath]);

    final now = DateTime.now().millisecondsSinceEpoch;
    _db.execute(
      'UPDATE playlists SET updated_at = ? WHERE id = ?;',
      [now, playlistId],
    );
  }

  List<String> trackPaths(int playlistId) {
    final rows = _db.select('''
      SELECT track_path FROM playlist_tracks
      WHERE playlist_id = ?
      ORDER BY position ASC, added_at ASC;
    ''', [playlistId]);
    return rows.map((r) => r['track_path'] as String).toList();
  }

  bool containsTrack(int playlistId, String trackPath) {
    final rows = _db.select(
      'SELECT 1 FROM playlist_tracks WHERE playlist_id = ? AND track_path = ? LIMIT 1;',
      [playlistId, trackPath],
    );
    return rows.isNotEmpty;
  }

  /// Id de la playlist importada desde [cleanUrl], o null.
  ///
  /// Coincidencia exacta: la descripción es la URL, o su última línea es
  /// `Fuente: <url>` (formato de `importYouTube`). No se usa `LIKE '%url%'`
  /// porque una URL más larga (`list=PL12`) casaría con `list=PL1` y los
  /// comodines `%`/`_` de la URL se interpretarían como patrón.
  int? findIdBySourceUrl(String cleanUrl) {
    final rows = _db.select(
      """
      SELECT id FROM playlists
      WHERE description = ?
         OR description = 'Fuente: ' || ?
         OR substr(description, -length(char(10) || 'Fuente: ' || ?))
            = char(10) || 'Fuente: ' || ?
      LIMIT 1;
      """,
      [cleanUrl, cleanUrl, cleanUrl, cleanUrl],
    );
    if (rows.isEmpty) return null;
    return rows.first['id'] as int;
  }

  /// Pistas de una playlist (soporta pistas locales y remotas)
  List<Map<String, dynamic>> tracksRaw(int playlistId) {
    final rows = _db.select('''
      SELECT t.path, t.title, t.artist, t.album, t.duration_ms, t.is_favorite, pt.position
      FROM playlist_tracks pt
      JOIN tracks t ON pt.track_path = t.path
      WHERE pt.playlist_id = ?
      ORDER BY pt.position ASC, pt.added_at ASC;
    ''', [playlistId]);
    return rows.map((r) => Map<String, dynamic>.from(r)).toList();
  }

  /// Importa atomicamente una lista desde YouTube. Devuelve el id creado.
  /// [name] debe venir ya recortado.
  int importYouTube({
    required String name,
    required String fullDescription,
    required List<Map<String, dynamic>> tracks,
  }) {
    final now = DateTime.now().millisecondsSinceEpoch;

    _db.execute('BEGIN TRANSACTION;');
    try {
      _db.execute('''
        INSERT INTO playlists (name, description, created_at, updated_at)
        VALUES (?, ?, ?, ?);
      ''', [name, fullDescription, now, now]);

      final playlistId = _db.lastInsertRowId;

      final trackStmt = _db.prepare(kUpsertTrackSql);

      final plTrackStmt = _db.prepare('''
        INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_path, position, added_at)
        VALUES (?, ?, ?, ?);
      ''');

      for (int i = 0; i < tracks.length; i++) {
        final t = tracks[i];
        final path = t['path'] as String;
        final title = t['title'] as String? ?? 'Sin título';
        final artist = t['artist'] as String? ?? 'Artista desconocido';
        final album = t['album'] as String? ?? name;
        final durationMs = (t['duration_ms'] as int?) ?? 0;

        trackStmt.execute([path, title, artist, album, durationMs, now]);
        plTrackStmt.execute([playlistId, path, i, now]);
      }

      trackStmt.dispose();
      plTrackStmt.dispose();

      _db.execute('COMMIT;');
      return playlistId;
    } catch (e) {
      _db.execute('ROLLBACK;');
      debugPrint('[DatabaseService] Error al importar playlist de YouTube: $e');
      rethrow;
    }
  }
}
