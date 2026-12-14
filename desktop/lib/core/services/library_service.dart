import 'dart:convert';
import 'dart:io';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:file_picker/file_picker.dart';
import '../models/track.dart';
import 'database_service.dart';
import 'titofy_native_bridge.dart';

export '../models/track.dart';

/// Servicio de biblioteca musical exclusivo para archivos locales reales
class LibraryService extends ChangeNotifier {
  List<Track> _tracks = [];
  final Set<String> _favorites = {};
  bool _isScanning = false;
  String? _scanFolder;
  DatabaseService? _dbService;

  final TextEditingController searchController = TextEditingController();
  String _searchQuery = '';
  String get searchQuery => _searchQuery;

  void setSearchQuery(String q) {
    _searchQuery = q;
    if (searchController.text != q) {
      searchController.value = TextEditingValue(
        text: q,
        selection: TextSelection.collapsed(offset: q.length),
      );
    }
    notifyListeners();
  }

  List<Track> get tracks => _tracks;
  List<Track> get realTracks => _tracks;
  bool get isScanning => _isScanning;
  String? get scannedFolder {
    if (_scanFolder != null && _scanFolder!.isNotEmpty) return _scanFolder;
    final fromDb = _dbService?.getSetting('music_folder');
    if (fromDb != null && fromDb.isNotEmpty && Directory(fromDb).existsSync()) {
      return fromDb;
    }
    return systemMusicFolder();
  }

  /// Carpeta a usar para descargas y rescaneos: la escaneada/guardada, o la
  /// estándar del sistema aunque aún no exista (`~/Music`).
  String get effectiveMusicFolder {
    final f = scannedFolder;
    if (f != null) return f;
    final home =
        Platform.environment['HOME'] ?? Platform.environment['USERPROFILE'] ?? '.';
    return '$home${Platform.pathSeparator}Music';
  }

  /// Carpeta de música estándar del sistema (`~/Música` o `~/Music`), o null
  /// si no existe ninguna. Única fuente del valor por defecto en toda la app.
  static String? systemMusicFolder() {
    final home =
        Platform.environment['HOME'] ?? Platform.environment['USERPROFILE'];
    if (home == null || home.isEmpty) return null;
    for (final name in const ['Música', 'Music']) {
      final dir = Directory('$home${Platform.pathSeparator}$name');
      if (dir.existsSync()) return dir.path;
    }
    return null;
  }

  List<Track> get topCharts => _tracks.take(12).toList();
  List<Track> get favoriteTracks => getFavoriteTracks();

  static const Set<String> _audioExtensions = {
    'mp3', 'flac', 'wav', 'aac', 'm4a', 'ogg', 'opus', 'wma',
    'mp4', 'mkv', 'webm', 'mov', 'avi',
  };

  bool _initialFolderResolved = false;
  int _scanSeq = 0;

  /// Carátulas embebidas por encima de este tamaño (base64) se ignoran al
  /// escanear: decodificarlas todas bloqueaba el escaneo y disparaba la memoria.
  static const int _maxArtworkBase64Chars = 3 * 1024 * 1024;

  /// Escanea la carpeta guardada (o, si no hay, la de música del sistema).
  /// Debe ejecutarse cuando SQLite ya cargó los ajustes; una sola vez.
  void _loadInitialMusicFolder() {
    if (_initialFolderResolved || _scanFolder != null) return;
    _initialFolderResolved = true;
    final folder = scannedFolder;
    // Fuera de la fase de build: scanFolder notifica a los listeners.
    if (folder != null) Future.microtask(() => scanFolder(folder));
  }

  void attachDatabaseService(DatabaseService db) {
    _dbService = db;
    if (db.isInitialized) _loadInitialMusicFolder();
    // Cargar pistas desde SQLite inmediatamente si estan disponibles
    if (_tracks.isEmpty) {
      final cached = _dbService!.getAllTracksRaw();
      if (cached.isNotEmpty) {
        _tracks = cached.map((m) {
          final isFav = (m['is_favorite'] as int? ?? 0) == 1;
          if (isFav) _favorites.add(m['path'] as String);
          return Track(
            path: m['path'] as String,
            title: m['title'] as String,
            artist: m['artist'] as String,
            album: m['album'] as String,
            duration: Duration(milliseconds: m['duration_ms'] as int? ?? 0),
            isFavorite: isFav,
          );
        }).toList();
        notifyListeners();
      }
    } else {
      // Sincronizar estado de favoritos. Se llama en cada notificación de la
      // base de datos: solo se notifica si algo cambió realmente (si no, se
      // reconstruiría toda la UI en cascada).
      var changed = false;
      for (final t in _tracks) {
        final fav = _dbService!.isFavorite(t.path);
        if (t.isFavorite != fav) {
          t.isFavorite = fav;
          changed = true;
        }
        if (fav) {
          changed = _favorites.add(t.path) || changed;
        } else {
          changed = _favorites.remove(t.path) || changed;
        }
      }
      if (changed) notifyListeners();
    }
  }

