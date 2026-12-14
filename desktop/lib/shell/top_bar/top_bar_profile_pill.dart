import 'dart:io';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../core/services/database_service.dart';
import '../../core/services/theme_service.dart';
import '../../core/theme/colors.dart';
import 'edit_profile_dialog.dart';

/// Píldora de perfil con menú de nombre, tema y color de acento.
class TopBarProfilePill extends StatelessWidget {
  const TopBarProfilePill({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final db = context.watch<DatabaseService>();
    final storedName = db.getSetting('user_display_name', '')?.trim() ?? '';
    final envUser = Platform.environment['USER'] ?? Platform.environment['USERNAME'] ?? 'Usuario';
    final displayName = storedName.isNotEmpty ? storedName : envUser;
    final initialLetter = displayName.isNotEmpty ? displayName[0].toUpperCase() : 'U';

    return PopupMenuButton<String>(
      tooltip: 'Perfil & Apariencia',
      offset: const Offset(0, 36),
      color: c.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: c.glassBorder),
      ),
      onSelected: (val) {
        if (val == 'edit_profile') {
          showEditProfileDialog(context, db, displayName);
        } else if (val == 'theme') {
          context.read<ThemeService>().toggleTheme();
        } else if (val.startsWith('accent_')) {
          final id = val.replaceFirst('accent_', '');
          context.read<ThemeService>().setAccentColor(id);
        }
      },
      itemBuilder: (ctx) => [
        PopupMenuItem(
          value: 'edit_profile',
          child: Row(
            children: [
              Icon(Icons.edit_rounded, size: 18, color: c.primary),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text('Editar Nombre', style: TextStyle(color: c.textPrimary, fontSize: 13, fontWeight: FontWeight.bold)),
                    Text(displayName, style: TextStyle(color: c.textMuted, fontSize: 11), maxLines: 1, overflow: TextOverflow.ellipsis),
                  ],
                ),
              ),
            ],
          ),
        ),
        const PopupMenuDivider(),
        PopupMenuItem(
          value: 'theme',
          child: Row(
            children: [
              Icon(c.isDark ? Icons.light_mode_rounded : Icons.dark_mode_rounded, size: 18, color: c.primary),
              const SizedBox(width: 10),
              Text(c.isDark ? 'Modo Claro' : 'Modo Oscuro (Obsidian)', style: TextStyle(color: c.textPrimary, fontSize: 13)),
            ],
          ),
        ),
        const PopupMenuDivider(),
        PopupMenuItem(
          enabled: false,
          child: Text('COLOR DE ACENTO', style: TextStyle(fontSize: 10, fontWeight: FontWeight.w800, color: c.textMuted)),
        ),
        ...AccentPresets.all.map((preset) => PopupMenuItem(
          value: 'accent_${preset.id}',
          child: Row(
            children: [
              Container(width: 12, height: 12, decoration: BoxDecoration(shape: BoxShape.circle, color: preset.primary)),
              const SizedBox(width: 10),
              Text(preset.name, style: TextStyle(color: c.textPrimary, fontSize: 12.5)),
            ],
          ),
        )),
      ],
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
        decoration: BoxDecoration(
          color: c.surface,
          borderRadius: BorderRadius.circular(20),
          border: Border.all(color: c.glassBorder),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 22,
              height: 22,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                gradient: c.primaryGradient,
              ),
              child: Center(
                child: Text(
                  initialLetter,
                  style: const TextStyle(color: Colors.white, fontSize: 11, fontWeight: FontWeight.w800),
                ),
              ),
            ),
            const SizedBox(width: 7),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 130),
              child: Text(
                displayName,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w700,
                  color: c.textPrimary,
                ),
              ),
            ),
            const SizedBox(width: 4),
            Icon(Icons.keyboard_arrow_down_rounded, size: 16, color: c.textMuted),
          ],
        ),
      ),
    );
  }
}
