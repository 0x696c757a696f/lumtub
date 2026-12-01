import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/ui/wander/wander_view.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('the first open shows the page once the collections are read', (tester) async {
    final root = Directory.systemTemp.createTempSync('wander_view');
    addTearDown(() {
      try {
        root.deleteSync(recursive: true);
      } on FileSystemException {
        // Left in the temp folder.
      }
    });
    final controller = AppController()..directories = AppDirectories.at(root);
    // Reading starts outside the test's fake clock; the page, opening
    // meanwhile, waits for the same reading.
    late Future<void> reading;
    await tester.runAsync(() async {
      reading = controller.wander!.load();
    });
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(body: WanderView(controller: controller, header: const SizedBox()))));
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    await tester.runAsync(() async {
      await reading;
    });
    expect(controller.wander!.loaded, isTrue);
    await tester.pump();
    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.text('Find good things you would never have searched for.'), findsOneWidget);
  });
}
