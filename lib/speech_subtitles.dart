import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';
import 'dart:math';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';
import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'background_json.dart';
import 'l10n/l10n.dart';
import 'local_db.dart';
import 'native_core.dart';
import 'process_priority.dart';
import 'process_runner.dart';
import 'translation.dart' show TranslationException;

/// How a speech recognition service is asked and how it answers.
enum SpeechKind {
  /// An OpenAI-compatible `/audio/transcriptions` answering `verbose_json`.
  whisper,

  /// Mistral's `/audio/transcriptions`: Whisper's segments, its own fields.
  mistral,

  /// Soniox: the file is uploaded, transcribed and read back as tokens.
  soniox,

  /// Deepgram `/listen`: the audio as the body, words come back.
  deepgram,

  /// AssemblyAI: the file is uploaded, transcribed and read back as sentences.
  assemblyai,

  /// ElevenLabs Scribe `/speech-to-text`: words come back.
  elevenlabs,

  /// Gemini `generateContent`, asked to write timed segments as JSON.
  gemini;

  /// Whether the answer is already Whisper's `segments`.
  bool get whisperShaped => this == whisper;
}

/// 语音识别: subtitles for a video that has none, from its audio sent to a
/// service ([kind]). Nothing is decoded here: yt-dlp fetches the smallest
/// audio stream, lumtub_core cuts long ones by copying whole clusters, and
/// the timed text comes back to lumtub_core to become WebVTT.
class SpeechRecognizer {
  SpeechRecognizer(this._client,
      {required String baseUrl,
      required this.key,
      required this.model,
      this.kind = SpeechKind.whisper,
      this.pollEvery = const Duration(seconds: 3)})
      : baseUrl = baseUrl.replaceAll(RegExp(r'/+$'), '');
  final http.Client _client;
  final String baseUrl;
  final String key;
  final String model;
  final SpeechKind kind;

  /// How often a service that works in the background is asked whether
  /// it is done.
  final Duration pollEvery;

  /// The longest a service that works in the background is waited for.
  static const longestWait = Duration(minutes: 30);

  /// What [kind] answered for [audio]: Whisper's `verbose_json` for
  /// [SpeechKind.whisper], the service's own answer otherwise, which
  /// [speechSegments] reads.
  Future<Map<String, dynamic>> transcribe(File audio,
      {String? language, bool Function()? cancelled}) async {
    final answer = await switch (kind) {
      SpeechKind.whisper || SpeechKind.mistral => _openAi(audio, language),
      SpeechKind.soniox => _soniox(audio, language, cancelled),
      SpeechKind.deepgram => _deepgram(audio, language),
      SpeechKind.assemblyai => _assemblyai(audio, language, cancelled),
      SpeechKind.elevenlabs => _elevenlabs(audio, language),
      SpeechKind.gemini => _gemini(audio, language),
    };
    if (kind.whisperShaped && answer['segments'] is! List) {
      throw TranslationException(
          tr('This speech recognition service returns no timing, so it cannot make subtitles'));
    }
    return answer;
  }

  Uri _uri(String path, [Map<String, String>? query]) {
    final uri = Uri.tryParse('$baseUrl$path');
    if (uri == null || !(uri.scheme == 'http' || uri.scheme == 'https') || uri.host.isEmpty) {
      throw TranslationException(tr('The speech recognition address is not valid'));
    }
    return query == null ? uri : uri.replace(queryParameters: {...uri.queryParameters, ...query});
  }

  /// The audio's media type, from its name.
  static String mediaTypeOf(File audio) {
    final name = audio.path.toLowerCase();
    if (name.endsWith('.webm') || name.endsWith('.weba')) return 'audio/webm';
    if (name.endsWith('.ogg') || name.endsWith('.opus')) return 'audio/ogg';
    if (name.endsWith('.m4a') || name.endsWith('.mp4')) return 'audio/mp4';
    if (name.endsWith('.mp3')) return 'audio/mpeg';
    if (name.endsWith('.wav')) return 'audio/wav';
    if (name.endsWith('.flac')) return 'audio/flac';
    return 'application/octet-stream';
  }

  Map<String, String> get _bearer => {if (key.isNotEmpty) 'Authorization': 'Bearer $key'};

