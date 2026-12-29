// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:desktop_drop/desktop_drop.dart';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';

import '../../../core/services/api_service.dart';
import 'subtitles_controller.dart';
import 'subtitles_editor.dart';

const _videoExtensions = ['mp4', 'mkv', 'webm', 'mov', 'avi'];
const _languages = {
  'auto': 'Detectar idioma',
  'es': 'Español',
  'en': 'Inglés',
  'pt': 'Portugués',
  'fr': 'Francés',
  'it': 'Italiano',
  'de': 'Alemán',
  'ja': 'Japonés',
};

/// Diálogo "Subtítulos de video": elegir archivo, opciones y ver el progreso.
class SubtitlesDialog extends StatelessWidget {
  final ApiService api;

  const SubtitlesDialog({super.key, required this.api});

  static final SubtitlesController _controller = SubtitlesController();

  static Future<void> show(BuildContext context, ApiService api) =>
      showDialog<void>(
        context: context,
        builder: (_) => SubtitlesDialog(api: api),
      );

  Future<void> _pick() async {
    final picked = await FilePicker.platform.pickFiles(
      type: FileType.custom,
      allowedExtensions: _videoExtensions,
    );
    final path = picked?.files.single.path;
    if (path != null) _controller.selectVideo(path);
  }

  void _drop(DropDoneDetails details) {
    if (_controller.running) return;
    for (final file in details.files) {
      if (_videoExtensions.contains(file.path.split('.').last.toLowerCase())) {
        _controller.selectVideo(file.path);
        return;
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = _controller;
    final engine = api.python;
    return AlertDialog(
      title: const Text('Subtítulos de video'),
      content: DropTarget(
        onDragDone: _drop,
        child: SizedBox(
          width: 460,
          child: ListenableBuilder(
            listenable: s,
            builder: (context, _) => Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                OutlinedButton.icon(
                  onPressed: s.running ? null : _pick,
                  icon: const Icon(Icons.video_file_outlined),
                  label: Text(
                    s.videoPath?.split(RegExp(r'[/\\]')).last ??
                        'Arrastra un video o haz clic para elegirlo',
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      child: _dropdown(
                        'Modelo',
                        s.model,
                        const {
                          'base': 'BASE',
                          'small': 'SMALL',
                          'turbo': 'TURBO',
                        },
                        s.running ? null : (v) => s.update(() => s.model = v),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: _dropdown(
                        'Idioma',
                        s.language,
                        _languages,
                        s.running
                            ? null
                            : (v) => s.update(() => s.language = v),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                _dropdown(
                  'Resultado',
                  s.output.name,
                  const {
                    'srt': 'Solo archivo .srt',
                    'pista': 'Video con subtítulos activables (rápido)',
                    'quemar': 'Video con subtítulos fijos en la imagen',
                  },
                  s.running
                      ? null
                      : (v) => s.update(
                          () => s.output = SubtitleOutput.values.byName(v),
                        ),
                ),
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: const Text('Filtro de voz'),
                  subtitle: const Text(
                    'Menos frases inventadas, pero pierde diálogo sobre música',
                  ),
                  value: s.voiceFilter,
                  onChanged: s.running
                      ? null
                      : (v) => s.update(() => s.voiceFilter = v),
                ),
                if (s.running)
                  LinearProgressIndicator(
                    value: s.progress > 0 ? s.progress : null,
                  ),
                if (s.status.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: SelectableText(s.status),
                  ),
                if (!engine.isReady)
                  const Text(
                    'Necesita el motor de IA Python (backend/instalar_ia.sh).',
                  ),
                if (!s.running && s.srtPath != null)
                  Wrap(
                    spacing: 8,
                    children: [
                      TextButton.icon(
                        onPressed: () => showDialog<void>(
                          context: context,
                          builder: (_) => SubtitlesEditor(path: s.srtPath!),
                        ),
                        icon: const Icon(Icons.edit_note),
                        label: const Text('Revisar subtítulos'),
                      ),
                      if (s.output != SubtitleOutput.srt)
                        TextButton.icon(
                          onPressed: () =>
                              s.start(engine, reviewedSrt: s.srtPath),
                          icon: const Icon(Icons.movie_creation_outlined),
                          label: const Text('Montar en el video'),
                        ),
                    ],
                  ),
              ],
            ),
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cerrar'),
        ),
        ListenableBuilder(
          listenable: s,
          builder: (context, _) => s.running
              ? FilledButton.tonal(
                  onPressed: () => s.cancel(engine),
                  child: const Text('Cancelar'),
                )
              : FilledButton(
                  onPressed: s.videoPath == null || !engine.isReady
                      ? null
                      : () => s.start(engine),
                  child: const Text('Generar'),
                ),
        ),
      ],
    );
  }

  Widget _dropdown(
    String label,
    String value,
    Map<String, String> items,
    ValueChanged<String>? onChanged,
  ) => DropdownButtonFormField<String>(
    value: value,
    isExpanded: true,
    decoration: InputDecoration(labelText: label),
    items: [
      for (final e in items.entries)
        DropdownMenuItem(
          value: e.key,
          child: Text(e.value, overflow: TextOverflow.ellipsis),
        ),
    ],
    onChanged: onChanged == null ? null : (v) => onChanged(v!),
  );
}
