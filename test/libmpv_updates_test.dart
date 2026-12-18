import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/libmpv_updates.dart';

void main() {
  const base = LibmpvBuild('20261018', LibmpvBuild.baseVariant);
  const v3 = LibmpvBuild('20261018', LibmpvBuild.v3Variant);

  test('names the Windows archive of a release for each CPU', () {
    const tag = 'libmpv-20261215-412645e6e';
    expect(libmpvAssetName(tag, LibmpvBuild.v3Variant),
        'libmpv-windows-x86_64-v3-libmpv-20261215-412645e6e.7z');
    expect(libmpvAssetName(tag, LibmpvBuild.baseVariant),
        'libmpv-windows-x86_64-libmpv-20261215-412645e6e.7z');
    expect(libmpvAssetName(tag, LibmpvBuild.arm64Variant),
        'libmpv-windows-aarch64-libmpv-20261215-412645e6e.7z');
  });

  test('takes the newest libmpv release that has the archive', () {
    Map<String, dynamic> release(String tag, List<String> assets,
            {bool draft = false, bool prerelease = false}) =>
        {
          'tag_name': tag,
          'draft': draft,
          'prerelease': prerelease,
          'assets': [
            for (final name in assets) {'name': name}
          ],
        };
    final releases = <Object?>[
      // Other things the repository releases, and unfinished releases.
      release('python-android-arm32-3.14.10-05ddc96b27', ['x.tar.gz']),
      release('libmpv-ios-1.1.0-n9.0.2-9c6439287c', ['libmpv-ios.tar.gz']),
      release('libmpv-20261217-aaaaaaaaa', ['libmpv-windows-x86_64-libmpv-20261217-aaaaaaaaa.7z'],
          draft: true),
      release('libmpv-20261216-bbbbbbbbb', ['libmpv-windows-x86_64-libmpv-20261216-bbbbbbbbb.7z'],
          prerelease: true),
      // Only the x86_64 archive.
      release('libmpv-20261215-ccccccccc', ['libmpv-windows-x86_64-libmpv-20261215-ccccccccc.7z']),
      release('libmpv-20261214-ddddddddd', [
        'libmpv-windows-x86_64-libmpv-20261214-ddddddddd.7z',
        'libmpv-windows-x86_64-v3-libmpv-20261214-ddddddddd.7z',
        'libmpv-windows-aarch64-libmpv-20261214-ddddddddd.7z',
      ]),
      'not a release',
    ];
    expect(newestLibmpvRelease(releases, LibmpvBuild.baseVariant)?['tag_name'],
        'libmpv-20261215-ccccccccc');
    expect(newestLibmpvRelease(releases, LibmpvBuild.v3Variant)?['tag_name'],
        'libmpv-20261214-ddddddddd');
    expect(newestLibmpvRelease(releases, LibmpvBuild.arm64Variant)?['tag_name'],
        'libmpv-20261214-ddddddddd');
    expect(newestLibmpvRelease(releases.sublist(0, 4), LibmpvBuild.baseVariant), isNull);
  });

  test('our builds replace the zhongfly builds older versions downloaded', () {
    const zhongfly = LibmpvBuild('2026-12-11-afd386480c', LibmpvBuild.v3Variant);
    const ours = LibmpvBuild('libmpv-20261215-412645e6e', LibmpvBuild.v3Variant);
    expect(LibmpvBuild.fromFolderName('2026-12-11-afd386480c-x86_64-v3'), zhongfly);
    expect(LibmpvBuild.fromFolderName('libmpv-20261215-412645e6e-x86_64-v3'), ours);
    expect(LibmpvBuild.fromFolderName('libmpv-20261215-412645e6e-aarch64')?.isArm64, isTrue);
    expect(zhongfly.isReplacedBy(ours), isTrue);
    expect(ours.isReplacedBy(zhongfly), isFalse);
    expect(ours.label, '20261215-412645e6e (x86-64-v3)');
  });

  test('an ARM64 build only replaces or is replaced by an ARM64 build', () {
    const arm = LibmpvBuild('20261018', LibmpvBuild.arm64Variant);
    expect(arm.isReplacedBy(const LibmpvBuild('20261019', LibmpvBuild.arm64Variant)), isTrue);
    expect(arm.isReplacedBy(const LibmpvBuild('20261019', LibmpvBuild.v3Variant)), isFalse);
    expect(base.isReplacedBy(const LibmpvBuild('20261019', LibmpvBuild.arm64Variant)), isFalse);
    expect(LibmpvBuild.fromFolderName('20261018-aarch64'), arm);
    expect(LibmpvBuild.fromVersionFile('20261018\naarch64\n'), arm);
    expect(arm.label, '20261018 (ARM64)');
  });

  test('a newer release or the AVX2 build of the same release replaces a build', () {
    expect(base.isReplacedBy(v3), isTrue);
    expect(v3.isReplacedBy(base), isFalse);
    expect(v3.isReplacedBy(const LibmpvBuild('20261019', LibmpvBuild.baseVariant)), isTrue);
    expect(base.isReplacedBy(const LibmpvBuild('20261017', LibmpvBuild.v3Variant)), isFalse);
    expect(base.isReplacedBy(base), isFalse);
  });

  test('reads the bundled version file and folder names', () {
    expect(LibmpvBuild.fromVersionFile('20261018\r\nx86_64\r\n'), base);
    expect(LibmpvBuild.fromVersionFile('20261018'), isNull);
    expect(LibmpvBuild.fromVersionFile('20261018\narm64\n'), isNull);
    expect(LibmpvBuild.fromFolderName('20261018-x86_64-v3'), v3);
    expect(LibmpvBuild.fromFolderName('20261018-x86_64'), base);
    expect(LibmpvBuild.fromFolderName('downloads'), isNull);
  });

  group('state shared with the Windows runner', () {
    late Directory dir;
    late String dll;

    setUp(() {
      dir = Directory.systemTemp.createTempSync('lumtub_mpv');
      dll = '${dir.path}/20261019-x86_64-v3/libmpv-2.dll';
    });
    tearDown(() => dir.deleteSync(recursive: true));

    String read(String name) => File('${dir.path}/$name').readAsStringSync();
    bool exists(String name) => File('${dir.path}/$name').existsSync();

    test('a selected download is used from the next launch', () async {
      final state = LibmpvState(dir, bundled: base);
      await state.select(dll);
      expect(read('use.txt'), dll);
      expect(state.selected, const LibmpvBuild('20261019', LibmpvBuild.v3Variant));
      expect(state.current, base);
      expect(state.usesDownload, isFalse);
    });

    test('playback marks, then confirms, the loaded download', () async {
      final state = LibmpvState(dir, loadedPath: dll, bundled: base);
      await state.markPlaying();
      expect(read('pending.txt'), '$dll\nplaying\n');
      await state.confirm();
      expect(read('confirmed.txt'), dll);
      expect(exists('pending.txt'), isFalse);
      await state.markPlaying();
      expect(exists('pending.txt'), isFalse);
    });

    test('a start that ran a minute does not count against the download', () async {
      // The runner counts starts that have not played a video yet; three
      // in a row set the DLL aside, as the 0.2.88 log showed for a DLL that
      // worked. One that ran fine sets the count back to 0.
      File('${dir.path}/pending.txt').writeAsStringSync('$dll\n2\n');
      final state = LibmpvState(dir, loadedPath: dll, bundled: base);
      await state.ranFine();
      expect(read('pending.txt'), '$dll\n0\n');
      // A video starting stays marked, so a crash then still counts.
      await state.markPlaying();
      await state.ranFine();
      expect(read('pending.txt'), '$dll\nplaying\n');
      // Another DLL's count is left alone.
      File('${dir.path}/pending.txt').writeAsStringSync('${dir.path}/other/libmpv-2.dll\n2\n');
      await state.ranFine();
      expect(read('pending.txt'), '${dir.path}/other/libmpv-2.dll\n2\n');
    });

    test('nothing is written when the bundled DLL is in use', () async {
      final state = LibmpvState(dir, bundled: base);
      await state.markPlaying();
      await state.confirm();
      expect(dir.listSync(), isEmpty);
    });

    test('rolling back blocks the download for good', () async {
      final state = LibmpvState(dir, loadedPath: dll, bundled: base);
      await state.select(dll);
      await state.rollBack();
      expect(exists('use.txt'), isFalse);
      expect(state.hasFailed(dll), isTrue);
      expect(state.selected, isNull);
    });

    test('an app update with a newer bundled DLL drops an older download', () async {
      await LibmpvState(dir, bundled: base).select('${dir.path}/20261017-x86_64-v3/libmpv-2.dll');
      await LibmpvState(dir, bundled: const LibmpvBuild('20261020', LibmpvBuild.baseVariant))
          .dropIfOutdated();
      expect(exists('use.txt'), isFalse);
      expect(exists('failed.txt'), isFalse);
    });

    test('an update that bundles our build drops a zhongfly download', () async {
      await LibmpvState(dir, bundled: base)
          .select('${dir.path}/2026-12-11-afd386480c-x86_64-v3/libmpv-2.dll');
      await LibmpvState(dir,
              bundled: const LibmpvBuild('libmpv-20261215-412645e6e', LibmpvBuild.v3Variant))
          .dropIfOutdated();
      expect(exists('use.txt'), isFalse);
    });

    test('a newer download survives an older bundled DLL', () async {
      final state = LibmpvState(dir, bundled: base);
      await state.select(dll);
      await state.dropIfOutdated();
      expect(exists('use.txt'), isTrue);
    });
  });
}
