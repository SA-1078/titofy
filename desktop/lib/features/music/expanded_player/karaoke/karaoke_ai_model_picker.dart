import 'package:flutter/material.dart';
import 'package:provider/provider.dart';

import '../../../../core/services/api_service.dart';
import '../../../../core/services/lyrics_service.dart';
import '../../../../core/theme/colors.dart';

/// Se muestra en el Karaoke cuando no hay letra en internet: deja elegir, entre los
/// modelos Whisper ya descargados, cuál usar para transcribir la canción.
class KaraokeAiModelPicker extends StatefulWidget {
  final String audioPath;
  final LyricsService lyrics;

  const KaraokeAiModelPicker({
    super.key,
    required this.audioPath,
    required this.lyrics,
  });

  @override
  State<KaraokeAiModelPicker> createState() => _KaraokeAiModelPickerState();
}

class _KaraokeAiModelPickerState extends State<KaraokeAiModelPicker> {
  List<Map<String, dynamic>>? _models; // solo los descargados
  String? _selected;

  @override
  void initState() {
    super.initState();
    _loadModels();
  }

  Future<void> _loadModels() async {
    final all = await context.read<ApiService>().getModels();
    if (!mounted) return;
    final downloaded = all.where((m) => m['downloaded'] == true).toList();
    setState(() {
      _models = downloaded;
      // Sin elección previa: se propone el más potente, pero el usuario decide.
      for (final id in const ['turbo', 'small', 'base']) {
        if (downloaded.any((m) => m['id']?.toString() == id)) {
          _selected = id;
          break;
        }
      }
      _selected ??= downloaded.isEmpty ? null : downloaded.first['id']?.toString();
    });
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final models = _models;
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 460),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.lyrics_outlined, size: 42, color: c.textMuted),
            const SizedBox(height: 14),
            Text(
              'No se encontró letra en internet para esta música',
              textAlign: TextAlign.center,
              style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800, color: c.textPrimary),
            ),
            const SizedBox(height: 6),
            Text(
              'Se usará IA local en su lugar. Elige un modelo disponible:',
              textAlign: TextAlign.center,
              style: TextStyle(fontSize: 12.5, color: c.textSecondary),
            ),
            const SizedBox(height: 16),
            if (models == null)
              const CircularProgressIndicator(strokeWidth: 2)
            else if (models.isEmpty)
              Text(
                'No hay modelos de IA descargados. Descarga uno desde IA Studio.',
                textAlign: TextAlign.center,
                style: TextStyle(fontSize: 12.5, color: c.textMuted),
              )
            else ...[
              for (final m in models) _modelTile(c, m),
              const SizedBox(height: 14),
              FilledButton.icon(
                onPressed: _selected == null
                    ? null
                    : () => widget.lyrics.regenerateWithAI(widget.audioPath, model: _selected!),
                icon: const Icon(Icons.auto_awesome_rounded, size: 16),
                label: const Text('Transcribir con IA'),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _modelTile(dynamic c, Map<String, dynamic> m) {
    final id = m['id']?.toString() ?? '';
    final selected = id == _selected;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: () => setState(() => _selected = id),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(12),
            color: selected ? c.primary.withValues(alpha: 0.12) : c.surface,
            border: Border.all(color: selected ? c.primary : c.glassBorder),
          ),
          child: Row(
            children: [
              Icon(
                selected ? Icons.radio_button_checked : Icons.radio_button_off,
                size: 18,
                color: selected ? c.primary : c.textMuted,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      '${m['name'] ?? id}  ·  ${m['size'] ?? ''}',
                      style: TextStyle(fontSize: 13, fontWeight: FontWeight.w700, color: c.textPrimary),
                    ),
                    if ('${m['description'] ?? ''}'.isNotEmpty)
                      Text(
                        '${m['description']}',
                        style: TextStyle(fontSize: 11.5, color: c.textSecondary),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
