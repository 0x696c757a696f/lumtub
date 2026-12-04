import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/android_subtitle_fonts.dart';
import 'package:lumtub/libass_layout.dart';

void main() {
  setUp(() {
    AndroidSubtitleFonts.cjk = true;
    AndroidSubtitleFonts.latin = 'Roboto';
    AndroidSubtitleFonts.families
      ..clear()
      ..addAll(
          {'Arabic': 'Noto Naskh Arabic', 'Thai': 'Noto Sans Thai', 'Hebrew': 'Noto Sans Hebrew'});
  });

  test('a system font file name gives its family', () {
    expect(AndroidSubtitleFonts.familyOf('NotoNaskhArabic-Regular.ttf'), 'Noto Naskh Arabic');
    expect(AndroidSubtitleFonts.familyOf('NotoSansDevanagari-VF.ttf'), 'Noto Sans Devanagari');
  });

  test(
      'Chinese, Japanese, Korean, Latin and Cyrillic share Noto Sans CJK, in the shapes of the language',
      () {
    expect(AndroidSubtitleFonts.familyFor('因此，首先\nSo first, the sandbox'), 'Noto Sans CJK SC');
    expect(AndroidSubtitleFonts.familyFor('因此', language: 'zh-Hant'), 'Noto Sans CJK TC');
    expect(AndroidSubtitleFonts.familyFor('そして最初に'), 'Noto Sans CJK JP');
    expect(AndroidSubtitleFonts.familyFor('안녕하세요 hello'), 'Noto Sans CJK KR');
    expect(AndroidSubtitleFonts.familyFor('Привет, мир'), 'Roboto',
        reason: 'lines without Chinese, Japanese or Korean take the Latin font');
  });

  test('quotes, apostrophes and dashes in Western lines are not a Chinese character wide', () {
    expect(AndroidSubtitleFonts.familyFor('actually that way at all—that’s what I'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('“Hello,” she said… ‘fine’'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('珍视或视作理所当然的东西——我'), 'Noto Sans CJK SC');
    expect(AndroidSubtitleFonts.familyFor('♪ la la la ♪'), 'Noto Sans CJK SC',
        reason: 'the Latin font may lack the note');
    expect(AndroidSubtitleFonts.familyFor('2026 — 1:30'), 'Noto Sans CJK SC',
        reason: 'no letters, nothing to tell the language by');
    AndroidSubtitleFonts.latin = null;
    expect(AndroidSubtitleFonts.familyFor('that’s what I'), 'Noto Sans CJK SC');
  });

  test('accented letters Noto Sans CJK lacks get the Latin font, as whole lines', () {
    expect(
        AndroidSubtitleFonts.familyFor(
            'historia świętego, dzisiaj świętej\nalbo raczej w sumie błogosławionej'),
        'Roboto');
    expect(AndroidSubtitleFonts.familyFor('Nadwrażliwość'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('Nadwraz\u0307liwos\u0301c\u0301'), 'Roboto',
        reason: 'decomposed accents too');
    expect(AndroidSubtitleFonts.familyFor('Dobrý den, příteli'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('Привіт, їжак'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('Xin chào thế giới'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('café, naïve, Müller · lǜ'), 'Roboto');
    expect(AndroidSubtitleFonts.familyFor('圣人的短篇故事\nhistoria świętego'), isNull,
        reason: 'no one font has both');
    AndroidSubtitleFonts.latin = null;
    expect(AndroidSubtitleFonts.familyFor('błogosławionej'), isNull);
  });

  test('the main and the second subtitle each need only a font of their own', () {
    expect(
        AndroidSubtitleFonts.forLines(['w sensie, no bo w takim świecie żyli.', '因为那就是他们生活的世界。']),
        (drawable: true, main: 'Roboto'));
    expect(AndroidSubtitleFonts.forLines(['因为那就是他们生活的世界。', 'w takim świecie żyli']),
        (drawable: true, main: 'Noto Sans CJK SC'));
    expect(AndroidSubtitleFonts.forLines(['مرحبا بالعالم', '你好，世界']),
        (drawable: true, main: 'Noto Naskh Arabic'));
    expect(AndroidSubtitleFonts.forLines(['Dobrý den, příteli', 'สวัสดี']),
        (drawable: true, main: 'Roboto'));
    expect(AndroidSubtitleFonts.forLines(['', '你好']), (drawable: true, main: null),
        reason: 'no main line: its font stays');
    expect(AndroidSubtitleFonts.forLines(['圣人的短篇故事 historia świętego', '']),
        (drawable: true, main: null),
        reason: 'drawn in stretches');
    expect(AndroidSubtitleFonts.forLines(['hello', 'مرحبا 你好']), (drawable: true, main: 'Roboto'));
    expect(AndroidSubtitleFonts.forLines(['hello', 'नमस्ते']).drawable, isFalse,
        reason: 'no Devanagari font was found');
    // The second subtitle's copy holds the main lines after a blank line.
    const copy = '早上好。亲爱的朋友们。\n\u00a0\n20 dzień listopada, piątunio.';
    expect(AndroidSubtitleFonts.forLines(['20 dzień listopada, piątunio.', copy]).drawable, isTrue,
        reason: 'in stretches too');
    expect(
        AndroidSubtitleFonts.forLines(['20 dzień listopada, piątunio.', secondCopyOwnText(copy)]),
        (drawable: true, main: 'Roboto'));
  });

  test('a second subtitle shown as it is needs the main font to draw it too', () {
    // mpv draws it in the main subtitle's style: Roboto has no Chinese.
    expect(
        AndroidSubtitleFonts.forLines(['But my name is Father Mike.', '但我的名字是迈克神父。'],
            together: true),
        (drawable: true, main: 'Noto Sans CJK SC'));
    expect(AndroidSubtitleFonts.forLines(['Hello there.', 'Bonjour.'], together: true),
        (drawable: true, main: 'Roboto'));
    expect(AndroidSubtitleFonts.forLines(['', '你好'], together: true),
        (drawable: true, main: 'Noto Sans CJK SC'));
    expect(AndroidSubtitleFonts.forLines(['Hello', ''], together: true),
        (drawable: true, main: 'Roboto'));
    expect(AndroidSubtitleFonts.forLines(['w takim świecie żyli', '你好'], together: true),
        (drawable: false, main: null),
        reason: 'no one font has Polish and Chinese');
    expect(AndroidSubtitleFonts.forLines(['圣人的短篇故事 historia świętego', '你好'], together: true),
        (drawable: true, main: 'Noto Sans CJK SC'),
        reason: 'the main line is in stretches in its copy');
  });

  test('a line mixing scripts is drawn in stretches, each in its font', () {
    AndroidSubtitleFonts.families['Devanagari'] = 'Noto Sans Devanagari';
    AndroidSubtitleFonts.families['Adlam'] = 'Noto Sans Adlam';
    final runs = AndroidSubtitleFonts.runs;
    expect(runs('ogni componente del sistema'),
        [(text: 'ogni componente del sistema', family: 'Roboto')]);
    expect(runs('यह iPhone बहुत अच्छा है'), [
      (text: 'यह ', family: 'Noto Sans Devanagari'),
      (text: 'iPhone ', family: 'Roboto'),
      (text: 'बहुत अच्छा है', family: 'Noto Sans Devanagari'),
    ]);
    expect(runs('مرحبا 你好!'),
        [(text: 'مرحبا ', family: 'Noto Naskh Arabic'), (text: '你好!', family: 'Noto Sans CJK SC')]);
    expect(runs('圣人的短篇故事 historia świętego'), [
      (text: '圣人的短篇故事 ', family: 'Noto Sans CJK SC'),
      (text: 'historia świętego', family: 'Roboto')
    ]);
    expect(runs('“Hello” — สวัสดี.'),
        [(text: '“Hello” — ', family: 'Roboto'), (text: 'สวัสดี.', family: 'Noto Sans Thai')]);
    expect(runs('नमस्ते\nhello'),
        [(text: 'नमस्ते\n', family: 'Noto Sans Devanagari'), (text: 'hello', family: 'Roboto')]);
    expect(
        runs('\u{1E900}\u{1E901} hello'),
        [
          (text: '\u{1E900}\u{1E901} ', family: 'Noto Sans Adlam'),
          (text: 'hello', family: 'Roboto')
        ],
        reason: 'beyond the BMP');
    expect(runs('hello ᠮᠣᠩᠭᠣᠯ'), isNull, reason: 'no Mongolian font was found');
    expect(AndroidSubtitleFonts.forLines(['hello', 'ᠮᠣᠩᠭᠣᠯ']).drawable, isFalse);
  });

  test('on Linux only stretches in scripts with downloaded fonts name them', () {
    expect(AndroidSubtitleFonts.scriptsIn('hello བཀྲ مرحبا'), {'Tibetan': 0xF56, 'Arabic': 0x645});
    expect(AndroidSubtitleFonts.stretches('yes བཀྲ་ཤིས no', {'Tibetan': 'Noto Serif Tibetan'}), [
      (text: 'yes ', family: null),
      (text: 'བཀྲ་ཤིས ', family: 'Noto Serif Tibetan'),
      (text: 'no', family: null),
    ]);
    expect(AndroidSubtitleFonts.scriptOfFile('NotoSerifTibetan-Regular.ttf'), 'Tibetan');
    expect(AndroidSubtitleFonts.scriptOfFile('NotoSans-Regular.ttf'), isNull);
  });

  test('another script gets its own font, alone with digits and punctuation', () {
    expect(AndroidSubtitleFonts.familyFor('مرحبا بالعالم 2026!'), 'Noto Naskh Arabic');
    expect(AndroidSubtitleFonts.familyFor('สวัสดี'), 'Noto Sans Thai');
  });

  test('text no one font draws, or a script whose font is missing, is left to Flutter', () {
    expect(AndroidSubtitleFonts.familyFor('مرحبا\n你好'), isNull);
    expect(AndroidSubtitleFonts.familyFor('สวัสดี hello'), isNull);
    expect(AndroidSubtitleFonts.familyFor('नमस्ते'), isNull,
        reason: 'no Devanagari font was found');
    expect(AndroidSubtitleFonts.familyFor('བཀྲ་ཤིས་བདེ་ལེགས'), isNull,
        reason: 'no Tibetan font was found');
    AndroidSubtitleFonts.families['Tibetan'] = 'Noto Serif Tibetan';
    expect(AndroidSubtitleFonts.familyFor('བཀྲ་ཤིས་བདེ་ལེགས'), 'Noto Serif Tibetan');
    AndroidSubtitleFonts.cjk = false;
    expect(AndroidSubtitleFonts.familyFor('你好'), isNull, reason: 'no CJK font');
    expect(AndroidSubtitleFonts.familyFor('hello'), AndroidSubtitleFonts.latin,
        reason: 'Latin needs no CJK font');
  });

  test('the folder links the CJK font and the plain face of each script, nothing else', () async {
    final root = Directory.systemTemp.createTempSync('fonts');
    addTearDown(() => root.deleteSync(recursive: true));
    final system = Directory('${root.path}/system')..createSync();
    for (final name in [
      'NotoSansCJK-Regular.ttc',
      'NotoNaskhArabic-Regular.ttf',
      'NotoNaskhArabic-Bold.ttf',
      'NotoNaskhArabicUI-Regular.ttf',
      'NotoSansThai-Regular.ttf',
      'NotoColorEmoji.ttf',
      'Roboto-Regular.ttf'
    ]) {
      File('${system.path}/$name').writeAsStringSync('x');
    }
    final folder = await AndroidSubtitleFonts.prepare('${root.path}/subs', system: system.path);
    expect(folder, '${root.path}/subs');
    expect(Directory(folder!).listSync().map((f) => f.path.split(RegExp(r'[/\\]')).last).toSet(), {
      'NotoSansCJK-Regular.ttc',
      'Roboto-Regular.ttf',
      'NotoNaskhArabic-Regular.ttf',
      'NotoSansThai-Regular.ttf'
    });
    expect(
        AndroidSubtitleFonts.families, {'Arabic': 'Noto Naskh Arabic', 'Thai': 'Noto Sans Thai'});
    expect(AndroidSubtitleFonts.latin, 'Roboto');
    File('${system.path}/NotoSansCJK-Regular.ttc').deleteSync();
    expect(await AndroidSubtitleFonts.prepare('${root.path}/subs', system: system.path), isNull,
        reason: 'without the CJK font libass gets nothing');
  });

  test("on iOS the folder links the app's own fonts, Korean in Noto Sans KR", () async {
    final root = Directory.systemTemp.createTempSync('fonts');
    addTearDown(() => root.deleteSync(recursive: true));
    final flutter = Directory('${root.path}/flutter')..createSync();
    final bundled = Directory('${root.path}/bundled')..createSync();
    File('${flutter.path}/NotoSansSC-Regular.ttf').writeAsStringSync('x');
    for (final name in [
      'NotoSansKR-Regular.otf',
      'NotoSans-Regular.ttf',
      'NotoSansArabic-Regular.ttf',
      'NotoSansThai-Regular.ttf',
      'SOURCES.md'
    ]) {
      File('${bundled.path}/$name').writeAsStringSync('x');
    }
    final android = AndroidSubtitleFonts.cjkFamilies;
    addTearDown(() => AndroidSubtitleFonts.cjkFamilies = android);
    final folder = await AndroidSubtitleFonts.prepareIos('${root.path}/subs',
        flutterFonts: flutter.path, bundled: bundled.path);
    expect(Directory(folder!).listSync().map((f) => f.path.split(RegExp(r'[/\\]')).last).toSet(), {
      'NotoSansSC-Regular.ttf',
      'NotoSansKR-Regular.otf',
      'NotoSans-Regular.ttf',
      'NotoSansArabic-Regular.ttf',
      'NotoSansThai-Regular.ttf'
    });
    expect(File('$folder/NotoSansKR-Regular.otf').readAsStringSync(), 'x');
    expect(AndroidSubtitleFonts.families, {'Arabic': 'Noto Sans Arabic', 'Thai': 'Noto Sans Thai'});
    expect(AndroidSubtitleFonts.familyFor('안녕하세요 hello'), 'Noto Sans KR');
    expect(AndroidSubtitleFonts.familyFor('そして最初に'), 'Noto Sans SC');
    expect(AndroidSubtitleFonts.familyFor('因此 so'), 'Noto Sans SC');
    expect(AndroidSubtitleFonts.familyFor('สวัสดี'), 'Noto Sans Thai');
    expect(AndroidSubtitleFonts.familyFor('błogosławionej'), 'Noto Sans');
    // Without the Chinese face libass still draws the other scripts.
    File('${flutter.path}/NotoSansSC-Regular.ttf').deleteSync();
    expect(
        await AndroidSubtitleFonts.prepareIos('${root.path}/subs',
            flutterFonts: flutter.path, bundled: bundled.path),
        isNotNull);
    expect(AndroidSubtitleFonts.familyFor('błogosławionej'), 'Noto Sans');
    expect(AndroidSubtitleFonts.familyFor('สวัสดี'), 'Noto Sans Thai');
    expect(AndroidSubtitleFonts.familyFor('因此 so'), isNull);
    expect(AndroidSubtitleFonts.forLines(['ciao', '你好']).drawable, isFalse);
    // With no font at all there is nothing for libass.
    for (final f in bundled.listSync()) {
      f.deleteSync();
    }
    expect(
        await AndroidSubtitleFonts.prepareIos('${root.path}/subs',
            flutterFonts: flutter.path, bundled: bundled.path),
        isNull);
  });

  test('the app bundles the Chinese face libass on iOS starts from', () {
    // Left out of pubspec.yaml once (0.2.59 to 0.2.61): iOS subtitles all
    // fell to Flutter's view and never reached picture in picture.
    final pubspec = File('pubspec.yaml').readAsStringSync();
    expect(pubspec, contains('asset: assets/fonts/NotoSansSC-Regular.ttf'));
    expect(File('assets/fonts/NotoSansSC-Regular.ttf').existsSync(), isTrue);
  });

  test('on iOS downloaded Japanese and traditional Chinese faces draw those languages', () async {
    final root = Directory.systemTemp.createTempSync('fonts');
    addTearDown(() => root.deleteSync(recursive: true));
    final flutter = Directory('${root.path}/flutter')..createSync();
    final bundled = Directory('${root.path}/bundled')..createSync();
    File('${flutter.path}/NotoSansSC-Regular.ttf').writeAsStringSync('x');
    final jp = File('${root.path}/NotoSansJP.ttf')..writeAsStringSync('jp');
    final android = AndroidSubtitleFonts.cjkFamilies;
    addTearDown(() => AndroidSubtitleFonts.cjkFamilies = android);
    final folder = await AndroidSubtitleFonts.prepareIos('${root.path}/subs',
        flutterFonts: flutter.path,
        bundled: bundled.path,
        downloaded: {'ja': (jp, 'Noto Sans JP')});
    expect(File('$folder/NotoSansJP.ttf').readAsStringSync(), 'jp');
    expect(AndroidSubtitleFonts.familyFor('そして最初に'), 'Noto Sans JP');
    expect(AndroidSubtitleFonts.familyFor('直角', language: 'ja'), 'Noto Sans JP');
    expect(AndroidSubtitleFonts.familyFor('直角', language: 'zh-TW'), 'Noto Sans SC');
    expect(AndroidSubtitleFonts.familyFor('直角'), 'Noto Sans SC');
  });
}
