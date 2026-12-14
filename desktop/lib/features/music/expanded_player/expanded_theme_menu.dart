import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';
import '../../visualizer/spectrum_controller.dart';

/// Menú de paleta de colores del espectro.
class ExpandedThemeMenu extends StatelessWidget {
  final ValueChanged<VisualizerTheme> onSelected;
  const ExpandedThemeMenu({super.key, required this.onSelected});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return PopupMenuButton<VisualizerTheme>(
      tooltip: 'Paleta del Espectro',
      icon: Icon(
        Icons.palette_rounded,
        color: c.primaryLight,
        size: 20,
      ),
      color: c.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
      ),
      onSelected: onSelected,
      itemBuilder: (_) => [
        PopupMenuItem(
          value: VisualizerTheme.coralNeon,
          child: Text(
            'Coral Neón Titofy',
            style: TextStyle(
              fontSize: 12,
              color: c.textPrimary,
            ),
          ),
        ),
        PopupMenuItem(
          value: VisualizerTheme.rainbow,
          child: Text(
            'Arcoíris Truecolor Winamp',
            style: TextStyle(
              fontSize: 12,
              color: c.textPrimary,
            ),
          ),
        ),
        PopupMenuItem(
          value: VisualizerTheme.cyberpunk,
          child: Text(
            'Cyberpunk Cyan / Violeta',
            style: TextStyle(
              fontSize: 12,
              color: c.textPrimary,
            ),
          ),
        ),
      ],
    );
  }
}
