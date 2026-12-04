import 'dart:io';

import 'app_log.dart';

/// Fonts for subtitles drawn by libmpv (libass) on Android.
///
/// Android's libmpv has no fontconfig, so libass sees only the fonts in
/// `sub-fonts-dir` and draws everything in the one `sub-font` names: it
/// does not fall back to another font for a character that one lacks. So
/// the folder holds links to the system's own fonts, Noto Sans CJK for
/// Chinese, Japanese, Korean, Latin, Greek and Cyrillic, Roboto for the
/// accented letters Noto Sans CJK lacks (Polish ł, ę, ś) and one font for
/// each other script, and the font is picked by the script of the text on
/// screen. A line mixing scripts no one of them draws whole, such as Hindi
/// with English words, is drawn in stretches each in its own font ([runs]),
/// marked in Lumtub's copies of the subtitles; only a letter no font here
/// has leaves the video's subtitles to Flutter's view, which falls back by
/// itself.
///
/// iOS works the same way with the app's own fonts ([prepareIos]): libass
/// looking through Core Text there stalled mpv's video thread for seconds.
class AndroidSubtitleFonts {
  AndroidSubtitleFonts._();

  static const _system = '/system/fonts';

  /// The system font for each script outside Noto Sans CJK, by the start
  /// of its file name, in order of preference.
  static const _scriptFiles = {
    'Arabic': ['NotoNaskhArabic-', 'NotoSansArabic-'],
    'Hebrew': ['NotoSansHebrew-'],
    'Thai': ['NotoSansThai-'],
    'Lao': ['NotoSansLao-'],
    'Khmer': ['NotoSansKhmer-'],
    'Myanmar': ['NotoSansMyanmar-'],
    'Devanagari': ['NotoSansDevanagari-'],
    'Bengali': ['NotoSansBengali-'],
    'Gujarati': ['NotoSansGujarati-'],
    'Gurmukhi': ['NotoSansGurmukhi-'],
    'Tamil': ['NotoSansTamil-'],
    'Telugu': ['NotoSansTelugu-'],
    'Kannada': ['NotoSansKannada-'],
    'Malayalam': ['NotoSansMalayalam-'],
    'Sinhala': ['NotoSansSinhala-'],
    'Oriya': ['NotoSansOriya-'],
    'Ethiopic': ['NotoSansEthiopic-'],
    'Georgian': ['NotoSansGeorgian-'],
    'Armenian': ['NotoSansArmenian-'],
    'Tibetan': ['NotoSerifTibetan-', 'NotoSansTibetan-'],
    'Mongolian': ['NotoSansMongolian-'],
    'Syriac': ['NotoSansSyriac-'],
    'Thaana': ['NotoSansThaana-'],
    'NKo': ['NotoSansNKo-'],
    'Tifinagh': ['NotoSansTifinagh-'],
    'Cherokee': ['NotoSansCherokee-'],
    'CanadianAboriginal': ['NotoSansCanadianAboriginal-'],
    'Yi': ['NotoSansYi-'],
    'Lisu': ['NotoSansLisu-'],
    'Vai': ['NotoSansVai-'],
    'Bamum': ['NotoSansBamum-'],
    'SylotiNagri': ['NotoSansSylotiNagri-'],
    'Saurashtra': ['NotoSansSaurashtra-'],
    'KayahLi': ['NotoSansKayahLi-'],
    'Javanese': ['NotoSansJavanese-'],
    'Cham': ['NotoSansCham-'],
    'TaiViet': ['NotoSansTaiViet-'],
    'MeeteiMayek': ['NotoSansMeeteiMayek-'],
    'Limbu': ['NotoSansLimbu-'],
    'TaiLe': ['NotoSansTaiLe-'],
    'NewTaiLue': ['NotoSansNewTaiLue-'],
    'Buginese': ['NotoSansBuginese-'],
    'TaiTham': ['NotoSansTaiTham-'],
    'Balinese': ['NotoSansBalinese-'],
    'Sundanese': ['NotoSansSundanese-'],
    'Batak': ['NotoSansBatak-'],
    'Lepcha': ['NotoSansLepcha-'],
    'OlChiki': ['NotoSansOlChiki-'],
    'Osage': ['NotoSansOsage-'],
    'HanifiRohingya': ['NotoSansHanifiRohingya-'],
    'Chakma': ['NotoSansChakma-'],
    'Adlam': ['NotoSansAdlam-'],
  };

