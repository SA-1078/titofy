import 'package:flutter/material.dart';
import '../../../../core/theme/colors.dart';
import 'studio_strategy_model_language.dart';
import 'studio_strategy_options.dart';

/// Tarjeta de Configuración de Transcripción (Paso 02)
/// Optimizada para ser compacta, evitar desorden visual y adaptarse
/// armoniosamente a los cambios entre estrategias sin desproporcionar la interfaz.
class StudioStrategyCard extends StatelessWidget {
  final String selectedMode;
  final String selectedModel;
  final String selectedLanguage;
  final TextEditingController customLyricsCtrl;
  final Map<String, Map<String, dynamic>> modelsInfo;
  final Function(String mode) onModeChanged;
  final Function(String model) onModelChanged;
  final Function(String language) onLanguageChanged;
  final VoidCallback onRefreshModels;

  static const List<String> availableModels = kStudioAvailableModels;
  static const Map<String, String> availableLanguages = kStudioAvailableLanguages;

  const StudioStrategyCard({
    super.key,
    required this.selectedMode,
    required this.selectedModel,
    required this.selectedLanguage,
    required this.customLyricsCtrl,
    required this.modelsInfo,
    required this.onModeChanged,
    required this.onModelChanged,
    required this.onLanguageChanged,
    required this.onRefreshModels,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: c.glassBorder),
        boxShadow: [
          if (!c.isDark)
            BoxShadow(
              color: Colors.black.withOpacity(0.04),
              blurRadius: 8,
              offset: const Offset(0, 2),
            ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          // ── Encabezado Paso 02 ──────────────────────────────────────────
          Row(
            children: [
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2.5),
                decoration: BoxDecoration(
                  color: c.primary.withOpacity(0.14),
                  borderRadius: BorderRadius.circular(5),
                ),
                child: Text(
                  '02',
                  style: TextStyle(
                    fontSize: 10.5,
                    fontWeight: FontWeight.w800,
                    color: c.primary,
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Text(
                'Configuración',
                style: TextStyle(
                  fontSize: 13.5,
                  fontWeight: FontWeight.w700,
                  color: c.textPrimary,
                  letterSpacing: -0.2,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),

          // ── Selector de Estrategia de Resolución ────────────────────────
          Text(
            'Estrategia de resolución',
            style: TextStyle(
              fontSize: 11,
              color: c.textSecondary,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: 7),

          // 4 opciones compactas y estilizadas
          Column(
            children: [
              StudioStrategyOption(
                mode: 'hybrid',
                title: 'Híbrido',
                subtitle: 'Online + ajuste acústico local',
                icon: Icons.layers_rounded,
                selectedMode: selectedMode,
                onModeChanged: onModeChanged,
              ),
              const SizedBox(height: 5),
              StudioStrategyOption(
                mode: 'ai_only',
                title: 'Transcribir con IA local',
                subtitle: 'Whisper local en GPU sin conexión',
                icon: Icons.memory_rounded,
                selectedMode: selectedMode,
                onModeChanged: onModeChanged,
              ),
              const SizedBox(height: 5),
              StudioStrategyOption(
                mode: 'online_only',
                title: 'Solo online',
                subtitle: 'Búsqueda web directa en fuentes online',
                icon: Icons.cloud_rounded,
                selectedMode: selectedMode,
                onModeChanged: onModeChanged,
              ),
              const SizedBox(height: 5),
              StudioStrategyOption(
                mode: 'align',
                title: 'Alinear con audio',
                subtitle: 'Sincroniza texto existente con el audio',
                icon: Icons.format_align_left_rounded,
                selectedMode: selectedMode,
                onModeChanged: onModeChanged,
              ),
            ],
          ),

          // ── Breve línea explicativa dinámica (sin caja pesada) ───────────
          Padding(
            padding: const EdgeInsets.only(top: 8, bottom: 4, left: 2),
            child: Row(
              children: [
                Icon(Icons.info_outline_rounded, size: 12.5, color: c.primary),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    studioStrategyExplanation(selectedMode),
                    style: TextStyle(
                      fontSize: 10.5,
                      color: c.textSecondary,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          ),

          // ── Campo de texto condicional SOLO para 'align' ─────────────────
          if (selectedMode == 'align') ...[
            const SizedBox(height: 8),
            StudioCustomLyricsField(controller: customLyricsCtrl),
          ],

          const SizedBox(height: 10),
          Divider(height: 1, thickness: 0.8, color: c.glassBorder.withOpacity(0.6)),
          const SizedBox(height: 10),

          // ── Sección Inferior: Modelo e Idioma o Aviso Informativo ─────────
          if (selectedMode == 'online_only')
            const StudioOnlineOnlyNotice()
          else
            StudioModelLanguageRow(
              selectedModel: selectedModel,
              selectedLanguage: selectedLanguage,
              modelsInfo: modelsInfo,
              onModelChanged: onModelChanged,
              onLanguageChanged: onLanguageChanged,
              onRefreshModels: onRefreshModels,
            ),
        ],
      ),
    );
  }
}
