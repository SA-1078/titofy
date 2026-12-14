import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Opción compacta de estrategia de resolución (híbrido, IA local, online, alinear).
class StudioStrategyOption extends StatelessWidget {
  final String mode;
  final String title;
  final String subtitle;
  final IconData icon;
  final String selectedMode;
  final Function(String mode) onModeChanged;

  const StudioStrategyOption({
    super.key,
    required this.mode,
    required this.title,
    required this.subtitle,
    required this.icon,
    required this.selectedMode,
    required this.onModeChanged,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final isSelected = selectedMode == mode;

    return InkWell(
      onTap: () => onModeChanged(mode),
      borderRadius: BorderRadius.circular(10),
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 140),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
        decoration: BoxDecoration(
          color: isSelected ? c.primary : c.backgroundAlt,
          borderRadius: BorderRadius.circular(10),
          border: Border.all(
            color: isSelected ? c.primary : c.glassBorder,
            width: isSelected ? 1.3 : 1.0,
          ),
          boxShadow: [
            if (isSelected)
              BoxShadow(
                color: c.primary.withOpacity(0.3),
                blurRadius: 8,
                offset: const Offset(0, 2),
              ),
          ],
        ),
        child: Row(
          children: [
            Icon(
              icon,
              size: 16.5,
              color: isSelected ? Colors.white : c.primary,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w700,
                      color: isSelected ? Colors.white : c.textPrimary,
                    ),
                  ),
                  Text(
                    subtitle,
                    style: TextStyle(
                      fontSize: 10,
                      fontWeight: FontWeight.w400,
                      color: isSelected
                          ? Colors.white.withOpacity(0.9)
                          : c.textMuted,
                    ),
                  ),
                ],
              ),
            ),
            if (isSelected)
              const Icon(
                Icons.check_circle_rounded,
                size: 16,
                color: Colors.white,
              ),
          ],
        ),
      ),
    );
  }
}

/// Campo de texto condicional (solo modo 'align') para pegar la letra a alinear.
class StudioCustomLyricsField extends StatelessWidget {
  final TextEditingController controller;

  const StudioCustomLyricsField({super.key, required this.controller});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: c.backgroundAlt,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: c.primary.withOpacity(0.4)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.edit_note_rounded, size: 14, color: c.primary),
              const SizedBox(width: 5),
              Text(
                'Texto para Forced Alignment',
                style: TextStyle(
                  fontSize: 10.5,
                  fontWeight: FontWeight.w600,
                  color: c.textPrimary,
                ),
              ),
            ],
          ),
          const SizedBox(height: 5),
          TextField(
            controller: controller,
            maxLines: 3,
            style: TextStyle(fontSize: 11, color: c.textPrimary),
            decoration: InputDecoration(
              isDense: true,
              contentPadding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              hintText: 'Pega aquí la letra verso por verso para sincronizarla...',
              hintStyle: TextStyle(fontSize: 10.5, color: c.textMuted),
              filled: true,
              fillColor: c.surface,
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(6),
                borderSide: BorderSide(color: c.glassBorder),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Breve explicación dinámica de la estrategia seleccionada.
String studioStrategyExplanation(String mode) {
  return switch (mode) {
    'hybrid' => 'Combina la resolución online con el ajuste acústico de Whisper si es necesario.',
    'ai_only' => 'Transcribe el audio localmente con Whisper, sin conexión a Internet.',
    'online_only' => 'Descarga la letra de fuentes online sin procesar el audio ni usar IA.',
    'align' => 'Sincroniza un texto previamente proporcionado con el audio mediante IA.',
    _ => '',
  };
}
