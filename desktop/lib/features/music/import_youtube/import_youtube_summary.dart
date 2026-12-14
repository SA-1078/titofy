import 'package:flutter/material.dart';
import '../../../core/models/playlist_model.dart';
import '../../../core/theme/colors.dart';

/// Nombre editable, aviso de duplicado y barra de selección (paso 2).
class ImportYouTubeSummary extends StatelessWidget {
  final TextEditingController nameCtrl;
  final PlaylistModel? duplicate;
  final int selectedCount;
  final int totalCount;
  final VoidCallback onToggleAll;

  const ImportYouTubeSummary({
    super.key,
    required this.nameCtrl,
    required this.duplicate,
    required this.selectedCount,
    required this.totalCount,
    required this.onToggleAll,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
      // Resumen y nombre editable
      TextField(
        controller: nameCtrl,
        style: TextStyle(color: c.textPrimary, fontSize: 15, fontWeight: FontWeight.bold),
        decoration: InputDecoration(
          labelText: 'Nombre de la Lista en Titofy',
          labelStyle: TextStyle(color: c.textMuted),
          filled: true,
          fillColor: c.surfaceLight,
          contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          border: OutlineInputBorder(borderRadius: BorderRadius.circular(12)),
        ),
      ),
      const SizedBox(height: 10),

      // Aviso de duplicado si aplica
      if (duplicate != null)
        Container(
          margin: const EdgeInsets.only(bottom: 10),
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
            color: Colors.amber.withOpacity(0.12),
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: Colors.amber.withOpacity(0.4)),
          ),
          child: Row(
            children: [
              const Icon(Icons.info_outline_rounded, color: Colors.amber, size: 16),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Esta lista ya existe como "${duplicate!.name}". Puedes reimportarla o cancelar.',
                  style: const TextStyle(color: Colors.amber, fontSize: 12),
                ),
              ),
            ],
          ),
        ),

      // Barra de selección
      Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            '${selectedCount} de ${totalCount} canciones seleccionadas',
            style: TextStyle(color: c.textMuted, fontSize: 12.5),
          ),
          TextButton(
            onPressed: onToggleAll,
            child: Text(
              selectedCount == totalCount ? 'Deseleccionar todas' : 'Seleccionar todas',
              style: TextStyle(color: c.primary, fontSize: 12),
            ),
          ),
        ],
      ),
      ],
    );
  }
}
