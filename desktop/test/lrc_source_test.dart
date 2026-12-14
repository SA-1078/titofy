import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/lyrics/lrc_source.dart';

void main() {
  test('una letra que menciona whisper o calibrado NO se marca como IA/híbrida', () {
    const lrc = '[ti:Song]\n[ar:Alguien]\n'
        '[00:01.00]Whisper in the dark\n[00:05.00]calibrado y alineada con audio\n';
    expect(inferLrcSource(lrc), LrcSourceKind.localFile);
  });

  test('detecta Whisper en la cabecera [by:]', () {
    const lrc = '[ti:Song]\n[by:Whisper IA (Transcripción)]\n[00:01.00]hola\n';
    expect(inferLrcSource(lrc), LrcSourceKind.localAi);
  });

  test('detecta letra alineada en la cabecera [by:]', () {
    const lrc = '[by:Fuente 1 · Alineada con Audio]\n[00:01.00]hola\n';
    expect(inferLrcSource(lrc), LrcSourceKind.hybrid);
  });

  test('acepta comentarios # y CRLF en la cabecera', () {
    const lrc = '# ai_generated\r\n[00:01.00]hola\r\n';
    expect(inferLrcSource(lrc), LrcSourceKind.localAi);
  });

  test('la cabecera termina en la primera marca de tiempo', () {
    const lrc = '[00:01.00]hola\n[by:whisper]\n';
    expect(inferLrcSource(lrc), LrcSourceKind.localFile);
  });

  test('híbrido tiene prioridad sobre IA', () {
    const lrc = '[by:whisper calibrado]\n[00:01.00]x\n';
    expect(inferLrcSource(lrc), LrcSourceKind.hybrid);
  });
}
