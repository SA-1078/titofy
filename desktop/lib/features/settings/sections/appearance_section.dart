import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/theme_service.dart';
import '../../../core/services/locale_service.dart';
import '../widgets/settings_card_container.dart';
import '../widgets/settings_option_widgets.dart';

/// Sección de tema visual (claro/oscuro y color de acento).
class ThemeSection extends StatelessWidget {
  const ThemeSection({super.key});

  @override
  Widget build(BuildContext context) {
    final themeService = context.watch<ThemeService>();
    final loc = context.watch<LocaleService>();
    final c = context.colors;
    return SettingsCardContainer(
      title: loc.t('theme').toUpperCase(),
      icon: Icons.palette_rounded,
      children: [
        Row(
          children: [
            Expanded(
              child: ThemeOptionCard(
                title: loc.t('themeDark'),
                subtitle: 'Fondo Medianoche (#090C15) & Acento Dinámico',
                isSelected: themeService.themeMode == ThemeMode.dark,
                accentColor: themeService.accentColor,
                bgColor: const Color(0xFF0D111E),
                icon: Icons.dark_mode_rounded,
                onTap: () => themeService.setThemeMode(ThemeMode.dark),
              ),
            ),
            const SizedBox(width: 16),
            Expanded(
              child: ThemeOptionCard(
                title: loc.t('themeLight'),
                subtitle: 'Fondo Claro (#F4F5FB) & Acento Dinámico',
                isSelected: themeService.themeMode == ThemeMode.light,
                accentColor: themeService.accentColor,
                bgColor: const Color(0xFFF1F3F9),
                icon: Icons.light_mode_rounded,
                onTap: () => themeService.setThemeMode(ThemeMode.light),
              ),
            ),
          ],
        ),
        const SizedBox(height: 20),
        Divider(height: 1, color: c.glassBorder),
        const SizedBox(height: 18),

        // ── APARTADO: COLOR DE LA APLICACIÓN ──────────
        Row(
          children: [
            Icon(Icons.color_lens_rounded, size: 18, color: themeService.accentColor),
            const SizedBox(width: 8),
            Text(
              loc.t('appAccentColor'),
              style: TextStyle(
                fontSize: 14,
                fontWeight: FontWeight.bold,
                color: c.textPrimary,
              ),
            ),
            const SizedBox(width: 8),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
              decoration: BoxDecoration(
                color: themeService.accentColor.withOpacity(0.15),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: themeService.accentColor.withOpacity(0.3)),
              ),
              child: Text(
                themeService.accentPreset.name,
                style: TextStyle(
                  fontSize: 11,
                  fontWeight: FontWeight.bold,
                  color: themeService.accentColor,
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 4),
        Text(
          loc.t('appAccentColorDesc'),
          style: TextStyle(fontSize: 12, color: c.textSecondary),
        ),
        const SizedBox(height: 14),

        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: AccentPresets.all.map((preset) {
            final isSelected = themeService.accentColorKey == preset.id;
            return AccentColorCard(
              preset: preset,
              isSelected: isSelected,
              onTap: () => themeService.setAccentColor(preset.id),
            );
          }).toList(),
        ),
      ],
    );
  }
}

/// Sección del selector global de idioma.
class LanguageSection extends StatelessWidget {
  const LanguageSection({super.key});

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final c = context.colors;
    return SettingsCardContainer(
      title: loc.t('language').toUpperCase(),
      icon: Icons.translate_rounded,
      children: [
        Wrap(
          spacing: 12,
          runSpacing: 10,
          children: LocaleService.supportedLanguages.entries.map((entry) {
            final isSelected = loc.currentLanguage == entry.key;
            return InkWell(
              borderRadius: BorderRadius.circular(12),
              onTap: () => loc.setLanguage(entry.key),
              child: AnimatedContainer(
                duration: const Duration(milliseconds: 180),
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(12),
                  color: isSelected ? c.primary : c.backgroundAlt,
                  border: Border.all(
                    color: isSelected ? c.primary : c.glassBorder,
                    width: 1.2,
                  ),
                  boxShadow: [
                    if (isSelected)
                      BoxShadow(
                        color: c.primary.withOpacity(0.35),
                        blurRadius: 12,
                      ),
                  ],
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(
                      isSelected ? Icons.check_circle_rounded : Icons.language_rounded,
                      size: 16,
                      color: isSelected ? Colors.white : c.textSecondary,
                    ),
                    const SizedBox(width: 8),
                    Text(
                      entry.value,
                    style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.bold,
                      color: isSelected ? Colors.white : c.textPrimary,
                    ),
                  ),
                ],
              ),
            ),
          );
        }).toList(),
      ),
    ],
    );
  }
}
