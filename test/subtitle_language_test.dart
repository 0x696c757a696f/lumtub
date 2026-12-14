import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/subtitle_translation.dart';
import 'package:lumtub/translation.dart' show TranslationLanguage;

/// yt-dlp's answer for a video with only uploaded subtitles, as for the
/// music video in the report: YouTube made no automatic captions, so yt-dlp
/// gives no `language`, and lists the subtitles by name with Arabic first.
Map<String, dynamic> _concert({String title = '', String description = ''}) => {
      'title': title,
      'description': description,
      'subtitles': {
        for (final code in ['ar', 'cs', 'nl', 'en', 'fr', 'de', 'el', 'hi', 'fa', 'es-419'])
          code: [
            {'ext': 'vtt', 'url': 'https://yt.example/api/timedtext?lang=$code', 'name': code},
          ],
      },
      'automatic_captions': <String, Object?>{},
    };

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('a music video with only uploaded subtitles is read as the language of its title', () {
    final details = VideoDetails.fromJson(_concert(
        title: 'Yanni - "Prelude-Love Is All"... The “Tribute” Concerts!...1080p '
            'Remastered & Restored',
        description: 'From the album Tribute, recorded live at the Taj Mahal and the '
            'Forbidden City. Yanni performs with his orchestra and friends.'));
    expect(details.language, 'en');
    expect(originalSubtitle(details.subtitles, language: details.language)?.language, 'en');
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('a title that tells nothing claims no original language', () {
    final details = VideoDetails.fromJson(_concert(title: '1080p 4K'));
    expect(details.language, isNull);
    expect(originalSubtitle(details.subtitles, language: details.language), isNull);
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test("yt-dlp's language and automatic captions are kept as they were", () {
    final tagged = VideoDetails.fromJson({..._concert(title: 'Ciao a tutti'), 'language': 'it'});
    expect(tagged.language, 'it');
    final captioned = VideoDetails.fromJson({
      ..._concert(title: 'Live at the Royal Albert Hall with the whole orchestra'),
      'automatic_captions': {
        'fr-orig': [
          {'ext': 'vtt', 'url': 'https://yt.example/api/timedtext?lang=fr&kind=asr'},
        ],
      },
    });
    expect(captioned.language, isNull);
    // The captions say French; the uploader's French subtitle comes first.
    expect(originalSubtitle(captioned.subtitles)?.language, 'fr');
  });

  test('every language Lumtub translates into is offered, not only the few YouTube lists', () {
    SubtitleOption own(String code) => SubtitleOption(
        language: code, name: '', url: 'https://yt.example/api/timedtext?lang=$code');
    final youtube = translatedOption(own('en'), TranslationLanguage.byCode('ja'));
    final options = [own('ar'), own('en'), own('fr'), youtube];
    final offered = translationsToOffer(options, language: 'en');
    // YouTube's own come first and are not repeated.
    expect(offered.first, same(youtube));
    expect(offered.where((o) => o.language == 'ja'), hasLength(1));
    // Languages the video has a subtitle in are listed with the video's.
    expect(offered.where((o) => ['ar', 'en', 'fr'].contains(o.language)), isEmpty);
    // The rest come from the original, as YouTube translations.
    expect(offered, hasLength(TranslationLanguage.all.length - 3));
    final chinese = offered.firstWhere((o) => o.language == 'zh-Hans');
    expect(Uri.parse(chinese.url).queryParameters, {'lang': 'en', 'tlang': 'zh-Hans'});
    expect(offered.every((o) => o.kind == SubtitleKind.translated), isTrue);
    expect(translationsToOffer(const []), isEmpty);
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test("the core's language match is the same as speaks", () {
    final tags = [
      'en',
      'en-GB',
      'EN_us',
      'eo',
      'zh',
      'zh-Hans',
      'zh-Hant',
      'zh-HK',
      'zh-CN',
      'chi',
      'he',
      'iw',
      'jv',
      'fil',
      'tl',
      'nb',
      'no',
      'pt-BR',
      'es-419',
      'sr-Latn',
      'und',
      '',
    ];
    const targets = TranslationLanguage.all;
    for (final tag in tags) {
      final missing = NativeCore.translationTargets(
          [tag], [for (final t in targets) (code: t.code, tags: t.tags)])!;
      for (final (i, target) in targets.indexed) {
        expect(missing.contains(i), !speaks(tag, target), reason: '$tag in ${target.code}');
      }
    }
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('every subtitle language has a translated name, regions too', () async {
    await loadTranslations();
    addTearDown(() => setLanguage(AppLanguage.en));
    setLanguage(AppLanguage.zhHans);
    expect(SubtitleOption.languageName('cs', 'Czech'), '捷克语');
    expect(SubtitleOption.languageName('el', 'Greek'), '希腊语');
    expect(SubtitleOption.languageName('fa', 'Persian'), '波斯语');
    expect(SubtitleOption.languageName('es-419', 'Spanish (Latin America)'), '西班牙语（拉丁美洲）');
    expect(SubtitleOption.languageName('fr-CA'), '法语（加拿大）');
    setLanguage(const AppLanguage('it'));
    expect(SubtitleOption.languageName('es-419'), 'Spagnolo (America Latina)');
    setLanguage(AppLanguage.zhHans);
    // YouTube's auto-translate list goes far beyond the languages Lumtub
    // translates into; CLDR names them all.
    expect(SubtitleOption.languageName('mfe', 'Morisyen'), '毛里求斯克里奥尔语');
    expect(SubtitleOption.languageName('pam', 'Pampanga'), '邦板牙语');
    expect(SubtitleOption.languageName('os', 'Ossetic'), '奥塞梯语');
    expect(SubtitleOption.languageName('sr-Latn'), '塞尔维亚语（拉丁文）');
    expect(SubtitleOption.languageName('iw'), '希伯来语');
    // Latin has no CLDR names: Lumtub's own translation, else English.
    setLanguage(const AppLanguage('la'));
    expect(SubtitleOption.languageName('pam'), 'Pampanga');
    // A tag no language list knows keeps YouTube's name with its code.
    expect(SubtitleOption.languageName('xyz', 'Something'), 'Something · xyz');
  });

  test('every interface language names the languages YouTube translates into', () async {
    await loadTranslations();
    addTearDown(() => setLanguage(AppLanguage.en));
    // Tags of YouTube's auto-translate list beyond Lumtub's own languages.
    const youtube = [
      'ab',
      'ak',
      'ay',
      'ba',
      'bho',
      'ceb',
      'co',
      'dv',
      'ee',
      'fo',
      'ff',
      'gn',
      'ha',
      'haw',
      'hmn',
      'ht',
      'ig',
      'iu',
      'ku',
      'lb',
      'lg',
      'ln',
      'mfe',
      'mg',
      'mi',
      'mt',
      'new',
      'nso',
      'ny',
      'oc',
      'om',
      'os',
      'pam',
      'ps',
      'qu',
      'rw',
      'sa',
      'sd',
      'sg',
      'sm',
      'sn',
      'so',
      'st',
      'tg',
      'tn',
      'to',
      'ts',
      'tt',
      'ug',
      've',
      'wo',
      'xh',
      'yi',
      'yo',
      'zh-Hans',
      'zh-Hant',
      'iw',
      'jw'
    ];
    for (final language in AppLanguage.selectable.skip(1)) {
      setLanguage(language);
      for (final tag in youtube) {
        final name = SubtitleOption.languageName(tag, 'Name from YouTube');
        expect(name.contains(' · '), isFalse, reason: '$tag in ${language.tag}: $name');
      }
    }
  }, skip: NativeCore.instance == null ? 'needs lumtub_core' : null);
}
