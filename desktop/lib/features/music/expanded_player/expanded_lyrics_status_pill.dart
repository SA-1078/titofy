import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Chip de progreso mostrado mientras se buscan letras.
class ExpandedLyricsStatusPill extends StatelessWidget {
  final String statusMessage;
  const ExpandedLyricsStatusPill({super.key, required this.statusMessage});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: 12,
        vertical: 6,
      ),
      decoration: BoxDecoration(
        color: c.primary.withOpacity(0.14),
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: c.primary.withOpacity(0.45)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            width: 12,
            height: 12,
            child: CircularProgressIndicator(
              strokeWidth: 2,
              color: c.primary,
            ),
          ),
          const SizedBox(width: 8),
          Text(
            statusMessage.isNotEmpty
                ? statusMessage
                : 'Buscando letras...',
            style: TextStyle(
              fontSize: 11,
              fontWeight: FontWeight.bold,
              color: c.primary,
            ),
          ),
        ],
      ),
    );
  }
}
