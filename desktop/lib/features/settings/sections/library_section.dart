import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/library_service.dart';
import '../../../core/services/locale_service.dart';
import '../widgets/settings_card_container.dart';

/// Sección de biblioteca de música local (carpeta).
class LibrarySection extends StatelessWidget {
  const LibrarySection({super.key});

  @override
  Widget build(BuildContext context) {
    final library = context.watch<LibraryService>();
    final loc = context.watch<LocaleService>();
    final c = context.colors;
    return SettingsCardContainer(
      title: loc.t('musicFolder').toUpperCase(),
      icon: Icons.folder_rounded,
      children: [
        Container(
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(
            color: c.backgroundAlt,
            borderRadius: BorderRadius.circular(14),
            border: Border.all(color: c.glassBorder),
          ),
          child: Row(
            children: [
              Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: c.primary.withOpacity(0.12),
                ),
                child: Icon(Icons.folder_special_rounded, color: c.primary, size: 28),
              ),
              const SizedBox(width: 16),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Carpeta activa de pistas:',
                      style: TextStyle(fontSize: 12, color: c.textSecondary),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      library.scannedFolder ?? 'Directorio predeterminado del sistema (~/Música)',
                      style: TextStyle(
                        fontSize: 14,
                        fontWeight: FontWeight.w700,
                        color: c.textPrimary,
                      ),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 6),
                    Row(
                      children: [
                        Container(
                          width: 8,
                          height: 8,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: c.primary,
                          ),
                        ),
                        const SizedBox(width: 6),
                        Text(
                          '${library.realTracks.length} archivos de audio reconocidos',
                          style: TextStyle(
                            fontSize: 12,
                            color: c.primaryLight,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        if (library.isScanning) ...[
                          const SizedBox(width: 12),
                          SizedBox(
                            width: 12,
                            height: 12,
                            child: CircularProgressIndicator(strokeWidth: 2, color: c.primary),
                          ),
                          const SizedBox(width: 6),
                          Text('Escaneando...', style: TextStyle(fontSize: 11, color: c.textMuted)),
                        ],
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 16),
              ElevatedButton.icon(
                icon: const Icon(Icons.folder_open_rounded, size: 18),
                label: Text(loc.t('changeFolder')),
                style: ElevatedButton.styleFrom(
                  backgroundColor: c.primary,
                  foregroundColor: Colors.white,
                  padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
                  elevation: 3,
                ),
                onPressed: library.isScanning ? null : () => library.pickAndScan(),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
