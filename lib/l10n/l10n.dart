import 'dart:convert';
import 'dart:io' show File, FileSystemException;
import 'dart:isolate';
import 'dart:typed_data';
import 'dart:ui' show Locale, PlatformDispatcher;

import 'package:flutter/services.dart' show AssetBundle, AssetManifest, rootBundle;

/// A language the interface can be shown in. The source strings are
/// English, each wrapped in a tr call; every other language, simplified
/// Chinese included, is a file in assets/l10n named by its language tag,
/// mapping each source string to its translation.
class AppLanguage {
  const AppLanguage(this.tag);

  /// The language Windows uses, or English when Lumtub has no good
  /// translation for it.
  static const system = AppLanguage('system');
  static const zhHans = AppLanguage('zh-Hans');
  static const en = AppLanguage('en');

  /// The language tag, the file's name without .json.
  final String tag;

  /// The language's own name, the same in every language.
  String get nativeName => _nativeNames[tag] ?? tag;
  String get label => this == system ? tr('Follow system') : nativeName;
  Locale? get locale => this == system
      ? null
      : Locale.fromSubtags(
          languageCode: tag.split('-').first, scriptCode: _script(tag), countryCode: _country(tag));
  bool get isChinese => tag.startsWith('zh');

  /// [system] as one of [selectable]: the Windows language when it is one,
  /// simplified Chinese for any other Chinese, English otherwise.
  AppLanguage get resolved {
    if (this != system) return this;
    final locale = PlatformDispatcher.instance.locale;
    final offered = selectable.where((l) => l != system).toList();
    for (final candidate in [
      locale.toLanguageTag(),
      if (locale.countryCode != null) '${locale.languageCode}-${locale.countryCode}',
      if (locale.scriptCode != null) '${locale.languageCode}-${locale.scriptCode}',
      // Windows may call Norwegian no rather than nb.
      if (locale.languageCode == 'no') 'nb',
      if (locale.languageCode == 'zh' && const {'TW', 'HK', 'MO'}.contains(locale.countryCode))
        'zh-Hant',
      locale.languageCode
    ]) {
      if (offered.where((l) => l.tag == candidate).firstOrNull case final match?) return match;
    }
    return locale.languageCode == 'zh' ? zhHans : en;
  }

  /// What can be chosen in settings: simplified Chinese, the source
  /// language English, and every other translation that covers at least
  /// [completeEnough] of the strings.
  static List<AppLanguage> get selectable => [
        system,
        zhHans,
        en,
        for (final tag in _files.keys.toList()..sort())
          if (tag != zhHans.tag && tag != en.tag && (_complete[tag] ?? true)) AppLanguage(tag)
      ];

  static AppLanguage parse(Object? raw) {
    final tag = switch (raw) { 'zhHans' => 'zh-Hans', final String s => s, _ => null };
    return selectable.where((l) => l.tag == tag).firstOrNull ?? system;
  }

  @override
  bool operator ==(Object other) => other is AppLanguage && other.tag == tag;

  @override
  int get hashCode => tag.hashCode;

  @override
  String toString() => tag;
}

/// The share of strings a translation needs before it is offered, so the
/// interface never shows a mix of languages.
const completeEnough = 0.9;

AppLanguage _current = AppLanguage.en; // source language, until main() calls setLanguage
Map<String, String> _strings = const {};
final _translations = <String, Map<String, String>>{};

/// Whether each translation checked so far covers [completeEnough] of the
/// strings, by tag. One not checked yet is offered until it is: every
/// translation is complete in practice, and the one shown is checked as it
/// is read.
final _complete = <String, bool>{};
final _files = <String, String>{};
AssetBundle? _bundle;

/// Where the answers of [checkTranslations] are kept for the next start.
File? _completeFile;

