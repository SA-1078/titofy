// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/services/api_service.dart';
import '../../../core/services/library_service.dart';
import '../../../core/services/notification_service.dart';
import '../../../core/theme/colors.dart';
import 'youtube_result_tile.dart';

/// Resultados de YouTube para [query], con descarga a la carpeta de música
/// (se añade a la biblioteca al terminar). Busca al montarse.
class YouTubeSearchResults extends StatefulWidget {
  final String query;
  const YouTubeSearchResults({super.key, required this.query});

  @override
  State<YouTubeSearchResults> createState() => _YouTubeSearchResultsState();
}

class _YouTubeSearchResultsState extends State<YouTubeSearchResults> {
  bool _loading = true;
  String? _error;
  List<Map<String, dynamic>> _results = [];
  final Map<String, YouTubeResultState> _states = {};

  @override
  void initState() {
    super.initState();
    _search();
  }

  Future<void> _search() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final res = await context.read<ApiService>().searchYouTube(widget.query);
      if (!mounted) return;
      setState(() {
        _results = res;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = e.toString().replaceFirst('Exception: ', '');
        _loading = false;
      });
    }
  }

  Future<void> _download(Map<String, dynamic> t) async {
    final id = '${t['id']}';
    final api = context.read<ApiService>();
    final library = context.read<LibraryService>();
    final notifs = context.read<NotificationService>();
    final folder = library.effectiveMusicFolder;
    setState(() => _states[id] = YouTubeResultState.downloading);
    try {
      final res = await api.downloadYouTubeTrack(
        videoId: id,
        title: t['title'] as String?,
        artist: t['artist'] as String?,
        targetFolder: folder,
      );
      if (res == null || res['file_path'] == null) throw Exception('Sin archivo descargado');
      await library.scanFolder(folder);
      notifs.add(
        title: 'Canción descargada',
        message: '"${t['title']}" guardada en $folder',
        type: NotificationType.download,
        filePath: res['file_path'] as String,
      );
      if (mounted) setState(() => _states[id] = YouTubeResultState.done);
    } catch (e) {
      debugPrint('[YouTubeSearch] Error descargando $id: $e');
      if (mounted) setState(() => _states[id] = YouTubeResultState.failed);
    }
  }

  @override
  Widget build(BuildContext context) => _body(context.colors);

  Widget _body(dynamic c) {
    if (_loading) {
      return const Padding(
        padding: EdgeInsets.all(40),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    if (_error != null) {
      return Padding(
        padding: const EdgeInsets.all(24),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          Text(_error!, textAlign: TextAlign.center, style: TextStyle(color: c.textSecondary, fontSize: 12)),
          const SizedBox(height: 12),
          OutlinedButton.icon(onPressed: _search, icon: const Icon(Icons.refresh_rounded), label: const Text('Reintentar')),
        ]),
      );
    }
    if (_results.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(32),
        child: Center(child: Text('YouTube no devolvió resultados.', style: TextStyle(color: c.textSecondary))),
      );
    }
    return ListView.builder(
      itemCount: _results.length,
      itemBuilder: (_, i) {
        final t = _results[i];
        final state = _states['${t['id']}'] ?? YouTubeResultState.idle;
        return YouTubeResultTile(track: t, state: state, onDownload: () => _download(t));
      },
    );
  }
}
