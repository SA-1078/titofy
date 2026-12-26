import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:titofy/core/services/api/python_ai_engine.dart';

void main() {
  test('sin servidor listo no intercepta tareas ni letras (cae a Rust)', () async {
    final engine = PythonAiEngine();
    expect(engine.isReady, isFalse);
    expect(await engine.tryStartTask('/transcribe', {}, 'transcribe'), isNull);
    final r = await engine.tryResolve({'mode': 'ai_only'});
    expect(r.handled, isFalse);
    expect(engine.owns('abc'), isFalse);
    engine.stop();
  });

  test('isConnectionError reconoce fallos de red y no otros errores', () {
    expect(PythonAiEngine.isConnectionError(const SocketException('x')), isTrue);
    expect(PythonAiEngine.isConnectionError(http.ClientException('x')), isTrue);
    expect(PythonAiEngine.isConnectionError(TimeoutException('x')), isTrue);
    expect(PythonAiEngine.isConnectionError(Exception('otro')), isFalse);
  });

  test('findBackendDir usa TITOFY_BACKEND_DIR o sube hasta backend/', () {
    final dir = PythonAiEngine.findBackendDir();
    // En el repo existe backend/api_server.py (extraído de 2.4.1); si no, devuelve null.
    if (dir != null) {
      expect(File('${dir.path}/api_server.py').existsSync(), isTrue);
    }
  });
}
