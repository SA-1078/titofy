/// Textos del estado real del motor de IA (nativo Rust o servidor HTTP remoto).
///
/// Funciones puras para poder probarlas sin widgets ni servicios.

/// Descripción corta del motor activo, para tooltips y estados.
String engineDescription({
  required bool isNative,
  required bool isOnline,
  required String baseUrl,
}) {
  if (isNative) return 'Motor Rust nativo';
  final url = baseUrl.replaceFirst(RegExp(r'^https?://'), '');
  return isOnline ? 'Servidor de IA en $url' : 'Servidor de IA sin conexión ($url)';
}

/// Mensaje al intentar arrancar el motor desde la barra superior.
String engineStartingMessage({
  required bool isNative,
  required String baseUrl,
}) {
  if (isNative) return 'Iniciando motor Rust nativo...';
  final url = baseUrl.replaceFirst(RegExp(r'^https?://'), '');
  return 'Conectando con el servidor de IA local ($url)...';
}
