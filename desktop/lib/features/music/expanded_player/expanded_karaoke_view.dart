// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/player_service.dart';
import '../../../core/services/lyrics_service.dart';
import '../../visualizer/spectrum_controller.dart';
import 'karaoke/karaoke_ai_model_picker.dart';
import 'karaoke/karaoke_artwork_column.dart';
import 'karaoke/karaoke_empty_state.dart';
import 'karaoke/karaoke_lyrics_actions.dart';
import 'karaoke/karaoke_loading_view.dart';
import 'karaoke/karaoke_row.dart';
import 'karaoke/karaoke_visualizer_panel.dart';

/// Vista interactiva de Karaoke Continuo con motor de animación de un solo
/// ticker y cero `saveLayer` (sin `Opacity`, sin cambio de `fontWeight`/tamaño
/// y sin reconstruir el `ListView` al cambiar de línea).
class ExpandedKaraokeView extends StatefulWidget {
  final PlayerService player;
  final LyricsService lyrics;
  final SpectrumController spectrumController;
  final ScrollController scrollCtrl;
  final bool forceShowLyrics;
  final bool forceShowVisualizer;
  final VoidCallback onToggleForceLyrics;
  final VoidCallback onToggleForceVisualizer;

  const ExpandedKaraokeView({
    super.key,
    required this.player,
    required this.lyrics,
    required this.spectrumController,
    required this.scrollCtrl,
    required this.forceShowLyrics,
    required this.forceShowVisualizer,
    required this.onToggleForceLyrics,
    required this.onToggleForceVisualizer,
  });

  @override
  State<ExpandedKaraokeView> createState() => _ExpandedKaraokeViewState();
}

