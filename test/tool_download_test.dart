import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/system_env.dart';
import 'package:lumtub/tool_manager.dart';

void main() {
  test('a folder held for a moment is moved once it is let go', () async {
    final temp = await Directory.systemTemp.createTemp('lumtub-move');
    addTearDown(() => temp.delete(recursive: true));
    final from = await Directory('${temp.path}/new.partial').create();
    await File('${from.path}/yt-dlp').writeAsString('x');
    // Something in the way, as a virus scanner holding a file would be.
    final to = await Directory('${temp.path}/new').create();
    await File('${to.path}/held').writeAsString('x');
    unawaited(
        Future<void>.delayed(const Duration(milliseconds: 50), () => to.delete(recursive: true)));
    await ToolManager.moveFolder(from, to, waits: const [Duration(milliseconds: 200)]);
    expect(File('${to.path}/yt-dlp').existsSync(), isTrue);
    expect(from.existsSync(), isFalse);

    final stuck = await Directory('${temp.path}/stuck.partial').create();
    final blocked = await Directory('${temp.path}/stuck').create();
    await File('${blocked.path}/held').writeAsString('x');
    await expectLater(
        ToolManager.moveFolder(stuck, blocked, waits: const [Duration(milliseconds: 1)]),
        throwsA(isA<FileSystemException>()));
  });

  test('The libmpv label is ready before the components are', () {
    final tools = ToolManager(AppDirectories.at(Directory.systemTemp), (a, b) {},
        client: MockClient((_) async => http.Response('', 404)));
    expect(tools.libmpvLabel, startsWith('libmpv'));
    expect(() => tools.libmpv, throwsStateError);
  });

  test("Windows' own programs are started by full path", () {
    expect(windowsProgram(r'System32\tar.exe', environment: {'SystemRoot': r'D:\Win\'}),
        r'D:\Win\System32\tar.exe');
    expect(windowsProgram('explorer.exe', environment: {}), r'C:\Windows\explorer.exe');
    expect(windowsProgram(r'System32\reg.exe', environment: {'SystemRoot': r'.\here'}),
        r'C:\Windows\System32\reg.exe');
  });

  test("yt-dlp's checksums count only with yt-dlp's signature", () {
    final sums = File('crates/lumtub-extractor/testdata/yt-dlp-SHA2-256SUMS').readAsStringSync();
    final signature = File('crates/lumtub-extractor/testdata/yt-dlp-SHA2-256SUMS.sig').readAsBytesSync();
    expect(ToolManager.verifyYtDlpSums(sums, signature, '2026.11.24.232900'), isNull);
    expect(ToolManager.verifyYtDlpSums(sums.replaceFirst('4', '5'), signature, '2026.11.24.232900'),
        contains('does not match'));
    expect(ToolManager.verifyYtDlpSums(sums, signature.sublist(0, 100), '2026.11.24.232900'),
        isNotNull);
    // A real signature from November passed off as a later release's.
    expect(ToolManager.verifyYtDlpSums(sums, signature, '2027.01.05.000000'), isNotNull);
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('the core takes libmpv-2.dll out of a 7z archive on any Windows', () async {
    final temp = await Directory.systemTemp.createTemp('lumtub-7z');
    addTearDown(() => temp.delete(recursive: true));
    // include/mpv/client.h and bin/libmpv-2.dll, LZMA2 as 7-Zip writes them.
    final archive = File('${temp.path}${Platform.pathSeparator}mpv-dev.7z')
      ..writeAsBytesSync(base64Decode(
          'N3q8ryccAASZaLytgQAAAAAAAAApAAAAAAAAAOJ7qFABAAVoZWFkZXIAAQAITVogbGlibXB2AAAAgTMHrjGY4vuPSmv36Xb8zVxwi7lDPJKrW6TRDuvtgPFw1ym3r3qGKacUioPks+ptjwkbCDBEFwYJ4C5P6f7Nyb8naq4st5Sitv3nt6F2/PDsEgigKkh7n8G59NHigkMZQVlcMdh/wAAXBhcBCWoKAcyYC/gABwsBAAEjAwEBBV0AAIAADICFAAgKAYtlBTgAAA=='));
    final out = '${temp.path}${Platform.pathSeparator}libmpv-2.dll';
    expect(NativeCore.extract7zFile(archive.path, 'libmpv-2.dll', out), isNull);
    expect(File(out).readAsStringSync(), 'MZ libmpv');
    // An existing file is never overwritten, and a miss leaves nothing.
    expect(NativeCore.extract7zFile(archive.path, 'libmpv-2.dll', out), isNotNull);
    final missing = '${temp.path}${Platform.pathSeparator}mpv.exe';
    expect(NativeCore.extract7zFile(archive.path, 'mpv.exe', missing), contains('no such file'));
    expect(File(missing).existsSync(), isFalse);
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('a download GitHub answers with 504 is asked again', () async {
    final temp = await Directory.systemTemp.createTemp('lumtub-tools');
    addTearDown(() => temp.delete(recursive: true));
    final body = utf8.encode('yt-dlp');
    var asked = 0;
    final client = MockClient((request) async {
      asked++;
      return asked < 3 ? http.Response('Gateway Time-out', 504) : http.Response.bytes(body, 200);
    });
    final tools = ToolManager(AppDirectories.at(temp), (a, b) {}, client: client);
    final asset = {
      'name': 'yt-dlp',
      'browser_download_url': 'https://github.com/yt-dlp/yt-dlp/releases/download/1/yt-dlp',
      'digest': 'sha256:${sha256.convert(body)}',
    };
    final file = await tools.downloadVerified(asset, temp, (a, b) {});
    expect(await file.readAsBytes(), body);
    expect(asked, 3);
  }, timeout: const Timeout(Duration(seconds: 60)));

  test('a download that keeps failing gives up with the last answer', () async {
    final temp = await Directory.systemTemp.createTemp('lumtub-tools');
    addTearDown(() => temp.delete(recursive: true));
    var asked = 0;
    final client = MockClient((request) async {
      asked++;
      return http.Response('Not Found', 404);
    });
    final tools = ToolManager(AppDirectories.at(temp), (a, b) {}, client: client);
    final asset = {
      'name': 'yt-dlp',
      'browser_download_url': 'https://github.com/yt-dlp/yt-dlp/releases/download/1/yt-dlp',
      'digest': 'sha256:${'0' * 64}',
    };
    await expectLater(
        tools.downloadVerified(asset, temp, (a, b) {}), throwsA(isA<HttpException>()));
    expect(asked, 1);
  });

  test('a first start offline opens without yt-dlp and uses it once it comes', () async {
    final temp = await Directory.systemTemp.createTemp('lumtub-offline');
    addTearDown(() => temp.delete(recursive: true));
    var asked = 0;
    final tools = ToolManager(AppDirectories.at(temp), (a, b) {}, client: MockClient((_) async {
      asked++;
      throw http.ClientException('Failed host lookup: api.github.com');
    }))
      ..missingYtDlpWaits = List.filled(3, const Duration(milliseconds: 20));
    addTearDown(tools.dispose);
    await tools.initialize();
    final paths = await tools.ensureReady();
    expect(paths.ytDlp, isEmpty);
    expect(tools.ytDlpMissing, isTrue);
    final came = Completer<String>();
    tools.onYtDlp = came.complete;
    // The network is back and a yt-dlp is in place, as an install leaves it.
    final folder = Directory('${tools.root.path}/yt-dlp/2026.12.01.000000')
      ..createSync(recursive: true);
    File('${folder.path}/yt-dlp').writeAsStringSync('');
    expect(await came.future.timeout(const Duration(seconds: 20)), '${folder.path}/yt-dlp');
    expect(tools.ytDlpMissing, isFalse);
    // The yt-dlp first asked for, then Deno, then the try in the background.
    expect(asked, greaterThanOrEqualTo(3));
  }, skip: Platform.isWindows ? 'Windows needs the bundled libmpv-2.dll' : null);
}
