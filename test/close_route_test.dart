import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/close_route.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  final navigatorKey = GlobalKey<NavigatorState>();

  Future<void> show(WidgetTester tester) => tester.pumpWidget(
        MaterialApp(
          navigatorKey: navigatorKey,
          onGenerateRoute: (settings) => HomeRoute<void>(
            builder: (context) => const Scaffold(body: Text('Home page')),
            settings: settings,
          ),
        ),
      );

  void dialog(WidgetTester tester, String text) => showDialog<void>(
        context: navigatorKey.currentContext!,
        builder: (context) => AlertDialog(content: Text(text)),
      );

  testWidgets('a pop with only the first page left keeps it', (tester) async {
    await show(tester);
    navigatorKey.currentState!.pop();
    await tester.pumpAndSettle();
    expect(find.text('Home page'), findsOneWidget);
    expect(navigatorKey.currentState!.canPop(), isFalse);
  });

  testWidgets('closing a dialog twice leaves the page', (tester) async {
    await show(tester);
    dialog(tester, 'Dialog');
    await tester.pumpAndSettle();
    final inside = tester.element(find.text('Dialog'));
    closeRoute(inside);
    closeRoute(inside);
    await tester.pumpAndSettle();
    expect(find.text('Dialog'), findsNothing);
    expect(find.text('Home page'), findsOneWidget);
  });

  testWidgets('closing from the first page does nothing', (tester) async {
    await show(tester);
    closeRoute(tester.element(find.text('Home page')));
    await tester.pumpAndSettle();
    expect(find.text('Home page'), findsOneWidget);
  });

  testWidgets('a panel in the overlay closes nothing', (tester) async {
    await show(tester);
    final entry = OverlayEntry(builder: (context) => const Text('Docked'));
    navigatorKey.currentState!.overlay!.insert(entry);
    await tester.pump();
    closeRoute(tester.element(find.text('Docked')));
    await tester.pumpAndSettle();
    expect(find.text('Home page'), findsOneWidget);
    entry.remove();
  });

  testWidgets('a dialog under another closes alone', (tester) async {
    await show(tester);
    dialog(tester, 'Lower');
    await tester.pumpAndSettle();
    final lower = tester.element(find.text('Lower'));
    dialog(tester, 'Upper');
    await tester.pumpAndSettle();
    closeRoute(lower, 'done');
    await tester.pumpAndSettle();
    expect(find.text('Lower'), findsNothing);
    expect(find.text('Upper'), findsOneWidget);
    expect(find.text('Home page', skipOffstage: false), findsOneWidget);
  });
}
