import 'package:flutter/material.dart';
import '../../../../core/theme/colors.dart';

/// Indicador de búsqueda/carga de letras.
class KaraokeLoadingView extends StatelessWidget {
  final String statusMessage;

  const KaraokeLoadingView({super.key, required this.statusMessage});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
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
}