/// Reads the translations in assets/l10n. Call before [setLanguage].
///
/// With [keepAll] false (the app) only simplified Chinese, whose keys stand
/// for the strings in the code, is read; [readLanguage] reads the one the
/// interface is shown in. All 82 files are 36 MB of JSON: decoded, they
/// held about 120 MiB of Dart heap, and reading them all held the first
/// frame for seconds on every start. Which translations are complete enough
/// to offer comes from [completeFile], kept by [checkTranslations] once
/// per build after the window is up.
Future<void> loadTranslations(
    {AssetBundle? bundle, bool keepAll = true, File? completeFile}) async {
  bundle ??= rootBundle;
  _bundle = bundle;
  _completeFile = completeFile;
  final manifest = await AssetManifest.loadFromAssetBundle(bundle);
  _translations.clear();
  _files.clear();
  _complete.clear();
  for (final path
      in manifest.listAssets().where((p) => p.startsWith('assets/l10n/') && p.endsWith('.json'))) {
    // Weblate may name a file zh_Hant as well as zh-Hant.
    final tag =
        path.substring('assets/l10n/'.length, path.length - '.json'.length).replaceAll('_', '-');
    _files[tag] = path;
  }
  if (_files.containsKey(AppLanguage.zhHans.tag)) {
    _translations[AppLanguage.zhHans.tag] = await _read(AppLanguage.zhHans.tag);
  }
  if (keepAll) {
    for (final tag in _files.keys) {
      _translations[tag] ??= await _read(tag);
    }
    for (final MapEntry(key: tag, value: strings) in _translations.entries) {
      _complete[tag] = _coversEnough(strings.keys);
    }
    return;
  }
  try {
    final kept = jsonDecode(await completeFile?.readAsString() ?? 'null');
    if (kept is Map<String, dynamic> && kept['for'] == _checkedFor) {
      for (final MapEntry(:key, :value) in (kept['complete'] as Map<String, dynamic>).entries) {
        if (_files.containsKey(key) && value is bool) _complete[key] = value;
      }
    }
  } on FileSystemException {
    // Not checked yet in this build.
  } on FormatException {
    // Damaged: checked again.
  }
}

/// What the kept answers of [checkTranslations] hold for: this build, its
/// translation files and the number of strings.
String get _checkedFor => [
      const String.fromEnvironment('LUMTUB_VERSION'),
      (_files.keys.toList()..sort()).join(','),
      _translations[AppLanguage.zhHans.tag]?.length ?? 0,
    ].join(' ');

/// Whether a translation of [keys] covers [completeEnough] of simplified
/// Chinese's strings.
bool _coversEnough(Iterable<String> keys) {
  final source = _translations[AppLanguage.zhHans.tag] ?? const {};
  return source.isNotEmpty &&
      keys.where(source.containsKey).length >= source.length * completeEnough;
}

/// Works out once per build which translations are complete enough to
/// offer in settings, on another isolate, and keeps the answer for the next
/// start; the app calls it after the first frame, so it never holds the
/// window up.
Future<void> checkTranslations() async {
  final bundle = _bundle;
  final file = _completeFile;
  if (bundle == null || file == null) return;
  final source = _translations[AppLanguage.zhHans.tag]?.keys.toSet() ?? const <String>{};
  if (source.isEmpty) return;
  final unchecked = [
    for (final tag in _files.keys)
      if (tag != AppLanguage.zhHans.tag && tag != AppLanguage.en.tag && !_complete.containsKey(tag))
        tag
  ];
  if (unchecked.isNotEmpty) {
    final files = [
      for (final tag in unchecked) (tag, Uint8List.sublistView(await bundle.load(_files[tag]!)))
    ];
    final covered = await _coverageOf(files, source);
    for (final MapEntry(key: tag, value: count) in covered.entries) {
      _complete[tag] = count >= source.length * completeEnough;
    }
  }
  try {
    await file.parent.create(recursive: true);
    await file.writeAsString(jsonEncode({
      'for': _checkedFor,
      'complete': {
        for (final tag in _files.keys)
          if (_complete[tag] case final complete?) tag: complete
      },
    }));
  } on FileSystemException {
    // Checked again at the next start.
  }
}

/// For each file, how many of [keys] it translates, read on another
/// isolate so that neither the decoding nor its garbage lands on this one.
Future<Map<String, int>> _coverageOf(List<(String, Uint8List)> files, Set<String> keys) =>
    Isolate.run(() => {for (final (tag, bytes) in files) tag: _coverage(bytes, keys)});

