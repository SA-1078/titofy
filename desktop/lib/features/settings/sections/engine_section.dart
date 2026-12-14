import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../core/theme/colors.dart';
import '../../../core/services/api_service.dart';
import '../widgets/settings_card_container.dart';

/// Sección del motor de IA local (estado, reinicio y URL del microservicio).
class EngineSection extends StatelessWidget {
  final TextEditingController urlController;

  const EngineSection({super.key, required this.urlController});

  @override
  Widget build(BuildContext context) {
    final api = context.watch<ApiService>();
    final c = context.colors;
    return SettingsCardContainer(
      title: 'MOTOR DE IA LOCAL',
      icon: Icons.memory_rounded,
      children: [
        Row(
          children: [
            Container(
              width: 10,
              height: 10,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: api.isOnline ? AppColors.success : AppColors.error,
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    api.isNativeEngine
                        ? 'Motor nativo Rust activo (${(api.lastHealth?['gpu_backend'] ?? 'cpu').toString().toUpperCase()} · sin Python)'
                        : api.isOnline
                            ? 'Conexión activa con el servidor de IA (${api.baseUrl})'
                            : 'Servidor de IA no detectado en ${api.baseUrl}',
                    style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.bold,
                      color: api.isOnline ? AppColors.success : AppColors.error,
                    ),
                  ),
                  if (!api.isOnline && api.lastErrorMessage != null) ...[
                    const SizedBox(height: 4),
                    Text(
                      api.lastErrorMessage!,
                      style: TextStyle(
                        fontSize: 11,
                        color: AppColors.error.withOpacity(0.85),
                      ),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ],
                ],
              ),
            ),
            ElevatedButton.icon(
              icon: api.isStartingBackend
                  ? const SizedBox(
                      width: 14,
                      height: 14,
                      child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white),
                    )
                  : const Icon(Icons.refresh_rounded, size: 16),
              label: Text(api.isOnline ? 'Reiniciar Conexión' : 'Iniciar Servidor'),
              style: ElevatedButton.styleFrom(
                backgroundColor: api.isOnline ? c.surfaceHover : c.primary,
                foregroundColor: api.isOnline ? c.textPrimary : Colors.white,
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
              ),
              onPressed: api.isStartingBackend ? null : () => api.restartBackend(),
            ),
          ],
        ),
        if (!api.isNativeEngine) ...[
          const SizedBox(height: 16),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: urlController,
                  style: TextStyle(fontSize: 13, color: c.textPrimary),
                  decoration: InputDecoration(
                    labelText: 'URL del Microservicio Local',
                    labelStyle: TextStyle(color: c.textSecondary, fontSize: 12),
                    filled: true,
                    fillColor: c.backgroundAlt,
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(10),
                      borderSide: BorderSide.none,
                    ),
                    contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                  ),
                ),
              ),
              const SizedBox(width: 12),
              ElevatedButton(
                style: ElevatedButton.styleFrom(
                  backgroundColor: c.surfaceHover,
                  foregroundColor: c.textPrimary,
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
                  padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
                ),
                onPressed: () => api.updateBaseUrl(urlController.text.trim()),
                child: const Text('Guardar'),
              ),
            ],
          ),
        ],
        if (api.lastHealth != null) ...[
          const SizedBox(height: 14),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: c.backgroundAlt,
              borderRadius: BorderRadius.circular(10),
            ),
            child: Row(
              children: [
                Icon(Icons.psychology_rounded, size: 20, color: c.primaryLight),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (api.isNativeEngine && (api.lastHealth!['gpu_devices'] as List?)?.isNotEmpty == true)
                        Text(
                          'GPU activa: ${((api.lastHealth!['gpu_devices'] as List).first as Map)['name']} (${((api.lastHealth!['gpu_devices'] as List).first as Map)['vram_total_mb']} MiB)',
                          style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: c.textPrimary),
                        ),
                      Text(
                        'Modelos en memoria: ${(api.lastHealth!['models_loaded'] as List?)?.isNotEmpty == true ? (api.lastHealth!['models_loaded'] as List).join(', ') : 'Ninguno cargado aún (se cargan on-demand)'}',
                        style: TextStyle(fontSize: 12, color: c.textSecondary),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}
