import 'package:flutter_test/flutter_test.dart';
import 'package:sqlite3/sqlite3.dart';
import 'package:titofy/core/services/db/database_schema.dart';
import 'package:titofy/core/services/db/playlist_repository.dart';
import 'package:titofy/core/services/db/track_repository.dart';

void main() {
  late Database db;

  setUp(() => db = sqlite3.openInMemory());
  tearDown(() => db.dispose());

  test('migrate fija user_version y crea el índice de playlist_tracks(track_path)', () {
    expect(DatabaseSchema.migrate(db), DatabaseSchema.currentVersion);
    final v = db.select('PRAGMA user_version;').first.values.first;
    expect(v, DatabaseSchema.currentVersion);
    final idx = db.select(
      "SELECT name FROM sqlite_master WHERE type='index' AND name='idx_playlist_tracks_path';",
    );
    expect(idx, hasLength(1));
  });

  test('migrate es idempotente y no baja una versión posterior', () {
    DatabaseSchema.migrate(db);
    db.execute('PRAGMA user_version = 99;');
    expect(DatabaseSchema.migrate(db), 99);
  });

  test('findIdBySourceUrl no casa URLs más largas ni usa comodines', () {
    DatabaseSchema.migrate(db);
    final repo = PlaylistRepository(db);
    final id12 = repo.importYouTube(
      name: 'Lista 12',
      fullDescription: 'Importada (1 canciones)\nFuente: https://y.com/list=PL12',
      tracks: [
        {'path': 'youtube:a', 'title': 'A', 'artist': 'X', 'album': 'Z', 'duration_ms': 0},
      ],
    );
    expect(repo.findIdBySourceUrl('https://y.com/list=PL12'), id12);
    // Prefijo de otra URL: antes casaba por LIKE '%url%'.
    expect(repo.findIdBySourceUrl('https://y.com/list=PL1'), isNull);
    // Comodín: debe tratarse como texto literal.
    expect(repo.findIdBySourceUrl('https://y.com/list=PL%'), isNull);
    expect(repo.findIdBySourceUrl('https://y.com/list=PL_2'), isNull);
  });

  test('playback_history conserva como máximo maxHistoryRows filas', () {
    DatabaseSchema.migrate(db);
    final repo = TrackRepository(db);
    repo.upsert(path: 'a', title: 'A', artist: 'X', album: 'Z', durationMs: 1);
    const extra = 25;
    for (var i = 0; i < TrackRepository.maxHistoryRows + extra; i++) {
      repo.recordPlayback('a');
    }
    final n = db.select('SELECT COUNT(*) AS n FROM playback_history;').first['n'];
    expect(n, TrackRepository.maxHistoryRows);
  });
}