/// How many of [keys] the translation file [bytes] translates.
int _coverage(Uint8List bytes, Set<String> keys) {
  final map = jsonDecode(utf8.decode(bytes)) as Map<String, dynamic>;
  return map.entries
      .where((e) => e.value is String && e.value != '' && keys.contains(e.key))
      .length;
}

Future<Map<String, String>> _read(String tag) async {
  final path = _files[tag];
  final bundle = _bundle;
  if (path == null || bundle == null) return const {};
  // Not kept by the bundle: the map below is all that is needed.
  final map = jsonDecode(await bundle.loadString(path, cache: false)) as Map<String, dynamic>;
  return {
    for (final e in map.entries)
      if (e.value case final String value when value.isNotEmpty) e.key: value
  };
}

/// Reads the strings [language] is shown with, when [loadTranslations] left
/// them out, and answers the language to show: [language], or when it turns
/// out to translate too little, the one [AppLanguage.system] picks. Call
/// before [setLanguage] with the answer.
Future<AppLanguage> readLanguage(AppLanguage language) async {
  for (var tries = 0; tries < 3; tries++) {
    final tag = language.resolved.tag;
    if (tag == AppLanguage.en.tag || tag == AppLanguage.zhHans.tag) return language;
    if (!_translations.containsKey(tag)) {
      try {
        _translations[tag] = await _read(tag);
      } catch (e) {
        _translations.remove(tag);
        rethrow;
      }
    }
    if (_complete[tag] ??= _coversEnough(_translations[tag]!.keys)) return language;
    _translations.remove(tag);
    language = AppLanguage.system;
  }
  return AppLanguage.en;
}

/// The translations read by [loadTranslations] and [readLanguage], by
/// language tag.
Map<String, Map<String, String>> get translations => _translations;

/// The language the interface is shown in, chosen when Lumtub starts.
AppLanguage get currentLanguage => _current;

/// Shows the interface in [language] from now on. Text already on screen
/// changes after a restart. A string a translation leaves out is shown in
/// English, or for traditional Chinese in simplified Chinese.
void setLanguage(AppLanguage language) {
  _current = language.resolved;
  _strings = switch (_current) {
    AppLanguage.en => const {},
    AppLanguage.zhHans => _translations[AppLanguage.zhHans.tag] ?? const {},
    final l when l.isChinese => {
        ...?_translations[AppLanguage.zhHans.tag],
        ...?_translations[l.tag]
      },
    final l => _translations[l.tag] ?? const {},
  };
}

/// The `hl` YouTube is asked in, so titles, dates, comment counts, community
/// posts and comments come in it where YouTube has them translated.
String get youtubeHl => switch (_current.tag) {
      'zh-Hans' => 'zh-CN',
      'zh-Hant' => 'zh-TW',
      'he' => 'iw',
      // Languages YouTube itself is not offered in.
      'eo' || 'la' || 'tk' || 'ti' => 'en',
      final tag => tag,
    };

/// `Accept-Language` to go with [youtubeHl].
String get youtubeAcceptLanguage => switch (_current.tag) {
      'en' => 'en-US,en;q=0.9',
      _ when _current.isChinese => '$youtubeHl,zh;q=0.9,en;q=0.8',
      final tag => '$tag,${tag.split('-').first};q=0.9,en;q=0.8',
    };

/// [text] in the current language, with `{0}`, `{1}`… replaced by [args].
/// Text with no translation stays as written, in English.
String tr(String text, [List<Object?> args = const []]) {
  final translated = _strings[text];
  if (translated == null) return _fill(text, args);
  final shown = _fill(translated, args);
  if (shown.length > 1 && shown != text && !_ascii.hasMatch(shown)) {
    _english.remove(shown);
    _english[shown] = _fill(text, args);
    if (_english.length > _englishKept) _english.remove(_english.keys.first);
  }
  return shown;
}

/// Translated texts [tr] gave lately, each with its English, so that the
/// log stays in English when one of them ends up in a message.
final _english = <String, String>{};
const _englishKept = 500;
final _ascii = RegExp(r'^[\x00-\x7F]*$');

