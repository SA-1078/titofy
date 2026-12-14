import 'package:flutter/material.dart';

import '../../core/services/api_service.dart';
import 'widgets/model_install_dialog.dart';

/// Comprueba que el modelo Whisper elegido esté descargado. Si no lo está, abre el
/// instalador en lugar de dejar que el motor use en silencio otro modelo más débil
/// (p. ej. pedir TURBO y recibir BASE). Devuelve `true` si ya se puede procesar.
Future<bool> ensureStudioModelAvailable(
  BuildContext context,
  ApiService api,
  String model,
) async {
  bool isReady(List<Map<String, dynamic>> models) =>
      models.any((m) => m['id']?.toString() == model && m['downloaded'] == true);

  if (isReady(await api.getModels())) return true;
  if (!context.mounted) return false;
  await ModelInstallDialog.show(context, currentModel: model);
  return isReady(await api.getModels());
}

/// Texto de estado inicial según la estrategia elegida en el Studio.
String studioInitialStatus(String mode) => switch (mode) {
      'ai_only' => 'Transcribiendo con Whisper IA Local...',
      'online_only' => 'Consultando proveedores de letras online...',
      _ => 'Buscando letra y calibrando con audio...',
    };
