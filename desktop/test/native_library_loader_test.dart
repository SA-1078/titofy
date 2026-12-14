import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/native_library_loader.dart';

void main() {
  group('candidatePaths', () {
    test('la DLL empaquetada va antes que las rutas de desarrollo', () {
      final c = NativeLibraryLoader.candidatePaths(
        exeDir: 'C:/app',
        cwd: 'C:/dev/titofy/desktop',
        env: const {},
        os: 'windows',
      );
      final packaged = c.indexWhere((e) => e.contains('app') && e.endsWith('titofy_ffi.dll') && !e.contains('target'));
      final dev = c.indexWhere((e) => e.contains('target'));
      expect(packaged, 0);
      expect(dev, greaterThan(packaged));
    });

    test('TITOFY_FFI_LIB va después de la empaquetada y antes de desarrollo', () {
      final c = NativeLibraryLoader.candidatePaths(
        exeDir: '/opt/titofy',
        cwd: '/home/u/titofy/desktop',
        env: const {'TITOFY_FFI_LIB': '/custom/libx.so'},
        os: 'linux',
      );
      final override = c.indexOf('/custom/libx.so');
      expect(override, greaterThan(c.indexWhere((e) => e.contains('/opt/titofy'))));
      expect(override, lessThan(c.indexWhere((e) => e.contains('target'))));
    });

    test('nombre según plataforma', () {
      expect(NativeLibraryLoader.fileNameFor('windows'), 'titofy_ffi.dll');
      expect(NativeLibraryLoader.fileNameFor('macos'), 'libtitofy_ffi.dylib');
      expect(NativeLibraryLoader.fileNameFor('linux'), 'libtitofy_ffi.so');
    });
  });

  group('openFirst', () {
    test('si el primer candidato falla prueba el siguiente', () {
      final tried = <String>[];
      final r = NativeLibraryLoader.openFirst<String>(
        ['a.dll', 'b.dll'],
        'bare.dll',
        (path) {
          tried.add(path);
          if (path == 'a.dll') throw Exception('corrupta');
          return 'ok:$path';
        },
        exists: (_) => true,
      );
      expect(r, 'ok:b.dll');
      expect(tried, ['a.dll', 'b.dll']);
    });

    test('ignora candidatos inexistentes y usa el nombre simple al final', () {
      final r = NativeLibraryLoader.openFirst<String>(
        ['no.dll'],
        'bare.dll',
        (path) => 'ok:$path',
        exists: (_) => false,
      );
      expect(r, 'ok:bare.dll');
    });

    test('si todo falla lanza con todos los motivos', () {
      expect(
        () => NativeLibraryLoader.openFirst<String>(
          ['a.dll'],
          'bare.dll',
          (path) => throw Exception('fallo $path'),
          exists: (_) => true,
        ),
        throwsA(predicate((e) => e.toString().contains('a.dll') && e.toString().contains('bare.dll'))),
      );
    });
  });
}
