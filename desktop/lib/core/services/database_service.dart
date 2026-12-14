import 'dart:io';
import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:sqlite3/sqlite3.dart';
import '../models/playlist_model.dart';
import 'db/database_schema.dart';
import 'db/playlist_repository.dart';
import 'db/track_repository.dart';

export '../models/playlist_model.dart';

/// Servicio local de persistencia con SQLite para Titofy
class DatabaseService extends ChangeNotifier {
  Database? _db;
  TrackRepository? _tracks;
  PlaylistRepository? _lists;
  bool _isInitialized = false;

  bool get isInitialized => _isInitialized;

  List<PlaylistModel> _playlists = [];
  List<PlaylistModel> get playlists => _playlists;

  Set<String> _favoritePaths = {};
  Set<String> get favoritePaths => _favoritePaths;

  DatabaseService() {
    init();
  }

  /// Inicializa la base de datos SQLite y crea el esquema necesario
  Future<void> init() async {
    if (_isInitialized) return;

    try {
      Directory appDir;
      try {
        appDir = await getApplicationSupportDirectory();
      } catch (_) {
        final home = Platform.environment['HOME'] ?? Platform.environment['USERPROFILE'] ?? '.';
        appDir = Directory(p.join(home, '.titofy'));
      }

      if (!appDir.existsSync()) {
        appDir.createSync(recursive: true);
      }

      final dbPath = p.join(appDir.path, 'titofy_library.db');
      _db = sqlite3.open(dbPath);
      _tracks = TrackRepository(_db!);
      _lists = PlaylistRepository(_db!);

      _db!.execute('PRAGMA foreign_keys = ON;');
      _db!.execute('PRAGMA journal_mode = WAL;');

      DatabaseSchema.migrate(_db!);
      _loadSettings();
      _flushPendingSettings();
      _loadFavorites();
      _loadPlaylists();

      _isInitialized = true;
      notifyListeners();
      debugPrint('[DatabaseService] SQLite inicializado con exito en: $dbPath');
    } catch (e) {
      debugPrint('[DatabaseService] Error al inicializar SQLite: $e');
    }
  }

  // ── CONFIGURACIONES DE USUARIO (SETTINGS) ──────────────────────────────────

  final Map<String, String> _settings = {};

  void _loadSettings() {
    if (_db == null) return;
    try {
      final rows = _db!.select('SELECT key, value FROM app_settings;');
      for (final r in rows) {
        _settings[r['key'] as String] = r['value'] as String;
      }
    } catch (e) {
      debugPrint('[DatabaseService] Error al cargar app_settings: $e');
    }
  }

  String? getSetting(String key, [String? defaultValue]) {
    return _settings[key] ?? defaultValue;
  }

  // Ajustes guardados antes de que `init()` abra la base: se conservan en
  // memoria y se escriben al terminar la inicialización (antes se perdían).
  final Map<String, String> _pendingSettings = {};

  void _flushPendingSettings() {
    if (_pendingSettings.isEmpty) return;
    final pending = Map<String, String>.from(_pendingSettings);
    _pendingSettings.clear();
    pending.forEach(_persistSetting);
  }

  void setSetting(String key, String value) {
    _settings[key] = value;
    if (_db == null) {
      _pendingSettings[key] = value;
      return;
    }
    _persistSetting(key, value);
    notifyListeners();
  }

  void _persistSetting(String key, String value) {
    _settings[key] = value;
    try {
      _db!.execute('''
        INSERT INTO app_settings (key, value)
        VALUES (?, ?)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value;
      ''', [key, value]);
    } catch (e) {
      debugPrint('[DatabaseService] Error al guardar setting $key: $e');
    }
  }

  // ── TRACKS & CACHE ────────────────────────────────────────────────────────

  /// Carga todas las pistas registradas en la base de datos
  List<Map<String, dynamic>> getAllTracksRaw() => _tracks?.getAllRaw() ?? [];

  /// Inserta o actualiza una pista preservando el estado de favorito y contador de reproducciones
  void upsertTrackRaw({
    required String path,
    required String title,
    required String artist,
    required String album,
    required int durationMs,
  }) {
    _tracks?.upsert(
      path: path,
      title: title,
      artist: artist,
      album: album,
      durationMs: durationMs,
    );
  }

  /// Insercion por lotes en una sola transaccion
  void upsertBatchTracksRaw(List<Map<String, dynamic>> trackMaps) {
    if (trackMaps.isEmpty) return;
    _tracks?.upsertBatch(trackMaps);
  }

  /// Actualiza la ruta remota de una pista (ej: youtube:id) a la ruta física descargada
  void updateTrackLocalPath({
    required String oldRemotePath,
    required String newLocalPath,
    int? durationMs,
    String? title,
    String? artist,
    String? album,
  }) {
    final tracks = _tracks;
    if (tracks == null) return;
    final ok = tracks.updateLocalPath(
      oldRemotePath: oldRemotePath,
      newLocalPath: newLocalPath,
      durationMs: durationMs,
      title: title,
      artist: artist,
      album: album,
    );
    if (ok) {
      // La ruta cambió: favoritos y playlists deben reflejar la nueva ruta.
      _loadFavorites();
      _loadPlaylists();
      notifyListeners();
    }
  }