  /// The characters of each script in [_scriptFiles].
  static final _scripts = {
    'Arabic': RegExp(r'[؀-ۿݐ-ݿࢠ-ࣿﭐ-﷿ﹰ-﻿]'),
    'Hebrew': RegExp(r'[֐-׿יִ-ﭏ]'),
    'Thai': RegExp(r'[฀-๿]'),
    'Lao': RegExp(r'[຀-໿]'),
    'Khmer': RegExp(r'[ក-៿]'),
    'Myanmar': RegExp(r'[က-႟]'),
    'Devanagari': RegExp(r'[ऀ-ॿ]'),
    'Bengali': RegExp(r'[ঀ-৿]'),
    'Gujarati': RegExp(r'[઀-૿]'),
    'Gurmukhi': RegExp(r'[਀-੿]'),
    'Tamil': RegExp(r'[஀-௿]'),
    'Telugu': RegExp(r'[ఀ-౿]'),
    'Kannada': RegExp(r'[ಀ-೿]'),
    'Malayalam': RegExp(r'[ഀ-ൿ]'),
    'Sinhala': RegExp(r'[඀-෿]'),
    'Oriya': RegExp(r'[଀-୿]'),
    'Ethiopic': RegExp(r'[ሀ-᎟]'),
    'Georgian': RegExp(r'[Ⴀ-ჿ]'),
    'Armenian': RegExp(r'[԰-֏]'),
    'Tibetan': RegExp(r'[\u0F00-\u0FFF]'),
    'Mongolian': RegExp(r'[\u1800-\u18AF]'),
    'Syriac': RegExp(r'[\u0700-\u074F\u0860-\u086F]'),
    'Thaana': RegExp(r'[\u0780-\u07BF]'),
    'NKo': RegExp(r'[\u07C0-\u07FF]'),
    'Tifinagh': RegExp(r'[\u2D30-\u2D7F]'),
    'Cherokee': RegExp(r'[\u13A0-\u13FF\uAB70-\uABBF]'),
    'CanadianAboriginal': RegExp(r'[\u1400-\u167F\u18B0-\u18FF]'),
    'Yi': RegExp(r'[\uA000-\uA4CF]'),
    'Lisu': RegExp(r'[\uA4D0-\uA4FF]'),
    'Vai': RegExp(r'[\uA500-\uA63F]'),
    'Bamum': RegExp(r'[\uA6A0-\uA6FF]'),
    'SylotiNagri': RegExp(r'[\uA800-\uA82F]'),
    'Saurashtra': RegExp(r'[\uA880-\uA8DF]'),
    'KayahLi': RegExp(r'[\uA900-\uA92F]'),
    'Javanese': RegExp(r'[\uA980-\uA9DF]'),
    'Cham': RegExp(r'[\uAA00-\uAA5F]'),
    'TaiViet': RegExp(r'[\uAA80-\uAADF]'),
    'MeeteiMayek': RegExp(r'[\uAAE0-\uAAFF\uABC0-\uABFF]'),
    'Limbu': RegExp(r'[\u1900-\u194F]'),
    'TaiLe': RegExp(r'[\u1950-\u197F]'),
    'NewTaiLue': RegExp(r'[\u1980-\u19DF]'),
    'Buginese': RegExp(r'[\u1A00-\u1A1F]'),
    'TaiTham': RegExp(r'[\u1A20-\u1AAF]'),
    'Balinese': RegExp(r'[\u1B00-\u1B7F]'),
    'Sundanese': RegExp(r'[\u1B80-\u1BBF\u1CC0-\u1CCF]'),
    'Batak': RegExp(r'[\u1BC0-\u1BFF]'),
    'Lepcha': RegExp(r'[\u1C00-\u1C4F]'),
    'OlChiki': RegExp(r'[\u1C50-\u1C7F]'),
    'Osage': RegExp(r'[\u{104B0}-\u{104FF}]', unicode: true),
    'HanifiRohingya': RegExp(r'[\u{10D00}-\u{10D3F}]', unicode: true),
    'Chakma': RegExp(r'[\u{11100}-\u{1114F}]', unicode: true),
    'Adlam': RegExp(r'[\u{1E900}-\u{1E95F}]', unicode: true),
  };

