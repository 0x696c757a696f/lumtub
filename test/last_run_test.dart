import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/native_core.dart';

void main() {
  test('a run that does not end normally is reported at the next start', () {
    if (NativeCore.instance == null) return;
    final logs = Directory.systemTemp.createTempSync('lumtub-last-run');
    addTearDown(() => logs.deleteSync(recursive: true));
    // The first start has nothing before it.
    expect(NativeCore.lastRunBegin(logs.path), isNull);
    // Started again without the first run ending: it did not exit normally.
    expect(NativeCore.lastRunBegin(logs.path), contains('did not exit normally'));
    // A normal exit leaves nothing to report.
    NativeCore.lastRunEnd();
    expect(NativeCore.lastRunBegin(logs.path), isNull);
    NativeCore.lastRunEnd();
  });
}