class _ExpandedKaraokeViewState extends State<ExpandedKaraokeView>
    with SingleTickerProviderStateMixin {
  static const double _itemHeight = 58.0;

  /// Posición visual de un índice de línea: antes de la primera línea (-1)
  /// ninguna fila queda resaltada y la vista se queda arriba.
  static double _visualFor(int index) => index < 0 ? -1.0 : index.toDouble();

  late final AnimationController _transitionCtrl;
  late final ValueNotifier<double> _visualIndex;
  double _fromIndex = 0.0;
  double _toIndex = 0.0;
  int _lastTargetIndex = -1;
  String? _lastTrackPath;
  DateTime? _userScrollUntil;

  @override
  void initState() {
    super.initState();
    final initial = _visualFor(widget.lyrics.currentIndex);
    _fromIndex = _toIndex = initial;
    _lastTargetIndex = widget.lyrics.currentIndex;
    _lastTrackPath = widget.player.currentTrack?.path;
    _visualIndex = ValueNotifier<double>(initial);

    // Curva S suave (`easeInOutCubic`): derivada 0 al inicio y al final,
    // elimina el golpe brusco del primer cuadro y mantiene fluidez uniforme.
    _transitionCtrl = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 420),
    )..addListener(_onTransitionTick);

    widget.lyrics.addListener(_onLyricsChanged);

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _syncScrollImmediate();
    });
  }

  @override
  void didUpdateWidget(covariant ExpandedKaraokeView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.lyrics, widget.lyrics)) {
      oldWidget.lyrics.removeListener(_onLyricsChanged);
      widget.lyrics.addListener(_onLyricsChanged);
    }
    final currentPath = widget.player.currentTrack?.path;
    if (oldWidget.player.currentTrack?.path != currentPath) {
      _lastTrackPath = currentPath;
      _lastTargetIndex = -1;
      _userScrollUntil = null;
      // Pista nueva: no dejar resaltada la línea de la anterior.
      _transitionCtrl.stop();
      _fromIndex = _toIndex = -1.0;
      _visualIndex.value = -1.0;
      _applyAutoScroll(-1.0);
      _onLyricsChanged();
    }
  }

  @override
  void dispose() {
    widget.lyrics.removeListener(_onLyricsChanged);
    _transitionCtrl
      ..removeListener(_onTransitionTick)
      ..dispose();
    _visualIndex.dispose();
    super.dispose();
  }

  void _onTransitionTick() {
    final eased = Curves.easeInOutCubic.transform(_transitionCtrl.value);
    final v = _fromIndex + (_toIndex - _fromIndex) * eased;
    _visualIndex.value = v;
    _applyAutoScroll(v);
  }

  void _applyAutoScroll(double indexPos) {
    if (!widget.scrollCtrl.hasClients) return;
    final until = _userScrollUntil;
    if (until != null && DateTime.now().isBefore(until)) return;
    final maxExtent = widget.scrollCtrl.position.maxScrollExtent;
    final target = (indexPos * _itemHeight).clamp(0.0, maxExtent);
    if ((widget.scrollCtrl.offset - target).abs() > 0.25) {
      widget.scrollCtrl.jumpTo(target);
    }
  }

  void _syncScrollImmediate() {
    final lyrics = widget.lyrics;
    if (lyrics.lines.isEmpty) return;
    final visual = _visualFor(lyrics.currentIndex);
    _fromIndex = _toIndex = visual;
    _lastTargetIndex = lyrics.currentIndex;
    _visualIndex.value = visual;
    _applyAutoScroll(visual);
  }

  void _onLyricsChanged() {
    if (!mounted) return;
    final lyrics = widget.lyrics;
    final trackPath = widget.player.currentTrack?.path;
    final isMatchingTrack =
        lyrics.loadedAudioPath == null ||
        trackPath == null ||
        lyrics.loadedAudioPath == trackPath;
    if (!isMatchingTrack || lyrics.lines.isEmpty) return;

    final idx = lyrics.currentIndex;
    if (idx >= lyrics.lines.length) return;
    if (idx == _lastTargetIndex && trackPath == _lastTrackPath) return;

    final bool isLargeJump =
        _lastTargetIndex < 0 ||
        (idx - _lastTargetIndex).abs() > 6 ||
        trackPath != _lastTrackPath;

    _lastTargetIndex = idx;
    _lastTrackPath = trackPath;

    if (isLargeJump) {
      _transitionCtrl.stop();
      final visual = _visualFor(idx);
      _fromIndex = _toIndex = visual;
      _visualIndex.value = visual;
      _applyAutoScroll(visual);
    } else {
      _fromIndex = _visualIndex.value;
      _toIndex = _visualFor(idx);
      _transitionCtrl.forward(from: 0.0);
    }
  }

  bool _isInstrumental(List<LyricLine> lines) {
    if (lines.isEmpty) return true;
    final vocalLines = lines.where((l) {
      final t = l.text.trim().toLowerCase();
      return t.isNotEmpty &&
          !t.startsWith('(instrumental') &&
          !t.startsWith('[instrumental') &&
          t != 'instrumental' &&
          t != '(música)' &&
          t != '(musica)' &&
          t != '(solo)' &&
          !t.startsWith('transcripción') &&
          !t.startsWith('transcripcion');
    });
    return vocalLines.length <= 1;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final isDark = c.isDark;
    final player = widget.player;
    final lyrics = widget.lyrics;

    if (player.currentTrack == null ||
        player.currentTitle.isEmpty ||
        player.currentTitle == 'Sin reproducción') {
      return const KaraokeEmptyState();
    }

    // Columna izquierda aislada en RepaintBoundary (ver KaraokeArtworkColumn).
    final leftArtworkColumn = Expanded(
      flex: 4,
      child: KaraokeArtworkColumn(player: player),
    );

    // Selector reacciona SOLO cuando cambia la lista de letras o el estado de
    // carga — NUNCA al cambiar `currentIndex`. Así el ListView jamás se
    // reconstruye en el primer cuadro de cambio de verso.
    return Row(
      children: [
        leftArtworkColumn,
        Expanded(
          flex: 6,
          child: Selector<LyricsService, (bool, String, String?, List<LyricLine>, bool)>(
            selector: (_, l) =>
                (l.isLoading, l.statusMessage, l.loadedAudioPath, l.lines,
                l.needsAiModelChoice),
            builder: (context, state, _) {
              final (isLoading, statusMessage, loadedAudioPath, allLines, needsAiChoice) =
                  state;
              final bool isMatchingTrack =
                  loadedAudioPath == null ||
                  player.currentTrack == null ||
                  loadedAudioPath == player.currentTrack!.path;
              final displayLines = isMatchingTrack
                  ? allLines
                  : const <LyricLine>[];

              if (isLoading) {
                return KaraokeLoadingView(statusMessage: statusMessage);
              }

              if (displayLines.isEmpty && isMatchingTrack && needsAiChoice) {
                return KaraokeAiModelPicker(
                  audioPath: player.currentTrack!.path,
                  lyrics: lyrics,
                );
              }

              final isInstrumental = _isInstrumental(displayLines);
              final showVisualizer =
                  (isInstrumental && !widget.forceShowLyrics) ||
                  widget.forceShowVisualizer;

              if (showVisualizer) {
                return KaraokeVisualizerPanel(
                  isInstrumental: isInstrumental,
                  hasLyrics: displayLines.isNotEmpty,
                  spectrumController: widget.spectrumController,
                  onToggleForceLyrics: widget.onToggleForceLyrics,
                );
              }

              if (displayLines.isNotEmpty && !widget.scrollCtrl.hasClients) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  if (mounted) _applyAutoScroll(_visualIndex.value);
                });
              }

              return Stack(
                children: [
                  Positioned.fill(
                    child: RepaintBoundary(
                      child: NotificationListener<UserScrollNotification>(
                        onNotification: (notification) {
                          if (notification.direction != ScrollDirection.idle) {
                            _userScrollUntil = DateTime.now().add(
                              const Duration(seconds: 3),
                            );
                          }
                          return false;
                        },
                        child: LayoutBuilder(
                          builder: (context, constraints) {
                            final halfViewport = constraints.maxHeight / 2;
                            final verticalPadding =
                                (halfViewport - (_itemHeight / 2)).clamp(
                                  40.0,
                                  800.0,
                                );

                            return ListView.builder(
                              controller: widget.scrollCtrl,
                              itemExtent: _itemHeight,
                              addAutomaticKeepAlives: false,
                              padding: EdgeInsets.symmetric(
                                horizontal: 24,
                                vertical: verticalPadding,
                              ),
                              physics: const BouncingScrollPhysics(),
                              itemCount: displayLines.length,
                              itemBuilder: (context, index) {
                                final line = displayLines[index];
                                return ZeroJankKaraokeRow(
                                  key: ValueKey<int>(index),
                                  index: index,
                                  text: line.text,
                                  visualIndex: _visualIndex,
                                  primaryColor: c.primary,
                                  textColor: c.textPrimary,
                                  isDark: isDark,
                                  onTap: () {
                                    _userScrollUntil = null;
                                    player.seekTo(line.time);
                                  },
                                );
                              },
                            );
                          },
                        ),
                      ),
                    ),
                  ),
                  Positioned(
                    top: 10,
                    right: 20,
                    child: KaraokeLyricsActions(
                      lyrics: lyrics,
                      isLoading: isLoading,
                      onToggleForceVisualizer: widget.onToggleForceVisualizer,
                    ),
                  ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}