  static final _letter = RegExp(r'[\p{L}]', unicode: true);
  static final _kana = RegExp(r'[぀-ヿ]');
  static final _hangul = RegExp(r'[가-힯ᄀ-ᇿ㄰-㆏]');

  /// The family for each script whose font was found, filled by [prepare].
  static final families = <String, String>{};

  /// Whether Noto Sans CJK was found.
  static bool cjk = false;

  /// The family for Latin, Greek and Cyrillic letters the CJK font lacks,
  /// such as Polish ł, ę and ś: Roboto on Android, the app's Noto Sans on
  /// iOS; null when it was not found.
  static String? latin;

  /// A letter or mark the bundled Noto Sans SC has no glyph for. Shaping
  /// would draw ś there as s plus a lone accent, and ł as a box.
  static final _beyondCjk = RegExp(
    r'(?![\u00A0-\u0103\u0110-\u0113\u011A\u011B\u0128-\u012B\u0143\u0144\u0147\u0148\u014C-\u014F\u0152\u0153\u0168-\u016D\u0192'
    r'\u01A0\u01A1\u01AF\u01B0\u01CD-\u01DC\u01F8\u01F9\u0251\u0261\u02BB\u02C7\u02C9-\u02CB\u02D9\u02EA\u02EB'
    r'\u0391-\u03A1\u03A3-\u03A9\u03B1-\u03C9\u0401\u0410-\u044F\u0451\u1E3E\u1E3F\u1EA0-\u1EF9])[\u00A0-\u052F\u1D00-\u1FFF]',
  );

  /// Letters Noto Sans CJK or [latin] has: Latin, Greek, Cyrillic,
  /// Chinese, Japanese and Korean.
  static final _drawnLetters = RegExp(
      r'[A-Za-z\u00AA-\u052F\u1D00-\u1FFF\u1100-\u11FF\u2E80-\u9FFF\uA960-\uA97F\uAC00-\uD7FF\uF900-\uFAFF\uFF00-\uFFEF]|[\u{20000}-\u{3FFFF}]',
      unicode: true);

  /// Text of Latin, Greek and Cyrillic letters, digits, the usual
  /// punctuation and currency signs only, all of which [latin] has.
  static final _latinOnly = RegExp(r'^[\s -~ -ɏͰ-ͷͺ-Ϳ΄-ΊΌΎ-ΡΣ-ϡϰ-ԯḀ-ỿ‐-‧‰-›₠-₿]*$');

  /// Chinese, Japanese or Korean characters, which [latin] lacks.
  static final _cjkText = RegExp(
      r'[\u1100-\u11FF\u2E80-\u9FFF\uAC00-\uD7AF\uF900-\uFAFF\uFF00-\uFFEF]|[\u{20000}-\u{3FFFF}]',
      unicode: true);

  /// The family drawing Chinese, Japanese and Korean text as each language
  /// writes it: Android's Noto Sans CJK, or the iPhone app's own fonts.
  static Map<String, String> cjkFamilies = _androidCjk;

  static const _androidCjk = {
    'ja': 'Noto Sans CJK JP',
    'ko': 'Noto Sans CJK KR',
    'zh-Hant': 'Noto Sans CJK TC',
    'zh': 'Noto Sans CJK SC'
  };

