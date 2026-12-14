// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/player_service.dart';
import '../../../core/services/lyrics_service.dart';
import '../../../core/services/library_service.dart';
import '../../visualizer/spectrum_controller.dart';
import '../../visualizer/spectrum_painter.dart';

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
    final initial = widget.lyrics.currentIndex >= 0
        ? widget.lyrics.currentIndex.toDouble()
        : 0.0;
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
    final idx = lyrics.currentIndex >= 0 ? lyrics.currentIndex : 0;
    _fromIndex = _toIndex = idx.toDouble();
    _lastTargetIndex = lyrics.currentIndex;
    _visualIndex.value = idx.toDouble();
    _applyAutoScroll(idx.toDouble());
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
    if (idx < 0 || idx >= lyrics.lines.length) return;
    if (idx == _lastTargetIndex && trackPath == _lastTrackPath) return;

    final bool isLargeJump =
        _lastTargetIndex < 0 ||
        (idx - _lastTargetIndex).abs() > 6 ||
        trackPath != _lastTrackPath;

    _lastTargetIndex = idx;
    _lastTrackPath = trackPath;

    if (isLargeJump) {
      _transitionCtrl.stop();
      _fromIndex = _toIndex = idx.toDouble();
      _visualIndex.value = idx.toDouble();
      _applyAutoScroll(idx.toDouble());
    } else {
      _fromIndex = _visualIndex.value;
      _toIndex = idx.toDouble();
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
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 90,
              height: 90,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: c.surface,
                border: Border.all(color: c.glassBorder),
                boxShadow: [
                  BoxShadow(
                    color: Colors.black.withValues(alpha: 0.06),
                    blurRadius: 20,
                  ),
                ],
              ),
              child: Icon(
                Icons.headphones_rounded,
                size: 40,
                color: c.textMuted.withValues(alpha: 0.6),
              ),
            ),
            const SizedBox(height: 20),
            Text(
              'Ninguna pista en reproducción',
              style: TextStyle(
                fontSize: 18,
                fontWeight: FontWeight.w700,
                color: c.textPrimary,
              ),
            ),
            const SizedBox(height: 6),
            Text(
              'Selecciona una canción en tu biblioteca para activar el karaoke y las visualizaciones',
              style: TextStyle(fontSize: 12.5, color: c.textSecondary),
              textAlign: TextAlign.center,
            ),
          ],
        ),
      );
    }

    // Columna izquierda aislada en RepaintBoundary: portada y sombra blur 30
    // quedan cacheadas como textura fija en GPU.
    final leftArtworkColumn = Expanded(
      flex: 4,
      child: RepaintBoundary(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 40),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Center(
                child: Container(
                  width: 230,
                  height: 230,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(22),
                    gradient: c.primaryGradient,
                    boxShadow: [
                      BoxShadow(
                        color: c.primary.withValues(alpha: 0.35),
                        blurRadius: 30,
                        offset: const Offset(0, 10),
                      ),
                    ],
                  ),
                  clipBehavior: Clip.antiAlias,
                  child: player.currentArtwork != null
                      ? Image.memory(
                          player.currentArtwork!,
                          fit: BoxFit.cover,
                          gaplessPlayback: true,
                        )
                      : const Center(
                          child: Icon(
                            Icons.music_note_rounded,
                            size: 70,
                            color: Colors.white,
                          ),
                        ),
                ),
              ),
              const SizedBox(height: 20),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Flexible(
                    child: Column(
                      children: [
                        Text(
                          player.currentTitle,
                          style: TextStyle(
                            fontSize: 20,
                            fontWeight: FontWeight.w800,
                            color: c.textPrimary,
                          ),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          textAlign: TextAlign.center,
                        ),
                        const SizedBox(height: 4),
                        Text(
                          player.currentArtist,
                          style: TextStyle(
                            fontSize: 13,
                            color: c.textSecondary,
                            fontWeight: FontWeight.w500,
                          ),
                          textAlign: TextAlign.center,
                        ),
                      ],
                    ),
                  ),
                  if (player.currentTrack != null)
                    Consumer<LibraryService>(
                      builder: (context, lib, _) {
                        final isFav = lib.isFavorite(player.currentTrack!);
                        return Padding(
                          padding: const EdgeInsets.only(left: 8),
                          child: IconButton(
                            tooltip: isFav
                                ? 'Quitar de favoritos'
                                : 'Añadir a canciones favoritas',
                            icon: Icon(
                              isFav
                                  ? Icons.favorite_rounded
                                  : Icons.favorite_border_rounded,
                              color: isFav ? c.primary : c.textMuted,
                              size: 24,
                            ),
                            splashRadius: 20,
                            onPressed: () =>
                                lib.toggleFavorite(player.currentTrack!),
                          ),
                        );
                      },
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );

    // Selector reacciona SOLO cuando cambia la lista de letras o el estado de
    // carga — NUNCA al cambiar `currentIndex`. Así el ListView jamás se
    // reconstruye en el primer cuadro de cambio de verso.
    return Row(
      children: [
        leftArtworkColumn,
        Expanded(
          flex: 6,
          child: Selector<LyricsService, (bool, String, String?, List<LyricLine>)>(
            selector: (_, l) =>
                (l.isLoading, l.statusMessage, l.loadedAudioPath, l.lines),
            builder: (context, state, _) {
              final (isLoading, statusMessage, loadedAudioPath, allLines) =
                  state;
              final bool isMatchingTrack =
                  loadedAudioPath == null ||
                  player.currentTrack == null ||
                  loadedAudioPath == player.currentTrack!.path;
              final displayLines = isMatchingTrack
                  ? allLines
                  : const <LyricLine>[];

              if (isLoading) {
                return Center(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Container(
                        width: 64,
                        height: 64,
                        padding: const EdgeInsets.all(16),
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: c.primary.withValues(alpha: 0.12),
                          border: Border.all(
                            color: c.primary.withValues(alpha: 0.35),
                          ),
                        ),
                        child: CircularProgressIndicator(
                          strokeWidth: 3,
                          color: c.primary,
                        ),
                      ),
                      const SizedBox(height: 20),
                      Text(
                        statusMessage.isNotEmpty
                            ? statusMessage
                            : 'Buscando letras...',
                        style: TextStyle(
                          fontSize: 16,
                          fontWeight: FontWeight.bold,
                          color: c.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 8),
                      Text(
                        'Consultando proveedor online (LRCLIB) y motores locales de IA...',
                        style: TextStyle(fontSize: 12, color: c.textSecondary),
                      ),
                    ],
                  ),
                );
              }

              final isInstrumental = _isInstrumental(displayLines);
              final showVisualizer =
                  (isInstrumental && !widget.forceShowLyrics) ||
                  widget.forceShowVisualizer;

              if (showVisualizer) {
                return Padding(
                  padding: const EdgeInsets.fromLTRB(16, 20, 36, 20),
                  child: Column(
                    children: [
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Row(
                            children: [
                              Icon(
                                Icons.equalizer_rounded,
                                size: 18,
                                color: c.primary,
                              ),
                              const SizedBox(width: 8),
                              Text(
                                isInstrumental
                                    ? 'Visualizador de Ritmo (Sin letra vocal)'
                                    : 'Visualizador de Ritmo',
                                style: TextStyle(
                                  fontSize: 13,
                                  fontWeight: FontWeight.bold,
                                  color: c.textPrimary,
                                ),
                              ),
                            ],
                          ),
                          if (displayLines.isNotEmpty)
                            TextButton.icon(
                              icon: Icon(
                                Icons.lyrics_rounded,
                                size: 15,
                                color: c.primary,
                              ),
                              label: Text(
                                'Ver Texto',
                                style: TextStyle(
                                  fontSize: 12,
                                  fontWeight: FontWeight.bold,
                                  color: c.primary,
                                ),
                              ),
                              onPressed: widget.onToggleForceLyrics,
                            ),
                        ],
                      ),
                      const SizedBox(height: 12),
                      Expanded(
                        child: Container(
                          decoration: BoxDecoration(
                            color: c.surface.withValues(alpha: 0.4),
                            borderRadius: BorderRadius.circular(20),
                            border: Border.all(
                              color: c.glassBorder.withValues(alpha: 0.3),
                            ),
                          ),
                          clipBehavior: Clip.antiAlias,
                          child: RepaintBoundary(
                            child: CustomPaint(
                              painter: SpectrumPainter.fromController(
                                widget.spectrumController,
                              ),
                              size: Size.infinite,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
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
                                return _ZeroJankKaraokeRow(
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
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Tooltip(
                          message:
                              'Ajusta las marcas de tiempo de esta letra escuchando tu archivo de audio con IA (Forced Alignment)',
                          child: TextButton.icon(
                            icon: Icon(
                              Icons.tune_rounded,
                              size: 15,
                              color: c.primary,
                            ),
                            label: Text(
                              'Alinear con Audio',
                              style: TextStyle(
                                fontSize: 12,
                                fontWeight: FontWeight.bold,
                                color: c.primary,
                              ),
                            ),
                            onPressed: isLoading
                                ? null
                                : () async {
                                    final ok = await lyrics.realignWithAudio();
                                    if (context.mounted) {
                                      ScaffoldMessenger.of(
                                        context,
                                      ).showSnackBar(
                                        SnackBar(
                                          content: Text(
                                            ok
                                                ? 'Letra alineada con el audio local mediante IA.'
                                                : 'No se pudo alinear la letra con el audio local.',
                                          ),
                                          duration: const Duration(seconds: 2),
                                        ),
                                      );
                                    }
                                  },
                          ),
                        ),
                        const SizedBox(width: 6),
                        TextButton.icon(
                          icon: Icon(
                            Icons.equalizer_rounded,
                            size: 15,
                            color: c.primary,
                          ),
                          label: Text(
                            'Ver Visualizador',
                            style: TextStyle(
                              fontSize: 12,
                              fontWeight: FontWeight.bold,
                              color: c.primary,
                            ),
                          ),
                          onPressed: widget.onToggleForceVisualizer,
                        ),
                      ],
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

/// Fila de karaoke sin `saveLayer` y sin re-layout:
/// - Escucha únicamente el `ValueNotifier<double> visualIndex` compartido.
/// - Solo se repinta si está dentro de ±4.2 filas del centro activo.
/// - Mantiene un único `FontWeight.w700` a `22 px` siempre montado (atlas GPU
///   caliente desde el primer cuadro, cero subida de glifos al activarse).
/// - Cero widgets `Opacity`: usa alfa directa en color/borde (cero `saveLayer`).
class _ZeroJankKaraokeRow extends StatefulWidget {
  final int index;
  final String text;
  final ValueNotifier<double> visualIndex;
  final Color primaryColor;
  final Color textColor;
  final bool isDark;
  final VoidCallback onTap;

  const _ZeroJankKaraokeRow({
    super.key,
    required this.index,
    required this.text,
    required this.visualIndex,
    required this.primaryColor,
    required this.textColor,
    required this.isDark,
    required this.onTap,
  });

  @override
  State<_ZeroJankKaraokeRow> createState() => _ZeroJankKaraokeRowState();
}

class _ZeroJankKaraokeRowState extends State<_ZeroJankKaraokeRow> {
  static const double _baseFontSize = 22.0;
  static const double _activeRadius = 4.2;

  late double _lastDist;

  @override
  void initState() {
    super.initState();
    _lastDist = (widget.index - widget.visualIndex.value).abs();
    widget.visualIndex.addListener(_onVisualIndexChanged);
  }

  @override
  void didUpdateWidget(covariant _ZeroJankKaraokeRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.visualIndex, widget.visualIndex)) {
      oldWidget.visualIndex.removeListener(_onVisualIndexChanged);
      widget.visualIndex.addListener(_onVisualIndexChanged);
    }
    _lastDist = (widget.index - widget.visualIndex.value).abs();
  }

  @override
  void dispose() {
    widget.visualIndex.removeListener(_onVisualIndexChanged);
    super.dispose();
  }

  void _onVisualIndexChanged() {
    final dist = (widget.index - widget.visualIndex.value).abs();
    // Filas lejanas (>= 4.2) ya alcanzaron su estado estable y no repintan.
    if (dist >= _activeRadius && _lastDist >= _activeRadius) return;
    _lastDist = dist;
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final double dist = (widget.index - widget.visualIndex.value).abs();
    final double rawActive = (1.0 - dist).clamp(0.0, 1.0);
    // Smoothstep continuo para fundido sin saltos al entrar/salir del centro
    final double activeT = rawActive * rawActive * (3.0 - 2.0 * rawActive);
    final double farFactor = 1.0 - (dist / 4.0).clamp(0.0, 1.0);

    final double scale = 0.62 + farFactor * 0.17 + activeT * 0.29;
    final double baseAlpha =
        (widget.isDark ? 0.16 : 0.24) + farFactor * (widget.isDark ? 0.56 : 0.54);
    final Color effectiveTextColor = Color.lerp(
      widget.textColor.withValues(alpha: baseAlpha.clamp(0.0, 1.0)),
      widget.primaryColor,
      activeT,
    )!;

    final double pillFillAlpha = (widget.isDark ? 0.18 : 0.16) * activeT;
    final double pillBorderAlpha = 0.52 * activeT;

    return RepaintBoundary(
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: widget.onTap,
        child: Stack(
          alignment: Alignment.centerLeft,
          children: [
            // 1. Píldora siempre montada con alfa directa (0 saveLayer, 0 montaje en Frame 0)
            Positioned.fill(
              top: 5,
              bottom: 5,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: widget.primaryColor.withValues(alpha: pillFillAlpha),
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(
                    color: widget.primaryColor.withValues(
                      alpha: pillBorderAlpha,
                    ),
                    width: 1.5,
                  ),
                ),
              ),
            ),

            // 2. Icono siempre montado con alfa directa (0 saveLayer)
            Positioned(
              left: 14,
              child: Transform.scale(
                scale: 0.65 + 0.35 * activeT,
                child: Icon(
                  Icons.graphic_eq_rounded,
                  size: 18,
                  color: widget.primaryColor.withValues(alpha: activeT),
                ),
              ),
            ),

            // 3. Texto único con fuente y peso constantes (atlas GPU siempre caliente)
            Positioned(
              left: 12,
              right: 52,
              child: Transform.translate(
                offset: Offset(activeT * 28.0, 0.0),
                child: Transform.scale(
                  scale: scale,
                  alignment: Alignment.centerLeft,
                  child: Text(
                    widget.text,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: _baseFontSize,
                      fontWeight: FontWeight.w700,
                      color: effectiveTextColor,
                      height: 1.15,
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
