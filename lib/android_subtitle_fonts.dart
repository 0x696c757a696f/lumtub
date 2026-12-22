import 'dart:io';

import 'app_log.dart';
import 'native_core.dart';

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

  /// The family for each script whose font was found, filled by [prepare].
  static final families = <String, String>{};

  /// Whether Noto Sans CJK was found.
  static bool cjk = false;

  /// The family for Latin, Greek and Cyrillic letters the CJK font lacks,
  /// such as Polish ł, ę and ś: Roboto on Android, the app's Noto Sans on
  /// iOS; null when it was not found.
  static String? latin;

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

  /// The fonts found, as lumtub_core's font choice reads them
  /// (crates/lumtub-subtitle/src/subtitle_fonts.rs). Built for each question,
  /// so the core never keeps a copy that could fall out of step.
  static Map<String, Object?> get _fonts =>
      {'families': families, 'cjk': cjk, 'latin': latin, 'cjkFamilies': cjkFamilies};

  static Map<String, dynamic> _ask(Map<String, Object?> request) =>
      NativeCore.instance?.subtitleFonts(request) ?? const {};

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
    final answer = _ask({
      'ask': 'forLines',
      'fonts': _fonts,
      'lines': lines,
      'language': language,
      'together': together,
    });
    return (drawable: answer['drawable'] == true, main: answer['main'] as String?);
  }

  /// [text] in stretches each drawn whole by one family: one stretch when
  /// one family draws it all ([familyFor]), more for a line mixing
  /// scripts, such as Hindi with English words or Arabic with Chinese.
  /// Spaces, digits and punctuation go with the stretch before them.
  /// Null when some letter has no font here.
  static List<({String text, String family})>? runs(String text, {String language = ''}) {
    final runs = _ask({'ask': 'runs', 'fonts': _fonts, 'text': text, 'language': language})['runs'];
    if (runs is! List) return null;
    return [
      for (final run in runs.cast<Map<String, dynamic>>())
        (text: run['text'] as String, family: run['family'] as String),
    ];
  }

  /// The scripts that have a font of their own in [text], each with one of
  /// its characters.
  static Map<String, int> scriptsIn(String text) {
    final scripts = _ask({'ask': 'scriptsIn', 'text': text})['scripts'];
    return scripts is Map ? scripts.cast<String, int>() : const {};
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
    final runs = _ask({'ask': 'stretches', 'text': text, 'families': families})['runs'];
    return [
      if (runs is List)
        for (final run in runs.cast<Map<String, dynamic>>())
          (text: run['text'] as String, family: run['family'] as String?),
    ];
  }

  /// The one family that draws all of [text], for subtitles whose language
  /// is [language]; null when no one family can.
  static String? familyFor(String text, {String language = ''}) =>
      _ask({'ask': 'familyFor', 'fonts': _fonts, 'text': text, 'language': language})['family']
          as String?;

  /// The stretches of each of [lines] in one call for a whole track
  /// ([LinesMode]); null for a line drawn as it is. [font] is the family
  /// the lines' style names ([LinesMode.against]); [scriptFamilies] the
  /// added fonts ([LinesMode.stretches]).
  static List<List<({String text, String? family})>?> linesRuns(List<String> lines, LinesMode mode,
      {String language = '', String? font, Map<String, String> scriptFamilies = const {}}) {
    final read = _ask({
      'ask': 'lines',
      'fonts': _fonts,
      'lines': lines,
      'language': language,
      'mode': mode.name,
      'font': font,
      'families': scriptFamilies,
    })['lines'];
    if (read is! List || read.length != lines.length) return List.filled(lines.length, null);
    return [
      for (final runs in read)
        runs is List
            ? [
                for (final run in runs.cast<Map<String, dynamic>>())
                  (text: run['text'] as String, family: run['family'] as String?),
              ]
            : null,
    ];
  }
}

/// Which stretches [AndroidSubtitleFonts.linesRuns] gives for a line.
enum LinesMode {
  /// A line no one family draws, in its stretches (Android, iOS).
  mixed,

  /// A line some of which another family than its style's draws.
  against,

  /// A line with a stretch in a script whose font was added (Linux).
  stretches,
}
