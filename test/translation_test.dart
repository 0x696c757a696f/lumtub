import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app_preferences.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/subtitle_translation.dart';
import 'package:lumtub/translation.dart';
import 'package:lumtub/translation_services.dart';
import 'package:lumtub/ui/translatable.dart';
import 'package:material_ui/material_ui.dart';

class _Fake implements Translator {
  int calls = 0;
  bool fail = false;
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    calls++;
    if (fail) throw const TranslationException('出错了');
    return '[$target] $text';
  }
}

class _BusyGoogle extends GoogleTranslator {
  _BusyGoogle() : super(MockClient((_) async => http.Response('', 500)));
  bool busy = true;
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    if (busy) throw const TranslationException('busy', busy: true);
    return 'G:$text';
  }
}

class _Microsoft extends MicrosoftTranslator {
  _Microsoft() : super(MockClient((_) async => http.Response('', 500)));
  @override
  Future<String> translate(String text, String target, {String? from}) async => 'M:$text';
}

void main() {
  test('the chosen free service comes first; a stand-in is shown only while it refuses', () async {
    final google = _BusyGoogle();
    final chain = FallbackTranslator(google, _Microsoft());
    expect(await chain.translate('hi', 'zh-CN'), 'M:hi');
    expect(FallbackTranslator.refusing.value, contains(GoogleTranslator));
    expect(FallbackTranslator.lastAnswered, TranslationService.microsoft.label);
    google.busy = false;
    expect(await chain.translate('hi', 'zh-CN'), 'G:hi');
    expect(FallbackTranslator.refusing.value, isNot(contains(GoogleTranslator)));
  });

  test('reads the endpoint reply and joins its segments', () {
    expect(
        GoogleTranslator.parseResponse('[[["你好，","Hello, ",null],["世界\\n","world\\n"]],null,"en"]'),
        '你好，世界\n');
    expect(() => GoogleTranslator.parseResponse('<html>'), throwsA(isA<TranslationException>()));
  });

  test('splits long text at line ends so that the pieces join back', () {
    final text = List.generate(30, (i) => 'line number $i').join('\n');
    final chunks = GoogleTranslator.splitText(text, max: 100);
    expect(chunks.length, greaterThan(1));
    expect(chunks.every((c) => c.length <= 100), isTrue);
    expect(chunks.join(), text);
    expect(GoogleTranslator.splitText('x' * 250, max: 100).join(), 'x' * 250);
  });

  test('English given back as it was is asked again as English', () async {
    final sources = <String>[];
    final translator = GoogleTranslator(MockClient((request) async {
      final source = request.url.queryParameters['sl']!;
      sources.add(source);
      final text = request.url.queryParameters['q']!;
      final answer = source == 'en' ? '那么告诉我' : text;
      return http.Response(
          jsonEncode([
            [
              [answer, text]
            ]
          ]),
          200,
          headers: {'content-type': 'application/json; charset=utf-8'});
    }));
    expect(await translator.translate('So tell me which phone you bought 😁', 'zh-CN'), '那么告诉我');
    expect(sources, ['auto', 'en']);
  });

  test('a text is given its language only when the core is sure of it', () {
    if (NativeCore.instance == null) return markTestSkipped('needs LUMTUB_CORE_DLL');
    expect(sureLanguageOf('Ich weiß nicht, was ich sagen soll'), 'de');
    expect(sureLanguageOf('这个视频很好'), 'zh-Hans');
    expect(sureLanguageOf('Spy norsk'), isNull, reason: 'too short to tell; the service decides');
    expect(sourceLanguageOf('en-orig'), 'en');
    expect(sourceLanguageOf('zh-TW'), 'zh-Hant');
    expect(sourceLanguageOf('Norwegian'), isNull);
  });

  test('tells the endpoint the language when it is known instead of guessing', () async {
    final sources = <String>[];
    final translator = GoogleTranslator(MockClient((request) async {
      sources.add(request.url.queryParameters['sl']!);
      return http.Response('[[["吐掉挪威语","Spy norsk"]]]', 200,
          headers: {'content-type': 'application/json; charset=utf-8'});
    }));
    expect(await translator.translate('Spy norsk', 'zh-CN', from: 'nn'), '吐掉挪威语');
    expect(await translator.translate('Hei', 'zh-CN', from: 'zh-Hant'), '吐掉挪威语');
    expect(sources, ['no', 'zh-TW']);
    expect(GoogleTranslator.sourceCode('fil'), 'tl');
    expect(GoogleTranslator.sourceCode('pt-BR'), 'pt');
  });

  test('asks the endpoint with the target language and caches the answer', () async {
    final requests = <Uri>[];
    final translator = GoogleTranslator(MockClient((request) async {
      requests.add(request.url);
      return http.Response('[[["你好","hello"]]]', 200,
          headers: {'content-type': 'application/json; charset=utf-8'});
    }), cacheSize: 2);
    expect(await translator.translate('hello', 'zh-CN'), '你好');
    expect(await translator.translate('hello', 'zh-CN'), '你好');
    expect(requests, hasLength(1));
    expect(requests.single.host, 'translate.googleapis.com');
    expect(requests.single.queryParameters,
        {'client': 'gtx', 'sl': 'auto', 'tl': 'zh-CN', 'dt': 't', 'q': 'hello'});
    // The oldest of three entries is dropped from a cache of two.
    await translator.translate('a', 'zh-CN');
    await translator.translate('hello', 'zh-CN');
    await translator.translate('b', 'zh-CN');
    expect(requests, hasLength(3));
    await translator.translate('hello', 'zh-CN');
    expect(requests, hasLength(3));
    await translator.translate('a', 'zh-CN');
    expect(requests, hasLength(4));
  });

  test('turns failures into short messages', () async {
    await expectLater(
        GoogleTranslator(MockClient((_) async => http.Response('', 429))).translate('x', 'en'),
        throwsA(isA<TranslationException>()));
    GoogleTranslator.resetPacing();
    expect(
        GoogleTranslator(MockClient((_) async => throw http.ClientException('offline')))
            .translate('x', 'en'),
        throwsA(isA<TranslationException>()));
  });

  test('the target language is saved and unknown codes fall back', () {
    final prefs = const AppPreferences().copyWith(translateLanguage: 'ja');
    expect(AppPreferences.fromJson(prefs.toJson()).translateLanguage, 'ja');
    expect(AppPreferences.fromJson({'translateLanguage': 'xx'}).translateLanguage, '');
    // Empty follows Windows; the old default, saved before, follows it too.
    expect(const AppPreferences().translateLanguage, '');
    expect(
        AppPreferences.fromJson({'translateLanguage': TranslationLanguage.defaultCode})
            .translateLanguage,
        '');
    final chosen = const AppPreferences().copyWith(translateLanguage: 'zh-CN');
    expect(AppPreferences.fromJson(chosen.toJson()).translateLanguage, 'zh-CN');
    expect(AppPreferences.fromJson(const AppPreferences().toJson()).bilingualTranslation, isTrue);
  });

  test('translated subtitles translate the original, or use a listed track', () {
    const en = SubtitleOption(
        language: 'en',
        name: 'English',
        url: 'https://yt.example/api/timedtext?v=1&lang=en&fmt=vtt',
        kind: SubtitleKind.automatic);
    const zh = SubtitleOption(
        language: 'zh-Hans',
        name: 'Chinese',
        url: 'https://yt.example/zh.vtt',
        kind: SubtitleKind.translated);
    final target = TranslationLanguage.byCode('zh-CN');
    expect(Uri.parse(translationOf([en, zh], target)!.url).queryParameters['tlang'], 'zh-Hans');
    expect(translationOf([zh], target), zh);
    final derived = translationOf([en], target)!;
    expect(derived.kind, SubtitleKind.translated);
    expect(derived.language, 'zh-Hans');
    expect(Uri.parse(derived.url).queryParameters,
        {'v': '1', 'lang': 'en', 'fmt': 'vtt', 'tlang': 'zh-Hans'});
    // Nothing to translate when the only subtitle is already in the target language.
    expect(
        translationOf(
            [const SubtitleOption(language: 'zh-Hans', name: '', url: 'https://yt.example/a.vtt')],
            target),
        isNull);
    expect(translationOf(const [], target), isNull);
  });

  test('a music video with only uploaded subtitles is not given the first one as original', () {
    // YouTube lists uploaded subtitles by name, so Arabic came first on an
    // English concert with no automatic captions and was shown as 原语言.
    SubtitleOption own(String code) =>
        SubtitleOption(language: code, name: '', url: 'https://yt.example/$code.vtt');
    final concert = [
      for (final code in ['ar', 'cs', 'nl', 'en', 'fr', 'de', 'el', 'hi']) own(code)
    ];
    expect(originalSubtitle(concert), isNull);
    expect(originalSubtitle(concert, language: 'en')!.language, 'en');
    // Not knowing the original, a translation is made from English.
    final target = TranslationLanguage.byCode('zh-CN');
    expect(Uri.parse(translationOf(concert, target)!.url).path, '/en.vtt');
    expect(Uri.parse(translationOf([own('ar'), own('cs')], target)!.url).path, '/ar.vtt');
  });

  test('a second subtitle translates the first one shown, so their lines match', () {
    const en = SubtitleOption(
        language: 'en', name: '', url: 'https://yt.example/api/timedtext?v=1&lang=en');
    const zh = SubtitleOption(
        language: 'zh-Hans', name: '', url: 'https://yt.example/api/timedtext?v=1&lang=zh-Hans');
    const asr = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://yt.example/api/timedtext?v=1&lang=zh-Hans&kind=asr',
        kind: SubtitleKind.automatic);
    final latin = TranslationLanguage.byCode('la');
    Map<String, String> query(SubtitleOption? o) => Uri.parse(o!.url).queryParameters;
    // Alone, a translation is of the creator's subtitle in the language
    // spoken, not of the first listed or of YouTube's automatic one.
    expect(query(subtitleIn([en, zh, asr], latin, language: 'zh-Hans')),
        {'v': '1', 'lang': 'zh-Hans', 'tlang': 'la'});
    expect(query(subtitleIn([en, zh, asr], latin)), {'v': '1', 'lang': 'zh-Hans', 'tlang': 'la'});
    // Beside a first subtitle, it is of that one.
    expect(
        query(subtitleIn([zh, en, asr], latin, from: en)), {'v': '1', 'lang': 'en', 'tlang': 'la'});
    // A first subtitle that is itself a translation lends its source.
    final shown = translatedOption(asr, TranslationLanguage.byCode('en'));
    expect(query(subtitleIn([zh, en, asr], latin, from: shown)),
        {'v': '1', 'lang': 'zh-Hans', 'kind': 'asr', 'tlang': 'la'});
    // Every interface language can be a target, under each tag it goes by.
    expect(speaks('he', TranslationLanguage.byCode('iw')), isTrue);
    expect(speaks('fil', TranslationLanguage.byCode('tl')), isTrue);
    expect(speaks('nb', TranslationLanguage.byCode('no')), isTrue);
    expect(TranslationLanguage.ofTag('zh-HK')?.code, 'zh-TW');
    expect(TranslationLanguage.ofTag('jv')?.youtube, 'jv');
  });

  test('tells languages apart by script and finds the second subtitle', () {
    final simplified = TranslationLanguage.byCode('zh-CN');
    final traditional = TranslationLanguage.byCode('zh-TW');
    final english = TranslationLanguage.byCode('en');
    expect(['zh', 'zh-Hans', 'zh_CN', 'chi'].every((t) => speaks(t, simplified)), isTrue);
    expect(speaks('zh-Hant', simplified), isFalse);
    expect(speaks('zh-HK', traditional), isTrue);
    expect(speaks('en-GB', english), isTrue);
    expect(speaks('eng', english), isFalse);
    expect(speaks(null, english), isFalse);

    const ja = SubtitleOption(
        language: 'ja',
        name: '',
        url: 'https://yt.example/api/timedtext?v=1&lang=ja',
        kind: SubtitleKind.automatic);
    const enAuto = SubtitleOption(
        language: 'en',
        name: '',
        url: 'https://yt.example/en-auto.vtt',
        kind: SubtitleKind.automatic);
    const enOwn = SubtitleOption(language: 'en-US', name: '', url: 'https://yt.example/en.vtt');
    expect(subtitleIn([ja, enAuto, enOwn], english), enOwn);
    expect(subtitleIn([ja, enAuto], english), enAuto);
    final translated = subtitleIn([ja], english)!;
    expect((translated.kind, Uri.parse(translated.url).queryParameters['tlang']),
        (SubtitleKind.translated, 'en'));
  });

  test('finds the subtitle in the language the video is spoken in', () {
    const jaAuto = SubtitleOption(
        language: 'ja',
        name: '',
        url: 'https://yt.example/ja-auto.vtt',
        kind: SubtitleKind.automatic);
    const jaOwn = SubtitleOption(language: 'ja-JP', name: '', url: 'https://yt.example/ja.vtt');
    const enOwn = SubtitleOption(language: 'en', name: '', url: 'https://yt.example/en.vtt');
    expect(originalSubtitle([enOwn, jaAuto, jaOwn]), jaOwn);
    expect(originalSubtitle([enOwn, jaAuto]), jaAuto);
    // Uploaded subtitles alone do not say which is the original.
    expect(originalSubtitle([enOwn]), isNull);
    expect(originalSubtitle([enOwn], language: 'en'), enOwn);
    expect(originalSubtitle(const []), isNull);
    // yt-dlp's tag for the video wins over the automatic captions' language.
    expect(originalSubtitle([enOwn, jaAuto, jaOwn], language: 'en'), enOwn);
    expect(originalSubtitle([enOwn, jaAuto], language: 'fr'), jaAuto);
    expect(sameLanguage('zh', 'zh-Hans'), isTrue);
    expect(sameLanguage('zh-Hans', 'zh-Hant'), isFalse);
    expect(sameLanguage('en-US', 'en'), isTrue);
    expect(sameLanguage(null, null), isFalse);
    final simplified = TranslationLanguage.byCode('zh-CN');
    expect(hasOwnSubtitle([enOwn, jaAuto], simplified), isFalse);
    expect(
        hasOwnSubtitle([
          const SubtitleOption(
              language: 'zh-Hans',
              name: '',
              url: 'https://yt.example/zh.vtt',
              kind: SubtitleKind.automatic)
        ], simplified),
        isTrue);
  });

  test('the translation service settings are saved', () {
    final prefs = const AppPreferences().copyWith(
      translation: const TranslationConfig(
          service: TranslationService.ai, aiPreset: 'deepseek', promptPreset: 'natural'),
      subtitlesByService: true,
    );
    final read = AppPreferences.fromJson(prefs.toJson());
    expect(read.translation, prefs.translation);
    expect(read.subtitlesByService, isTrue);
    expect(
        AppPreferences.fromJson(const AppPreferences(immersiveLanguage: 'fr').toJson())
            .immersiveLanguage,
        'fr');
    expect(AppPreferences.fromJson({}).immersiveLanguage, '');
    expect(AppPreferences.fromJson({}).translation.service, TranslationService.google);
  });

  testWidgets('沉浸式翻译 shows foreign text with its translation unasked', (tester) async {
    final fake = _Fake();
    final controller = AppController()
      ..translator = fake
      ..textTranslator = fake;
    controller.preferences = controller.preferences.copyWith(
        translateLanguage: 'ja',
        immersiveLanguage: 'zh-CN',
        immersiveTranslation: true,
        bilingualTranslation: false);
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Column(children: [
      Translatable(
          controller: controller, text: 'Hello there', builder: (context, text) => Text(text)),
      Translatable(controller: controller, text: '你好，世界', builder: (context, text) => Text(text)),
    ]))));
    await tester.pump();
    await tester.pump();
    await tester.pump();
    // 翻译布局 is 译文替换原文 here, so the translation takes its place.
    expect(find.text('Hello there'), findsNothing);
    expect(find.text('[zh-CN] Hello there'), findsOneWidget);
    expect(fake.calls, 1);
    await tester.tap(find.text('Show original'));
    await tester.pump();
    expect(find.text('[zh-CN] Hello there'), findsNothing);
    expect(find.text('Hello there'), findsOneWidget);
  });

  testWidgets('沉浸式翻译 follows the target language, the layout and later changes', (tester) async {
    final fake = _Fake();
    final controller = AppController()
      ..translator = fake
      ..textTranslator = fake;
    // No language of its own: the one set for every translation.
    controller.preferences = controller.preferences.copyWith(
        translateLanguage: 'zh-CN',
        immersiveLanguage: '',
        immersiveTranslation: true,
        bilingualTranslation: true);
    expect(controller.preferences.immersiveTarget, 'zh-CN');
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Translatable(
                controller: controller,
                text: 'Это очень интересное видео, спасибо всем',
                builder: (context, text) => Text(text)))));
    await tester.pump();
    await tester.pump();
    expect(find.text('Это очень интересное видео, спасибо всем'), findsOneWidget);
    expect(find.text('[zh-CN] Это очень интересное видео, спасибо всем'), findsOneWidget);
    // Another target: what shows is made again in it.
    await controller.savePreferences(controller.preferences.copyWith(translateLanguage: 'ja'));
    await tester.pump();
    await tester.pump();
    await tester.pump();
    expect(find.text('[zh-CN] Это очень интересное видео, спасибо всем'), findsNothing);
    expect(find.text('[ja] Это очень интересное видео, спасибо всем'), findsOneWidget);
    // A language listed as never translated is left alone.
    await controller.savePreferences(controller.preferences.copyWith(neverTranslate: const ['ru']));
    await tester.pump();
    await tester.pump();
    expect(find.text('[ja] Это очень интересное видео, спасибо всем'), findsNothing);
    expect(find.text('Это очень интересное видео, спасибо всем'), findsOneWidget);
  });

  testWidgets('a tap turns Traditional Chinese into Simplified even when the two count as one',
      (tester) async {
    final fake = _Fake();
    final controller = AppController()
      ..translator = fake
      ..textTranslator = fake;
    controller.preferences = controller.preferences.copyWith(
        translateLanguage: 'zh-CN',
        immersiveLanguage: 'zh-CN',
        immersiveTranslation: true,
        bilingualTranslation: false);
    expect(controller.preferences.chineseAsOne, isTrue);
    const text = '這樣的國家還會說這些話';
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Translatable(
                controller: controller, text: text, builder: (context, text) => Text(text)))));
    await tester.pump();
    await tester.pump();
    // 沉浸式翻译 leaves it alone; a tap asks for Simplified.
    expect(fake.calls, 0);
    await tester.tap(find.text('Translation'));
    await tester.pump();
    await tester.pump();
    expect(find.text('[zh-CN] $text'), findsOneWidget);
    expect(fake.calls, 1);
  });

  testWidgets('translates on tap, shows the original again and reports errors', (tester) async {
    final fake = _Fake();
    final controller = AppController()
      ..translator = fake
      ..textTranslator = fake;
    controller.preferences = controller.preferences.copyWith(translateLanguage: 'zh-CN');
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Translatable(
                controller: controller, text: 'Hello', builder: (context, text) => Text(text)))));
    expect(find.text('Hello'), findsOneWidget);
    expect(fake.calls, 0);
    // 双语对照 (the default) keeps the original above the translation.
    await tester.tap(find.text('Translation'));
    await tester.pump();
    await tester.pump();
    expect(find.text('Hello'), findsOneWidget);
    expect(find.text('[zh-CN] Hello'), findsOneWidget);
    await tester.tap(find.text('Hide translation'));
    await tester.pump();
    expect(find.text('[zh-CN] Hello'), findsNothing);
    expect(fake.calls, 1);
    fake.calls = 0;
    controller.preferences = controller.preferences.copyWith(bilingualTranslation: false);
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Translatable(
                key: const ValueKey('replace'),
                controller: controller,
                text: 'Hello',
                builder: (context, text) => Text(text)))));
    await tester.tap(find.text('Translation'));
    await tester.pump();
    await tester.pump();
    expect(find.text('[zh-CN] Hello'), findsOneWidget);
    await tester.tap(find.text('Show original'));
    await tester.pump();
    expect(find.text('Hello'), findsOneWidget);
    // Showing the translation again does not ask a second time.
    await tester.tap(find.text('Translation'));
    await tester.pump();
    expect(find.text('[zh-CN] Hello'), findsOneWidget);
    expect(fake.calls, 1);

    final failing = _Fake()..fail = true;
    controller.translator = failing;
    controller.textTranslator = failing;
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Translatable(
                key: const ValueKey('b'),
                controller: controller,
                text: 'Other',
                builder: (context, text) => Text(text)))));
    await tester.tap(find.text('Translation'));
    await tester.pump();
    await tester.pump();
    expect(find.text('Other'), findsOneWidget);
    expect(find.text('出错了'), findsOneWidget);
  });

  test('the subtitle panel lists the interface and system languages once, under the original', () {
    const italian =
        SubtitleOption(language: 'it', name: 'Italiano', url: 'a', kind: SubtitleKind.automatic);
    const english = SubtitleOption(language: 'en', name: 'English', url: 'b');
    final zh = TranslationLanguage.byCode('zh-CN');
    final en = TranslationLanguage.byCode('en');
    final it = TranslationLanguage.byCode('it');
    final rows = languageRows(
        [italian, english], italian, [('Interface language', zh), ('System language', en)]);
    expect([
      for (final r in rows) (r.name, r.option.kind, r.option.language)
    ], [
      ('Interface language', SubtitleKind.translated, 'zh-Hans'),
      ('System language', SubtitleKind.uploaded, 'en'),
    ]);
    expect(
        languageRows([italian], italian, [('Interface language', en), ('System language', en)])
            .map((r) => r.name),
        ['Interface language'],
        reason: 'the same language once');
    expect(
        languageRows([italian], italian, [('Interface language', it), ('System language', en)])
            .map((r) => r.name),
        ['System language'],
        reason: 'the original stands for its language');
  });
}
