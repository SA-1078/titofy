// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:provider/provider.dart';

import '../../core/theme/colors.dart';
import '../../core/services/player_service.dart';
import '../../core/services/lyrics_service.dart';
import '../../core/services/database_service.dart';
import '../visualizer/spectrum_controller.dart';
import '../../shell/window_controls.dart';

import 'expanded_player/expanded_playback_controls.dart';
import 'expanded_player/expanded_spectrum_view.dart';
import 'expanded_player/expanded_rhythm_view.dart';
import 'expanded_player/expanded_karaoke_view.dart';
import 'expanded_player/expanded_lyrics_status_pill.dart';
import 'expanded_player/expanded_mode_tab.dart';
import 'expanded_player/expanded_theme_menu.dart';
import 'expanded_player/visualizer_prefs.dart';

export 'expanded_player/expanded_playback_controls.dart';
export 'expanded_player/expanded_spectrum_view.dart';
export 'expanded_player/spectrum_style_selector.dart';
export 'expanded_player/expanded_rhythm_view.dart';
export 'expanded_player/expanded_karaoke_view.dart';

/// Reproductor Inmersivo con Modos Múltiples (Espectro Neón, Modo Ritmo y Karaoke)
class ExpandedPlayerView extends StatefulWidget {
  final bool isEmbedded;
  final VisualizerMode? initialMode;
  const ExpandedPlayerView({
    super.key,
    this.isEmbedded = false,
    this.initialMode,
  });

  static void show(BuildContext context, {VisualizerMode? initialMode}) {
    showGeneralDialog(
      context: context,
      barrierDismissible: true,
      barrierLabel: 'ExpandedPlayer',
      barrierColor: Colors.black.withOpacity(0.85),
      transitionDuration: const Duration(milliseconds: 280),
      pageBuilder: (context, anim1, anim2) =>
          ExpandedPlayerView(isEmbedded: false, initialMode: initialMode),
      transitionBuilder: (context, anim1, anim2, child) {
        return SlideTransition(
          position: Tween<Offset>(
            begin: const Offset(0, 0.15),
            end: Offset.zero,
          ).animate(CurvedAnimation(parent: anim1, curve: Curves.easeOutCubic)),
          child: FadeTransition(opacity: anim1, child: child),
        );
      },
    );
  }

  @override
  State<ExpandedPlayerView> createState() => _ExpandedPlayerViewState();
}