  /// On iOS: makes [folder] hold links to the app's own fonts, Noto Sans SC
  /// in [flutterFonts] (with Latin, Greek, Cyrillic and kana) and the
  /// others in [bundled] (Korean, Noto Sans for the accented letters Noto
  /// Sans SC lacks and one for each other script), and
  /// returns it; null when Noto Sans SC is not there. [downloaded] are the
  /// Japanese, Korean or traditional Chinese faces downloaded as data packs
  /// (CjkFontPacks), by forms and with their families, which then draw
  /// those languages in their own character forms.
  static Future<String?> prepareIos(String folder,
      {required String flutterFonts,
      required String bundled,
      Map<String, (File, String)> downloaded = const {}}) async {
    try {
      const sc = 'NotoSansSC-Regular.ttf';
      final hasSc = File('$flutterFonts/$sc').existsSync();
      final names = Directory(bundled).existsSync()
          ? ([for (final f in Directory(bundled).listSync()) f.path.split(RegExp(r'[/\\]')).last]
            ..sort())
          : <String>[];
      // Without the Chinese face the other scripts are still drawn by
      // libass; Chinese, Japanese and Korean lines go to Flutter's view.
      if (!hasSc && names.isEmpty) return null;
      if (!hasSc) logWarn('No $sc in $flutterFonts; libass draws no Chinese, Japanese or Korean');
      final dir = Directory(folder);
      if (dir.existsSync()) dir.deleteSync(recursive: true);
      dir.createSync(recursive: true);
      if (hasSc) Link('$folder/$sc').createSync('$flutterFonts/$sc');
      families.clear();
      latin = null;
      var korean = false;
      for (final name in names) {
        if (!RegExp(r'\.[ot]tf$').hasMatch(name)) continue;
        Link('$folder/$name').createSync('$bundled/$name');
        if (name.startsWith('NotoSansKR-')) korean = true;
        if (name.startsWith('NotoSans-')) latin = 'Noto Sans';
        for (final MapEntry(key: script, value: prefixes) in _scriptFiles.entries) {
          if (prefixes.any(name.startsWith)) families.putIfAbsent(script, () => familyOf(name));
        }
      }
      for (final (file, _) in downloaded.values) {
        Link('$folder/${file.uri.pathSegments.last}').createSync(file.path);
      }
      cjk = hasSc;
      cjkFamilies = {
        'ja': downloaded['ja']?.$2 ?? 'Noto Sans SC',
        'ko': downloaded['ko']?.$2 ?? (korean ? 'Noto Sans KR' : 'Noto Sans SC'),
        'zh-Hant': downloaded['zh-Hant']?.$2 ?? 'Noto Sans SC',
        'zh': 'Noto Sans SC',
      };
      return folder;
    } catch (e) {
      logWarn('Could not gather the subtitle fonts: $e');
      return null;
    }
  }

  /// Makes [folder] hold links to the system fonts libass may use and
  /// returns it; null when Android has no Noto Sans CJK.
  static Future<String?> prepare(String folder, {String system = _system}) async {
    try {
      final names = [
        await for (final f in Directory(system).list()) f.path.split(RegExp(r'[/\\]')).last
      ]..sort();
      final dir = Directory(folder);
      if (await dir.exists()) await dir.delete(recursive: true);
      await dir.create(recursive: true);
      Future<void> link(String name) async {
        try {
          await Link('$folder/$name').create('$system/$name');
        } on FileSystemException {
          await File('$system/$name').copy('$folder/$name');
        }
      }

      final cjkFile = names.where((n) => n.startsWith('NotoSansCJK-Regular.tt')).firstOrNull;
      cjk = cjkFile != null;
      cjkFamilies = _androidCjk;
      if (!cjk) return null;
      await link(cjkFile!);
      families.clear();
      final roboto =
          names.where((n) => RegExp(r'^Roboto-(Regular|VF)\.[ot]tf$').hasMatch(n)).firstOrNull;
      if (roboto != null) await link(roboto);
      latin = roboto == null ? null : 'Roboto';
      for (final MapEntry(key: script, value: prefixes) in _scriptFiles.entries) {
        for (final prefix in prefixes) {
          // The plain face, not the narrower UI one nor a bold or serif one.
          final file = names
              .where((n) => n.startsWith(prefix) && RegExp(r'-(Regular|VF)\.[ot]tf$').hasMatch(n))
              .firstOrNull;
          if (file == null) continue;
          await link(file);
          families[script] = familyOf(file);
          break;
        }
      }
      return folder;
    } catch (e) {
      logWarn('Could not gather the system fonts for subtitles: $e');
      return null;
    }
  }

  /// "NotoNaskhArabic-Regular.ttf" is the family "Noto Naskh Arabic".
  static String familyOf(String file) =>
      file.split('-').first.replaceAllMapped(RegExp(r'(?<=[a-z])(?=[A-Z])'), (_) => ' ');

