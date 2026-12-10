import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/select_builder.dart';

void main() {
  testWidgets('A selection that throws keeps the last value and the page around it',
      (tester) async {
    final notifier = ValueNotifier(0);
    var fail = false;
    String select() => fail ? throw StateError('not ready') : 'value ${notifier.value}';
    Widget app() => Directionality(
        textDirection: TextDirection.ltr,
        child: Column(children: [
          const Text('page'),
          SelectBuilder<String>(
              listenable: notifier,
              select: select,
              builder: (context, value, child) => Text(value)),
        ]));
    final errors = <FlutterErrorDetails>[];
    final before = FlutterError.onError;
    FlutterError.onError = errors.add;
    try {
      await tester.pumpWidget(app());
      expect(find.text('value 0'), findsOneWidget);
      fail = true;
      await tester.pumpWidget(app());
      notifier.value = 1;
      await tester.pump();
      expect(find.text('page'), findsOneWidget);
      expect(find.text('value 0'), findsOneWidget);
      fail = false;
      notifier.value = 2;
      await tester.pump();
      expect(find.text('value 2'), findsOneWidget);
    } finally {
      FlutterError.onError = before;
    }
    expect(errors, hasLength(2));
    expect(errors.first.exception, isStateError);
  });
}
