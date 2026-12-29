// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/core/services/api/python_ai_engine.dart';
import 'package:titofy/core/services/api_service.dart';
import 'package:titofy/features/studio/subtitles/subtitles_dialog.dart';

class _FakeApi extends Fake implements ApiService {
  @override
  final PythonAiEngine python = PythonAiEngine();
}

void main() {
  testWidgets('el diálogo se dibuja sin desbordes y sin motor no deja generar', (tester) async {
    tester.view.physicalSize = const Size(900, 620);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(MaterialApp(
      home: Scaffold(body: SubtitlesDialog(api: _FakeApi())),
    ));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(find.text('Arrastra un video o haz clic para elegirlo'), findsOneWidget);
    expect(find.textContaining('Necesita el motor de IA Python'), findsOneWidget);
    final generate = tester.widget<FilledButton>(find.widgetWithText(FilledButton, 'Generar'));
    expect(generate.onPressed, isNull);
  });
}
