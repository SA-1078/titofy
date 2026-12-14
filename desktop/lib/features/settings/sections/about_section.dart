import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/locale_service.dart';
import '../widgets/settings_card_container.dart';

const String _appVersion = String.fromEnvironment('APP_VERSION', defaultValue: '3.0.0');

/// Sección "Acerca de Titofy".
class AboutSection extends StatelessWidget {
  const AboutSection({super.key});

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final c = context.colors;
    return SettingsCardContainer(
      title: loc.t('about').toUpperCase(),
      icon: Icons.info_outline_rounded,
      children: [
        Row(
          children: [
            Container(
              width: 42,
              height: 42,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(10),
                boxShadow: [
                  BoxShadow(
                    color: c.primary.withOpacity(0.25),
                    blurRadius: 8,
                    offset: const Offset(0, 2),
                  ),
                ],
              ),
              clipBehavior: Clip.antiAlias,
              child: Image.asset('assets/images/logo.png', fit: BoxFit.cover),
            ),
            const SizedBox(width: 14),
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Titofy Desktop v$_appVersion', style: TextStyle(fontSize: 15, fontWeight: FontWeight.bold, color: c.textPrimary)),
                Text('Suite de Letras Sincronizadas & Reproductor con IA Offline', style: TextStyle(fontSize: 12, color: c.textSecondary)),
              ],
            ),
          ],
        ),
        const SizedBox(height: 14),
        Text(
          'Desarrollado bajo licencia GNU General Public License v3.0 (GPL-3.0).\n'
          'Combina la fluidez de Flutter nativo en escritorio con el motor neuronal Whisper y Forced Alignment de PyTorch en Python.\n'
          '© 2026 Titofy — Santiago Colimba.',
          style: TextStyle(fontSize: 12, color: c.textMuted, height: 1.5),
        ),
      ],
    );
  }
}