class _ExpandedPlayerViewState extends State<ExpandedPlayerView>
    with SingleTickerProviderStateMixin {
  late final Ticker _ticker;
  late final SpectrumController _spectrumController;
  final ScrollController _lyricsScrollCtrl = ScrollController();
  Duration _lastTick = Duration.zero;

  bool _forceShowLyrics = false;
  bool _forceShowVisualizer = false;
  String? _flagsTrackPath;

  @override
  void initState() {
    super.initState();
    _spectrumController = SpectrumController();

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      restoreVisualizerPrefs(
        context.read<DatabaseService>(),
        _spectrumController,
        hasInitialMode: widget.initialMode != null,
      );
    });

    if (widget.initialMode != null) {
      _spectrumController.setMode(widget.initialMode!);
    }

    _ticker = createTicker((elapsed) {
      if (_lastTick != Duration.zero) {
        final dt = (elapsed - _lastTick).inMicroseconds / 1000000.0;
        final player = context.read<PlayerService>();
        final playing = player.isPlaying;
        // En pausa se sigue actualizando solo hasta que las barras caen a
        // reposo; después no hay trabajo visual que recalcular. El modo Ritmo
        // tiene su propio ticker; Karaoke (lyricsOnly) sí pinta el espectro de
        // fondo con este controlador.
        final modeUsesSpectrum =
            _spectrumController.mode == VisualizerMode.spectrumOnly ||
            _spectrumController.mode == VisualizerMode.hybrid ||
            _spectrumController.mode == VisualizerMode.lyricsOnly;
        if (modeUsesSpectrum && (playing || !_spectrumController.isSettled)) {
          _spectrumController.updateFrame(
            playing,
            dt.clamp(0.001, 0.05),
            playbackPositionMs: player.position.inMilliseconds,
          );
        }
      }
      _lastTick = elapsed;
    })..start();
  }

  @override
  void dispose() {
    _ticker.dispose();
    _spectrumController.dispose();
    _lyricsScrollCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // La posición se consume en los tickers/painters y en los controles.
    // Las líneas de letra se escuchan localmente en cada vista (Karaoke, pills)
    // para no reconstruir toda la pantalla ni la portada con cada cambio de verso.
    final trackPath = context.select<PlayerService, String?>(
      (player) => player.currentTrack?.path,
    );
    // "Mostrar letra" forzado solo vale para la pista donde se pidió.
    if (trackPath != _flagsTrackPath) {
      _flagsTrackPath = trackPath;
      _forceShowLyrics = false;
    }
    context.select<LyricsService, (bool, String)>(
      (l) => (l.isLoading, l.statusMessage),
    );
    final player = context.read<PlayerService>();
    final lyrics = context.read<LyricsService>();

    final c = context.colors;
    final isDark = context.isDarkMode;

    return Scaffold(
      backgroundColor: widget.isEmbedded ? Colors.transparent : c.background,
      body: SafeArea(
        child: Column(
          children: [
            // ── Barra Superior: Conmutador de Modo y Opciones ─────────────
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 12),
              child: Row(
                children: [
                  if (!widget.isEmbedded)
                    IconButton(
                      icon: Icon(
                        Icons.keyboard_arrow_down_rounded,
                        size: 28,
                        color: c.textSecondary,
                      ),
                      onPressed: () => Navigator.of(context).pop(),
                    )
                  else
                    Icon(Icons.graphic_eq_rounded, color: c.primary, size: 24),

                  const SizedBox(width: 8),

                  Container(
                    height: 38,
                    padding: const EdgeInsets.all(3),
                    decoration: BoxDecoration(
                      color: c.surface,
                      borderRadius: BorderRadius.circular(10),
                      border: Border.all(color: c.glassBorder),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        _buildModeTab(
                          'Espectro Neón',
                          Icons.graphic_eq_rounded,
                          VisualizerMode.spectrumOnly,
                          c,
                        ),
                        _buildModeTab(
                          'Modo Ritmo',
                          Icons.bolt_rounded,
                          VisualizerMode.rhythm,
                          c,
                        ),
                        _buildModeTab(
                          'Karaoke',
                          Icons.mic_external_on_rounded,
                          VisualizerMode.lyricsOnly,
                          c,
                        ),
                      ],
                    ),
                  ),

                  if (lyrics.isLoading) ...[
                    const SizedBox(width: 12),
                    ExpandedLyricsStatusPill(statusMessage: lyrics.statusMessage),
                  ],

                  const Spacer(),

                  if (_spectrumController.mode == VisualizerMode.spectrumOnly ||
                      _spectrumController.mode == VisualizerMode.hybrid) ...[
                    ExpandedThemeMenu(
                      onSelected: (t) {
                        setState(() {
                          _spectrumController.setTheme(t);
                        });
                        context.read<DatabaseService>().setSetting(
                          'visualizer_theme',
                          t.name,
                        );
                      },
                    ),
                    const SizedBox(width: 8),
                  ],

                  if (!widget.isEmbedded) WindowControls(isDark: isDark),
                ],
              ),
            ),

            // ── Área Central: Modo Activo ─────────────────────────────────
            Expanded(
              child: AnimatedSwitcher(
                duration: const Duration(milliseconds: 250),
                child: _buildActiveContent(player, lyrics),
              ),
            ),

            // ── Barra de Controles Inferior (Solo si es modal flotante) ──
            if (!widget.isEmbedded) const ExpandedPlaybackControls(),
          ],
        ),
      ),
    );
  }

  Widget _buildModeTab(
    String label,
    IconData icon,
    VisualizerMode mode,
    ThemeColors c,
  ) {
    return ExpandedModeTab(
      label: label,
      icon: icon,
      isSelected: _spectrumController.mode == mode,
      onTap: () {
        setState(() {
          _spectrumController.setMode(mode);
        });
        context.read<DatabaseService>().setSetting(
          'visualizer_mode',
          mode.name,
        );
      },
    );
  }

  Widget _buildActiveContent(PlayerService player, LyricsService lyrics) {
    switch (_spectrumController.mode) {
      case VisualizerMode.spectrumOnly:
      case VisualizerMode.hybrid:
        return ExpandedSpectrumView(
          player: player,
          lyrics: lyrics,
          spectrumController: _spectrumController,
        );
      case VisualizerMode.rhythm:
        return ExpandedRhythmView(player: player, lyrics: lyrics);
      case VisualizerMode.lyricsOnly:
        return ExpandedKaraokeView(
          player: player,
          lyrics: lyrics,
          spectrumController: _spectrumController,
          scrollCtrl: _lyricsScrollCtrl,
          forceShowLyrics: _forceShowLyrics,
          forceShowVisualizer: _forceShowVisualizer,
          onToggleForceLyrics: () {
            setState(() {
              _forceShowLyrics = true;
              _forceShowVisualizer = false;
            });
          },
          onToggleForceVisualizer: () {
            setState(() {
              _forceShowVisualizer = true;
              _forceShowLyrics = false;
            });
          },
        );
    }
  }
}
