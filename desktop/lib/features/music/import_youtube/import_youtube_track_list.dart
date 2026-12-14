import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Lista con casillas de las canciones detectadas en el enlace.
class ImportYouTubeTrackList extends StatelessWidget {
  final List<Map<String, dynamic>> tracks;
  final Set<int> selected;
  final void Function(int index, bool isSelected) onChanged;

  const ImportYouTubeTrackList({
    super.key,
    required this.tracks,
    required this.selected,
    required this.onChanged,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      decoration: BoxDecoration(
        color: c.surfaceLight.withOpacity(0.5),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.surfaceLight),
      ),
      child: ListView.builder(
        itemCount: tracks.length,
        padding: const EdgeInsets.symmetric(vertical: 4),
        itemBuilder: (ctx, idx) {
          final t = tracks[idx];
          final isSelected = selected.contains(idx);
          final durationSec = ((t['duration_ms'] as int?) ?? 0) ~/ 1000;
          final durationStr = durationSec > 0
              ? '${durationSec ~/ 60}:${(durationSec % 60).toString().padLeft(2, '0')}'
              : '--:--';

          return CheckboxListTile(
            value: isSelected,
            dense: true,
            activeColor: c.primary,
            contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 0),
            title: Text(
              t['title'] as String? ?? 'Sin título',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                color: isSelected ? c.textPrimary : c.textMuted,
                fontSize: 13,
                fontWeight: isSelected ? FontWeight.w500 : FontWeight.normal,
              ),
            ),
            subtitle: Text(
              t['artist'] as String? ?? 'Artista desconocido',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(color: c.textMuted, fontSize: 11.5),
            ),
            secondary: Text(
              durationStr,
              style: TextStyle(color: c.textMuted, fontSize: 11.5),
            ),
            onChanged: (val) => onChanged(idx, val == true),
          );
        },
      ),
    );
  }
}
