import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/translation.dart';
import 'package:lumtub/translation_services.dart';

http.Response _json(Object body, [int status = 200]) =>
    http.Response.bytes(utf8.encode(jsonEncode(body)), status,
        headers: {'content-type': 'application/json; charset=utf-8'});

Future<Object?> _fails(Future<String> future) async {
  try {
    await future;
  } on TranslationException catch (e) {
    return e.message;
  }
  return null;
}

void main() {
  group('DeepLTranslator', () {
    test('uses the free endpoint for :fx keys and the pro one otherwise', () async {
      final hosts = <String>[];
      final client = MockClient((request) async {
        hosts.add(request.url.host);
        return _json({
          'translations': [
            {'text': 'x'}
          ]
        });
      });
      await DeepLTranslator(client, key: 'abc:fx').translate('a', 'ja');
      await DeepLTranslator(client, key: 'abc').translate('a', 'ja');
      expect(hosts, ['api-free.deepl.com', 'api.deepl.com']);
    });

    test('sends one text per non-empty line and keeps empty lines', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        final texts = Uri(query: request.body).queryParametersAll['text']!;
        return _json({
          'translations': [
            for (final t in texts) {'text': '译$t'}
          ]
        });
      });
      final result = await DeepLTranslator(client, key: 'k:fx').translate('a\n\nb\n  \nc', 'zh-TW');
      expect(result, '译a\n\n译b\n  \n译c');
      expect(seen.method, 'POST');
      expect(seen.url.path, '/v2/translate');
      expect(seen.headers['Authorization'], 'DeepL-Auth-Key k:fx');
      final params = Uri(query: seen.body).queryParametersAll;
      expect(params['text'], ['a', 'b', 'c']);
      expect(params['target_lang'], ['ZH-HANT']);
    });

    test('batches 50 lines per request', () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        final texts = Uri(query: request.body).queryParametersAll['text']!;
        return _json({
          'translations': [
            for (final t in texts) {'text': t}
          ]
        });
      });
      final text = [for (var i = 0; i < 120; i++) 'l$i'].join('\n');
      expect(await DeepLTranslator(client, key: 'k').translate(text, 'fr'), text);
      expect(calls, 3);
    });

    test('maps target languages', () {
      expect(DeepLTranslator.languageCode('zh-CN'), 'ZH-HANS');
      expect(DeepLTranslator.languageCode('en'), 'EN-US');
      expect(DeepLTranslator.languageCode('pt'), 'PT-BR');
      expect(DeepLTranslator.languageCode('ja'), 'JA');
      expect(DeepLTranslator.languageCode('vi'), isNull);
    });

    test('rejects unsupported languages and maps errors', () async {
      final ok = MockClient((_) async => _json({'translations': <Object?>[]}));
      expect(await _fails(DeepLTranslator(ok, key: 'k').translate('a', 'th')),
          tr('DeepL does not support this language'));
      for (final entry in {
        403: tr('The DeepL key is not valid'),
        456: tr('The DeepL quota for this month is used up'),
        429: tr('Too many translation requests. Please try again later.'),
        500: tr('Translation service temporarily unavailable ({0})', [500]),
      }.entries) {
        final client = MockClient((_) async => http.Response('', entry.key));
        expect(await _fails(DeepLTranslator(client, key: 'k').translate('a', 'de')), entry.value);
      }
      final broken = MockClient((_) async => throw http.ClientException('down'));
      expect(await _fails(DeepLTranslator(broken, key: 'k').translate('a', 'de')),
          tr('Translation failed. Check your network or proxy.'));
    });

    test('returns empty input as is and caches results', () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        return _json({
          'translations': [
            {'text': 'b'}
          ]
        });
      });
      final translator = DeepLTranslator(client, key: 'k');
      expect(await translator.translate('  ', 'de'), '  ');
      expect(calls, 0);
      await translator.translate('a', 'de');
      await translator.translate('a', 'de');
      expect(calls, 1);
    });
  });

  group('MicrosoftTranslator', () {
    test('request shape and line preservation', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        final items = (jsonDecode(request.body) as List).cast<Map<String, dynamic>>();
        return _json([
          for (final item in items)
            {
              'translations': [
                {'text': '译${item['Text']}', 'to': 'zh-Hans'}
              ]
            }
        ]);
      });
      final result = await MicrosoftTranslator(client, key: 'k', region: 'eastasia')
          .translate('a\n\nb', 'zh-CN');
      expect(result, '译a\n\n译b');
      expect(seen.method, 'POST');
      expect(seen.url.host, 'api.cognitive.microsofttranslator.com');
      expect(seen.url.path, '/translate');
      expect(seen.url.queryParameters, {'api-version': '3.0', 'to': 'zh-Hans'});
      expect(seen.headers['Ocp-Apim-Subscription-Key'], 'k');
      expect(seen.headers['Ocp-Apim-Subscription-Region'], 'eastasia');
      expect(seen.headers['Content-Type'], contains('application/json'));
      expect(jsonDecode(seen.body), [
        {'Text': 'a'},
        {'Text': 'b'}
      ]);
    });

    test('omits the region header when empty and maps codes', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return _json([
          {
            'translations': [
              {'text': 'x'}
            ]
          }
        ]);
      });
      await MicrosoftTranslator(client, key: 'k').translate('a', 'zh-TW');
      expect(seen.headers.containsKey('Ocp-Apim-Subscription-Region'), isFalse);
      expect(seen.url.queryParameters['to'], 'zh-Hant');
      await MicrosoftTranslator(client, key: 'k').translate('a', 'ja');
      expect(seen.url.queryParameters['to'], 'ja');
    });

    test('batches 100 lines and maps errors', () async {
      var calls = 0;
      final client = MockClient((request) async {
        calls++;
        final items = (jsonDecode(request.body) as List).cast<Map<String, dynamic>>();
        return _json([
          for (final item in items)
            {
              'translations': [
                {'text': item['Text']}
              ]
            }
        ]);
      });
      final text = [for (var i = 0; i < 250; i++) 'l$i'].join('\n');
      expect(await MicrosoftTranslator(client, key: 'k').translate(text, 'de'), text);
      expect(calls, 3);
      final unauthorized = MockClient((_) async => http.Response('', 401));
      expect(await _fails(MicrosoftTranslator(unauthorized, key: 'k').translate('a', 'de')),
          tr('The Microsoft Translator key is not valid'));
      final busy = MockClient((_) async => http.Response('', 429));
      expect(await _fails(MicrosoftTranslator(busy, key: 'k').translate('a', 'de')),
          tr('Too many translation requests. Please try again later.'));
    });
  });

  group('LibreTranslator', () {
    test('request shape and line preservation', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        final q = ((jsonDecode(request.body) as Map)['q'] as List).cast<String>();
        return _json({
          'translatedText': [for (final s in q) '译$s']
        });
      });
      final result =
          await LibreTranslator(client, server: 'https://libre.example.com/', key: 'secret')
              .translate('a\n\nb', 'zh-CN');
      expect(result, '译a\n\n译b');
      expect(seen.url.toString(), 'https://libre.example.com/translate');
      expect(jsonDecode(seen.body), {
        'q': ['a', 'b'],
        'source': 'auto',
        'target': 'zh-Hans',
        'format': 'text',
        'api_key': 'secret',
      });
    });

    test('omits the key when empty and accepts a single string', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return _json({'translatedText': 'bonjour'});
      });
      expect(
          await LibreTranslator(client, server: 'http://localhost:5000').translate('hello', 'fr'),
          'bonjour');
      expect((jsonDecode(seen.body) as Map).containsKey('api_key'), isFalse);
      expect((jsonDecode(seen.body) as Map)['target'], 'fr');
    });

    test('needs a http or https server', () async {
      final client = MockClient((_) async => _json({'translatedText': 'x'}));
      for (final server in ['', 'libre.example.com', 'ftp://x.com']) {
        expect(await _fails(LibreTranslator(client, server: server).translate('a', 'fr')),
            tr('Fill in the LibreTranslate server address'));
      }
      final failing = MockClient((_) async => http.Response('', 503));
      expect(await _fails(LibreTranslator(failing, server: 'http://x.com').translate('a', 'fr')),
          tr('Translation service temporarily unavailable ({0})', [503]));
    });
  });

  group('LibreTranslator languages', () {
    test('asks the server which code it knows a language by', () async {
      final targets = <String>[];
      final client = MockClient((request) async {
        if (request.url.path.endsWith('/languages')) {
          return _json([
            {
              'code': 'en',
              'name': 'English',
              'targets': ['en', 'zh', 'zt', 'tl']
            },
            {
              'code': 'zh',
              'name': 'Chinese',
              'targets': ['en', 'zh', 'zt']
            },
          ]);
        }
        targets.add((jsonDecode(request.body) as Map)['target'] as String);
        return _json({
          'translatedText': ['x']
        });
      });
      final libre = LibreTranslator(client, server: 'https://old-libre.example.com');
      await libre.translate('a', 'zh-CN');
      await libre.translate('b', 'zh-TW');
      await libre.translate('c', 'tl');
      expect(targets, ['zh', 'zt', 'tl']);
      expect(await _fails(libre.translate('d', 'ja')),
          tr('{0} does not support this language', ['LibreTranslate']));
    });

    test('reads codes and targets from /languages', () {
      expect(
          LibreTranslator.parseLanguages([
            {
              'code': 'zh-Hans',
              'targets': ['zh-Hant', 'en']
            },
          ]),
          {'zh-Hans', 'zh-Hant', 'en'});
      expect(LibreTranslator.parseLanguages({'error': 'x'}), isNull);
      expect(LibreTranslator.languageCode('zh-TW'), 'zh-Hant');
      expect(LibreTranslator.languageCode('tl'), 'tl');
    });
  });

  group('MyMemoryTranslator', () {
    setUp(MyMemoryTranslator.resetPacing);
    tearDown(MyMemoryTranslator.resetPacing);

    test('asks with autodetect, one request per piece, and the email when given', () async {
      final seen = <Uri>[];
      final client = MockClient((request) async {
        seen.add(request.url);
        return _json({
          'responseData': {'translatedText': '译${request.url.queryParameters['q']}'},
          'quotaFinished': false,
          'responseStatus': 200
        });
      });
      final translator = MyMemoryTranslator(client, email: () => 'me@example.com');
      expect(await translator.translate('a\nb', 'iw'), '译a\n译b');
      expect(seen.first.host, 'api.mymemory.translated.net');
      expect(seen.first.queryParameters['langpair'], 'autodetect|he');
      expect(seen.first.queryParameters['de'], 'me@example.com');
      final plain = MockClient((request) async {
        seen.add(request.url);
        return _json({
          'responseData': {'translatedText': 'x'},
          'responseStatus': 200
        });
      });
      await MyMemoryTranslator(plain).translate('c', 'fr');
      expect(seen.last.queryParameters.containsKey('de'), isFalse);
    });

    test('refuses long texts so the next service takes them', () async {
      var asked = 0;
      final client = MockClient((_) async {
        asked++;
        return _json({
          'responseData': {'translatedText': 'x'},
          'responseStatus': 200
        });
      });
      final long = List.filled(400, 'word').join(' ');
      expect(await _fails(MyMemoryTranslator(client).translate(long, 'fr')),
          tr('This text is too long for {0}', ['MyMemory']));
      expect(asked, 0);
      final pieces =
          MyMemoryTranslator.piecesOf('${List.filled(60, 'Sentence one.').join(' ')}\nshort')!;
      expect(pieces.every((p) => utf8.encode(p).length <= MyMemoryTranslator.requestBytes), isTrue);
      expect(pieces.last, 'short');
    });

    test('a used-up allowance is busy until the next day, without asking again', () async {
      var asked = 0;
      final client = MockClient((_) async {
        asked++;
        return _json({
          'responseData': {
            'translatedText': 'MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS FOR TODAY'
          },
          'quotaFinished': true,
          'responseStatus': 429
        });
      });
      final translator = MyMemoryTranslator(client);
      expect(await _fails(translator.translate('a', 'fr')), TranslationException.busy().message);
      expect(MyMemoryTranslator.coolingDown, isTrue);
      expect(await _fails(translator.translate('b', 'fr')), TranslationException.busy().message);
      expect(asked, 1);
    });

    test('is chosen for short texts only; subtitles stay with Google', () {
      final fallback = MockClient((_) async => _json({}));
      final google = GoogleTranslator(fallback);
      expect(
          translatorFor(const TranslationConfig(service: TranslationService.mymemory), {}, fallback,
              fallback: google),
          same(google));
      expect(TranslationService.mymemory.subtitlesOnGoogle, isTrue);
      expect(TranslationService.deepl.subtitlesOnGoogle, isFalse);
      for (final service in TranslationService.values) {
        expect(service.kind, isA<String>());
      }
    });
  });

  group('AiTranslator', () {
    test('sends the key over https except to this computer or the local network', () {
      expect(AiTranslator.aiEndpoint('http://api.example.com/v1/', 'models').toString(),
          'https://api.example.com/v1/models');
      expect(AiTranslator.aiEndpoint('http://api.example.com:8080/v1', 'models').toString(),
          'https://api.example.com:8080/v1/models');
      expect(AiTranslator.aiEndpoint('http://localhost:11434/v1', 'models').toString(),
          'http://localhost:11434/v1/models');
      expect(AiTranslator.aiEndpoint('http://192.168.1.5:11434/v1', 'models').toString(),
          'http://192.168.1.5:11434/v1/models');
      expect(AiTranslator.aiEndpoint('ftp://example.com', 'models'), isNull);
    });

    http.Response reply(String content) => _json({
          'choices': [
            {
              'message': {'role': 'assistant', 'content': content}
            }
          ]
        });

    AiTranslator make(MockClient client,
            {String key = 'sk', String prompt = 'To {target}, {lines} lines.'}) =>
        AiTranslator(client,
            baseUrl: 'https://api.example.com/v1/', key: key, model: 'm1', prompt: prompt);

    test('request shape', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return reply('一\n二');
      });
      expect(await make(client).translate('one\ntwo', 'zh-CN'), '一\n二');
      expect(seen.url.toString(), 'https://api.example.com/v1/chat/completions');
      expect(seen.headers['Authorization'], 'Bearer sk');
      final body = jsonDecode(seen.body) as Map;
      expect(body['model'], 'm1');
      expect(body['temperature'], 0.2);
      final messages = body['messages'] as List;
      expect(messages[0], {
        'role': 'system',
        'content': 'To ${TranslationLanguage.byCode('zh-CN').label}, 2 lines.'
      });
      expect(messages[1], {'role': 'user', 'content': 'one\ntwo'});
    });

    test('omits Authorization without a key and keeps empty lines in place', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return reply('一\n二');
      });
      expect(await make(client, key: '').translate('one\n\ntwo', 'zh-CN'), '一\n\n二');
      expect(seen.headers.containsKey('Authorization'), isFalse);
    });

    test('strips a code fence and trailing newline', () async {
      final client = MockClient((_) async => reply('```text\n一\n二\n```\n'));
      expect(await make(client).translate('one\ntwo', 'zh-CN'), '一\n二');
      expect(AiTranslator.cleanReply('```\n甲\n```'), '甲');
      expect(AiTranslator.cleanReply('甲\n\n'), '甲');
    });

    test('sends several lines as numbered segments and matches the answer by number', () async {
      final bodies = <Map<String, dynamic>>[];
      final client = MockClient((request) async {
        bodies.add(jsonDecode(request.body) as Map<String, dynamic>);
        // Out of order, with a code fence: still matched by id.
        return reply(
            '```json\n{"segments": [{"id": "2", "text": "二"}, {"id": "1", "text": "一"}]}\n```');
      });
      expect(
          await make(client, prompt: AiTranslator.promptPresets.first.text)
              .translate('one\ntwo', 'zh-CN'),
          '一\n二');
      expect(bodies.length, 1);
      final messages = bodies.single['messages'] as List;
      final system = (messages[0] as Map)['content'] as String;
      expect(system, contains(AiTranslator.segmentRule));
      expect(system, isNot(contains('Output exactly 2 lines')));
      expect(jsonDecode((messages[1] as Map)['content'] as String), {
        'segments': [
          {'id': '1', 'text': 'one'},
          {'id': '2', 'text': 'two'},
        ],
      });
    });

    test('retries once with a note when the line count is wrong', () async {
      final bodies = <Map<String, dynamic>>[];
      final client = MockClient((request) async {
        bodies.add(jsonDecode(request.body) as Map<String, dynamic>);
        // No JSON, then one line short, then right.
        return reply(bodies.length <= 2 ? '一' : '一\n二');
      });
      expect(await make(client).translate('one\ntwo', 'zh-CN'), '一\n二');
      expect(bodies.length, 3);
      final messages = bodies.last['messages'] as List;
      expect(messages.last, {'role': 'user', 'content': 'Return exactly 2 lines.'});
    });

    test('gives up after the retry', () async {
      var calls = 0;
      final client = MockClient((_) async {
        calls++;
        return reply('一');
      });
      expect(await _fails(make(client).translate('one\ntwo', 'zh-CN')),
          tr('The AI returned a different number of lines, so the subtitles cannot be aligned'));
      expect(calls, 3);
    });

    test('splits long text at line ends', () async {
      final sizes = <int>[];
      final client = MockClient((request) async {
        final user = ((jsonDecode(request.body) as Map)['messages'] as List<dynamic>)
            .cast<Map<String, dynamic>>()[1]['content'] as String;
        // Segments are measured by their texts, as the limit is.
        final segments = user.startsWith('{')
            ? [
                for (final s in ((jsonDecode(user) as Map)['segments'] as List<dynamic>)
                    .cast<Map<String, dynamic>>())
                  s['text'] as String
              ]
            : null;
        sizes.add(segments == null ? user.length : segments.join('\n').length);
        return reply(user);
      });
      final text = [for (var i = 0; i < 100; i++) 'line $i ${'x' * 90}'].join('\n');
      expect(await make(client).translate(text, 'en'), text);
      expect(sizes.length, greaterThan(1));
      expect(sizes.every((s) => s <= 3000), isTrue);
    });

    test('maps errors', () async {
      for (final entry in {
        401: tr('The AI API key is not valid'),
        404: tr('The AI endpoint address or model name is wrong'),
        429: tr('Too many translation requests. Please try again later.'),
        500: tr('Translation service temporarily unavailable ({0})', [500]),
      }.entries) {
        final client = MockClient((_) async => http.Response('', entry.key));
        expect(await _fails(make(client).translate('a', 'en')), entry.value);
      }
    });

    test('every prompt preset keeps the line-count rule', () {
      for (final preset in AiTranslator.promptPresets) {
        expect(preset.text, contains('{target}'));
        expect(preset.text, contains('{lines}'));
        expect(preset.text, contains('exactly {lines} lines'));
      }
      expect(AiTranslator.aiPresets.map((p) => p.id), [
        'openai',
        'deepseek',
        'anthropic',
        'gemini',
        'qwen',
        'zhipu',
        'siliconflow',
        'kimi',
        'doubao',
        'hunyuan',
        'qianfan',
        'minimax',
        'stepfun',
        'spark',
        'openrouter',
        'ollama',
        'custom'
      ]);
    });
  });

  group('TranslationConfig', () {
    test('defaults', () {
      const config = TranslationConfig();
      expect(config.service, TranslationService.google);
      expect(config.aiPreset, 'openai');
      expect(config.promptPreset, 'subtitle');
      expect(config.effectiveAiBaseUrl, 'https://api.openai.com/v1');
      expect(config.effectiveAiModel, 'gpt-4o-mini');
      expect(config.effectivePrompt, AiTranslator.promptPresets.first.text);
    });

    test('json round trip', () {
      const config = TranslationConfig(
        service: TranslationService.ai,
        libreServer: 'http://x',
        microsoftRegion: 'r',
        aiPreset: 'deepseek',
        aiBaseUrl: 'http://proxy/v1',
        aiModel: 'm',
        promptPreset: 'custom',
        customPrompt: 'hello {target}',
      );
      final restored = TranslationConfig.fromJson(jsonDecode(jsonEncode(config.toJson())));
      expect(restored, config);
      expect(restored.hashCode, config.hashCode);
      expect(restored.effectiveAiBaseUrl, 'http://proxy/v1');
      expect(restored.effectiveAiModel, 'm');
      expect(restored.effectivePrompt, 'hello {target}');
    });

    test('tolerates missing and bad fields', () {
      expect(TranslationConfig.fromJson(null), const TranslationConfig());
      expect(TranslationConfig.fromJson('x'), const TranslationConfig());
      final config = TranslationConfig.fromJson({
        'service': 'nope',
        'aiPreset': 3,
        'promptPreset': 'zzz',
        'libreServer': 7,
        'aiModel': 'q'
      });
      expect(config.service, TranslationService.google);
      expect(config.aiPreset, 'openai');
      expect(config.promptPreset, 'subtitle');
      expect(config.libreServer, '');
      expect(config.aiModel, 'q');
    });

    test('copyWith and preset overrides', () {
      final config =
          const TranslationConfig().copyWith(aiPreset: 'ollama', promptPreset: 'faithful');
      expect(config.effectiveAiBaseUrl, 'http://localhost:11434/v1');
      expect(config.effectiveAiModel, 'qwen2.5');
      expect(config.effectivePrompt, AiTranslator.promptPresets.last.text);
      expect(config.copyWith(), config);
    });
  });

  group('translatorFor', () {
    final client = MockClient((_) async => http.Response('', 500));
    final fallback = GoogleTranslator(client);

    test('google gives the fallback', () {
      expect(
          translatorFor(const TranslationConfig(), {}, client, fallback: fallback), same(fallback));
    });

    test('a missing key gives a translator that throws', () async {
      for (final service in [
        TranslationService.deepl,
        TranslationService.baidu,
        TranslationService.ai
      ]) {
        final translator =
            translatorFor(TranslationConfig(service: service), {}, client, fallback: fallback);
        expect(await _fails(translator.translate('a', 'en')),
            tr('Fill in the key for {0} in Settings first', [service.label]));
        expect(await translator.translate(' ', 'en'), ' ');
      }
    });

    test('builds the configured translators', () {
      Translator build(TranslationService service,
              [Map<String, String> keys = const {}, String preset = 'openai']) =>
          translatorFor(TranslationConfig(service: service, aiPreset: preset), keys, client,
              fallback: fallback);
      expect(build(TranslationService.deepl, {'deepl': 'k'}), isA<DeepLTranslator>());
      expect(build(TranslationService.microsoft, {'microsoft': 'k'}), isA<MicrosoftTranslator>());
      expect(build(TranslationService.libre), isA<LibreTranslator>());
      expect(build(TranslationService.ai, {'ai@api.openai.com': 'k'}), isA<AiTranslator>());
      expect(build(TranslationService.ai, {}, 'ollama'), isA<AiTranslator>());
      expect(build(TranslationService.microsoft), isA<MicrosoftTranslator>());
      expect(build(TranslationService.deeplx), isA<DeepLXTranslator>());
      expect(build(TranslationService.hunyuan), isA<HunyuanTranslator>());
      expect(build(TranslationService.baidu, {'baidu': 'k'}), isA<BaiduTranslator>());
    });

    test('chunkLengthOf', () {
      expect(chunkLengthOf(fallback), 1200);
      expect(chunkLengthOf(DeepLTranslator(client, key: 'k')), 5000);
      expect(chunkLengthOf(MicrosoftTranslator(client, key: 'k')), 5000);
      expect(chunkLengthOf(LibreTranslator(client, server: 'http://x')), 5000);
      expect(
          chunkLengthOf(AiTranslator(client, baseUrl: 'http://x', model: 'm', prompt: 'p')), 3000);
    });
  });

  test('TranslationService.needsKey', () {
    expect(TranslationService.google.needsKey, isFalse);
    expect(TranslationService.deepl.needsKey, isTrue);
    expect(TranslationService.libre.needsKey, isFalse);
  });

  group('new services', () {
    test("Microsoft without a key asks Edge's translatetext address with the texts as strings",
        () async {
      final requests = <http.Request>[];
      final client = MockClient((request) async {
        requests.add(request);
        final texts = (jsonDecode(request.body) as List).cast<String>();
        return _json([
          for (final t in texts)
            {
              'translations': [
                {'text': '译$t', 'to': 'zh-Hans'}
              ]
            }
        ]);
      });
      final translator = MicrosoftTranslator(client);
      expect(await translator.translate('a\nb', 'zh-CN'), '译a\n译b');
      final api = requests.single;
      expect(api.url.host, 'edge.microsoft.com');
      expect(api.url.path, '/translate/translatetext');
      expect(api.url.queryParameters, {'to': 'zh-Hans', 'isEnterpriseClient': 'false'});
      expect(api.headers['User-Agent'], contains('Edg/'));
      expect(api.headers.containsKey('Authorization'), isFalse);
      expect(MicrosoftTranslator.parseReply(['x', 'y']), ['x', 'y']);
    });

    test('DeepLX joins lines and asks again in halves when it loses a line break', () async {
      final bodies = <Map<String, dynamic>>[];
      final client = MockClient((request) async {
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        bodies.add(body);
        final text = body['text'] as String;
        // Loses the line break the first time.
        return _json({'code': 200, 'data': text.contains('\n') ? 'joined' : '译$text'});
      });
      final translator = DeepLXTranslator(client, server: 'http://localhost:1188');
      expect(await translator.translate('a\nb', 'zh-CN'), '译a\n译b');
      expect(bodies.first['target_lang'], 'ZH');
      expect(translator.endpoint.toString(), 'http://localhost:1188/translate');
      expect(await _fails(DeepLXTranslator(client, server: '').translate('x', 'en')),
          tr('Fill in the DeepLX server address'));
    });

    test('Hunyuan signs in anonymously, numbers lines and reads the event stream', () async {
      final requests = <http.Request>[];
      var logins = 0;
      final client = MockClient((request) async {
        requests.add(request);
        if (request.url.path == '/api/login/anon') {
          logins++;
          return _json({'userId': 'u$logins', 'token': 't$logins', 'maxAge': 3600});
        }
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        // The first token is refused once, as an expired one is.
        if (request.headers['X-Token'] == 't1') return http.Response('', 401);
        final text = body['source_text'] as String;
        final translated = text
            .split('\n')
            .map((l) => l.replaceFirstMapped(RegExp(r'^(\[\d+\] )?'), (m) => '${m[0]}译'))
            .join('\n');
        final frames = [
          for (final part in [translated.substring(0, 1), translated.substring(1)])
            'data: ${jsonEncode({
                  'choices': [
                    {
                      'delta': {'content': part},
                      'finish_reason': null
                    }
                  ]
                })}\n\n',
          'data: [DONE]\n\n',
        ];
        return http.Response.bytes(utf8.encode(frames.join()), 200,
            headers: {'content-type': 'text/event-stream'});
      });
      final translator =
          HunyuanTranslator(client, deviceId: '00000000-0000-4000-8000-000000000000');
      expect(await translator.translate('a\n\nb', 'zh-TW'), '译a\n\n译b');
      expect(logins, 2);
      final login = jsonDecode(requests.first.body) as Map<String, dynamic>;
      expect(login['deviceId'], '00000000-0000-4000-8000-000000000000');
      final last = requests.last;
      expect(last.url.toString(), 'https://translate.hunyuan.tencent.com/api/v1/translate');
      expect(last.headers['X-Source'], 'pc_plugin');
      expect(last.headers['X-ID'], 'u2');
      final body = jsonDecode(last.body) as Map<String, dynamic>;
      expect(body['target_language'], 'zh-TR');
      expect(body['source_text'], '[1] a\n[2] b');
      expect(await _fails(translator.translate('x', 'sw')),
          tr('Tencent Hunyuan does not translate into this language'));
      expect(
          RegExp(r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')
              .hasMatch(HunyuanTranslator.newDeviceId()),
          isTrue);
    });

    test('Hunyuan asks again in halves when it merges numbered lines', () async {
      final asked = <String>[];
      final sources = <Object?>{};
      final client = MockClient((request) async {
        if (request.url.path == '/api/login/anon') return _json({'userId': 'u', 'token': 't'});
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        final text = body['source_text'] as String;
        sources.add(body['source_language']);
        asked.add(text);
        // Four lines come back as one sentence; two keep their numbers.
        final reply = text.split('\n').length > 2
            ? '译${text.replaceAll(RegExp(r'\[\d+\] |\n'), '')}'
            : text.replaceAllMapped(RegExp(r'\] '), (_) => '] 译');
        return http.Response.bytes(
            utf8.encode('data: ${jsonEncode({
                  'choices': [
                    {
                      'delta': {'content': reply}
                    }
                  ]
                })}\n\ndata: [DONE]\n\n'),
            200);
      });
      final translator =
          HunyuanTranslator(client, deviceId: '00000000-0000-4000-8000-000000000000');
      expect(await translator.translateBatch(['a', 'b', 'c', 'd'], 'zh-CN', from: 'it-IT'),
          ['译a', '译b', '译c', '译d']);
      expect(asked, ['[1] a\n[2] b\n[3] c\n[4] d', '[1] a\n[2] b', '[1] c\n[2] d']);
      expect(sources, {'it'});
    });

    test('pieces are sized for the chosen service behind a stand-in', () {
      final client = MockClient((_) async => http.Response('', 500));
      final hunyuan = HunyuanTranslator(client, deviceId: '00000000-0000-4000-8000-000000000000');
      expect(chunkLengthOf(FallbackTranslator(hunyuan, GoogleTranslator(client))), 1000);
      expect(chunkLengthOf(LibreTranslator(client, server: 'http://localhost:5000')), 1000);
    });

    test('Hunyuan numbered replies are read only when every line is there', () {
      expect(HunyuanTranslator.numberedLines('[1] 你好\n\n[2]  世界 ', 2), ['你好', '世界']);
      expect(HunyuanTranslator.numberedLines('[1] 你好世界', 2), isNull);
      expect(HunyuanTranslator.numberedLines('[2] 世界\n[1] 你好', 2), isNull);
      expect(HunyuanTranslator.numberedLines('你好\n世界', 2), isNull);
    });

    test('Hunyuan reads a JSON answer and reports refused text', () {
      expect(HunyuanTranslator.parseReply('{"translated_text":"你好"}'), '你好');
      expect(HunyuanTranslator.languageCode('zh-CN'), 'zh');
      expect(HunyuanTranslator.languageCode('iw'), 'he');
      expect(HunyuanTranslator.languageCode('tl'), 'fil');
      expect(HunyuanTranslator.languageCode('la'), isNull);
      final word = HunyuanTranslator.parseWord(
          '{"is_word":true,"translated_text":"境内","context_explanation":"寺院的范围"}');
      expect(word.isWord, isTrue);
      expect(word.meaning, '境内');
      expect(word.explanation, '寺院的范围');
      expect(HunyuanTranslator.parseWord('境内').meaning, '境内');
      expect(
          () => HunyuanTranslator.parseReply(
              'data: {"choices":[{"delta":{"content":""},"finish_reason":"content_filter"}]}\n\n'),
          throwsA(isA<TranslationException>()));
    });

    test('Baidu signs requests and reads trans_result', () async {
      late Map<String, String> form;
      final client = MockClient((request) async {
        form = Uri(query: request.body).queryParameters;
        return _json({
          'trans_result': [
            {'src': 'a', 'dst': '甲'},
            {'src': 'b', 'dst': '乙'}
          ]
        });
      });
      expect(await BaiduTranslator(client, appId: 'id', key: 'secret').translate('a\nb', 'ja'),
          '甲\n乙');
      expect(form['to'], 'jp');
      expect(form['sign'], hasLength(32));
      final failing = MockClient((_) async => _json({'error_code': '54004'}));
      expect(await _fails(BaiduTranslator(failing, appId: 'id', key: 'k').translate('a', 'en')),
          tr('The Baidu Translate account is out of credit'));
    });

    test('AI style, glossary, temperature and context reach the request', () async {
      final sent = <Map<String, dynamic>>[];
      final client = MockClient((request) async {
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        sent.add(body);
        final user = ((body['messages'] as List)[1] as Map)['content'] as String;
        return _json({
          'choices': [
            {
              'message': {'content': user.split('\n').map((l) => '译$l').join('\n')}
            }
          ]
        });
      });
      final translator = AiTranslator(client,
          baseUrl: 'http://x/v1',
          model: 'm',
          prompt: 'To {target}.',
          tone: AiTone.byId('casual').instruction,
          glossary: 'Lumtub=路姆\nOther=别的\nbad line',
          temperature: 0.7,
          contextLines: 2);
      await translator.translate('one\ntwo\nthree', 'zh-CN');
      // Only the terms the text uses go along.
      expect(((sent.last['messages'] as List)[0] as Map)['content'], isNot(contains('Lumtub')));
      await translator.translate('four lumtub', 'zh-CN');
      final system = ((sent.last['messages'] as List)[0] as Map)['content'] as String;
      expect(sent.last['temperature'], 0.7);
      expect(system, contains('casual'));
      expect(system, contains('Lumtub=路姆'));
      expect(system, isNot(contains('Other')));
      expect(system, isNot(contains('bad line')));
      expect(system, endsWith('do not translate or repeat them:\ntwo\nthree'));
    });

    test('lists models from /models', () async {
      final client = MockClient((request) async {
        expect(request.url.path, '/v1/models');
        return _json({
          'data': [
            {'id': 'b'},
            {'id': 'a'},
            {'id': 'a'}
          ]
        });
      });
      expect(await AiTranslator.listModels(client, 'https://x/v1/', ''), ['a', 'b']);
    });

    test('the new settings round-trip and stay in range', () {
      const config = TranslationConfig(
          service: TranslationService.baidu,
          baiduAppId: 'id',
          deeplxServer: 'http://d',
          aiTone: 'formal',
          aiGlossary: 'a=b',
          aiTemperature: 0.9,
          aiContext: 5);
      final read = TranslationConfig.fromJson(jsonDecode(jsonEncode(config.toJson())));
      expect(read, config);
      expect(read.cacheScope,
          isNot(const TranslationConfig(service: TranslationService.baidu).cacheScope));
      final wild = TranslationConfig.fromJson({'aiTone': 'x', 'aiTemperature': 9, 'aiContext': 99});
      expect((wild.aiTone, wild.aiTemperature, wild.aiContext), ('default', 1.5, 10));
    });
  });

  test('a fallback translator asks the second service when the first fails', () async {
    final busy = MockClient((_) async => http.Response('', 429));
    final ok = MockClient((request) async => http.Response(
        jsonEncode([
          [
            ['gut', 'good']
          ]
        ]),
        200));
    final translator =
        FallbackTranslator(MicrosoftTranslator(busy, key: 'k'), GoogleTranslator(ok));
    expect(await translator.translate('good', 'de'), 'gut');
  });

  test(
      'while Google cools down after a 429 the other service takes over, and Google is asked again afterwards',
      () async {
    GoogleTranslator.resetPacing();
    var googleAsked = 0;
    var refuse = true;
    final google = GoogleTranslator(MockClient((request) async {
      googleAsked++;
      return refuse
          ? http.Response('', 429)
          : http.Response(
              jsonEncode([
                [
                  ['von Google', 'x']
                ]
              ]),
              200);
    }));
    final other = MockClient((request) async => http.Response(
        jsonEncode([
          {
            'translations': [
              {'text': 'von Microsoft'}
            ]
          }
        ]),
        200));
    final translator = FallbackTranslator(google, MicrosoftTranslator(other, key: 'k'));
    expect(await translator.translate('a', 'de'), 'von Microsoft');
    expect(await translator.translate('b', 'de'), 'von Microsoft');
    expect(googleAsked, 1);
    expect(GoogleTranslator.coolingDown, isTrue);
    GoogleTranslator.resetPacing();
    refuse = false;
    expect(await translator.translate('c', 'de'), 'von Google');
    expect(googleAsked, 2);
  });
}