/// [message] with the translations [tr] gave in it put back in English.
String inEnglish(String message) {
  if (_english.isEmpty || _ascii.hasMatch(message)) return message;
  final found = [
    for (final shown in _english.keys)
      if (message.contains(shown)) shown
  ]..sort((a, b) => b.length.compareTo(a.length));
  var out = message;
  for (final shown in found) {
    out = out.replaceAll(shown, _english[shown]!);
  }
  return out;
}

/// [text] in English whatever the interface language, for the log.
String trLog(String text, [List<Object?> args = const []]) => _fill(text, args);

String _fill(String text, List<Object?> args) {
  if (args.isEmpty) return text;
  return text.replaceAllMapped(_placeholder, (m) {
    final i = int.parse(m.group(1)!);
    return i < args.length ? '${args[i]}' : m.group(0)!;
  });
}

final _placeholder = RegExp(r'\{(\d+)\}');

String? _script(String tag) => tag.split('-').skip(1).where((p) => p.length == 4).firstOrNull;
String? _country(String tag) => tag
    .split('-')
    .skip(1)
    .where((p) => p.length == 2 || p.length == 3 && int.tryParse(p) != null)
    .firstOrNull;

/// Names of languages a translation may be added for, each in itself.
const _nativeNames = {
  'zh-Hans': '简体中文',
  'zh-Hant': '繁體中文',
  'en': 'English',
  'ar': 'العربية',
  'bn': 'বাংলা',
  'cs': 'Čeština',
  'da': 'Dansk',
  'de': 'Deutsch',
  'el': 'Ελληνικά',
  'es': 'Español',
  'fa': 'فارسی',
  'fi': 'Suomi',
  'fr': 'Français',
  'he': 'עברית',
  'hi': 'हिन्दी',
  'hu': 'Magyar',
  'id': 'Bahasa Indonesia',
  'it': 'Italiano',
  'ja': '日本語',
  'ko': '한국어',
  'ms': 'Bahasa Melayu',
  'nb': 'Norsk bokmål',
  'nl': 'Nederlands',
  'pl': 'Polski',
  'pt': 'Português',
  'pt-BR': 'Português (Brasil)',
  'ro': 'Română',
  'ru': 'Русский',
  'sv': 'Svenska',
  'th': 'ไทย',
  'tr': 'Türkçe',
  'uk': 'Українська',
  'vi': 'Tiếng Việt',
  'ti': 'ትግርኛ',
  'tk': 'Türkmençe',
  'ur': 'اردو',
  'my': 'မြန်မာ',
  'eo': 'Esperanto',
  'la': 'Latina',
  'zh-HK': '中文（香港）',
  'af': 'Afrikaans',
  'sq': 'Shqip',
  'am': 'አማርኛ',
  'hy': 'Հայերեն',
  'az': 'Azərbaycan',
  'eu': 'Euskara',
  'be': 'Беларуская',
  'bg': 'Български',
  'km': 'ខ្មែរ',
  'et': 'Eesti',
  'fil': 'Filipino',
  'gl': 'Galego',
  'ka': 'ქართული',
  'gu': 'ગુજરાતી',
  'is': 'Íslenska',
  'jv': 'Basa Jawa',
  'kn': 'ಕನ್ನಡ',
  'lo': 'ລາວ',
  'lv': 'Latviešu',
  'lt': 'Lietuvių',
  'mk': 'Македонски',
  'ml': 'മലയാളം',
  'mr': 'मराठी',
  'mn': 'Монгол',
  'ne': 'नेपाली',
  'pa': 'ਪੰਜਾਬੀ',
  'si': 'සිංහල',
  'sk': 'Slovenčina',
  'su': 'Basa Sunda',
  'sw': 'Kiswahili',
  'ta': 'தமிழ்',
  'te': 'తెలుగు',
  'uz': 'Oʻzbek',
  'zu': 'isiZulu',
  'sr': 'Српски',
  'sr-Latn': 'Srpski (latinica)',
  'hr': 'Hrvatski',
  'sl': 'Slovenščina',
  'bs': 'Bosanski',
  'ca': 'Català',
  'kk': 'Қазақ',
  'ky': 'Кыргызча',
  'as': 'অসমীয়া',
  'or': 'ଓଡ଼ିଆ',
};
