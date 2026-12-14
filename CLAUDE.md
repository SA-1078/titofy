# Titofy — reglas del proyecto

Estas reglas aplican a **todo** el código del repositorio (Rust, Dart/Flutter, JavaScript, Python, scripts), en cualquier carpeta.

## 1. Límite de 400 líneas por archivo

- Ningún archivo de código puede superar **400 líneas**.
- Aplica a archivos nuevos y a los existentes: si uno pasa del límite, se segmenta y modulariza por responsabilidad (módulos pequeños y cohesivos, idealmente 150-300 líneas).
- Al dividir, la API pública y las rutas de import no deben cambiar: usar reexports (`pub use` en Rust, `export` en Dart, `module.exports` en JS) para no romper a quien ya importa el archivo original.
- Antes de cerrar cualquier cambio, comprobar el tamaño de cada archivo tocado o creado (`wc -l`).
- Quedan fuera solo los archivos generados o de dependencias: lockfiles (`pubspec.lock`, `Cargo.lock`, `package-lock.json`), `generated_plugin*`, `GeneratedPluginRegistrant*`, `project.pbxproj` y `target/`.

## 2. Tests siempre en archivos separados

- El código de tests **nunca** va mezclado con el código de producción en el mismo archivo.
- Rust: en el archivo de producción solo `#[cfg(test)] mod tests;`, y el código de los tests en `<módulo>/tests.rs` (para `src/foo.rs` → `src/foo/tests.rs`; para `src/foo/mod.rs` → `src/foo/tests.rs`). Los tests de integración van en `tests/` del crate.
- Dart: tests en `desktop/test/`.
- JavaScript: tests en su propia carpeta o archivos `*.test.js`, nunca dentro de los módulos de `src/`.
- Los tests deben cubrir el comportamiento que se corrige o añade, y el archivo de tests también respeta el límite de 400 líneas.

## Verificación antes de dar un cambio por terminado

- Rust: `cargo test --workspace` (desde `rust/`).
- Dart: `flutter analyze --no-pub --no-fatal-infos` (sin errores ni advertencias reales) y `flutter test --no-pub` (desde `desktop/`).
- JavaScript: `node --check` de los archivos modificados.