  Future<http.Response> _send(http.BaseRequest request,
      {Duration timeout = const Duration(minutes: 5)}) async {
    final http.Response response;
    try {
      response =
          await Future(() async => _read(await _client.send(request), timeout)).timeout(timeout);
    } on TranslationException {
      rethrow;
    } catch (e) {
      throw TranslationException(tr('Could not reach the speech recognition service: {0}', [e]));
    }
    switch (response.statusCode) {
      case >= 200 && < 300:
        return response;
      case 401 || 403:
        throw TranslationException(tr('The speech recognition key is not valid'));
      case 404:
        throw TranslationException(tr('The speech recognition address or model name is wrong'));
      case 413:
        throw TranslationException(tr('The audio is too large for the speech recognition service'));
      case 429:
        throw TranslationException(
            tr('Too many speech recognition requests or the quota is used up; try again later'));
      default:
        logWarn('Speech recognition ${request.method} ${request.url.path} '
            'answered ${response.statusCode}: ${_head(response)}');
        throw TranslationException(
            tr('The speech recognition service failed ({0})', [response.statusCode]));
    }
  }

  /// The most a service's answer may hold: a word-timed transcript of a
  /// ten-minute part is well under 2 MB.
  static const answerBytes = 32 << 20;

  /// [streamed] read whole, refusing more than [answerBytes]; [timeout]
  /// bounds any silence in it (the caller bounds the whole).
  static Future<http.Response> _read(http.StreamedResponse streamed, Duration timeout) async {
    if ((streamed.contentLength ?? 0) > answerBytes) {
      await streamed.stream.drain<void>().catchError((_) {});
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    final bytes = BytesBuilder(copy: false);
    await for (final chunk in streamed.stream.timeout(timeout)) {
      if (bytes.length + chunk.length > answerBytes) {
        throw TranslationException(
            tr('The speech recognition service answered with something unreadable'));
      }
      bytes.add(chunk);
    }
    return http.Response.bytes(bytes.takeBytes(), streamed.statusCode,
        request: streamed.request,
        headers: streamed.headers,
        isRedirect: streamed.isRedirect,
        persistentConnection: streamed.persistentConnection,
        reasonPhrase: streamed.reasonPhrase);
  }

  static String _head(http.Response response) {
    final body = utf8.decode(response.bodyBytes, allowMalformed: true);
    return body.length > 300 ? '${body.substring(0, 300)}…' : body;
  }

  Future<Map<String, dynamic>> _json(http.Response response) async {
    if (response.bodyBytes.isEmpty) return {};
    final json =
        await decodeJsonInBackground(utf8.decode(response.bodyBytes, allowMalformed: true));
    if (json is! Map<String, dynamic>) {
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    return json;
  }

  Future<Map<String, dynamic>> _ask(String method, Uri uri,
      {Map<String, String> headers = const {}, Object? json, List<int>? bytes}) async {
    final request = http.Request(method, uri)..headers.addAll(headers);
    if (json != null) {
      request.headers['Content-Type'] = 'application/json';
      request.body = jsonEncode(json);
    } else if (bytes != null) {
      request.bodyBytes = bytes;
    }
    return _json(await _send(request));
  }

  /// Asks again every [pollEvery] until [done] says the answer is final.
  Future<Map<String, dynamic>> _poll(Future<Map<String, dynamic>> Function() ask,
      bool Function(Map<String, dynamic> answer) done, bool Function()? cancelled) async {
    final until = DateTime.now().add(longestWait);
    while (true) {
      final answer = await ask();
      if (done(answer)) return answer;
      if (cancelled?.call() ?? false) {
        throw TranslationException(tr('Speech recognition was cancelled'));
      }
      if (DateTime.now().isAfter(until)) {
        throw TranslationException(tr('The speech recognition service failed ({0})', ['timeout']));
      }
      await Future<void>.delayed(pollEvery);
    }
  }

  /// Removes what was left with the service; a failure only costs space
  /// there, which the service clears itself later.
  Future<void> _forget(Uri uri, Map<String, String> headers) async {
    try {
      await _send(http.Request('DELETE', uri)..headers.addAll(headers),
          timeout: const Duration(seconds: 30));
    } catch (e) {
      logDebug(() => 'Could not remove ${uri.path} from the speech recognition service: $e');
    }
  }

  Future<Map<String, dynamic>> _openAi(File audio, String? language) async {
    final request = http.MultipartRequest('POST', _uri('/audio/transcriptions'))
      ..fields['model'] = model
      ..headers.addAll(_bearer)
      ..files.add(await http.MultipartFile.fromPath('file', audio.path,
          filename: audio.uri.pathSegments.last));
    if (kind == SpeechKind.mistral) {
      request.fields['timestamp_granularities'] = 'segment';
    } else {
      request.fields['response_format'] = 'verbose_json';
      request.fields['timestamp_granularities[]'] = 'segment';
    }
    if (language != null && language.isNotEmpty) request.fields['language'] = language;
    return _json(await _send(request));
  }

  Future<Map<String, dynamic>> _soniox(
      File audio, String? language, bool Function()? cancelled) async {
    final upload = http.MultipartRequest('POST', _uri('/files'))
      ..headers.addAll(_bearer)
      ..files.add(await http.MultipartFile.fromPath('file', audio.path,
          filename: audio.uri.pathSegments.last));
    final file = (await _json(await _send(upload)))['id'];
    if (file is! String || file.isEmpty) {
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    String? job;
    try {
      final created = await _ask('POST', _uri('/transcriptions'), headers: _bearer, json: {
        'model': model,
        'file_id': file,
        'enable_language_identification': true,
        if (language != null && language.isNotEmpty) 'language_hints': [language],
      });
      job = switch (created['id']) { final String id when id.isNotEmpty => id, _ => null };
      if (job == null) {
        throw TranslationException(
            tr('The speech recognition service answered with something unreadable'));
      }
      final status = await _poll(() => _ask('GET', _uri('/transcriptions/$job'), headers: _bearer),
          (a) => a['status'] == 'completed' || a['status'] == 'error', cancelled);
      if (status['status'] == 'error') {
        logWarn('Soniox could not transcribe: ${status['error_type']} ${status['error_message']}');
        throw TranslationException(tr('The speech recognition service failed ({0})',
            [status['error_message'] ?? status['error_type'] ?? 'error']));
      }
      return await _ask('GET', _uri('/transcriptions/$job/transcript'), headers: _bearer);
    } finally {
      if (job != null) await _forget(_uri('/transcriptions/$job'), _bearer);
      await _forget(_uri('/files/$file'), _bearer);
    }
  }

  /// Nova-3's multilingual mode: it follows the speakers from language to
  /// language, which a video mixing languages needs; the video's language
  /// is not passed, as a hint outside its list is refused.
  Future<Map<String, dynamic>> _deepgram(File audio, String? language) async {
    final query = {
      'model': model,
      'smart_format': 'true',
      'punctuate': 'true',
      'language': 'multi',
    };
    return _ask('POST', _uri('/listen', query),
        headers: {
          if (key.isNotEmpty) 'Authorization': 'Token $key',
          'Content-Type': mediaTypeOf(audio),
        },
        bytes: await audio.readAsBytes());
  }

  Future<Map<String, dynamic>> _assemblyai(
      File audio, String? language, bool Function()? cancelled) async {
    final headers = {if (key.isNotEmpty) 'Authorization': key};
    final uploaded = await _ask('POST', _uri('/upload'),
        headers: {...headers, 'Content-Type': 'application/octet-stream'},
        bytes: await audio.readAsBytes());
    final url = uploaded['upload_url'];
    if (url is! String || url.isEmpty) {
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    final models = [
      for (final m in model.split(','))
        if (m.trim().isNotEmpty) m.trim(),
    ];
    String? job;
    try {
      final created = await _ask('POST', _uri('/transcript'), headers: headers, json: {
        'audio_url': url,
        if (models.isNotEmpty) 'speech_models': models,
        // Detected rather than set: the video's language is what its
        // uploader chose, and a set language holds for the whole audio.
        'language_detection': true,
      });
      job = switch (created['id']) { final String id when id.isNotEmpty => id, _ => null };
      if (job == null) {
        throw TranslationException(
            tr('The speech recognition service answered with something unreadable'));
      }
      final status = await _poll(() => _ask('GET', _uri('/transcript/$job'), headers: headers),
          (a) => a['status'] == 'completed' || a['status'] == 'error', cancelled);
      if (status['status'] == 'error') {
        logWarn('AssemblyAI could not transcribe: ${status['error']}');
        throw TranslationException(
            tr('The speech recognition service failed ({0})', [status['error'] ?? 'error']));
      }
      final sentences = await _ask('GET', _uri('/transcript/$job/sentences'), headers: headers);
      return {...sentences, 'language_code': status['language_code']};
    } finally {
      // Removes the text and the uploaded audio with it.
      if (job != null) await _forget(_uri('/transcript/$job'), headers);
    }
  }

  Future<Map<String, dynamic>> _elevenlabs(File audio, String? language) async {
    final request = http.MultipartRequest('POST', _uri('/speech-to-text'))
      ..fields['model_id'] = model
      ..fields['timestamps_granularity'] = 'word'
      ..fields['tag_audio_events'] = 'false'
      ..files.add(await http.MultipartFile.fromPath('file', audio.path,
          filename: audio.uri.pathSegments.last));
    // Scribe detects the language and follows a switch to another one; a
    // language_code would hold for the whole audio.
    if (key.isNotEmpty) request.headers['xi-api-key'] = key;
    return _json(await _send(request));
  }

  /// What Gemini takes inline: a request is 20 MB at most, base64 included.
  static const geminiInlineBytes = 14 * 1024 * 1024;

  /// What Gemini is asked for each part of the audio.
  static String geminiPrompt(String? language) =>
      'Transcribe all speech in this audio verbatim, in the language spoken '
      '${language == null || language.isEmpty ? '' : '(most likely "$language") '}'
      'without translating; when speakers switch languages, write each part in '
      'its own language. Split it into subtitle segments of one sentence or '
      'at most about 7 seconds each, in order, covering the whole audio. Give '
      'each segment its start and end time in seconds from the beginning of '
      'the audio, as precisely as you can. Leave out music, noises and '
      'silence. Set "language" to the BCP-47 tag of the main language spoken.';

  static const _geminiSchema = {
    'type': 'OBJECT',
    'properties': {
      'language': {'type': 'STRING'},
      'segments': {
        'type': 'ARRAY',
        'items': {
          'type': 'OBJECT',
          'properties': {
            'start': {'type': 'NUMBER'},
            'end': {'type': 'NUMBER'},
            'text': {'type': 'STRING'},
          },
          'required': ['start', 'end', 'text'],
        },
      },
    },
    'required': ['segments'],
  };

  Future<Map<String, dynamic>> _gemini(File audio, String? language) async {
    final headers = {if (key.isNotEmpty) 'x-goog-api-key': key};
    final type = mediaTypeOf(audio);
    final size = await audio.length();
    String? uploaded;
    try {
      final Map<String, dynamic> media;
      if (size <= geminiInlineBytes) {
        media = {
          'inline_data': {'mime_type': type, 'data': base64Encode(await audio.readAsBytes())}
        };
      } else {
        final file = await _geminiUpload(audio, type, size, headers);
        uploaded = switch (file['name']) { final String name => name, _ => null };
        media = {
          'file_data': {'mime_type': type, 'file_uri': file['uri']}
        };
      }
      final model = this.model.startsWith('models/') ? this.model : 'models/${this.model}';
      final request = http.Request('POST', _uri('/$model:generateContent'))
        ..headers.addAll({...headers, 'Content-Type': 'application/json'})
        ..body = jsonEncode({
          'contents': [
            {
              'role': 'user',
              'parts': [
                media,
                {'text': geminiPrompt(language)},
              ],
            }
          ],
          'generation_config': {
            'response_mime_type': 'application/json',
            'response_schema': _geminiSchema,
          },
        });
      return await _json(await _send(request, timeout: const Duration(minutes: 10)));
    } finally {
      if (uploaded != null) await _forget(_uri('/$uploaded'), headers);
    }
  }

  /// [audio] through Gemini's resumable upload; answers its `file`.
  Future<Map<String, dynamic>> _geminiUpload(
      File audio, String type, int size, Map<String, String> headers) async {
    final root = _uri('').replace(path: '/upload${_uri('').path}/files');
    final start = http.Request('POST', root)
      ..headers.addAll({
        ...headers,
        'X-Goog-Upload-Protocol': 'resumable',
        'X-Goog-Upload-Command': 'start',
        'X-Goog-Upload-Header-Content-Length': '$size',
        'X-Goog-Upload-Header-Content-Type': type,
        'Content-Type': 'application/json',
      })
      ..body = jsonEncode({
        'file': {'display_name': audio.uri.pathSegments.last}
      });
    final started = await _send(start);
    final at = Uri.tryParse(started.headers['x-goog-upload-url'] ?? '');
    if (at == null || at.scheme != 'https' || at.host != root.host) {
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    final send = http.Request('POST', at)
      ..headers.addAll({
        ...headers,
        'X-Goog-Upload-Offset': '0',
        'X-Goog-Upload-Command': 'upload, finalize',
      })
      ..bodyBytes = await audio.readAsBytes();
    final sent = (await _json(await _send(send)))['file'];
    if (sent is! Map<String, dynamic> || sent['uri'] is! String || sent['name'] is! String) {
      throw TranslationException(
          tr('The speech recognition service answered with something unreadable'));
    }
    var file = sent;
    // Audio is usually ready at once; a file still being processed is
    // asked after for a minute at most.
    for (var i = 0; i < 20 && file['state'] == 'PROCESSING'; i++) {
      await Future<void>.delayed(pollEvery);
      file = await _ask('GET', _uri('/${file['name']}'), headers: headers);
    }
    if (file['state'] == 'FAILED') {
      throw TranslationException(tr('The speech recognition service failed ({0})', ['upload']));
    }
    return file;
  }
}

/// Whisper-shaped `{segments, language}` from what a service of [kind]
/// answered, by lumtub_core.
Future<Map<String, dynamic>> speechSegments(SpeechKind kind, Map<String, dynamic> answer) async {
  if (kind.whisperShaped) return answer;
  if (NativeCore.instance == null) throw TranslationException(NativeCore.missingMessage);
  final ask = jsonEncode({'kind': kind.name, 'answer': answer});
  final read = await Isolate.run(() => callCoreJson('lumtub_speech_segments', ask));
  if (read['segments'] is! List) {
    logWarn('Speech recognition answer of ${kind.name} not read: ${read['error']}');
    throw TranslationException(
        tr('This speech recognition service returns no timing, so it cannot make subtitles'));
  }
  return read;
}

/// One stretch of audio to recognize and where in the video it starts.
typedef SpeechPart = ({File file, Duration offset});

/// Audio fetched for 语音识别, cut by lumtub_core into parts each
/// [SpeechAudio.partBytes] or smaller.
class SpeechAudio {
  /// What one request may carry: the services take 25 MB at most.
  static const partBytes = 20 * 1024 * 1024;

  /// About ten minutes of the smallest audio YouTube serves (50 kbit/s
  /// Opus): short requests answer before a read times out and run side
  /// by side.
  static const partLength = Duration(minutes: 10);

  /// yt-dlp arguments that save the smallest audio stream of [videoId] to
  /// [folder] and print its length and path.
  static List<String> arguments(String videoId, Directory folder,
          {String? proxy, String? cacheDirectory, String? deno}) =>
      [
        '--no-warnings',
        '--no-playlist',
        '--no-progress',
        '--no-part',
        // Left as YouTube sends it, which lumtub_core cuts.
        '--fixup', 'never',
        if (proxy != null) ...['--proxy', proxy],
        if (cacheDirectory != null) ...['--cache-dir', cacheDirectory],
        if (deno != null) ...['--js-runtimes', 'deno:$deno'],
        '--extractor-retries', '3',
        '--format', 'wa[acodec=opus]/wa/ba',
        '--output', '${folder.path}${Platform.pathSeparator}audio.%(ext)s',
        '--print', 'after_move:%(duration)s|%(filepath)s',
        '--', 'https://www.youtube.com/watch?v=$videoId',
      ];

  /// The audio of [videoId] in parts.
  static Future<List<SpeechPart>> fetch(
    String videoId,
    Directory folder, {
    required String ytDlp,
    required Map<String, String> environment,
    String? proxy,
    String? cacheDirectory,
    String? deno,
  }) async {
    await folder.create(recursive: true);
    // What an earlier try fetched.
    final fetched = File('${folder.path}${Platform.pathSeparator}audio.txt');
    var printed = await fetched.exists() ? (await fetched.readAsString()).trim() : null;
    if (printed == null || !await File(printed.substring(printed.indexOf('|') + 1)).exists()) {
      // A try stopped part way leaves audio that yt-dlp (with --no-part)
      // would take as already downloaded.
      await _removeAudio(folder);
      final result = await runWithTimeout(
        ytDlp,
        arguments(videoId, folder, proxy: proxy, cacheDirectory: cacheDirectory, deno: deno),
        timeout: const Duration(minutes: 15),
        environment: environment,
        onStart: (process) => lowerPriority(process.pid),
      );
      printed = const LineSplitter()
          .convert(result.stdout.toString())
          .where((l) => l.contains('|'))
          .lastOrNull;
      if (result.exitCode != 0 || printed == null) {
        await _removeAudio(folder);
        throw TranslationException(tr("Could not download this video's audio"));
      }
      await fetched.writeAsString(printed);
    }
    final split = printed.indexOf('|');
    final seconds = double.tryParse(printed.substring(0, split)) ?? 0;
    final audio = File(printed.substring(split + 1).trim());
    if (!await audio.exists()) {
      throw TranslationException(tr("Could not download this video's audio"));
    }
    final size = await audio.length();
    final length = Duration(milliseconds: (seconds * 1000).round());
    final count = max((size / partBytes).ceil(), (length.inSeconds / partLength.inSeconds).ceil());
    if (count <= 1) return [(file: audio, offset: Duration.zero)];
    final every = Duration(seconds: (length.inSeconds / count).ceil() + 1);
    final stem = '${folder.path}${Platform.pathSeparator}part';
    final cut = await Isolate.run(() => NativeCore.cutAudio(audio.path, stem, every));
    final parts = cut.parts;
    if (parts == null) {
      logWarn('Speech audio not cut: ${cut.error}');
      throw TranslationException(tr('Could not split the audio'));
    }
    return [
      for (final p in parts)
        (file: File(p.path), offset: Duration(milliseconds: (p.start * 1000).round()))
    ];
  }

  static Future<void> _removeAudio(Directory folder) async {
    await for (final entry in folder.list()) {
      final name = entry.uri.pathSegments.lastWhere((s) => s.isNotEmpty, orElse: () => '');
      if (entry is! File || !name.startsWith('audio.')) continue;
      try {
        await entry.delete();
      } on FileSystemException {
        // Tried again next time.
      }
    }
  }
}

/// WebVTT of the answers to each part, by lumtub_core.
Future<String> speechVtt(List<({Duration offset, Map<String, dynamic> answer})> parts) async {
  if (NativeCore.instance == null) throw TranslationException(NativeCore.missingMessage);
  final input = jsonEncode({
    'parts': [
      for (final p in parts) {'offset': p.offset.inMilliseconds, 'segments': p.answer['segments']},
    ],
  });
  final vtt = await Isolate.run(() {
    final core = NativeCore.instance!;
    final convert = core.library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_speech_vtt');
    return core.take(core.withText(input, convert));
  });
  return vtt ?? 'WEBVTT\n\n';
}

/// A language tag for what Whisper calls the language it heard ("english"
/// from OpenAI, "English" from Groq, or a tag already).
String? speechLanguageTag(Object? language) {
  if (language is! String || language.trim().isEmpty) return null;
  final name = language.trim().toLowerCase();
  if (RegExp(r'^[a-z]{2,3}(-[a-z0-9]+)*$').hasMatch(name) && name.length <= 3) return name;
  return _whisperLanguages[name];
}

const _whisperLanguages = {
  'english': 'en',
  'chinese': 'zh',
  'japanese': 'ja',
  'korean': 'ko',
  'spanish': 'es',
  'french': 'fr',
  'german': 'de',
  'russian': 'ru',
  'portuguese': 'pt',
  'italian': 'it',
  'dutch': 'nl',
  'arabic': 'ar',
  'hindi': 'hi',
  'turkish': 'tr',
  'vietnamese': 'vi',
  'thai': 'th',
  'indonesian': 'id',
  'malay': 'ms',
  'polish': 'pl',
  'ukrainian': 'uk',
  'swedish': 'sv',
  'czech': 'cs',
  'greek': 'el',
  'hebrew': 'he',
  'persian': 'fa',
  'finnish': 'fi',
  'danish': 'da',
  'norwegian': 'no',
  'hungarian': 'hu',
  'romanian': 'ro',
  'tagalog': 'tl',
  'cantonese': 'yue',
  'bengali': 'bn',
  'tamil': 'ta',
  'urdu': 'ur',
};

/// Recognized subtitles, kept so a video is sent once: in `lumtub.db`
/// with the core ([db]), marked as machine-made, else in [folder] as
/// `<video id>.<language>.vtt`. Files from before the database are moved
/// into it when their video is next looked up. Past [keep], the oldest go.
class SpeechSubtitleStore {
  SpeechSubtitleStore(this.folder, {this.keep = 300, this.db, Directory? cache})
      : cache = cache ?? folder;
  final Directory folder;
  final int keep;
  final LocalDb? db;

  /// Where subtitles read from [db] are written for the player.
  final Directory cache;

  /// The origins recognized subtitles are kept under.
  static const origins = ['machine-local', 'machine-cloud'];

  /// The file and language of [videoId]'s recognized subtitles, if any.
  Future<({File file, String language})?> of(String videoId) async {
    final db = this.db;
    if (db != null) {
      try {
        final found = (await db.transcripts(videoId, origins: origins)).firstOrNull;
        if (found != null) {
          return (file: await _forPlayer(videoId, found.lang, found.body), language: found.lang);
        }
      } on LocalDbException catch (e) {
        logWarn('Could not read recognized subtitles from lumtub.db: $e');
      }
    }
    final old = await _fileOf(videoId);
    if (old == null || db == null) return old;
    try {
      final vtt = await old.file.readAsString();
      await db.putTranscript(videoId, old.language, 'machine-cloud', vtt, keep: keep);
      await old.file.delete();
      return (file: await _forPlayer(videoId, old.language, vtt), language: old.language);
    } catch (e) {
      logDebug(() => 'Could not move a speech subtitle file into lumtub.db: $e');
      return old;
    }
  }

  Future<({File file, String language})?> _fileOf(String videoId) async {
    try {
      if (!await folder.exists()) return null;
      await for (final entity in folder.list()) {
        final name = entity.uri.pathSegments.last;
        if (entity is File && name.startsWith('$videoId.') && name.endsWith('.vtt')) {
          return (file: entity, language: name.substring(videoId.length + 1, name.length - 4));
        }
      }
    } catch (e) {
      logDebug(() => 'Could not look for a speech subtitle file: $e');
    }
    return null;
  }

  Future<File> _forPlayer(String videoId, String language, String vtt) async {
    await cache.create(recursive: true);
    final file = File('${cache.path}${Platform.pathSeparator}$videoId.$language.vtt');
    await file.writeAsString(vtt);
    return file;
  }

  /// Keeps [vtt] as [videoId]'s subtitles in [language], made by [model]
  /// on this device or a service ([origin]).
  Future<File> save(String videoId, String language, String vtt,
      {String origin = 'machine-cloud', String model = ''}) async {
    final db = this.db;
    if (db != null) {
      try {
        await db.putTranscript(videoId, language, origin, vtt, model: model, keep: keep);
        return await _forPlayer(videoId, language, vtt);
      } on LocalDbException catch (e) {
        logWarn('Could not keep recognized subtitles in lumtub.db: $e');
      }
    }
    await folder.create(recursive: true);
    final file = File('${folder.path}${Platform.pathSeparator}$videoId.$language.vtt');
    await file.writeAsString(vtt);
    try {
      final files = folder.listSync().whereType<File>().toList();
      if (files.length > keep) {
        files.sort((a, b) => a.lastModifiedSync().compareTo(b.lastModifiedSync()));
        for (final old in files.take(files.length - keep)) {
          await old.delete();
        }
      }
    } catch (e) {
      logDebug(() => 'Could not clear old speech subtitle files: $e');
    }
    return file;
  }
}
