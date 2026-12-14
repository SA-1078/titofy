import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';
import 'model_install_dialog.dart';

const List<String> kStudioAvailableModels = ['base', 'small', 'turbo'];
const Map<String, String> kStudioAvailableLanguages = {
  'auto': 'Auto-detectar',
  'es': 'Español (es)',
  'en': 'Inglés (en)',
  'pt': 'Portugués (pt)',
  'fr': 'Francés (fr)',
};

/// Aviso mostrado en modo "solo online" (no requiere Whisper ni GPU).
class StudioOnlineOnlyNotice extends StatelessWidget {
  const StudioOnlineOnlyNotice({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: c.backgroundAlt.withOpacity(0.5),
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: c.glassBorder.withOpacity(0.5)),
      ),
      child: Row(
        children: [
          Icon(Icons.cloud_done_rounded, size: 16, color: AppColors.success),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              'Solo Online descarga la letra directamente desde internet. No requiere Whisper ni tarjeta gráfica.',
              style: TextStyle(
                fontSize: 10.5,
                color: c.textSecondary,
                height: 1.25,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Selectores de modelo de IA e idioma (columnas lado a lado).
class StudioModelLanguageRow extends StatelessWidget {
  final String selectedModel;
  final String selectedLanguage;
  final Map<String, Map<String, dynamic>> modelsInfo;
  final Function(String model) onModelChanged;
  final Function(String language) onLanguageChanged;
  final VoidCallback onRefreshModels;

  const StudioModelLanguageRow({
    super.key,
    required this.selectedModel,
    required this.selectedLanguage,
    required this.modelsInfo,
    required this.onModelChanged,
    required this.onLanguageChanged,
    required this.onRefreshModels,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Columna 1: Modelo de IA
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Text(
                    'Modelo de IA',
                    style: TextStyle(
                      fontSize: 11,
                      color: c.textSecondary,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(width: 6),
                  InkWell(
                    onTap: () async {
                      await ModelInstallDialog.show(
                        context,
                        currentModel: selectedModel,
                        onModelSelected: onModelChanged,
                      );
                      onRefreshModels();
                    },
                    borderRadius: BorderRadius.circular(4),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1.5),
                      decoration: BoxDecoration(
                        color: c.primary.withOpacity(0.12),
                        borderRadius: BorderRadius.circular(4),
                      ),
                      child: Text(
                        'Gestionar',
                        style: TextStyle(
                          fontSize: 9.5,
                          fontWeight: FontWeight.w700,
                          color: c.primary,
                        ),
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 5),
              Container(
                height: 38,
                padding: const EdgeInsets.symmetric(horizontal: 10),
                decoration: BoxDecoration(
                  color: c.backgroundAlt,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: c.glassBorder),
                ),
                child: DropdownButton<String>(
                  value: selectedModel,
                  isExpanded: true,
                  underline: const SizedBox.shrink(),
                  dropdownColor: c.surface,
                  style: TextStyle(
                    color: c.textPrimary,
                    fontSize: 11.5,
                    fontWeight: FontWeight.w600,
                  ),
                  items: kStudioAvailableModels.map((m) {
                    final label = m == 'turbo'
                        ? 'TURBO (large-v3)'
                        : m == 'small'
                            ? 'SMALL (Recomendado)'
                            : 'BASE (Rápido)';
                    return DropdownMenuItem(value: m, child: Text(label));
                  }).toList(),
                  onChanged: (v) => onModelChanged(v ?? 'small'),
                ),
              ),
              const SizedBox(height: 4),
              _buildModelStatus(c),
            ],
          ),
        ),
        const SizedBox(width: 12),

        // Columna 2: Idioma
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Idioma',
                style: TextStyle(
                  fontSize: 11,
                  color: c.textSecondary,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: 5),
              Container(
                height: 38,
                padding: const EdgeInsets.symmetric(horizontal: 10),
                decoration: BoxDecoration(
                  color: c.backgroundAlt,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: c.glassBorder),
                ),
                child: DropdownButton<String>(
                  value: selectedLanguage,
                  isExpanded: true,
                  underline: const SizedBox.shrink(),
                  dropdownColor: c.surface,
                  style: TextStyle(
                    color: c.textPrimary,
                    fontSize: 11.5,
                    fontWeight: FontWeight.w600,
                  ),
                  items: kStudioAvailableLanguages.entries
                      .map((e) => DropdownMenuItem(value: e.key, child: Text(e.value)))
                      .toList(),
                  onChanged: (v) => onLanguageChanged(v ?? 'auto'),
                ),
              ),
              const SizedBox(height: 4),
              Text(
                'Detección automática recomendada',
                style: TextStyle(fontSize: 9.5, color: c.textMuted),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ),
        ),
      ],
    );
  }

Widget _buildModelStatus(ThemeColors c) {
  final info = modelsInfo[selectedModel];
  final isDownloaded = info?['downloaded'] == true;
  final sizeStr = info?['size'] ??
      (selectedModel == 'turbo'
          ? '~1.5 GB'
          : selectedModel == 'small'
              ? '~460 MB'
              : '~140 MB');

  return Row(
    children: [
      Icon(
        isDownloaded ? Icons.check_circle_rounded : Icons.cloud_download_rounded,
        size: 11,
        color: isDownloaded ? AppColors.success : c.accent,
      ),
      const SizedBox(width: 4),
      Expanded(
        child: Text(
          isDownloaded ? 'En disco ($sizeStr)' : 'Descarga en 1er uso ($sizeStr)',
          style: TextStyle(
            fontSize: 9.5,
            color: isDownloaded ? AppColors.success : c.textMuted,
          ),
          overflow: TextOverflow.ellipsis,
        ),
      ),
    ],
  );
}
}