  List<Track> getFavoriteTracks() {
    if (_dbService != null) {
      final favPaths = _dbService!.favoritePaths;
      return _tracks.where((t) => favPaths.contains(t.path)).toList();
    }
    return _tracks.where((t) => _favorites.contains(t.path)).toList();
  }

  List<Track> getRecentlyPlayedTracks() {
    if (_dbService != null) {
      final recentPaths = _dbService!.getRecentlyPlayedPaths();
      final trackMap = {for (final t in _tracks) t.path: t};
      return recentPaths.map((p) => trackMap[p]).whereType<Track>().toList();
    }
    return [];
  }

  List<Track> getTracksForPlaylist(int playlistId) {
    if (_dbService != null) {
      final rows = _dbService!.getTracksForPlaylistRaw(playlistId);
      final trackMap = {for (final t in _tracks) t.path: t};

      final result = <Track>[];
      for (final r in rows) {
        final path = r['path'] as String;
        if (trackMap.containsKey(path)) {
          result.add(trackMap[path]!);
        } else {
          // Track remoto (ej: youtube:id) o archivo local pendiente de escaneo
          result.add(Track(
            path: path,
            title: r['title'] as String? ?? 'Sin título',
            artist: r['artist'] as String? ?? 'Artista desconocido',
            album: r['album'] as String? ?? 'YouTube',
            duration: Duration(milliseconds: (r['duration_ms'] as int?) ?? 0),
            isFavorite: (r['is_favorite'] as int?) == 1,
          ));
        }
      }
      return result;
    }
    return [];
  }

  void toggleFavorite(Track track) {
    if (_dbService != null) {
      final isFav = _dbService!.toggleFavorite(track.path);
      track.isFavorite = isFav;
      if (isFav) {
        _favorites.add(track.path);
      } else {
        _favorites.remove(track.path);
      }
    } else {
      if (_favorites.contains(track.path)) {
        _favorites.remove(track.path);
        track.isFavorite = false;
      } else {
        _favorites.add(track.path);
        track.isFavorite = true;
      }
    }
    notifyListeners();
  }

  bool isFavorite(Track track) {
    if (_dbService != null) {
      return _dbService!.isFavorite(track.path);
    }
    return _favorites.contains(track.path);
  }

  /// Registra o actualiza una pista local en la lista en memoria y notifica a la UI
  void registerLocalTrack(Track track) {
    final idx = _tracks.indexWhere((t) => t.path == track.path);
    if (idx != -1) {
      _tracks[idx] = track;
    } else {
      _tracks.add(track);
    }
    notifyListeners();
  }

  /// Reemplaza una referencia remota por la pista descargada localmente
  void replaceRemoteTrack({required String oldRemotePath, required Track newTrack}) {
    _tracks.removeWhere((t) => t.path == oldRemotePath);
    registerLocalTrack(newTrack);
  }

  /// Selección interactiva de carpeta desde Ajustes
  Future<void> pickAndScan() async {
    final folder = await FilePicker.platform.getDirectoryPath(
      dialogTitle: 'Selecciona tu carpeta de música para Titofy',
    );
    if (folder == null) return;
    await scanFolder(folder);
  }

  /// Escanea una carpeta específica en segundo plano
  Future<void> scanFolder(String folderPath) async {
    // Carpeta inexistente: no tocar la biblioteca ni el ajuste guardado.
    if (!Directory(folderPath).existsSync()) {
      debugPrint('[LibraryService] Carpeta no existe, se omite: $folderPath');
      return;
    }
    // Ya hay un escaneo de esa misma carpeta en curso: no lanzar otro.
    if (_isScanning && _scanFolder == folderPath) return;
    // Cada escaneo lleva un número; si empieza otro, el resultado antiguo se descarta.
    final scanId = ++_scanSeq;
    _isScanning = true;
    _scanFolder = folderPath;
    _dbService?.setSetting('music_folder', folderPath);
    notifyListeners();

    try {
      final newTracks = await compute(_scanFolderIsolate, folderPath);
      if (scanId != _scanSeq) return; // sustituido por un escaneo más reciente
      _tracks = newTracks;

      // Guardar pistas en SQLite de forma persistente
      if (_dbService != null && newTracks.isNotEmpty) {
        final trackMaps = newTracks.map((t) => {
          'path': t.path,
          'title': t.title,
          'artist': t.artist,
          'album': t.album,
          'duration_ms': t.duration.inMilliseconds,
        }).toList();
        _dbService!.upsertBatchTracksRaw(trackMaps);

        // Restaurar estado de favoritos desde la base de datos
        for (final t in _tracks) {
          t.isFavorite = _dbService!.isFavorite(t.path);
          if (t.isFavorite) _favorites.add(t.path);
        }
      }
    } catch (e) {
      debugPrint('[LibraryService] Error escaneando carpeta: $e');
    }

    if (scanId != _scanSeq) return;
    _isScanning = false;
    notifyListeners();
  }

