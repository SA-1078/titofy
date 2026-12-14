// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Estado de descarga de un resultado de YouTube.
enum YouTubeResultState { idle, downloading, done, failed }

/// Fila de un resultado de búsqueda de YouTube con su botón de descarga.
class YouTubeResultTile extends StatelessWidget {
  final Map<String, dynamic> track;
  final YouTubeResultState state;
  final VoidCallback? onDownload;

  const YouTubeResultTile({
    super.key,
    required this.track,
    required this.state,
    required this.onDownload,
  });

  static String formatDuration(int ms) {
    final s = ms ~/ 1000;
    if (s <= 0) return '--:--';
    final h = s ~/ 3600;
    final m = (s % 3600) ~/ 60;
    final sec = (s % 60).toString().padLeft(2, '0');
    return h > 0 ? '$h:${m.toString().padLeft(2, '0')}:$sec' : '$m:$sec';
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final thumb = track['thumbnail'] as String?;
    final durationMs = (track['duration_ms'] as num?)?.toInt() ?? 0;
    return ListTile(
      dense: true,
      leading: ClipRRect(
        borderRadius: BorderRadius.circular(8),
        child: SizedBox(
          width: 56,
          height: 40,
          child: thumb == null
              ? Container(color: c.surfaceLight, child: Icon(Icons.music_note_rounded, color: c.textMuted))
              : Image.network(
                  thumb,
                  fit: BoxFit.cover,
                  errorBuilder: (_, __, ___) =>
                      Container(color: c.surfaceLight, child: Icon(Icons.music_note_rounded, color: c.textMuted)),
                ),
        ),
      ),
      title: Text(
        '${track['title'] ?? ''}',
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: c.textPrimary),
      ),
      subtitle: Text(
        '${track['artist'] ?? ''}  ·  ${formatDuration(durationMs)}',
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: TextStyle(fontSize: 11, color: c.textSecondary),
      ),
      trailing: _trailing(c),
    );
  }

  Widget _trailing(dynamic c) {
    switch (state) {
      case YouTubeResultState.downloading:
        return const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2));
      case YouTubeResultState.done:
        return const Tooltip(message: 'En tu biblioteca', child: Icon(Icons.check_circle_rounded, color: Color(0xFF2E7D32)));
      case YouTubeResultState.failed:
        return IconButton(
          tooltip: 'Reintentar',
          icon: const Icon(Icons.refresh_rounded, color: Colors.redAccent),
          onPressed: onDownload,
        );
      case YouTubeResultState.idle:
        return IconButton(
          tooltip: 'Descargar a tu biblioteca',
          icon: Icon(Icons.download_rounded, color: c.primary),
          onPressed: onDownload,
        );
    }
  }
}
