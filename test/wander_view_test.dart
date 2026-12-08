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

  testWidgets('the rule panel keeps the popularity weights and the before-AI switch',
      (tester) async {
    final root = Directory.systemTemp.createTempSync('wander_rules');
    addTearDown(() {
      try {
        root.deleteSync(recursive: true);
      } on FileSystemException {
        // Left in the temp folder.
      }
    });
    tester.view.physicalSize = const Size(1200, 2400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = AppController()..directories = AppDirectories.at(root);
    final wander = controller.wander!;
    await tester.runAsync(wander.load);
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(body: WanderView(controller: controller, header: const SizedBox()))));
    await tester.pump();
    await tester.tap(find.text(wander.mode.label).first);
    await tester.pumpAndSettle();
    expect(find.text('Popular of all time'), findsOneWidget);
    expect(find.text('Little known'), findsOneWidget);
    expect(find.text('Everything else'), findsOneWidget);
    // Little known as far right as it goes.
    final cold = find.byType(Slider).at(1);
    await tester.ensureVisible(cold);
    await tester.pumpAndSettle();
    await tester.drag(cold, const Offset(2000, 0));
    await tester.pump();
    final ai = find.text('Only from before generative AI');
    await tester.ensureVisible(ai);
    await tester.pumpAndSettle();
    await tester.tap(ai);
    await tester.pump();
    await tester.tap(find.text('Use this rule'));
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await tester.pumpAndSettle();
    expect(wander.beforeAi, isTrue);
    expect(wander.heat.cold, wander.maxWeight);
    expect(wander.heat.hot, 1);
    // Kept by the core: read again from disk.
    final again = AppController()..directories = AppDirectories.at(root);
    await tester.runAsync(again.wander!.load);
    expect(again.wander!.beforeAi, isTrue);
    expect(again.wander!.heat.cold, wander.maxWeight);
  });
}
