import 'dart:io';
import 'dart:isolate';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/po_token.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('a kept token is used without opening the page, only on its own network', () async {
    final core = NativeCore.instance;
    if (core == null || !core.library.providesSymbol('lumtub_pot')) return;
    final dir = await Directory.systemTemp.createTemp('lumtub_pot');
    addTearDown(() => dir.delete(recursive: true));
    final folder = dir.path;
    final kept = await Isolate.run(() => NativeCore.pot('keep', {
          'folder': folder,
          'proxy': '',
          'visitor': 'CgtWSVNJVE9S',
          'token': 'TOKEN_123',
          'seconds': 3600,
        }));
    expect(kept, isEmpty);
    var calls = 0;
    const channel = MethodChannel('lumtub/botguard_test');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
      calls++;
      return null;
    });
    String? proxy = '';
    final tokens = PoTokens(folder: folder, proxy: () => proxy, channel: channel);
    expect(await tokens.get(), (visitor: 'CgtWSVNJVE9S', token: 'TOKEN_123'));
    expect(calls, 0, reason: 'a kept token needs no page');
    proxy = 'socks5://127.0.0.1:1080';
    // Another network has no token, and this platform (the test's) cannot
    // make one.
    expect(await tokens.get(), PoTokens.supported ? isNotNull : isNull);
    proxy = '';
    await tokens.forget();
    expect(await tokens.get(), PoTokens.supported ? isNotNull : isNull);
  });
}
