import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/locale_service.dart';
import '../../../core/services/database_service.dart';
import '../widgets/settings_card_container.dart';
import '../widgets/settings_option_widgets.dart';

/// Sección de visualizador y espectro de audio.
class VisualizerSection extends StatelessWidget {
  const VisualizerSection({super.key});

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final db = context.watch<DatabaseService>();
    final c = context.colors;
    final currentVizTheme = db.getSetting('visualizer_theme', 'coralNeon');
    final currentVizMode = db.getSetting('visualizer_mode', 'hybrid');
    return SettingsCardContainer(
      title: loc.t('visualizerSettings').toUpperCase(),
      icon: Icons.graphic_eq_rounded,
      children: [
        Text(
          loc.t('visualizerTheme'),
          style: TextStyle(
            fontSize: 13,
            fontWeight: FontWeight.w700,
            color: c.textPrimary,
          ),
        ),
        const SizedBox(height: 12),
        Row(
          children: [
            Expanded(
              child: VisualizerThemeCard(
                title: 'Coral Neón',
                subtitle: 'Púrpura y Rosa Titofy',
                isSelected: currentVizTheme == 'coralNeon',
                gradientColors: const [
                  Color(0xFF6B21A8),
                  Color(0xFFD946EF),
                  Color(0xFFFF5E62),
                  Color(0xFFFF9966),
                ],
                onTap: () => db.setSetting('visualizer_theme', 'coralNeon'),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: VisualizerThemeCard(
                title: 'Cyberpunk',
                subtitle: 'Cyan Eléctrico & Violeta',
                isSelected: currentVizTheme == 'cyberpunk',
                gradientColors: const [
                  Color(0xFF1E1B4B),
                  Color(0xFF6366F1),
                  Color(0xFF06B6D4),
                  Color(0xFFA855F7),
                ],
                onTap: () => db.setSetting('visualizer_theme', 'cyberpunk'),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: VisualizerThemeCard(
                title: 'Arcoíris',
                subtitle: 'Espectro Completo RGB',
                isSelected: currentVizTheme == 'rainbow',
                gradientColors: const [
                  Color(0xFF3B82F6),
                  Color(0xFF10B981),
                  Color(0xFFEAB308),
                  Color(0xFFEF4444),
                ],
                onTap: () => db.setSetting('visualizer_theme', 'rainbow'),
              ),
            ),
          ],
        ),
        const SizedBox(height: 20),
        Text(
          loc.t('visualizerDefaultMode'),
          style: TextStyle(
            fontSize: 13,
            fontWeight: FontWeight.w700,
            color: c.textPrimary,
          ),
        ),
        const SizedBox(height: 12),
        Wrap(
          spacing: 12,
          runSpacing: 10,
          children: [
            ModeOptionChip(
              label: loc.t('hybridMode'),
              icon: Icons.layers_rounded,
              isSelected: currentVizMode == 'hybrid',
              onTap: () => db.setSetting('visualizer_mode', 'hybrid'),
            ),
            ModeOptionChip(
              label: loc.t('spectrumMode'),
              icon: Icons.graphic_eq_rounded,
              isSelected: currentVizMode == 'spectrumOnly',
              onTap: () => db.setSetting('visualizer_mode', 'spectrumOnly'),
            ),
            ModeOptionChip(
              label: loc.t('karaokeMode'),
              icon: Icons.subtitles_rounded,
              isSelected: currentVizMode == 'lyricsOnly',
              onTap: () => db.setSetting('visualizer_mode', 'lyricsOnly'),
            ),
          ],
        ),
      ],
    );
  }
}
