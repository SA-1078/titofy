import 'dart:async';
import 'package:flutter/material.dart';
import 'package:file_picker/file_picker.dart';
import 'package:provider/provider.dart';
import '../../core/theme/colors.dart';
import '../../core/services/api_service.dart';
import '../../core/services/player_service.dart';
import '../../core/services/lyrics_service.dart';
import '../../core/services/notification_service.dart';
import '../../core/services/library_service.dart';
import 'widgets/studio_header.dart';
import 'widgets/studio_audio_card.dart';
import 'widgets/studio_strategy_card.dart';
import 'widgets/studio_control_card.dart';
import 'widgets/studio_responsive_row.dart';
import 'widgets/studio_results_card.dart';
import 'studio_helpers.dart';
import 'studio_model_guard.dart';
import 'studio_poll.dart';

/// Estudio de Inteligencia Artificial para Transcripción y Alineación
class StudioPage extends StatefulWidget {
  const StudioPage({super.key});

  @override
  State<StudioPage> createState() => _StudioPageState();
}

class _StudioPageState extends State<StudioPage> with AutomaticKeepAliveClientMixin {
  @override
  bool get wantKeepAlive => true;
  String? _selectedFilePath;
  String _selectedModel = 'small';
  String _selectedLanguage = 'auto';
  String _selectedMode = 'hybrid'; // 'hybrid', 'ai_only', 'online_only', 'align'
  bool _isProcessing = false;
  int _runId = 0; // invalida sondeos de ejecuciones canceladas
  double _progressValue = 0.0;
  String _currentStatusText = 'Listo para procesar';
  List<dynamic> _resultLines = [];
  String? _resultSource;
  final TextEditingController _customLyricsCtrl = TextEditingController();
  final TextEditingController _artistCtrl = TextEditingController();
  final TextEditingController _titleCtrl = TextEditingController();
  Map<String, Map<String, dynamic>> _modelsInfo = {};

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _loadModelsInfo());
  }

  @override
  void dispose() {
    _customLyricsCtrl.dispose();
    _artistCtrl.dispose();
    _titleCtrl.dispose();
    super.dispose();
  }

  Future<void> _loadModelsInfo() async {
    try {
      final map = await fetchStudioModelsInfo(context.read<ApiService>());
      if (mounted && map != null) setState(() => _modelsInfo = map);
    } catch (_) {}
  }

  Future<void> _pickAudioFile() async {
    final res = await FilePicker.platform.pickFiles(
      type: FileType.custom,
      allowedExtensions: kStudioAudioExtensions,
      dialogTitle: 'Selecciona una pista para IA Studio',
    );
    if (res != null && res.files.single.path != null) {
      final path = res.files.single.path!;
      final player = context.read<PlayerService>();
      setState(() {
        _selectedFilePath = path;
        _currentStatusText = 'Archivo seleccionado: ${res.files.single.name}';
        if (player.currentTrack != null && player.currentTrack!.path == path) {
          _artistCtrl.text = player.currentTrack!.artist;
          _titleCtrl.text = player.currentTrack!.title;
        } else {
          final (artist, title) = parseStudioFileName(res.files.single.name);
          if (artist != null) _artistCtrl.text = artist;
          _titleCtrl.text = title;
        }
      });
    }
  }

  void _useCurrentTrack() {
    final player = context.read<PlayerService>();
    if (player.currentTrack != null) {
      setState(() {
        _selectedFilePath = player.currentTrack!.path;
        _artistCtrl.text = player.currentTrack!.artist;
        _titleCtrl.text = player.currentTrack!.title;
        _currentStatusText =
            'Pista cargada: ${player.currentTrack!.artist} - ${player.currentTrack!.title}';
      });
    }
  }

  Future<void> _processAudio(ApiService api) async {
    if (_selectedFilePath == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Por favor, selecciona un archivo de audio primero'),
          backgroundColor: AppColors.error,
        ),
      );
      return;
    }

    // Si la pista proviene de YouTube, descargar automáticamente antes de procesar con Whisper
    if (_selectedFilePath!.startsWith('youtube:')) {
      setState(() {
        _isProcessing = true;
        _progressValue = 0.10;
        _currentStatusText = 'Descargando audio de YouTube a tu biblioteca...';
        _resultLines = [];
      });

      final lib = context.read<LibraryService>();
      final targetFolder = lib.effectiveMusicFolder;
      try {
        final dlRes = await api.downloadYouTubeTrack(
          videoId: _selectedFilePath!,
          title: _titleCtrl.text.isNotEmpty ? _titleCtrl.text : null,
          artist: _artistCtrl.text.isNotEmpty ? _artistCtrl.text : null,
          targetFolder: targetFolder,
        );
        if (dlRes != null && dlRes['file_path'] != null) {
          final localPath = dlRes['file_path'] as String;
          _selectedFilePath = localPath;
          lib.scanFolder(targetFolder);
          notifyStudio(
            context,
            title: 'Descarga de YouTube completada',
            message: '${dlRes['title'] ?? 'Pista'} guardada en $targetFolder',
            type: NotificationType.download,
            filePath: localPath,
          );
        }
      } catch (e) {
        if (_selectedMode != 'online_only') {
          setState(() {
            _isProcessing = false;
            _currentStatusText = 'Error descargando pista de YouTube: $e';
          });
          return;
        }
      }
    }

    if (_selectedMode != 'online_only' &&
        !await ensureStudioModelAvailable(context, api, _selectedModel)) {
      if (!mounted) return;
      setState(() {
        _isProcessing = false;
        _currentStatusText =
            'El modelo ${_selectedModel.toUpperCase()} no está descargado. Descárgalo o elige otro.';
      });
      return;
    }

    _runId++;
    setState(() {
      _isProcessing = true;
      _progressValue = 0.20;
      _currentStatusText = 'Conectando con motor de IA local...';
      _resultLines = [];
    });

    try {
      if (_selectedMode == 'align') {
        if (_customLyricsCtrl.text.trim().isEmpty) {
          throw Exception(
              'Por favor pega o escribe la letra de la canción antes de iniciar Forced Alignment.');
        }
        setState(() {
          _progressValue = 0.35;
          _currentStatusText = 'Enviando audio y texto para Forced Alignment...';
        });

        final taskId = await api.align(
          audioPath: _selectedFilePath!,
          lyricsText: _customLyricsCtrl.text.trim(),
          model: _selectedModel,
          language: _selectedLanguage == 'auto' ? 'es' : _selectedLanguage,
        );

        if (taskId != null) {
          await _pollTask(api, taskId);
        } else {
          throw Exception('No se pudo iniciar la tarea de alineación en el backend');
        }
      } else {
        setState(() {
          _progressValue = 0.25;
          _currentStatusText = studioInitialStatus(_selectedMode);
        });

        Map<String, dynamic>? res;
        if (_selectedMode == 'ai_only') {
          final taskId = await api.transcribe(
            audioPath: _selectedFilePath!,
            model: _selectedModel,
            language: _selectedLanguage == 'auto' ? 'es' : _selectedLanguage,
          );
          if (taskId != null) {
            await _pollTask(api, taskId);
            return;
          } else {
            throw Exception('No se pudo iniciar la transcripción con Whisper');
          }
        } else {
          final songTitle = _titleCtrl.text.trim();
          final artistName = _artistCtrl.text.trim();

          res = await api.resolveLyrics(
            audioPath: _selectedFilePath!,
            title: songTitle.isNotEmpty ? songTitle : null,
            artist: artistName.isNotEmpty ? artistName : null,
            mode: _selectedMode,
            model: _selectedModel,
            language: _selectedLanguage == 'auto' ? 'es' : _selectedLanguage,
          );
        }

        if (res != null) {
          final displaySource = resolveStudioDisplaySource(res);
          setState(() {
            _progressValue = 1.0;
            _resultLines = res?['lines'] as List? ?? [];
            _resultSource = displaySource;
            _currentStatusText = '¡Proceso completado! (${_resultLines.length} líneas generadas)';
          });

          final trackName = studioTrackName(
            title: _titleCtrl.text,
            artist: _artistCtrl.text,
            filePath: _selectedFilePath,
          );

          notifyStudio(
            context,
            title: 'Sincronización IA completada',
            message: '$trackName (${_resultLines.length} líneas generadas con $displaySource)',
            type: NotificationType.lyrics,
            filePath: _selectedFilePath,
          );

          if (!mounted) return;
          try {
            final player = context.read<PlayerService>();
            if (player.currentTrack != null && player.currentTrack!.path == _selectedFilePath) {
              context.read<LyricsService>().applyResolvedResponse(res);
            }
          } catch (_) {}
        } else {
          throw Exception('No se obtuvieron resultados para los parámetros seleccionados');
        }
      }
    } catch (e) {
      final cleanMsg = humanizeStudioError(e);
      notifyStudio(
        context,
        title: 'Error en proceso de IA',
        message: cleanMsg,
        type: NotificationType.error,
        filePath: _selectedFilePath,
      );
      if (mounted) {
        setState(() {
          _currentStatusText = 'Error: $cleanMsg';
          _progressValue = 0.0;
        });
      }
    } finally {
      if (mounted) {
        setState(() => _isProcessing = false);
      }
    }
  }

  Future<void> _pollTask(ApiService api, String taskId) async {
    final runId = _runId;
    final done = await pollStudioTask(
      fetch: () => api.status(taskId),
      isActive: () => mounted && _isProcessing && runId == _runId,
      onProgress: (st, prog) => setState(() {
        _progressValue = (prog / 100).clamp(0.1, 0.95);
        _currentStatusText = 'Procesando en segundo plano ($st: ${prog.toInt()}%)...';
      }),
    );
    if (done == null || !mounted) return;

    final result = studioTaskResult(done);
    final trackName = studioTrackName(
      title: _titleCtrl.text,
      artist: _artistCtrl.text,
      filePath: _selectedFilePath,
    );
    notifyStudio(
      context,
      title: 'Alineación IA completada',
      message: '$trackName: letras y audio sincronizados con éxito',
      type: NotificationType.lyrics,
      filePath: _selectedFilePath,
    );
    setState(() {
      _progressValue = 1.0;
      _currentStatusText = '¡Alineación completada exitosamente!';
      if (result != null) {
        _resultLines = result.lines;
        _resultSource = resolveStudioDisplaySource(result.response);
      }
    });
    final track = context.read<PlayerService>().currentTrack;
    if (track != null && track.path == _selectedFilePath) {
      context.read<LyricsService>().applyTaskResult(result?.response, studioTaskOutputPath(done));
    }
  }

  @override
  Widget build(BuildContext context) {
    super.build(context);
    final api = context.watch<ApiService>();
    return Scaffold(
      backgroundColor: Colors.transparent,
      body: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 20),
        physics: const BouncingScrollPhysics(),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            StudioHeader(api: api),

            const SizedBox(height: 22),

            // ── Zona 01: Archivo de Audio (Ancho Completo Superior) ──────────
            StudioAudioCard(
              selectedFilePath: _selectedFilePath,
              artistCtrl: _artistCtrl,
              titleCtrl: _titleCtrl,
              onPickFile: _pickAudioFile,
              onUseCurrentTrack: _useCurrentTrack,
            ),

            const SizedBox(height: 18),

            // ── Zona 02 y Zona 03: Configuración (60%) y Procesamiento (40%) ──
            StudioResponsiveRow(
              strategy: StudioStrategyCard(
                selectedMode: _selectedMode,
                selectedModel: _selectedModel,
                selectedLanguage: _selectedLanguage,
                customLyricsCtrl: _customLyricsCtrl,
                modelsInfo: _modelsInfo,
                onModeChanged: (mode) => setState(() => _selectedMode = mode),
                onModelChanged: (model) => setState(() => _selectedModel = model),
                onLanguageChanged: (lang) => setState(() => _selectedLanguage = lang),
                onRefreshModels: _loadModelsInfo,
              ),
              control: StudioControlCard(
                isProcessing: _isProcessing,
                progressValue: _progressValue,
                currentStatusText: _currentStatusText,
                selectedMode: _selectedMode,
                selectedModel: _selectedModel,
                selectedLanguage: _selectedLanguage,
                api: api,
                onStartProcessing: () => _processAudio(api),
                onCancelProcessing: () {
                  _runId++;
                  setState(() {
                    _isProcessing = false;
                    _progressValue = 0.0;
                    _currentStatusText = 'Cancelado por el usuario';
                  });
                },
              ),
            ),

            // ── Resultados de Letras Sincronizadas ──────────────────────────
            if (_resultLines.isNotEmpty) ...[
              const SizedBox(height: 20),
              StudioResultsCard(
                resultLines: _resultLines,
                resultSource: _resultSource,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
