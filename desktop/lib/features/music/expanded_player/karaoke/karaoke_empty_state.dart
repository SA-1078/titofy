import 'package:flutter/material.dart';
import '../../../../core/theme/colors.dart';

/// Estado vacío cuando no hay ninguna pista en reproducción.
class KaraokeEmptyState extends StatelessWidget {

  const KaraokeEmptyState({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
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
}