  // ── FAVORITOS ──────────────────────────────────────────────────────────────

  void _loadFavorites() {
    final tracks = _tracks;
    if (tracks == null) return;
    _favoritePaths = tracks.loadFavoritePaths();
  }

  bool isFavorite(String path) => _favoritePaths.contains(path);

  void setFavorite(String path, bool isFav) {
    final tracks = _tracks;
    if (tracks == null) return;
    tracks.setFavorite(path, isFav);

    if (isFav) {
      _favoritePaths.add(path);
    } else {
      _favoritePaths.remove(path);
    }
    notifyListeners();
  }

  bool toggleFavorite(String path) {
    final nextState = !_favoritePaths.contains(path);
    setFavorite(path, nextState);
    return nextState;
  }

  List<String> getFavoriteTrackPaths() => _tracks?.favoritePathsOrdered() ?? [];

  // ── HISTORIAL Y REPRODUCCIONES RECIENTES ───────────────────────────────────

  void recordPlayback(String path) {
    final tracks = _tracks;
    if (tracks == null) return;
    tracks.recordPlayback(path);
    notifyListeners();
  }

  List<String> getRecentlyPlayedPaths({int limit = 50}) =>
      _tracks?.recentlyPlayedPaths(limit) ?? [];

  // ── PLAYLISTS ─────────────────────────────────────────────────────────────

  void _loadPlaylists() {
    final lists = _lists;
    if (lists == null) return;
    _playlists = lists.loadAll();
  }

  PlaylistModel? createPlaylist(String name, [String? description]) {
    final lists = _lists;
    if (lists == null || name.trim().isEmpty) return null;

    final id = lists.create(name, description);
    _loadPlaylists();
    notifyListeners();

    return _playlists.firstWhere((p) => p.id == id);
  }

  void renamePlaylist(int id, String newName, [String? newDesc]) {
    final lists = _lists;
    if (lists == null || newName.trim().isEmpty) return;

    lists.rename(id, newName, newDesc);
    _loadPlaylists();
    notifyListeners();
  }

  void deletePlaylist(int id) {
    final lists = _lists;
    if (lists == null) return;
    lists.delete(id);
    _loadPlaylists();
    notifyListeners();
  }

  bool addTrackToPlaylist(int playlistId, String trackPath) {
    final lists = _lists;
    if (lists == null) return false;
    if (!lists.addTrack(playlistId, trackPath)) return false;
    _loadPlaylists();
    notifyListeners();
    return true;
  }

  void removeTrackFromPlaylist(int playlistId, String trackPath) {
    final lists = _lists;
    if (lists == null) return;
    lists.removeTrack(playlistId, trackPath);
    _loadPlaylists();
    notifyListeners();
  }

  List<String> getPlaylistTrackPaths(int playlistId) =>
      _lists?.trackPaths(playlistId) ?? [];

  bool isTrackInPlaylist(int playlistId, String trackPath) =>
      _lists?.containsTrack(playlistId, trackPath) ?? false;

  /// Busca si una playlist ya ha sido importada previamente mediante su URL de origen
  PlaylistModel? findPlaylistBySourceUrl(String sourceUrl) {
    final lists = _lists;
    if (lists == null || sourceUrl.trim().isEmpty) return null;
    final id = lists.findIdBySourceUrl(sourceUrl.trim());
    if (id == null) return null;
    for (final p in _playlists) {
      if (p.id == id) return p;
    }
    return null;
  }

  /// Obtiene los datos de pistas para una playlist desde SQLite (soporta pistas locales y remotas)
  List<Map<String, dynamic>> getTracksForPlaylistRaw(int playlistId) =>
      _lists?.tracksRaw(playlistId) ?? [];

  /// Importa atómicamente una lista de reproducción desde YouTube / YouTube Music
  PlaylistModel? importYouTubePlaylist({
    required String name,
    required String sourceUrl,
    String? description,
    required List<Map<String, dynamic>> tracks,
  }) {
    final lists = _lists;
    if (lists == null || name.trim().isEmpty) return null;
    final fullDesc = description != null && description.trim().isNotEmpty
        ? '${description.trim()}\nFuente: $sourceUrl'
        : 'Fuente: $sourceUrl';

    final playlistId = lists.importYouTube(
      name: name.trim(),
      fullDescription: fullDesc,
      tracks: tracks,
    );
    _loadPlaylists();
    notifyListeners();

    for (final p in _playlists) {
      if (p.id == playlistId) return p;
    }
    return null;
  }

  @override
  void dispose() {
    _db?.dispose();
    super.dispose();
  }
}
