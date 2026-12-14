import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Botones Cancelar / Importar del diálogo de importación.
class ImportYouTubeActions extends StatelessWidget {
  final bool hasData;
  final bool isImporting;
  final int selectedCount;
  final VoidCallback onConfirm;

  const ImportYouTubeActions({
    super.key,
    required this.hasData,
    required this.isImporting,
    required this.selectedCount,
    required this.onConfirm,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      mainAxisAlignment: MainAxisAlignment.end,
      children: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text('Cancelar', style: TextStyle(color: c.textSecondary)),
        ),
        if (hasData) ...[
          const SizedBox(width: 10),
          ElevatedButton.icon(
            onPressed: (isImporting || selectedCount == 0) ? null : onConfirm,
            style: ElevatedButton.styleFrom(
              backgroundColor: c.primary,
              foregroundColor: c.textOnPrimary,
              padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
              elevation: 0,
            ),
            icon: isImporting
                ? const SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white),
                  )
                : const Icon(Icons.playlist_add_check_rounded, size: 18),
            label: Text(
              isImporting ? 'Guardando...' : 'Importar (${selectedCount})',
              style: const TextStyle(fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ],
    );
  }
}
