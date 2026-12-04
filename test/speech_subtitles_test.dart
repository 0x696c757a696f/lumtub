import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/speech_subtitles.dart';
import 'package:lumtub/subtitle_files.dart';
import 'package:lumtub/subtitle_translation.dart';
import 'package:lumtub/translation.dart';
import 'package:lumtub/translation_services.dart';

class _Upper implements Translator {
  @override
  Future<String> translate(String text, String target, {String? from}) async => text.toUpperCase();
}

void main() {
  late Directory dir;
  setUp(() => dir = Directory.systemTemp.createTempSync('lumtub_speech'));
  tearDown(() => dir.deleteSync(recursive: true));

  test('asks /audio/transcriptions for timed segments and reads the answer', () async {
    late http.BaseRequest seen;
    String? fields;
    final client = MockClient.streaming((request, body) async {
      seen = request;
      fields = utf8.decode(await body.toBytes(), allowMalformed: true);
      final answer = {
        'language': 'english',
        'segments': [
          {'start': 0.0, 'end': 1.5, 'text': 'Hi'}
        ]
      };
      return http.StreamedResponse(Stream.value(utf8.encode(jsonEncode(answer))), 200);
    });
    final audio = File('${dir.path}/audio.webm')..writeAsBytesSync([1, 2, 3]);
    final recognizer = SpeechRecognizer(client,
        baseUrl: 'https://api.groq.com/openai/v1/', key: 'k', model: 'whisper-large-v3-turbo');
    final answer = await recognizer.transcribe(audio, language: 'en');
    expect(seen.url.toString(), 'https://api.groq.com/openai/v1/audio/transcriptions');
    expect(seen.headers['Authorization'], 'Bearer k');
    expect(
        fields,
        allOf(contains('verbose_json'), contains('whisper-large-v3-turbo'),
            contains('filename="audio.webm"'), contains('name="language"')));
    expect(answer['segments'], hasLength(1));
    expect(speechLanguageTag(answer['language']), 'en');
  });

  test('says why a service fails or gives no timing', () async {
    Future<String> failure(int status, Object body) async {
      final client = MockClient((_) async => http.Response(jsonEncode(body), status));
      final audio = File('${dir.path}/a.m4a')..writeAsBytesSync([1]);
      try {
        await SpeechRecognizer(client, baseUrl: 'https://x.example/v1', key: '', model: 'm')
            .transcribe(audio);
        return '';
      } on TranslationException catch (e) {
        return e.message;
      }
    }

    expect(await failure(401, {}), 'The speech recognition key is not valid');
    expect(await failure(429, {}),
        'Too many speech recognition requests or the quota is used up; try again later');
    expect(await failure(200, {'text': 'only text'}),
        'This speech recognition service returns no timing, so it cannot make subtitles');
  });

  test('fetches the smallest audio stream with yt-dlp', () {
    final args = SpeechAudio.arguments('abc', dir, proxy: 'socks5://p', deno: 'deno.exe');
    expect(args, containsAllInOrder(['--format', 'wa[acodec=opus]/wa/ba']));
    expect(args, containsAllInOrder(['--fixup', 'never']));
    expect(args, containsAllInOrder(['--proxy', 'socks5://p']));
    expect(args, containsAllInOrder(['--js-runtimes', 'deno:deno.exe']));
    expect(args.last, 'https://www.youtube.com/watch?v=abc');
  });

  test('a long video is cut by lumtub_core, and the audio is kept when it cannot be', () async {
    final runs = File('${dir.path}/runs');
    final fake = File('${dir.path}/yt-dlp.sh')
      ..writeAsStringSync(
          '#!/bin/sh\necho run >> ${runs.path}\nhead -c 21000000 /dev/zero > ${dir.path}/work/audio.webm\necho "3600.0|${dir.path}/work/audio.webm"\n');
    await Process.run('chmod', ['+x', fake.path]);
    Future<List<SpeechPart>> fetch() => SpeechAudio.fetch('abc', Directory('${dir.path}/work'),
        ytDlp: fake.path, environment: const {});
    final notAudio = throwsA(isA<TranslationException>()
        .having((e) => e.message, 'message', 'Could not split the audio'));
    await expectLater(fetch(), notAudio);
    await expectLater(fetch(), notAudio);
    expect(runs.readAsLinesSync(), hasLength(1));
  }, skip: Platform.isWindows ? 'uses a shell script for yt-dlp' : null);

  test('lumtub_core turns the answers into subtitles at their offsets', () async {
    final vtt = await speechVtt([
      (
        offset: Duration.zero,
        answer: {
          'segments': [
            {'start': 0.0, 'end': 2.0, 'text': 'first'}
          ]
        }
      ),
      (
        offset: const Duration(minutes: 10),
        answer: {
          'segments': [
            {'start': 1.0, 'end': 2.0, 'text': 'second'}
          ]
        }
      ),
    ]);
    expect(vtt, contains('00:00:00.000 --> 00:00:02.000\nfirst'));
    expect(vtt, contains('00:10:01.000 --> 00:10:02.000\nsecond'));
  });

  test('keeps recognized subtitles by video and language', () async {
    final store = SpeechSubtitleStore(Directory('${dir.path}/speech'), keep: 2);
    expect(await store.of('vid'), isNull);
    await store.save('vid', 'en', 'WEBVTT\n\n');
    expect((await store.of('vid'))?.language, 'en');
    await store.save('two', 'ja', 'WEBVTT\n\n');
    await Future<void>.delayed(const Duration(milliseconds: 20));
    await store.save('three', 'ja', 'WEBVTT\n\n');
    expect(Directory('${dir.path}/speech').listSync(), hasLength(2));
  });

  test('a recognized track is the original and can be translated', () async {
    final file = File('${dir.path}/vid.en.vtt')
      ..writeAsStringSync('WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nhello\n');
    final speech = SubtitleOption(
        language: 'en', name: '', url: file.uri.toString(), kind: SubtitleKind.speech);
    expect(speech.label, contains('speech recognition'));
    expect(originalSubtitle([speech]), same(speech));
    final translated =
        translationOf([speech], TranslationLanguage.all.firstWhere((l) => l.code == 'zh-CN'))!;
    final files = SubtitleFiles(
        MockClient((_) async => http.Response('', 500)), Directory('${dir.path}/subs'), _Upper.new);
    expect(await File(await files.pathFor(speech)).readAsString(), contains('hello'));
    expect(await File(await files.pathFor(translated)).readAsString(), contains('HELLO'));
  });

  test('语音识别 settings survive a round trip and reuse an OpenAI key', () {
    const config = TranslationConfig(speechPreset: 'openai', speechModel: 'gpt-4o-transcribe');
    final again = TranslationConfig.fromJson(jsonDecode(jsonEncode(config.toJson())));
    expect(again, config);
    expect(again.effectiveSpeechBaseUrl, 'https://api.openai.com/v1');
    expect(speechKeyFor(config, const {'ai@api.openai.com': 'sk'}), 'sk');
    expect(speechReady(config, const {'ai@api.openai.com': 'sk'}), isTrue);
    expect(speechReady(const TranslationConfig(), const {'ai': 'sk'}), isFalse);
    expect(speechReady(const TranslationConfig(), const {'speech@api.groq.com': 'gsk'}), isTrue);
    expect(config.cacheScope, const TranslationConfig().cacheScope);
  });

  group('other speech recognition services', () {
    late File audio;
    setUp(() => audio = File('${dir.path}/part0.webm')..writeAsBytesSync([1, 2, 3]));

    http.Response reply(Object body, [int status = 200, Map<String, String> headers = const {}]) =>
        http.Response(jsonEncode(body), status,
            headers: {'content-type': 'application/json', ...headers});

    SpeechRecognizer recognizer(http.Client client, SpeechPreset preset, {String? model}) =>
        SpeechRecognizer(client,
            baseUrl: preset.baseUrl,
            key: 'k',
            model: model ?? preset.model,
            kind: preset.kind,
            pollEvery: Duration.zero);

    SpeechPreset preset(String id) => SpeechPreset.byId(id);

    test('Soniox: uploads, transcribes, reads the tokens and deletes both', () async {
      final asked = <String>[];
      Object? created;
      var polls = 0;
      final client = MockClient((request) async {
        asked.add('${request.method} ${request.url.path}');
        expect(request.headers['Authorization'], 'Bearer k');
        return switch ('${request.method} ${request.url.path}') {
          'POST /v1/files' => reply({'id': 'f1'}, 201),
          'POST /v1/transcriptions' => () {
              created = jsonDecode(request.body);
              return reply({'id': 't1', 'status': 'queued'}, 201);
            }(),
          'GET /v1/transcriptions/t1' =>
            reply({'status': ++polls < 2 ? 'processing' : 'completed'}),
          'GET /v1/transcriptions/t1/transcript' => reply({
              'tokens': [
                {'text': 'Hi', 'start_ms': 0, 'end_ms': 300}
              ]
            }),
          _ => http.Response('', 204),
        };
      });
      final answer = await recognizer(client, preset('soniox')).transcribe(audio, language: 'en');
      expect(answer['tokens'], hasLength(1));
      expect(created, {
        'model': 'stt-async-v6',
        'file_id': 'f1',
        'enable_language_identification': true,
        'language_hints': ['en'],
      });
      expect(asked, containsAllInOrder(['DELETE /v1/transcriptions/t1', 'DELETE /v1/files/f1']));
    });

    test('Soniox: a failed job still deletes the uploaded file', () async {
      final asked = <String>[];
      final client = MockClient((request) async {
        asked.add('${request.method} ${request.url.path}');
        return switch ('${request.method} ${request.url.path}') {
          'POST /v1/files' => reply({'id': 'f1'}, 201),
          'POST /v1/transcriptions' => reply({'id': 't1'}, 201),
          'GET /v1/transcriptions/t1' => reply({'status': 'error', 'error_message': 'bad audio'}),
          _ => http.Response('', 204),
        };
      });
      await expectLater(recognizer(client, preset('soniox')).transcribe(audio),
          throwsA(isA<TranslationException>()));
      expect(asked, contains('DELETE /v1/files/f1'));
    });

    test('Deepgram: sends the audio as the body in multilingual mode', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return reply({
          'results': {'channels': <Object>[]}
        });
      });
      await recognizer(client, preset('deepgram')).transcribe(audio, language: 'de');
      expect(seen.url.path, '/v1/listen');
      expect(seen.url.queryParameters,
          allOf(containsPair('model', 'nova-3'), containsPair('language', 'multi')));
      expect(seen.url.queryParameters.containsKey('detect_language'), isFalse);
      expect(seen.headers['Authorization'], 'Token k');
      expect(seen.headers['Content-Type'], startsWith('audio/webm'));
      expect(seen.bodyBytes, [1, 2, 3]);
    });

    test('AssemblyAI: uploads, polls, reads sentences with the language and deletes', () async {
      final asked = <String>[];
      Map<String, dynamic>? created;
      final client = MockClient((request) async {
        asked.add('${request.method} ${request.url.path}');
        expect(request.headers['Authorization'], 'k');
        return switch ('${request.method} ${request.url.path}') {
          'POST /v2/upload' => reply({'upload_url': 'https://cdn.assemblyai.com/upload/x'}),
          'POST /v2/transcript' => () {
              created = jsonDecode(request.body) as Map<String, dynamic>;
              return reply({'id': 'a1', 'status': 'queued'});
            }(),
          'GET /v2/transcript/a1' => reply({'status': 'completed', 'language_code': 'fr'}),
          'GET /v2/transcript/a1/sentences' => reply({
              'sentences': [
                {'text': 'Salut.', 'start': 0, 'end': 800}
              ]
            }),
          _ => reply({}),
        };
      });
      final answer = await recognizer(client, preset('assemblyai')).transcribe(audio);
      expect(answer['language_code'], 'fr');
      expect(answer['sentences'], hasLength(1));
      expect(created,
          {'audio_url': 'https://cdn.assemblyai.com/upload/x', 'language_detection': true});
      expect(asked.last, 'DELETE /v2/transcript/a1');

      await recognizer(client, preset('assemblyai'), model: 'universal-3-5-pro, universal-2')
          .transcribe(audio, language: 'fr');
      expect(created?['speech_models'], ['universal-3-5-pro', 'universal-2']);
      expect(created?['language_detection'], isTrue);
      expect(created?.containsKey('language_code'), isFalse);
    });

    test('ElevenLabs: asks Scribe for word times', () async {
      late http.BaseRequest seen;
      String? body;
      final client = MockClient.streaming((request, stream) async {
        seen = request;
        body = utf8.decode(await stream.toBytes(), allowMalformed: true);
        return http.StreamedResponse(
            Stream.value(utf8.encode(jsonEncode({'language_code': 'eng', 'words': <Object>[]}))),
            200);
      });
      await recognizer(client, preset('elevenlabs')).transcribe(audio, language: 'en');
      expect(seen.url.toString(), 'https://api.elevenlabs.io/v1/speech-to-text');
      expect(seen.headers['xi-api-key'], 'k');
      expect(
          body,
          allOf(
              contains('scribe_v2'), contains('name="timestamps_granularity"'), contains('word')));
    });

    test('Mistral: asks for segments without OpenAI-only fields', () async {
      String? body;
      final client = MockClient.streaming((request, stream) async {
        body = utf8.decode(await stream.toBytes(), allowMalformed: true);
        return http.StreamedResponse(
            Stream.value(utf8.encode(jsonEncode({'segments': <Object>[]}))), 200);
      });
      await recognizer(client, preset('mistral')).transcribe(audio);
      expect(
          body, allOf(contains('name="timestamp_granularities"'), contains('voxtral-mini-latest')));
      expect(body, isNot(contains('verbose_json')));
    });

    test('Gemini: small audio goes inline with a JSON schema', () async {
      late http.Request seen;
      final client = MockClient((request) async {
        seen = request;
        return reply({'candidates': <Object>[]});
      });
      await recognizer(client, preset('gemini')).transcribe(audio, language: 'ja');
      expect(seen.url.toString(),
          'https://generativelanguage.googleapis.com/v1beta/models/gemini-flash-latest:generateContent');
      expect(seen.headers['x-goog-api-key'], 'k');
      final sent = jsonDecode(seen.body) as Map<String, dynamic>;
      final parts = ((sent['contents'] as List).first as Map)['parts'] as List;
      expect((parts[0] as Map)['inline_data'], {
        'mime_type': 'audio/webm',
        'data': base64Encode([1, 2, 3])
      });
      expect((parts[1] as Map)['text'], contains('"ja"'));
      expect((sent['generation_config'] as Map)['response_mime_type'], 'application/json');
    });

    test('Gemini: large audio goes through the Files API and is deleted', () async {
      final big = File('${dir.path}/part1.webm')
        ..writeAsBytesSync(List.filled(SpeechRecognizer.geminiInlineBytes + 1, 0));
      final asked = <String>[];
      final client = MockClient((request) async {
        asked.add('${request.method} ${request.url.path}');
        return switch ('${request.method} ${request.url.path}') {
          'POST /upload/v1beta/files' => request.headers['X-Goog-Upload-Command'] == 'start'
              ? reply(
                  {},
                  200,
                  {
                    'x-goog-upload-url':
                        'https://generativelanguage.googleapis.com/upload/v1beta/files?upload_id=u'
                  })
              : reply({
                  'file': {'name': 'files/abc', 'uri': 'https://g/files/abc', 'state': 'ACTIVE'}
                }),
          'POST /v1beta/models/gemini-flash-latest:generateContent' => () {
              final sent = jsonDecode(request.body) as Map;
              final parts = ((sent['contents'] as List).first as Map)['parts'] as List;
              expect((parts[0] as Map)['file_data'],
                  {'mime_type': 'audio/webm', 'file_uri': 'https://g/files/abc'});
              return reply({'candidates': <Object>[]});
            }(),
          _ => reply({}),
        };
      });
      await recognizer(client, preset('gemini')).transcribe(big);
      expect(asked.last, 'DELETE /v1beta/files/abc');
    });

    test('an answer over the size limit is refused', () async {
      final client = MockClient.streaming((request, body) async {
        await body.drain<void>();
        return http.StreamedResponse(
            Stream.fromIterable([
              List.filled(SpeechRecognizer.answerBytes ~/ 2, 32),
              List.filled(SpeechRecognizer.answerBytes ~/ 2 + 1, 32),
            ]),
            200);
      });
      await expectLater(recognizer(client, preset('elevenlabs')).transcribe(audio),
          throwsA(isA<TranslationException>()));
    });

    test('a refused key is reported as such', () async {
      final client = MockClient((_) async => reply({}, 401));
      for (final id in ['soniox', 'deepgram', 'assemblyai', 'elevenlabs', 'mistral', 'gemini']) {
        await expectLater(
            recognizer(client, preset(id)).transcribe(audio),
            throwsA(isA<TranslationException>()
                .having((e) => e.message, id, 'The speech recognition key is not valid')));
      }
    });

    test('only AssemblyAI works without a model', () {
      for (final p in SpeechPreset.all) {
        final config = const TranslationConfig().copyWith(speechPreset: p.id, speechModel: ' ');
        final keys = {speechKeyName(config): 'k'};
        expect(speechReady(config, keys),
            p.baseUrl.isNotEmpty && (p.model.isNotEmpty || p.modelOptional),
            reason: p.id);
      }
    });
  });

  test('the core turns each service\'s answer into timed segments', () async {
    final read = await speechSegments(SpeechKind.soniox, {
      'tokens': [
        {'text': 'Hi', 'start_ms': 100, 'end_ms': 400, 'language': 'en'},
        {'text': ' there.', 'start_ms': 400, 'end_ms': 800, 'language': 'en'},
      ]
    });
    expect(read['segments'], [
      {'start': 0.1, 'end': 0.8, 'text': 'Hi there.'}
    ]);
    expect(read['language'], 'en');
    final whisper = {'segments': <Object>[]};
    expect(await speechSegments(SpeechKind.whisper, whisper), same(whisper));
  }, skip: NativeCore.instance == null ? 'needs lumtub_core (LUMTUB_CORE_DLL)' : false);
}
