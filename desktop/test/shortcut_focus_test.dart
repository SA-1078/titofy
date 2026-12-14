import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:titofy/shell/shortcut_focus.dart';

void main() {
  testWidgets('sin foco no bloquea los atajos', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: SizedBox()));
    expect(focusBlocksGlobalShortcuts(null), isFalse);
    expect(focusBlocksGlobalShortcuts(FocusManager.instance.primaryFocus), isFalse);
  });

  testWidgets('un campo de texto con foco bloquea los atajos', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(
      MaterialApp(home: Scaffold(body: TextField(focusNode: node))),
    );
    node.requestFocus();
    await tester.pump();
    expect(focusBlocksGlobalShortcuts(FocusManager.instance.primaryFocus), isTrue);
  });

  testWidgets('un slider con foco bloquea los atajos', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Slider(value: 0.5, onChanged: (_) {}, focusNode: node),
        ),
      ),
    );
    node.requestFocus();
    await tester.pump();
    expect(focusBlocksGlobalShortcuts(FocusManager.instance.primaryFocus), isTrue);
  });

  testWidgets('un elemento de menú con foco bloquea los atajos', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MenuItemButton(
            focusNode: node,
            onPressed: () {},
            child: const Text('x'),
          ),
        ),
      ),
    );
    node.requestFocus();
    await tester.pump();
    expect(focusBlocksGlobalShortcuts(FocusManager.instance.primaryFocus), isTrue);
  });

  testWidgets('un botón normal no bloquea los atajos', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: IconButton(
            focusNode: node,
            onPressed: () {},
            icon: const Icon(Icons.add),
          ),
        ),
      ),
    );
    node.requestFocus();
    await tester.pump();
    expect(focusBlocksGlobalShortcuts(FocusManager.instance.primaryFocus), isFalse);
  });
}
