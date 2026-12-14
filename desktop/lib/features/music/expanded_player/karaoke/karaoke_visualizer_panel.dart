import 'package:flutter/material.dart';
import '../../../../core/theme/colors.dart';
import '../../../visualizer/spectrum_controller.dart';
import '../../../visualizer/spectrum_painter.dart';

/// Panel del visualizador de ritmo (espectro) mostrado en pistas instrumentales o a demanda.
class KaraokeVisualizerPanel extends StatelessWidget {
  final bool isInstrumental;
  final bool hasLyrics;
  final SpectrumController spectrumController;
  final VoidCallback onToggleForceLyrics;

  const KaraokeVisualizerPanel({super.key, required this.isInstrumental, required this.hasLyrics, required this.spectrumController, required this.onToggleForceLyrics});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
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
              if (hasLyrics)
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
                  onPressed: onToggleForceLyrics,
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
                    spectrumController,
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
}
