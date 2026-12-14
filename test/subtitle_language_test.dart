import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/subtitle_translation.dart';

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
        title: 'Yanni - "Prelude-Love Is All"... The “Tribute” Concerts!...'
            '1080p Remastered & Restored',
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
    expect(originalSubtitle(captioned.subtitles)?.kind, SubtitleKind.automatic);
  });

  testWidgets('every subtitle language has a translated name, regions too', (tester) async {
    await loadTranslations(bundle: rootBundle);
    addTearDown(() => setLanguage(AppLanguage.en));
    setLanguage(AppLanguage.zhHans);
    expect(SubtitleOption.languageName('cs', 'Czech'), '捷克语');
    expect(SubtitleOption.languageName('el', 'Greek'), '希腊语');
    expect(SubtitleOption.languageName('fa', 'Persian'), '波斯语');
    expect(SubtitleOption.languageName('es-419', 'Spanish (Latin America)'), '西班牙语（拉丁美洲）');
    expect(SubtitleOption.languageName('fr-CA'), '法语（加拿大）');
    setLanguage(const AppLanguage('it'));
    expect(SubtitleOption.languageName('es-419'), 'Spagnolo (America Latina)');
    // A script subtag is no region: the name keeps the code beside it.
    expect(SubtitleOption.languageName('sr-Latn').endsWith(' · sr-Latn'), isTrue);
    // A tag no language list knows keeps YouTube's name with its code.
    expect(SubtitleOption.languageName('xyz', 'Something'), 'Something · xyz');
  });
}
