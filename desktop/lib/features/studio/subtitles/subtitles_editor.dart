// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:io';

import 'package:flutter/material.dart';

import 'srt_document.dart';

/// Revisión de los subtítulos antes de montarlos: corregir texto y tiempos.
class SubtitlesEditor extends StatefulWidget {
  final String path;
  const SubtitlesEditor({super.key, required this.path});

  @override
  State<SubtitlesEditor> createState() => _SubtitlesEditorState();
}

class _SubtitlesEditorState extends State<SubtitlesEditor> {
  List<SrtCue>? _cues;
  String _error = '';

  @override
  void initState() {
    super.initState();
    File(widget.path).readAsString().then(
      (text) {
        if (mounted) setState(() => _cues = parseSrt(text));
      },
      onError: (Object e) {
        if (mounted) setState(() => _error = 'No se pudo leer: $e');
      },
    );
  }

  Future<void> _save() async {
    final bad = _cues!.indexWhere((c) => !isValidSrtTime(c.time));
    if (bad >= 0) {
      setState(() => _error = 'Tiempo mal escrito en el subtítulo ${bad + 1}');
      return;
    }
    try {
      await File(widget.path).writeAsString(buildSrt(_cues!));
      if (mounted) Navigator.pop(context);
    } catch (e) {
      setState(() => _error = 'No se pudo guardar: $e');
    }
  }

  @override
  Widget build(BuildContext context) {
    final cues = _cues;
    return AlertDialog(
      title: const Text('Revisar subtítulos'),
      content: SizedBox(
        width: 620,
        height: 520,
        child: Column(children: [
          if (_error.isNotEmpty)
            Text(_error, style: TextStyle(color: Theme.of(context).colorScheme.error)),
          Expanded(
            child: cues == null
                ? const Center(child: CircularProgressIndicator())
                : ListView.builder(
                    itemCount: cues.length,
                    itemBuilder: (_, i) => Column(
                      key: ObjectKey(cues[i]),
                      children: [
                        TextFormField(
                          initialValue: cues[i].time,
                          style: const TextStyle(fontSize: 11),
                          decoration: InputDecoration(prefixText: '${i + 1}.  '),
                          onChanged: (v) => cues[i].time = v,
                        ),
                        TextFormField(
                          initialValue: cues[i].text,
                          maxLines: null,
                          onChanged: (v) => cues[i].text = v,
                        ),
                        const SizedBox(height: 14),
                      ],
                    ),
                  ),
          ),
        ]),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Descartar')),
        FilledButton(onPressed: cues == null ? null : _save, child: const Text('Guardar')),
      ],
    );
  }
}
