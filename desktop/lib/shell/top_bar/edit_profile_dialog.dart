import 'package:flutter/material.dart';
import '../../core/services/database_service.dart';
import '../../core/theme/colors.dart';
import '../../core/utils/dialog_controllers.dart';

void showEditProfileDialog(BuildContext context, DatabaseService db, String currentName) {
  final c = context.colors;
  final controller = TextEditingController(text: currentName == 'Usuario' ? '' : currentName);
  final closed = showDialog<void>(
    context: context,
    builder: (ctx) => AlertDialog(
      backgroundColor: c.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: c.glassBorder),
      ),
      title: Row(
        children: [
          Container(
            padding: const EdgeInsets.all(8),
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              gradient: c.primaryGradient,
            ),
            child: const Icon(Icons.person_rounded, color: Colors.white, size: 20),
          ),
          const SizedBox(width: 12),
          Text('Nombre de Perfil', style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold, color: c.textPrimary)),
        ],
      ),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            'Este nombre se mostrará en la aplicación:',
            style: TextStyle(fontSize: 12.5, color: c.textSecondary),
          ),
          const SizedBox(height: 14),
          TextField(
            controller: controller,
            autofocus: true,
            style: TextStyle(color: c.textPrimary, fontSize: 14),
            decoration: InputDecoration(
              hintText: 'Escribe tu nombre...',
              hintStyle: TextStyle(color: c.textMuted),
              filled: true,
              fillColor: c.isDark ? Colors.white.withOpacity(0.04) : Colors.black.withOpacity(0.03),
              contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(12),
                borderSide: BorderSide(color: c.glassBorder),
              ),
              focusedBorder: OutlineInputBorder(
                borderRadius: BorderRadius.circular(12),
                borderSide: BorderSide(color: c.primary, width: 1.5),
              ),
            ),
            onSubmitted: (val) {
              final trimmed = val.trim();
              if (trimmed.isNotEmpty) {
                db.setSetting('user_display_name', trimmed);
              }
              Navigator.of(ctx).pop();
            },
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(),
          child: Text('Cancelar', style: TextStyle(color: c.textSecondary)),
        ),
        ElevatedButton(
          style: ElevatedButton.styleFrom(
            backgroundColor: c.primary,
            foregroundColor: Colors.white,
            shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
          ),
          onPressed: () {
            final trimmed = controller.text.trim();
            if (trimmed.isNotEmpty) {
              db.setSetting('user_display_name', trimmed);
            }
            Navigator.of(ctx).pop();
          },
          child: const Text('Guardar'),
        ),
      ],
    ),
  );
  disposeControllersAfterDialog(closed, [controller]);
}
