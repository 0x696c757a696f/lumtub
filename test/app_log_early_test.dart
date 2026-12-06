import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_log.dart';

void main() {
  test('lines logged before the log opens are written once it does, at their own time', () async {
    final folder = await Directory.systemTemp.createTemp('lumtub_log');
    addTearDown(() => folder.delete(recursive: true));
    logInfo('First frame shown 900 ms after start');
    final before = DateTime.now();
    await Future<void>.delayed(const Duration(milliseconds: 20));
    final log = (await AppLog.open(folder))!;
    AppLog.level = LogLevel.info;
    logInfo('Lumtub started');
    await log.flush();
    final lines = log.file.readAsLinesSync();
    expect(lines, hasLength(2));
    expect(lines.first, endsWith('First frame shown 900 ms after start'));
    expect(DateTime.parse(lines.first.split(' ').first).isAfter(before), isFalse);
    expect(lines.last, endsWith('Lumtub started'));
    // Once the log has been open, nothing waits for it any more.
    AppLog.current = null;
    logInfo('After the log was closed');
    final again = (await AppLog.open(folder))!;
    await again.flush();
    expect(again.file.readAsStringSync(), isNot(contains('After the log was closed')));
    AppLog.current = null;
  });
}
