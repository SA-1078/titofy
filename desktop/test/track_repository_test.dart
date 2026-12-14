import 'package:flutter_test/flutter_test.dart';
import 'package:sqlite3/sqlite3.dart';
import 'package:titofy/core/services/db/database_schema.dart';
import 'package:titofy/core/services/db/track_repository.dart';

void main() {
  late Database db;
  late TrackRepository repo;

  setUp(() {
    db = sqlite3.openInMemory();
    DatabaseSchema.createTables(db);
    repo = TrackRepository(db);
  });

  tearDown(() => db.dispose());

  test('updateLocalPath conserva favorito, reproducciones y last_played_at', () {
    repo.upsert(
      path: 'youtube:abc',
      title: 'Canción',
      artist: 'Artista',
      album: 'Álbum',
      durationMs: 1000,
    );
    repo.setFavorite('youtube:abc', true);
    repo.recordPlayback('youtube:abc');
    final before = db
        .select('SELECT last_played_at FROM tracks WHERE path = ?;', ['youtube:abc'])
        .first['last_played_at'];
    expect(before, isNotNull);

    final ok = repo.updateLocalPath(
      oldRemotePath: 'youtube:abc',
      newLocalPath: 'C:/musica/cancion.mp3',
      durationMs: 2000,
    );
    expect(ok, isTrue);

    final rows = db.select('SELECT * FROM tracks;');
    expect(rows.length, 1);
    final row = rows.first;
    expect(row['path'], 'C:/musica/cancion.mp3');
    expect(row['is_favorite'], 1);
    expect(row['play_count'], 1);
    expect(row['last_played_at'], before);
    expect(row['duration_ms'], 2000);
    expect(repo.recentlyPlayedPaths(10), ['C:/musica/cancion.mp3']);
    expect(repo.loadFavoritePaths(), {'C:/musica/cancion.mp3'});
  });
}
