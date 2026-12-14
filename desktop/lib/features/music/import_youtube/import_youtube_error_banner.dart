import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Banner de error del diálogo de importación.
class ImportYouTubeErrorBanner extends StatelessWidget {
  final String message;
  const ImportYouTubeErrorBanner({super.key, required this.message});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            decoration: BoxDecoration(
              color: c.error.withOpacity(0.12),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: c.error.withOpacity(0.4)),
            ),
            child: Row(
              children: [
                Icon(Icons.error_outline_rounded, color: c.error, size: 16),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    message,
                    style: TextStyle(color: c.error, fontSize: 12),
                  ),
                ),
              ],
            ),
          );
  }
}
