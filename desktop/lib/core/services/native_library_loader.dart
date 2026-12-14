// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'dart:io';

import 'package:path/path.dart' as p;

/// Localiza y abre la librería nativa `titofy_ffi` probando todos los candidatos.
class NativeLibraryLoader {
  NativeLibraryLoader._();

  /// Nombre de archivo de la librería según el sistema operativo.
  static String fileNameFor(String os) {
    if (os == 'windows') return 'titofy_ffi.dll';
    if (os == 'macos') return 'libtitofy_ffi.dylib';
    return 'libtitofy_ffi.so';
  }

  /// Rutas candidatas en orden de prioridad: primero la librería empaquetada junto
  /// al ejecutable, luego la variable `TITOFY_FFI_LIB` y por último las rutas de
  /// desarrollo (`rust/target/...`), que nunca deben ganar a la empaquetada.
  static List<String> candidatePaths({
    required String exeDir,
    required String cwd,
    required Map<String, String> env,
    required String os,
  }) {
    final name = fileNameFor(os);
    final override = env['TITOFY_FFI_LIB'];
    return <String>[
      if (os == 'linux') p.join(exeDir, 'lib', name),
      if (os == 'macos') p.join(exeDir, '..', 'Frameworks', name),
      p.join(exeDir, name),
      if (override != null && override.trim().isNotEmpty) override,
      p.join(cwd, 'rust', 'target', 'release', name),
      p.join(cwd, '..', 'rust', 'target', 'release', name),
      p.join(cwd, 'rust', 'target', 'debug', name),
      p.join(cwd, '..', 'rust', 'target', 'debug', name),
    ];
  }

  /// Abre el primer candidato que exista y cargue. Si uno falla (DLL corrupta, de otra
  /// arquitectura, dependencia ausente...) sigue con el siguiente y, como último
  /// recurso, deja que el sistema busque [bareName]. Lanza con todos los motivos si
  /// ninguno funciona.
  static T openFirst<T>(
    List<String> candidates,
    String bareName,
    T Function(String path) open, {
    bool Function(String path)? exists,
  }) {
    final fileExists = exists ?? (String path) => File(path).existsSync();
    final errors = <String>[];
    for (final path in candidates) {
      if (!fileExists(path)) continue;
      try {
        return open(path);
      } catch (e) {
        errors.add('$path: $e');
      }
    }
    try {
      return open(bareName);
    } catch (e) {
      errors.add('$bareName: $e');
    }
    throw Exception('No se pudo cargar la librería nativa. Intentos: ${errors.join(' | ')}');
  }
}