  /// For the lines libmpv shows, the main subtitle's first and the second
  /// subtitle's after it: the family for the main one, and whether libmpv
  /// can draw them at all. Each is a track of its own in its own font (the
  /// second one is Lumtub's copy in the family for its track), so each line
  /// only has to fit one font by itself: Polish under Chinese is drawn,
  /// Polish and Chinese in one line is not.
  ///
  /// A line mixing scripts is drawable when each stretch of it has a font
  /// ([runs]): Lumtub's copies mark the stretches. Its main family is then
  /// null, and libmpv keeps the font it has.
  ///
  /// [together] is for a second subtitle shown as it is, not as Lumtub's
  /// copy: mpv draws it in the main one's style, so the main family must
  /// draw every line. English under Chinese then takes the Chinese face, as
  /// the Latin one has no Chinese and libass here no fallback (boxes).
  static ({bool drawable, String? main}) forLines(List<String> lines,
      {String language = '', bool together = false}) {
    if (together) {
      final main = lines.isEmpty ? '' : lines.first.trim();
      final second = lines.skip(1).map((l) => l.trim()).where((l) => l.isNotEmpty).join('\n');
      if (second.isEmpty) return forLines([main], language: language);
      final both = familyFor(main.isEmpty ? second : '$main\n$second', language: language);
      if (both != null) return (drawable: true, main: both);
      // A main line mixing scripts is in stretches in Lumtub's copy, each
      // naming its font: the style's font is the second one's.
      final own = familyFor(second, language: language);
      final mainApart = familyFor(main, language: language) == null &&
          (runs(main, language: language)?.length ?? 0) > 1;
      return own != null && mainApart ? (drawable: true, main: own) : (drawable: false, main: null);
    }
    final main = lines.isEmpty ? '' : lines.first.trim();
    final rest = lines.skip(1).map((l) => l.trim()).where((l) => l.isNotEmpty);
    final family = main.isEmpty ? null : familyFor(main, language: language);
    bool fits(String line, String? whole, String language) =>
        whole != null || runs(line, language: language) != null;
    final drawable = (main.isEmpty || fits(main, family, language)) &&
        rest.every((l) => fits(l, familyFor(l), ''));
    return (drawable: drawable, main: family);
  }

  /// The kind of each character [runs] has met: a script, 'cjk', 'letter'
  /// or null.
  static final _kinds = <int, String?>{};

  /// [text] in stretches each drawn whole by one family: one stretch when
  /// one family draws it all ([familyFor]), more for a line mixing
  /// scripts, such as Hindi with English words or Arabic with Chinese.
  /// Spaces, digits and punctuation go with the stretch before them.
  /// Null when some letter has no font here.
  ///
  /// One pass over the text; the stretches are looked up only for a line
  /// no one family draws.
  static List<({String text, String family})>? runs(String text, {String language = ''}) {
    final whole = familyFor(text, language: language);
    if (whole != null) return [(text: text, family: whole)];
    // Each character's kind: a script of [_scripts], 'cjk' for Chinese,
    // Japanese and Korean, 'letter' for any other letter, null for the
    // rest, which joins its neighbours.
    final out = <({String text, String family})>[];
    for (final piece in _pieces(text)) {
      final part = piece.text;
      final family = familyFor(part, language: language);
      if (family == null) {
        // Only spaces or punctuation: drawn in the stretch before.
        if (piece.kind == null && out.isNotEmpty) {
          out[out.length - 1] = (text: out.last.text + part, family: out.last.family);
          continue;
        }
        if (piece.kind == null) continue;
        return null;
      }
      if (out.isNotEmpty && out.last.family == family) {
        out[out.length - 1] = (text: out.last.text + part, family: family);
      } else {
        out.add((text: part, family: family));
      }
    }
    return out.isEmpty ? null : out;
  }

  /// Each character's kind, looked up once per run of the app: a script
  /// of [_scripts], 'cjk' for Chinese, Japanese and Korean, 'letter' for
  /// any other letter, null for the rest (spaces, digits, punctuation).
  static String? _kindOf(int rune) => _kinds.putIfAbsent(rune, () {
        final c = String.fromCharCode(rune);
        for (final MapEntry(key: script, value: pattern) in _scripts.entries) {
          if (pattern.hasMatch(c)) return script;
        }
        if (_cjkText.hasMatch(c) || _kana.hasMatch(c)) return 'cjk';
        return _letter.hasMatch(c) ? 'letter' : null;
      });

