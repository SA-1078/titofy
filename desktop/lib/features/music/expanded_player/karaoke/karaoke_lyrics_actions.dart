import 'package:flutter/material.dart';
import '../../../../core/theme/colors.dart';
import '../../../../core/services/lyrics_service.dart';

/// Botones superiores de la vista de letras: alinear con audio y ver visualizador.
class KaraokeLyricsActions extends StatelessWidget {
  final LyricsService lyrics;
  final bool isLoading;
  final VoidCallback onToggleForceVisualizer;

  const KaraokeLyricsActions({super.key, required this.lyrics, required this.isLoading, required this.onToggleForceVisualizer});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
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
          onPressed: onToggleForceVisualizer,
        ),
      ],
    );
  }
}
