import 'package:flutter/material.dart';
import '../../core/services/api_service.dart';
import '../../core/services/engine_status_text.dart';
import '../../core/services/locale_service.dart';
import '../../core/theme/colors.dart';

/// Indicador de estado del motor de IA local (en línea / sin conexión).
class TopBarAiStatusChip extends StatelessWidget {
  final ApiService api;
  final LocaleService loc;

  const TopBarAiStatusChip({super.key, required this.api, required this.loc});

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: engineDescription(
        isNative: api.isNativeEngine,
        isOnline: api.isOnline,
        baseUrl: api.baseUrl,
      ),
      child: InkWell(
      borderRadius: BorderRadius.circular(14),
      onTap: () async {
        if (!api.isOnline) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(engineStartingMessage(isNative: api.isNativeEngine, baseUrl: api.baseUrl)),
              duration: Duration(seconds: 3),
            ),
          );
          await api.ensureServerRunning();
        }
      },
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
        decoration: BoxDecoration(
          color: (api.isOnline ? AppColors.success : AppColors.error).withOpacity(0.12),
          borderRadius: BorderRadius.circular(12),
          border: Border.all(
            color: (api.isOnline ? AppColors.success : AppColors.error).withOpacity(0.4),
          ),
        ),
        child: Row(
          children: [
            Container(
              width: 6.5,
              height: 6.5,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: api.isOnline ? AppColors.success : AppColors.error,
              ),
            ),
            const SizedBox(width: 6),
            Text(
              api.isOnline ? loc.t('iaOnline') : loc.t('iaOffline'),
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.w700,
                color: api.isOnline ? AppColors.success : AppColors.error,
                letterSpacing: 0.4,
              ),
            ),
          ],
        ),
      ),
      ),
    );
  }
}