  static Future<List<Track>> _scanFolderIsolate(String folderPath) async {
    final dir = Directory(folderPath);
    if (!dir.existsSync()) return [];

    final native = TitofyNativeBridge.tryInstance();
    final tracks = <Track>[];

    await for (final entity in dir.list(recursive: true, followLinks: false)) {
      if (entity is! File) continue;

      final ext = entity.path.split('.').last.toLowerCase();
      if (!_audioExtensions.contains(ext)) continue;

      final filename = _filenameWithoutExt(entity.path);
      final parsed = _parseArtistAndTitle(filename);

      try {
        final metadata = native?.readMetadataSync(entity.path, includePicture: true);
        if (metadata == null) {
          throw Exception('Motor nativo no disponible');
        }
        final picB64 = metadata['picture_base64'] as String?;
        final artworkData = (picB64 != null &&
                picB64.isNotEmpty &&
                picB64.length <= _maxArtworkBase64Chars)
            ? base64Decode(picB64)
            : null;

        final rawTitle = metadata['title'] as String?;
        final title = (rawTitle != null && rawTitle.trim().isNotEmpty)
            ? rawTitle.trim()
            : parsed['title']!;

        final rawArtist = metadata['artist'] as String?;
        final artist = (rawArtist != null && rawArtist.trim().isNotEmpty)
            ? rawArtist.trim()
            : parsed['artist']!;

        final rawAlbum = metadata['album'] as String?;
        final durationMs = (metadata['duration_ms'] as num?)?.toInt() ?? 0;

        tracks.add(Track(
          path: entity.path,
          title: title,
          artist: artist,
          album: (rawAlbum != null && rawAlbum.trim().isNotEmpty)
              ? rawAlbum.trim()
              : 'Álbum local',
          duration: Duration(milliseconds: durationMs),
          artwork: artworkData,
        ));
      } catch (_) {
        tracks.add(Track(
          path: entity.path,
          title: parsed['title']!,
          artist: parsed['artist']!,
          album: 'Álbum local',
          duration: Duration.zero,
        ));
      }
    }

    tracks.sort((a, b) => a.title.toLowerCase().compareTo(b.title.toLowerCase()));
    return tracks;
  }

  static String _filenameWithoutExt(String path) {
    final base = path.split(Platform.pathSeparator).last;
    final dot = base.lastIndexOf('.');
    return dot != -1 ? base.substring(0, dot) : base;
  }

  /// Normaliza y extrae artista y título del nombre de archivo (limpiando tags de YouTube / rip)
  static Map<String, String> _parseArtistAndTitle(String filename) {
    var clean = filename
        .replaceAll(RegExp(r'\((?:Official\s*(?:Video|Audio|Music\s*Video)|Video\s*Oficial|Audio\s*Oficial)\)', caseSensitive: false), '')
        .replaceAll(RegExp(r'\[(?:Official\s*(?:Video|Audio|Music\s*Video)|Video\s*Oficial|Audio\s*Oficial)\]', caseSensitive: false), '')
        .replaceAll(RegExp(r'\((?:Video\s*Lyric|Lyric\s*Video|Letra|Lyrics)\)', caseSensitive: false), '')
        .replaceAll(RegExp(r'\[(?:Video\s*Lyric|Lyric\s*Video|Letra|Lyrics)\]', caseSensitive: false), '')
        .replaceAll(RegExp(r'\(Audio\)', caseSensitive: false), '')
        .replaceAll(RegExp(r'\[Audio\]', caseSensitive: false), '')
        .replaceAll(RegExp(r'[\(\[](?:mp3|flac|wav|m4a|aac|ogg|wma)[_\-\s]*\d+k?\w*[\)\]]', caseSensitive: false), '')
        .replaceAll(RegExp(r'[\(\[]\d+p[_\-\w]*[\)\]]', caseSensitive: false), '')
        .replaceAll(RegExp(r'[\(\[](?:1080p|720p|480p|360p|4k|hd|hq)[_\-\w]*[\)\]]', caseSensitive: false), '')
        .trim();

    if (clean.contains(' - ')) {
      final parts = clean.split(' - ');
      final rawArtist = parts[0].trim();
      final artist = rawArtist.replaceAll('_', ', ').replaceAll(RegExp(r'\s+'), ' ').trim();
      final title = parts.sublist(1).join(' - ').trim();
      return {'artist': artist.isNotEmpty ? artist : 'Artista local', 'title': title.isNotEmpty ? title : clean};
    } else if (clean.contains('_ ')) {
      final parts = clean.split('_ ');
      final artist = parts[0].trim();
      final title = parts.sublist(1).join('_ ').trim();
      return {'artist': artist.isNotEmpty ? artist : 'Artista local', 'title': title.isNotEmpty ? title : clean};
    }

    return {'artist': 'Artista local', 'title': clean};
  }
}
