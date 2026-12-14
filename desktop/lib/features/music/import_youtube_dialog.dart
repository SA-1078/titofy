import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../core/theme/colors.dart';
import '../../core/services/api_service.dart';
import '../../core/services/database_service.dart';
import 'import_youtube/import_youtube_actions.dart';
import 'import_youtube/import_youtube_error_banner.dart';
import 'import_youtube/import_youtube_header.dart';
import 'import_youtube/import_youtube_summary.dart';
import 'import_youtube/import_youtube_track_list.dart';
import 'import_youtube/import_youtube_url_input.dart';

/// Diálogo modal interactivo para importar playlists y vídeos desde YouTube / YouTube Music
class ImportYouTubeDialog extends StatefulWidget {
  const ImportYouTubeDialog({super.key});

  static Future<PlaylistModel?> show(BuildContext context) {
    return showDialog<PlaylistModel>(
      context: context,
      barrierColor: Colors.black.withOpacity(0.65),
      builder: (ctx) => const ImportYouTubeDialog(),
    );
  }

  @override
  State<ImportYouTubeDialog> createState() => _ImportYouTubeDialogState();
}

class _ImportYouTubeDialogState extends State<ImportYouTubeDialog> {
  final TextEditingController _urlCtrl = TextEditingController();
  final TextEditingController _nameCtrl = TextEditingController();

  bool _isAnalyzing = false;
  bool _isImporting = false;
  String? _errorMessage;

  Map<String, dynamic>? _extractedData;
  List<Map<String, dynamic>> _extractedTracks = [];
  Set<int> _selectedIndices = {};
  PlaylistModel? _existingDuplicate;

  @override
  void dispose() {
    _urlCtrl.dispose();
    _nameCtrl.dispose();
    super.dispose();
  }

  Future<void> _analyzeUrl() async {
    final rawUrl = _urlCtrl.text.trim();
    if (rawUrl.isEmpty) {
      setState(() => _errorMessage = 'Por favor ingresa un enlace de YouTube o YouTube Music');
      return;
    }

    setState(() {
      _isAnalyzing = true;
      _errorMessage = null;
      _extractedData = null;
      _extractedTracks = [];
      _selectedIndices = {};
      _existingDuplicate = null;
    });

    try {
      final api = context.read<ApiService>();
      final db = context.read<DatabaseService>();
      final data = await api.extractYouTubePlaylist(rawUrl);

      if (!mounted) return;

      if (data == null || data['tracks'] == null || (data['tracks'] as List).isEmpty) {
        throw Exception('No se encontraron canciones en el enlace proporcionado.');
      }

      final tracks = List<Map<String, dynamic>>.from(data['tracks']);
      final canonicalUrl = data['canonical_url'] as String? ?? rawUrl;
      final defaultTitle = data['title'] as String? ?? 'Playlist de YouTube';

      // Verificar duplicados existentes en SQLite
      final duplicate = db.findPlaylistBySourceUrl(canonicalUrl);

      setState(() {
        _isAnalyzing = false;
        _extractedData = data;
        _extractedTracks = tracks;
        _selectedIndices = Set<int>.from(List.generate(tracks.length, (i) => i));
        _nameCtrl.text = defaultTitle;
        _existingDuplicate = duplicate;
      });
    } catch (e) {
      String msg = e.toString().replaceFirst('Exception: ', '');
      if (msg.contains('SocketException') || msg.contains('Connection refused')) {
        msg = 'No se pudo conectar con el motor local de Titofy. Verifica que el backend esté activo.';
      }
      if (!mounted) return;
      setState(() {
        _isAnalyzing = false;
        _errorMessage = msg;
      });
    }
  }

  Future<void> _confirmImport() async {
    if (_extractedData == null || _selectedIndices.isEmpty) return;

    final name = _nameCtrl.text.trim();
    if (name.isEmpty) {
      setState(() => _errorMessage = 'La lista debe tener un nombre');
      return;
    }

    final selectedTracks = _selectedIndices.map((i) => _extractedTracks[i]).toList();
    final canonicalUrl = _extractedData!['canonical_url'] as String? ?? _urlCtrl.text.trim();

    setState(() {
      _isImporting = true;
      _errorMessage = null;
    });

    try {
      final db = context.read<DatabaseService>();
      final created = db.importYouTubePlaylist(
        name: name,
        sourceUrl: canonicalUrl,
        description: 'Importada desde YouTube (${selectedTracks.length} canciones)',
        tracks: selectedTracks,
      );

      if (created != null) {
        if (mounted) {
          Navigator.of(context).pop(created);
        }
      } else {
        throw Exception('No se pudo guardar la lista de reproducción en SQLite');
      }
    } catch (e) {
      setState(() {
        _isImporting = false;
        _errorMessage = 'Error al guardar la lista: $e';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;

    return Dialog(
      backgroundColor: c.surface,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20)),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 580, maxHeight: 680),
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // ── Encabezado ────────────────────────────────────────────────
              const ImportYouTubeHeader(),
              const SizedBox(height: 20),

              // ── Campo de URL o Vista Previa ────────────────────────────────
              if (_extractedData == null)
                ImportYouTubeUrlInput(
                  urlCtrl: _urlCtrl,
                  isAnalyzing: _isAnalyzing,
                  onAnalyze: _analyzeUrl,
                )
              else
                ImportYouTubeSummary(
                  nameCtrl: _nameCtrl,
                  duplicate: _existingDuplicate,
                  selectedCount: _selectedIndices.length,
                  totalCount: _extractedTracks.length,
                  onToggleAll: () {
                    setState(() {
                      if (_selectedIndices.length == _extractedTracks.length) {
                        _selectedIndices.clear();
                      } else {
                        _selectedIndices = Set<int>.from(List.generate(_extractedTracks.length, (i) => i));
                      }
                    });
                  },
                ),

              // ── Mensaje de error si aplica ─────────────────────────────────
              if (_errorMessage != null) ...[
                const SizedBox(height: 12),
                ImportYouTubeErrorBanner(message: _errorMessage!),
              ],

              // ── Lista de canciones detectadas ──────────────────────────────
              if (_extractedTracks.isNotEmpty) ...[
                const SizedBox(height: 8),
                Expanded(
                  child: ImportYouTubeTrackList(
                    tracks: _extractedTracks,
                    selected: _selectedIndices,
                    onChanged: (idx, isSelected) {
                      setState(() {
                        if (isSelected) {
                          _selectedIndices.add(idx);
                        } else {
                          _selectedIndices.remove(idx);
                        }
                      });
                    },
                  ),
                ),
              ],

              const SizedBox(height: 16),

              // ── Botones de acción ──────────────────────────────────────────
              ImportYouTubeActions(
                hasData: _extractedData != null,
                isImporting: _isImporting,
                selectedCount: _selectedIndices.length,
                onConfirm: _confirmImport,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
