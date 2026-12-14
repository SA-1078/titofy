import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

/// Directorios de cache LRC que se registran en el motor nativo Rust.
Future<List<String>> collectNativeCacheDirs() async {
  final dirs = <String>[];
  try {
    final support = await getApplicationSupportDirectory();
    final appLrc = p.join(support.path, 'lrc');
    Directory(appLrc).createSync(recursive: true);
    dirs.add(appLrc);
  } catch (e) {
    debugPrint('[NativeCacheDirs] Sin carpeta de soporte de la app: $e');
  }

  final sysLrc = p.join(Directory.systemTemp.path, 'titofy', 'lrc');
  try {
    Directory(sysLrc).createSync(recursive: true);
    dirs.add(sysLrc);
  } catch (e) {
    debugPrint('[NativeCacheDirs] Sin carpeta temporal de caché: $e');
  }

  for (final rel in ['cli/lrc', '../cli/lrc']) {
    final d = Directory(rel);
    if (d.existsSync()) {
      dirs.add(d.absolute.path);
    }
  }
  return dirs;
}