  /// [text] in pieces of one kind each; the rest joins the piece before
  /// it, or the first one.
  static List<({String text, String? kind})> _pieces(String text) {
    final pieces = <({StringBuffer text, String? kind})>[];
    for (final rune in text.runes) {
      final kind = _kindOf(rune);
      if (pieces.isEmpty ||
          (kind != null && pieces.last.kind != null && kind != pieces.last.kind)) {
        pieces.add((text: StringBuffer()..writeCharCode(rune), kind: kind));
      } else if (kind != null && pieces.last.kind == null) {
        // Leading spaces or punctuation take the first letters' kind.
        pieces[pieces.length - 1] = (text: pieces.last.text..writeCharCode(rune), kind: kind);
      } else {
        pieces.last.text.writeCharCode(rune);
      }
    }
    return [for (final p in pieces) (text: p.text.toString(), kind: p.kind)];
  }

  /// The scripts of [_scripts] in [text], each with one of its characters.
  static Map<String, int> scriptsIn(String text) {
    final found = <String, int>{};
    for (final rune in text.runes) {
      final kind = _kindOf(rune);
      if (kind != null && kind != 'cjk' && kind != 'letter') found.putIfAbsent(kind, () => rune);
    }
    return found;
  }

  /// The script whose font [fileName] is, by [_scriptFiles]; null for none.
  static String? scriptOfFile(String fileName) {
    for (final MapEntry(key: script, value: prefixes) in _scriptFiles.entries) {
      if (prefixes.any(fileName.startsWith)) return script;
    }
    return null;
  }

  /// [text] in stretches, those in a script of [families] marked with its
  /// family and the rest with null: where libass finds fonts by itself
  /// (fontconfig on Linux) and only [families] were added beside them.
  static List<({String text, String? family})> stretches(
      String text, Map<String, String> families) {
    final out = <({String text, String? family})>[];
    for (final piece in _pieces(text)) {
      final family = families[piece.kind];
      if (out.isNotEmpty && (out.last.family == family || piece.kind == null)) {
        out[out.length - 1] = (text: out.last.text + piece.text, family: out.last.family);
      } else {
        out.add((text: piece.text, family: family));
      }
    }
    return out;
  }

  /// The one family that draws all of [text], for subtitles whose language
  /// is [language]; null when no one family can.
  static String? familyFor(String text, {String language = ''}) {
    final needed = {
      for (final MapEntry(key: script, value: pattern) in _scripts.entries)
        if (pattern.hasMatch(text)) script,
    };
    // The CJK font also has Latin, Greek and Cyrillic; a script font has
    // none of them, so a line mixing the two cannot be drawn in one.
    var other = text;
    for (final pattern in _scripts.values) {
      other = other.replaceAll(pattern, '');
    }
    final rest = _letter.hasMatch(other);
    if (needed.length > 1 || (needed.length == 1 && rest)) return null;
    if (needed.length == 1) return families[needed.first];
    // Without the CJK font only Latin, Greek and Cyrillic lines have one.
    if (!cjk) {
      return _cjkText.hasMatch(text) || _kana.hasMatch(text) || _hangul.hasMatch(text)
          ? null
          : latin;
    }
    // A letter of a script no font here has (Tibetan, Mongolian...).
    if (_letter.hasMatch(other.replaceAll(_drawnLetters, ''))) return null;
    // Polish, Czech, Vietnamese, Ukrainian and the like: the Latin font,
    // unless the text has Chinese too, which that one lacks.
    if (_beyondCjk.hasMatch(other)) return _cjkText.hasMatch(text) ? null : latin;
    // English, French, Russian and the like: the Latin font, whose quotes,
    // apostrophes, dashes and ellipses are as narrow as the letters; the
    // CJK font draws ’ “ ” — … a Chinese character wide.
    if (latin != null && _latinOnly.hasMatch(text) && _letter.hasMatch(text)) return latin;
    // Han characters are drawn in the shapes of the language read.
    if (_kana.hasMatch(text) || language.startsWith('ja')) return cjkFamilies['ja'];
    if (_hangul.hasMatch(text) || language.startsWith('ko')) return cjkFamilies['ko'];
    if (RegExp(r'^zh-(Hant|TW|HK|MO)').hasMatch(language)) return cjkFamilies['zh-Hant'];
    return cjkFamilies['zh'];
  }
}
