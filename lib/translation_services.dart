import 'dart:convert';
import 'dart:math' as math;

import 'package:crypto/crypto.dart' show md5;
import 'package:flutter/foundation.dart' show ValueNotifier;
import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'l10n/l10n.dart';
import 'network_proxy.dart' show isLocalHost;
import 'speech_subtitles.dart' show SpeechKind;
import 'translation.dart';
import 'translation_cache.dart';

/// The engines a person can pick for translating subtitles and comments.
enum TranslationService {
  google('Google Translate (free)'),
  microsoft('Microsoft Translator (free, key optional)'),
  deepl('DeepL'),
  deeplx('DeepLX (no key)'),
  hunyuan('Tencent Hunyuan (free, no key)'),
  baidu('Baidu Translate'),
  libre('LibreTranslate'),
  ai('AI model'),
  mymemory('MyMemory (free, short texts)');

  const TranslationService(this._label);
  final String _label;
  String get label => tr(_label);

  /// Whether an API key must be filled in before it works. LibreTranslate's,
  /// DeepLX's and Microsoft's are optional, and an AI endpoint on this
  /// computer or a custom one may need none.
  bool get needsKey => this == deepl || this == baidu || this == ai;

  /// Whether subtitles stay with Google's free endpoint (Microsoft's while
  /// it refuses) when this service is chosen: MyMemory's daily allowance is
  /// too small for them.
  bool get subtitlesOnGoogle => this == google || this == mymemory;

  /// The service that translates subtitles when this one is chosen, by
  /// its name alone, as the 字幕 panel names who translates a track.
  String get subtitleName => switch (this) {
        google || mymemory => tr('Google Translate'),
        microsoft => tr('Microsoft Translator'),
        deepl => 'DeepL',
        deeplx => 'DeepLX',
        hunyuan => tr('Tencent Hunyuan'),
        baidu => tr('Baidu Translate'),
        libre => 'LibreTranslate',
        ai => tr('AI model'),
      };

  /// What kind of interface it is, for 设置: an official API, an unofficial
  /// web endpoint, or a server of one's own. Empty where the page says it.
  String get kind => switch (this) {
        google || deeplx => tr(
            'Unofficial web interface: free and needs no key, but it may be limited or stop working without notice.'),
        mymemory => tr(
            'Public API with a small free daily allowance (about 5,000 characters, more with your email). Used only for short texts such as comments and titles; subtitles keep Google Translate.'),
        deepl ||
        baidu =>
          tr('Official API: needs your own key; the provider sets its free allowance and prices.'),
        libre => tr('Open-source service: use your own server, or a public one you trust.'),
        hunyuan => tr(
            'Unofficial web interface of the Tencent Hunyuan browser extension: free and needs no key, but it may be limited or stop working without notice. Text is sent to Tencent, which refuses some topics.'),
        microsoft || ai => '',
      };
}

/// A ready-made AI endpoint.
class AiPreset {
  const AiPreset(this.id, this._label, this.baseUrl, this.model);
  final String id;
  final String _label;
  final String baseUrl;
  final String model;
  String get label => tr(_label);
}

/// A ready-made system prompt. Every one keeps the line-count rule, since
/// subtitles are matched back by line.
class PromptPreset {
  const PromptPreset(this.id, this._label, this.text);
  final String id;
  final String _label;
  final String text;
  String get label => tr(_label);
}

const _lineRule =
    'The input has {lines} lines. Output exactly {lines} lines, in the same order, one translation per line. '
    'Do not number the lines, do not add explanations, notes or quotation marks, and do not merge or split lines. ';

/// Network failures and statuses shared by every service.
Future<String> _post(http.Client client, Uri uri, Map<String, String> headers, String body,
    Map<int, String> errors, Duration timeout) async {
  final http.Response response;
  try {
    response = await client.post(uri, headers: headers, body: body).timeout(timeout);
  } catch (_) {
    throw TranslationException(tr('Translation failed. Check your network or proxy.'));
  }
  final status = response.statusCode;
  if (status == 200) return utf8.decode(response.bodyBytes);
  if (errors.containsKey(status)) throw TranslationException(errors[status]!);
  if (status == 429) throw TranslationException.busy();
  throw TranslationException(tr('Translation service temporarily unavailable ({0})', [status]));
}

TranslationException _unrecognized() =>
    TranslationException(tr('Translation service returned unrecognized content'));

Object? _decode(String body) {
  try {
    return jsonDecode(body);
  } on FormatException {
    throw _unrecognized();
  }
}

abstract class _CachedTranslator implements Translator {
  _CachedTranslator(this.client, {this.cacheSize = 200});
  final http.Client client;
  final int cacheSize;

  // A map keeps insertion order, which is recency: a hit moves the entry to the end.
  final _cache = <String, String>{};

  @override
  Future<String> translate(String text, String target, {String? from}) async {
    if (text.trim().isEmpty) return text;
    final key = '$target\u0000${from ?? ''}\u0000$text';
    final cached = _cache.remove(key);
    if (cached != null) return _cache[key] = cached;
    final result = await translateUncached(text, target, from: from);
    _cache[key] = result;
    if (_cache.length > cacheSize) _cache.remove(_cache.keys.first);
    return result;
  }

  Future<String> translateUncached(String text, String target, {String? from});
}

/// A service that translates a list of lines at a time. Empty lines are not
/// sent and stay where they are, so the line count never changes.
abstract class _LineTranslator extends _CachedTranslator {
  _LineTranslator(super.client, {super.cacheSize});

  int get batchSize;

  Future<List<String>> translateBatch(List<String> lines, String target, {String? from});

  @override
  Future<String> translateUncached(String text, String target, {String? from}) async {
    final lines = text.split('\n');
    final out = List<String>.of(lines);
    final indexes = [
      for (var i = 0; i < lines.length; i++)
        if (lines[i].trim().isNotEmpty) i
    ];
    for (var start = 0; start < indexes.length; start += batchSize) {
      final part = indexes.sublist(start, math.min(start + batchSize, indexes.length));
      final result = await translateBatch([for (final i in part) lines[i]], target, from: from);
      if (result.length != part.length) throw _unrecognized();
      for (var k = 0; k < part.length; k++) {
        out[part[k]] = result[k].replaceAll(RegExp(r'\r\n|\r|\n'), ' ');
      }
    }
    return out.join('\n');
  }
}

/// DeepL's API. A key ending in `:fx` belongs to the free plan, which has its
/// own address.
class DeepLTranslator extends _LineTranslator {
  DeepLTranslator(super.client, {required this.key, super.cacheSize = 200});
  final String key;

  @override
  int get batchSize => 50;

  Uri get endpoint {
    final host = key.trim().endsWith(':fx') ? 'api-free.deepl.com' : 'api.deepl.com';
    return Uri.https(host, '/v2/translate');
  }

  static String? languageCode(String target) => switch (target) {
        'zh-CN' => 'ZH-HANS',
        'zh-TW' => 'ZH-HANT',
        'en' => 'EN-US',
        'pt' => 'PT-BR',
        'iw' => 'HE',
        'no' => 'NB',
        'ar' ||
        'bg' ||
        'cs' ||
        'da' ||
        'de' ||
        'el' ||
        'es' ||
        'et' ||
        'fi' ||
        'fr' ||
        'hu' ||
        'id' ||
        'it' ||
        'ja' ||
        'ko' ||
        'lt' ||
        'lv' ||
        'nl' ||
        'pl' ||
        'ro' ||
        'ru' ||
        'sk' ||
        'sv' ||
        'tr' ||
        'uk' =>
          target.toUpperCase(),
        _ => null,
      };

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    final code = languageCode(target);
    if (code == null) throw TranslationException(tr('DeepL does not support this language'));
    // DeepL names a source language without its variant.
    final source = from == null ? null : languageCode(from)?.split('-').first;
    final body = [
      for (final line in lines) 'text=${Uri.encodeQueryComponent(line)}',
      'target_lang=$code',
      if (source != null) 'source_lang=$source',
    ].join('&');
    final reply = await _post(
      client,
      endpoint,
      {
        'Authorization': 'DeepL-Auth-Key ${key.trim()}',
        'Content-Type': 'application/x-www-form-urlencoded'
      },
      body,
      {403: tr('The DeepL key is not valid'), 456: tr('The DeepL quota for this month is used up')},
      const Duration(seconds: 30),
    );
    final data = _decode(reply);
    if (data is Map && data['translations'] is List) {
      final list = data['translations'] as List;
      return [
        for (final item in list)
          if (item is Map && item['text'] is String) item['text'] as String
      ];
    }
    throw _unrecognized();
  }
}

/// Microsoft (Azure) Translator, version 3. Without a key it uses the free
/// endpoint Microsoft Edge translates pages with, signing in with a short
/// token Edge's own address hands out.
class MicrosoftTranslator extends _LineTranslator {
  MicrosoftTranslator(super.client, {this.key = '', this.region = '', super.cacheSize = 200});
  final String key;
  final String region;

  @override
  int get batchSize => 100;

  static String languageCode(String target) => switch (target) {
        'zh-CN' => 'zh-Hans',
        'zh-TW' => 'zh-Hant',
        'iw' => 'he',
        'tl' => 'fil',
        'jw' => 'jv',
        'no' => 'nb',
        _ => target,
      };

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    final free = key.trim().isEmpty;
    // Without a key: the address Microsoft Edge translates pages with since
    // its token address (edge.microsoft.com/translate/auth) went away in
    // 2026. It takes the texts as a JSON array of strings, needs no token,
    // and detects the source itself (a `from` of auto is refused).
    final source = from == null ? null : languageCode(from);
    final uri = free
        ? Uri.https('edge.microsoft.com', '/translate/translatetext', {
            if (source != null) 'from': source,
            'to': languageCode(target),
            'isEnterpriseClient': 'false',
          })
        : Uri.https('api.cognitive.microsofttranslator.com', '/translate', {
            'api-version': '3.0',
            if (source != null) 'from': source,
            'to': languageCode(target),
          });
    final headers = {
      if (free) 'User-Agent': edgeUserAgent else 'Ocp-Apim-Subscription-Key': key.trim(),
      if (!free && region.trim().isNotEmpty) 'Ocp-Apim-Subscription-Region': region.trim(),
      'Content-Type': 'application/json',
    };
    final reply = await _post(
      client,
      uri,
      headers,
      jsonEncode(free
          ? lines
          : [
              for (final line in lines) {'Text': line}
            ]),
      {401: tr('The Microsoft Translator key is not valid')},
      const Duration(seconds: 30),
    );
    final out = parseReply(_decode(reply));
    if (out != null) return out;
    throw _unrecognized();
  }

  /// A browser's, which the keyless address asks for.
  static const edgeUserAgent =
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36 Edg/142.0.0.0';

  /// The translated texts of a reply: Translator v3's
  /// `[{"translations": [{"text": …}]}, …]`, or plain strings.
  static List<String>? parseReply(Object? data) {
    if (data is! List) return null;
    final out = <String>[];
    for (final item in data) {
      if (item is String) {
        out.add(item);
        continue;
      }
      final translations = item is Map ? item['translations'] : null;
      if (translations is List &&
          translations.isNotEmpty &&
          translations.first is Map &&
          (translations.first as Map)['text'] is String) {
        out.add((translations.first as Map)['text'] as String);
      } else if (item is Map && item['text'] is String) {
        out.add(item['text'] as String);
      }
    }
    return out;
  }
}

/// A DeepLX server (an open-source bridge to DeepL's web translator), the
/// person's own or one they trust. Lines go in one request, joined.
class DeepLXTranslator extends _LineTranslator {
  DeepLXTranslator(super.client, {required this.server, this.key = '', super.cacheSize = 200});
  final String server;
  final String key;

  @override
  int get batchSize => 30;

  Uri get endpoint {
    final uri = Uri.tryParse(server.trim());
    if (uri == null || !(uri.scheme == 'http' || uri.scheme == 'https') || uri.host.isEmpty) {
      throw TranslationException(tr('Fill in the DeepLX server address'));
    }
    return uri.path.isEmpty || uri.path == '/' ? uri.replace(path: '/translate') : uri;
  }

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    final code = DeepLTranslator.languageCode(target);
    if (code == null) throw TranslationException(tr('DeepL does not support this language'));
    Future<String> one(String text) async {
      final reply = await _post(
        client,
        endpoint,
        {
          'Content-Type': 'application/json',
          if (key.trim().isNotEmpty) 'Authorization': 'Bearer ${key.trim()}'
        },
        jsonEncode({
          'text': text,
          'source_lang': from == null
              ? 'auto'
              : DeepLTranslator.languageCode(from)?.split('-').first ?? 'auto',
          'target_lang': code == 'ZH-HANS' || code == 'ZH-HANT' ? 'ZH' : code.split('-').first
        }),
        {401: tr('The DeepLX key is invalid')},
        const Duration(seconds: 30),
      );
      final data = _decode(reply);
      if (data is Map && data['data'] is String) return data['data'] as String;
      throw _unrecognized();
    }

    if (lines.length == 1) return [await one(lines.single)];
    final joined = (await one(lines.join('\n'))).split('\n');
    if (joined.length == lines.length) return joined;
    // Asked again in halves side by side, not line after line, which takes
    // a request per line in turn.
    final half = lines.length ~/ 2;
    final parts = await Future.wait([
      translateBatch(lines.sublist(0, half), target, from: from),
      translateBatch(lines.sublist(half), target, from: from),
    ]);
    return [...parts[0], ...parts[1]];
  }
}

/// Tencent Hunyuan's translator, as its browser extension asks it: an
/// anonymous sign-in with a device id made here gives a token, which goes
/// with every request. A large model translates, so lines go in one
/// request, joined, and one at a time when it merges or splits them.
class HunyuanTranslator extends _LineTranslator {
  HunyuanTranslator(super.client, {String? deviceId, super.cacheSize = 200})
      : deviceId = deviceId ?? newDeviceId();

  /// Only a UUID is accepted.
  final String deviceId;

  static const base = 'translate.hunyuan.tencent.com';

  ({String id, String token, DateTime? expires})? _auth;
  Future<({String id, String token, DateTime? expires})>? _signingIn;

  @override
  int get batchSize => 20;

  static String newDeviceId() {
    final random = math.Random.secure();
    final b = [for (var i = 0; i < 16; i++) random.nextInt(256)];
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    final hex = b.map((x) => x.toRadixString(16).padLeft(2, '0')).join();
    return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-${hex.substring(12, 16)}-'
        '${hex.substring(16, 20)}-${hex.substring(20)}';
  }

  static const _languages = {
    'zh', 'zh-TR', 'yue', 'en', 'ja', 'ko', 'fr', 'de', 'es', 'pt', 'ru', 'ar', 'it', 'th', //
    'tr', 'vi', 'ms', 'id', 'fil', 'hi', 'pl', 'cs', 'nl', 'km', 'my', 'fa', 'gu', 'ur', 'te',
    'mr', 'he', 'bn', 'ta', 'uk', 'bo', 'kk', 'mn', 'ug',
  };

  /// Its code for [target], or null when it does not translate into it.
  static String? languageCode(String target) {
    final code = switch (target) {
      'zh-CN' || 'zh-Hans' || 'zh' => 'zh',
      'zh-TW' || 'zh-HK' || 'zh-Hant' => 'zh-TR',
      'iw' => 'he',
      'tl' => 'fil',
      _ => target.split('-').first,
    };
    return _languages.contains(code) ? code : null;
  }

  static const _userAgent =
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36';

  Future<({String id, String token, DateTime? expires})> _signIn() async {
    final reply = await _post(
      client,
      Uri.https(base, '/api/login/anon'),
      {
        'Accept': 'application/json',
        'Content-Type': 'application/json',
        'X-Source': 'pc_plugin',
        'User-Agent': _userAgent,
      },
      jsonEncode({'deviceId': deviceId}),
      const {},
      const Duration(seconds: 20),
    );
    final data = _decode(reply);
    final id = data is Map ? data['userId'] ?? data['user_id'] : null;
    final token = data is Map ? data['token'] : null;
    if (id is! String || id.isEmpty || token is! String || token.isEmpty) throw _unrecognized();
    final maxAge = data is Map ? data['maxAge'] ?? data['max_age'] : null;
    final seconds = maxAge is num ? maxAge.toInt() : 0;
    return (
      id: id,
      token: token,
      expires: seconds > 0 ? DateTime.now().add(Duration(seconds: seconds - 60)) : null
    );
  }

  Future<({String id, String token, DateTime? expires})> _authorize({bool fresh = false}) {
    final auth = _auth;
    if (!fresh &&
        auth != null &&
        (auth.expires == null || DateTime.now().isBefore(auth.expires!))) {
      return Future.value(auth);
    }
    if (fresh) _auth = null;
    return _signingIn ??= _signIn().then((a) => _auth = a).whenComplete(() => _signingIn = null);
  }

  /// The translation in [body]: server-sent events shaped like chat
  /// completions, or one JSON answer. Throws when the text was refused.
  static String parseReply(String body) {
    final trimmed = body.trimLeft();
    if (trimmed.startsWith('{')) {
      final data = _decode(trimmed);
      if (data is Map && data['error'] != null) throw _unrecognized();
      final text = data is Map ? data['translated_text'] ?? data['translation'] : null;
      return text is String ? text : '';
    }
    final out = StringBuffer();
    for (final line in const LineSplitter().convert(body)) {
      if (!line.startsWith('data:')) continue;
      final data = line.substring(5).trim();
      if (data == '[DONE]') break;
      final Object? frame;
      try {
        frame = jsonDecode(data);
      } on FormatException {
        continue;
      }
      if (frame is! Map) continue;
      final choices = frame['choices'];
      final choice = choices is List && choices.isNotEmpty && choices.first is Map
          ? choices.first as Map
          : const <Object?, Object?>{};
      final delta = choice['delta'];
      final content = delta is Map ? delta['content'] : null;
      if (content is String) out.write(content);
      if (choice['finish_reason'] == 'content_filter') {
        throw TranslationException(tr('Tencent Hunyuan refused to translate this text'));
      }
    }
    return out.toString();
  }

  Future<String> _one(String text, String code,
      {String scene = 'web_auto', String source = 'auto'}) async {
    for (var attempt = 0;; attempt++) {
      final auth = await _authorize(fresh: attempt > 0);
      final http.Response response;
      try {
        response = await client
            .post(Uri.https(base, '/api/v1/translate'),
                headers: {
                  'Accept': 'text/event-stream',
                  'Cache-Control': 'no-cache',
                  'Content-Type': 'application/json',
                  'User-Agent': _userAgent,
                  'X-Source': 'pc_plugin',
                  'X-ID': auth.id,
                  'X-Token': auth.token,
                },
                body: jsonEncode({
                  'source_text': text,
                  'source_language': source,
                  'target_language': code,
                  'scene': scene,
                }))
            .timeout(const Duration(seconds: 30));
      } catch (_) {
        throw TranslationException(tr('Translation failed. Check your network or proxy.'));
      }
      final status = response.statusCode;
      // A token it no longer takes, or an empty answer, is what an expired
      // sign-in looks like: sign in again once.
      if ((status == 401 || status == 403) && attempt == 0) continue;
      if (status == 429) throw TranslationException.busy();
      if (status != 200) {
        throw TranslationException(
            tr('Translation service temporarily unavailable ({0})', [status]));
      }
      final translated = parseReply(utf8.decode(response.bodyBytes)).trim();
      if (translated.isNotEmpty) return translated;
      if (attempt > 0) throw _unrecognized();
    }
  }

  static String _codeOrThrow(String target) =>
      languageCode(target) ??
      (throw TranslationException(tr('Tencent Hunyuan does not translate into this language')));

  /// A selected word or phrase translated into [target] the way the
  /// extension's word lookup does: its meaning and, when it is a word, a
  /// short note on it. Not cached.
  Future<({bool isWord, String meaning, String explanation})> explainWord(
      String text, String target) async {
    final answer = await _one(text.trim(), _codeOrThrow(target), scene: 'web_selection_word');
    return parseWord(answer);
  }

  /// The word lookup's answer: a JSON object of `is_word`,
  /// `translated_text` and `context_explanation`, or plain text.
  static ({bool isWord, String meaning, String explanation}) parseWord(String answer) {
    try {
      final data = jsonDecode(answer);
      if (data is Map && data['translated_text'] is String) {
        final explanation = data['context_explanation'];
        return (
          isWord: data['is_word'] == true,
          meaning: (data['translated_text'] as String).trim(),
          explanation: explanation is String ? explanation.trim() : '',
        );
      }
    } on FormatException {
      // Plain text.
    }
    return (isWord: false, meaning: answer.trim(), explanation: '');
  }

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    final code = _codeOrThrow(target);
    final source = from == null ? 'auto' : languageCode(from) ?? 'auto';
    if (lines.length == 1) return [await _one(lines.single, code, source: source)];
    // Lines joined plainly come back as one paragraph; numbered, they keep
    // their places. A reply that still does not fit is asked again in halves.
    final numbered = [for (final (i, line) in lines.indexed) '[${i + 1}] $line'].join('\n');
    final reply = await _one(numbered, code, source: source);
    if (numberedLines(reply, lines.length) case final out?) return out;
    final half = lines.length ~/ 2;
    final parts = await Future.wait([
      translateBatch(lines.sublist(0, half), target, from: from),
      translateBatch(lines.sublist(half), target, from: from),
    ]);
    return [...parts[0], ...parts[1]];
  }

  /// The [count] lines of a reply to lines sent as `[1] text`, `[2] text`,
  /// without their numbers; null when they are not all there, in order.
  static List<String>? numberedLines(String reply, int count) {
    final out = <String>[];
    for (final line in const LineSplitter().convert(reply)) {
      if (line.trim().isEmpty) continue;
      final match = RegExp(r'^\s*\[(\d+)\]\s?(.*)$').firstMatch(line);
      if (match == null || int.parse(match[1]!) != out.length + 1) return null;
      out.add(match[2]!.trim());
    }
    return out.length == count ? out : null;
  }
}

/// Baidu's general translation API, signed with the app ID and key.
class BaiduTranslator extends _LineTranslator {
  BaiduTranslator(super.client, {required this.appId, required this.key, super.cacheSize = 200});
  final String appId;
  final String key;

  @override
  int get batchSize => 50;

  static String languageCode(String target) => switch (target) {
        'zh-CN' => 'zh',
        'zh-TW' => 'cht',
        'ja' => 'jp',
        'ko' => 'kor',
        'fr' => 'fra',
        'es' => 'spa',
        'vi' => 'vie',
        'ar' => 'ara',
        _ => target,
      };

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    if (appId.trim().isEmpty) {
      throw TranslationException(tr('Fill in the Baidu Translate APP ID in Settings first'));
    }
    final query = lines.join('\n');
    final salt = '${DateTime.now().millisecondsSinceEpoch}';
    final sign = md5.convert(utf8.encode('${appId.trim()}$query$salt${key.trim()}')).toString();
    final body = {
      'q': query,
      'from': from == null ? 'auto' : languageCode(from),
      'to': languageCode(target),
      'appid': appId.trim(),
      'salt': salt,
      'sign': sign
    };
    final reply = await _post(
      client,
      Uri.https('fanyi-api.baidu.com', '/api/trans/vip/translate'),
      {'Content-Type': 'application/x-www-form-urlencoded'},
      body.entries.map((e) => '${e.key}=${Uri.encodeQueryComponent(e.value)}').join('&'),
      const {},
      const Duration(seconds: 30),
    );
    final data = _decode(reply);
    if (data is Map && data['error_code'] != null && '${data['error_code']}' != '52000') {
      final code = '${data['error_code']}';
      if (code == '54003' || code == '54005') throw TranslationException.busy();
      throw TranslationException(switch (code) {
        '52003' || '54001' => tr('The Baidu Translate APP ID or key is invalid'),
        '54004' => tr('The Baidu Translate account is out of credit'),
        final code => tr('Translation service temporarily unavailable ({0})', [code]),
      });
    }
    if (data is Map && data['trans_result'] is List) {
      return [
        for (final item in data['trans_result'] as List)
          if (item is Map && item['dst'] is String) item['dst'] as String
      ];
    }
    throw _unrecognized();
  }
}

/// A LibreTranslate server, the person's own or a public one.
class LibreTranslator extends _LineTranslator {
  LibreTranslator(super.client, {required this.server, this.key = '', super.cacheSize = 200});
  final String server;
  final String key;

  @override
  // A server of one's own often runs on a small CPU, where a hundred lines
  // take longer than a request may.
  int get batchSize => 25;

  /// The codes LibreTranslate may know [target] (Google's code) by, the
  /// current one first: servers before 1.6 call Chinese `zh` and `zt`.
  static List<String> languageCodes(String target) => switch (target) {
        'zh-CN' => const ['zh-Hans', 'zh', 'zh-CN'],
        'zh-TW' => const ['zh-Hant', 'zt', 'zh-TW'],
        'iw' => const ['he', 'iw'],
        'jw' => const ['jv', 'jw'],
        'no' => const ['nb', 'no'],
        'tl' => const ['tl', 'fil'],
        'pt' => const ['pt', 'pt-BR'],
        _ => [target, if (target.contains('-')) target.split('-').first],
      };

  static String languageCode(String target) => languageCodes(target).first;

  /// The target languages each server lists at `/languages`, asked once;
  /// a failed ask is tried again after ten minutes.
  static final _languages = <String, Set<String>>{};
  static final _languagesFailed = <String, DateTime>{};

  /// The code this server knows [target] by: the first of [languageCodes]
  /// its `/languages` lists, or the first when the list can't be had. Null
  /// when the server lists languages and this one is not among them.
  Future<String?> codeFor(String target) async {
    final codes = languageCodes(target);
    final known = await _knownLanguages();
    if (known == null) return codes.first;
    for (final code in codes) {
      if (known.contains(code)) return code;
    }
    return null;
  }

  Future<Set<String>?> _knownLanguages() async {
    final base = _base;
    final have = _languages[base];
    if (have != null) return have;
    final failed = _languagesFailed[base];
    if (failed != null && DateTime.now().difference(failed) < const Duration(minutes: 10)) {
      return null;
    }
    try {
      final response =
          await client.get(Uri.parse('$base/languages')).timeout(const Duration(seconds: 15));
      final data = response.statusCode == 200 ? jsonDecode(utf8.decode(response.bodyBytes)) : null;
      final codes = parseLanguages(data);
      if (codes != null && codes.isNotEmpty) return _languages[base] = codes;
    } catch (_) {}
    _languagesFailed[base] = DateTime.now();
    return null;
  }

  /// Every code a `/languages` answer lists, as a language or a target.
  static Set<String>? parseLanguages(Object? data) {
    if (data is! List) return null;
    final out = <String>{};
    for (final item in data) {
      if (item is! Map) continue;
      if (item['code'] is String) out.add(item['code'] as String);
      final targets = item['targets'];
      if (targets is List) out.addAll(targets.whereType<String>());
    }
    return out;
  }

  String get _base => server.trim().replaceAll(RegExp(r'/+$'), '');

  Uri get endpoint {
    final base = _base;
    final uri = Uri.tryParse('$base/translate');
    if (uri == null || !(uri.scheme == 'http' || uri.scheme == 'https') || uri.host.isEmpty) {
      throw TranslationException(tr('Fill in the LibreTranslate server address'));
    }
    return uri;
  }

  @override
  Future<List<String>> translateBatch(List<String> lines, String target, {String? from}) async {
    final uri = endpoint;
    final code = await codeFor(target);
    if (code == null) {
      throw TranslationException(tr('{0} does not support this language', ['LibreTranslate']));
    }
    final source = from == null ? null : await codeFor(from);
    final body = {
      'q': lines,
      'source': source ?? 'auto',
      'target': code,
      'format': 'text',
      if (key.trim().isNotEmpty) 'api_key': key.trim(),
    };
    final reply = await _post(client, uri, {'Content-Type': 'application/json'}, jsonEncode(body),
        const {}, const Duration(seconds: 60));
    final data = _decode(reply);
    if (data is Map) {
      final result = data['translatedText'];
      if (result is String) return [result];
      if (result is List && result.every((e) => e is String)) return result.cast<String>();
    }
    throw _unrecognized();
  }
}

/// MyMemory's public API (api.mymemory.translated.net): no key, a small
/// daily allowance per address (more with an email), at most 500 bytes a
/// request. It is for short texts only; longer ones are refused so that
/// the next service takes them.
class MyMemoryTranslator extends _CachedTranslator {
  MyMemoryTranslator(super.client, {String Function()? email}) : _email = email ?? (() => '');
  final String Function() _email;

  /// The most bytes a request may carry, and a text may have in all.
  static const requestBytes = 500, textBytes = 1500;

  /// Until when the allowance is used up: the next midnight UTC, when it
  /// starts again. Shared by every instance, like the address it counts.
  static DateTime? _coolUntil;
  static bool get coolingDown => _coolUntil != null && DateTime.now().toUtc().isBefore(_coolUntil!);
  static void resetPacing() => _coolUntil = null;

  static String languageCode(String target) => switch (target) {
        'iw' => 'he',
        'jw' => 'jv',
        _ => target,
      };

  /// [text] in requests of at most [requestBytes]: by line, and a line by
  /// sentence. Null when a sentence alone is too long.
  static List<String>? piecesOf(String text) {
    int size(String s) => utf8.encode(s).length;
    final pieces = <String>[];
    for (final line in text.split('\n')) {
      if (size(line) <= requestBytes) {
        pieces.add(line);
        continue;
      }
      var part = '';
      for (final sentence in RegExp(r'[^.!?。！？]+[.!?。！？]*\s*').allMatches(line).map((m) => m[0]!)) {
        if (size(sentence) > requestBytes) return null;
        if (size(part + sentence) > requestBytes) {
          pieces.add(part);
          part = '';
        }
        part += sentence;
      }
      if (part.isNotEmpty) pieces.add(part);
    }
    return pieces;
  }

  @override
  Future<String> translateUncached(String text, String target, {String? from}) async {
    if (coolingDown) throw TranslationException.busy();
    if (utf8.encode(text).length > textBytes) {
      throw TranslationException(tr('This text is too long for {0}', ['MyMemory']));
    }
    final pieces = piecesOf(text);
    if (pieces == null) {
      throw TranslationException(tr('This text is too long for {0}', ['MyMemory']));
    }
    final out = <String>[];
    // Lines that end up in one request stay joined; the rest keep their breaks.
    for (final piece in pieces) {
      out.add(piece.trim().isEmpty ? piece : await _one(piece, target, from));
    }
    return out.join('\n');
  }

  Future<String> _one(String text, String target, String? from) async {
    final email = _email().trim();
    final uri = Uri.https('api.mymemory.translated.net', '/get', {
      'q': text,
      'langpair': '${from == null ? 'autodetect' : languageCode(from)}|${languageCode(target)}',
      if (email.contains('@')) 'de': email
    });
    final http.Response response;
    try {
      response = await client.get(uri).timeout(const Duration(seconds: 20));
    } catch (_) {
      throw TranslationException(tr('Translation failed. Check your network or proxy.'));
    }
    final data =
        response.statusCode == 200 || response.statusCode == 429 || response.statusCode == 403
            ? _decode(utf8.decode(response.bodyBytes))
            : null;
    if (data is! Map) {
      if (response.statusCode == 429) _usedUp();
      throw TranslationException(
          tr('Translation service temporarily unavailable ({0})', [response.statusCode]));
    }
    final status = '${data['responseStatus']}';
    final details = '${data['responseDetails'] ?? ''}';
    if (data['quotaFinished'] == true ||
        status == '429' ||
        details.toUpperCase().contains('USED ALL AVAILABLE FREE TRANSLATIONS')) {
      _usedUp();
    }
    final translated =
        data['responseData'] is Map ? (data['responseData'] as Map)['translatedText'] : null;
    if (status != '200' || translated is! String) {
      throw TranslationException(tr('Translation service temporarily unavailable ({0})', [status]));
    }
    return translated;
  }

  static Never _usedUp() {
    final now = DateTime.now().toUtc();
    _coolUntil = DateTime.utc(now.year, now.month, now.day + 1);
    throw TranslationException.busy();
  }
}

/// A translation style the AI is asked to write in, as KISS Translator
/// offers them.
class AiTone {
  const AiTone(this.id, this._label, this.instruction);
  final String id;
  final String _label;
  final String instruction;
  String get label => tr(_label);

  static const all = [
    AiTone('default', 'As the prompt says', ''),
    AiTone('neutral', 'Neutral tone', 'Use a neutral, plain tone.'),
    AiTone('casual', 'Casual', 'Use a casual, spoken tone, as people talk.'),
    AiTone('formal', 'Formal', 'Use a formal, polite tone.'),
    AiTone('literal', 'Literal',
        'Stay as close to the original wording as the target language allows.'),
    AiTone('idiomatic', 'Idiomatic',
        'Convey the meaning freely with idiomatic expressions rather than the original wording.'),
    AiTone('technical', 'Technical', 'Use precise technical terminology.'),
    AiTone('academic', 'Academic', 'Use an academic, precise register.'),
    AiTone('literary', 'Literary', 'Use a literary, expressive style.'),
    AiTone('humorous', 'Humorous', 'Keep jokes, puns and humour working in the target language.'),
  ];

  static AiTone byId(String id) => all.firstWhere((t) => t.id == id, orElse: () => all.first);
}

/// Any OpenAI-compatible Chat Completions endpoint.
class AiTranslator extends _CachedTranslator {
  AiTranslator(
    super.client, {
    required this.baseUrl,
    required this.model,
    required this.prompt,
    this.key = '',
    this.tone = '',
    this.glossary = '',
    this.temperature = 0.2,
    this.contextLines = 0,
    super.cacheSize = 200,
  });
  final String baseUrl;
  final String key;
  final String model;
  final String prompt;

  /// [AiTone.instruction], added to the system prompt.
  final String tone;

  /// Terms and their translations, one `原文=译文` per line.
  final String glossary;
  final double temperature;

  /// How many lines before each request are sent along as context (for
  /// subtitles, the earlier cues), to be read but not translated.
  final int contextLines;

  /// The last lines sent, the context for the next request.
  List<String> _recent = const [];

  /// Text beyond this is sent in several requests, cut at line ends.
  static const requestLength = 3000;

  static const aiPresets = [
    AiPreset('openai', 'OpenAI', 'https://api.openai.com/v1', 'gpt-4o-mini'),
    AiPreset('deepseek', 'DeepSeek', 'https://api.deepseek.com/v1', 'deepseek-chat'),
    AiPreset('anthropic', 'Anthropic Claude', 'https://api.anthropic.com/v1', 'claude-haiku-5-5'),
    AiPreset('gemini', 'Google Gemini', 'https://generativelanguage.googleapis.com/v1beta/openai',
        'gemini-2.5-flash'),
    AiPreset('qwen', 'Qwen', 'https://dashscope.aliyuncs.com/compatible-mode/v1', 'qwen-plus'),
    AiPreset('zhipu', 'Zhipu GLM', 'https://open.bigmodel.cn/api/paas/v4', 'glm-4-flash'),
    AiPreset(
        'siliconflow', 'SiliconFlow', 'https://api.siliconflow.cn/v1', 'Qwen/Qwen2.5-7B-Instruct'),
    AiPreset('kimi', 'Kimi (Moonshot)', 'https://api.moonshot.cn/v1', 'kimi-latest'),
    AiPreset('doubao', 'Doubao (Volcano Ark)', 'https://ark.cn-beijing.volces.com/api/v3',
        'doubao-seed-1-6-flash-250615'),
    AiPreset('hunyuan', 'Tencent Hunyuan', 'https://api.hunyuan.cloud.tencent.com/v1',
        'hunyuan-turbos-latest'),
    AiPreset('qianfan', 'Baidu Qianfan (ERNIE)', 'https://qianfan.baidubce.com/v2',
        'ernie-4.5-turbo-32k'),
    AiPreset('minimax', 'MiniMax', 'https://api.minimaxi.com/v1', 'MiniMax-M2'),
    AiPreset('stepfun', 'StepFun', 'https://api.stepfun.com/v1', 'step-2-mini'),
    AiPreset('spark', 'iFlytek Spark', 'https://spark-api-open.xf-yun.com/v1', '4.0Ultra'),
    AiPreset('openrouter', 'OpenRouter', 'https://openrouter.ai/api/v1', 'openai/gpt-4o-mini'),
    AiPreset('ollama', 'Ollama (this computer)', 'http://localhost:11434/v1', 'qwen2.5'),
    AiPreset('custom', 'Custom', '', ''),
  ];

  static const promptPresets = [
    PromptPreset(
      'subtitle',
      'Subtitles (line for line)',
      'You are a professional subtitle translator. Translate the user\'s text into {target}. $_lineRule'
          'Keep names and terms consistent throughout, and keep each line short and natural, like a subtitle.',
    ),
    PromptPreset(
      'natural',
      'Natural',
      'You are a translator who writes natural, conversational language. Translate the user\'s text into {target} the way a native speaker would say it, '
          'using idiomatic expressions instead of word-for-word renderings. $_lineRule'
          'Keep names and terms consistent throughout, and keep each line short.',
    ),
    PromptPreset(
      'faithful',
      'Faithful',
      'You are a precise translator. Translate the user\'s text into {target} as literally and faithfully as possible without adding or omitting anything. $_lineRule'
          'Keep proper nouns and technical terms in the original language in parentheses after their translation on first use, and keep them consistent afterwards.',
    ),
  ];

  @override
  Future<String> translateUncached(String text, String target, {String? from}) async {
    final lines = text.split('\n');
    final out = List<String>.of(lines);
    final indexes = [
      for (var i = 0; i < lines.length; i++)
        if (lines[i].trim().isNotEmpty) i
    ];
    var start = 0;
    while (start < indexes.length) {
      var end = start;
      var length = 0;
      while (end < indexes.length &&
          (end == start || length + lines[indexes[end]].length + 1 <= requestLength)) {
        length += lines[indexes[end]].length + 1;
        end++;
      }
      final part = indexes.sublist(start, end);
      final result = await _translatePiece([for (final i in part) lines[i]], target, from: from);
      for (var k = 0; k < part.length; k++) {
        out[part[k]] = result[k];
      }
      start = end;
    }
    return out.join('\n');
  }

  /// [text] in [target], with [before] (the lines that came just before
  /// it, as subtitle sentences do) sent along to read but not translate.
  /// Not cached: the same line can read differently after other lines.
  Future<String> translateInContext(String text, String target, List<String> before,
      {String? from}) async {
    if (text.trim().isEmpty) return text;
    final lines = text.split('\n');
    final out = List<String>.of(lines);
    final indexes = [
      for (var i = 0; i < lines.length; i++)
        if (lines[i].trim().isNotEmpty) i
    ];
    final result = await _translatePiece([for (final i in indexes) lines[i]], target,
        given: before.sublist(before.length > contextLines ? before.length - contextLines : 0),
        from: from);
    for (var k = 0; k < indexes.length; k++) {
      out[indexes[k]] = result[k];
    }
    return out.join('\n');
  }

  Future<List<String>> _translatePiece(List<String> lines, String target,
      {List<String>? given, String? from}) async {
    final input = lines.join('\n');
    final context = given ??
        (contextLines <= 0
            ? const <String>[]
            : _recent.sublist(_recent.length > contextLines ? _recent.length - contextLines : 0));
    if (given == null && contextLines > 0) {
      final recent = [..._recent, ...lines];
      _recent = recent.sublist(recent.length > contextLines ? recent.length - contextLines : 0);
    }
    // Several lines go as numbered segments in JSON, matched back by
    // number, so a model that joins two lines cannot shift the rest; one
    // that does not answer in JSON gets them as lines.
    if (lines.length > 1) {
      final numbered = _segments(await _askSegments(lines, target, context, from), lines.length);
      if (numbered != null) return numbered;
    }
    final first = _split(await _ask(input, lines.length, target, null, context, from));
    if (first.length == lines.length) return first;
    final second = _split(await _ask(
        input, lines.length, target, 'Return exactly ${lines.length} lines.', context, from));
    if (second.length == lines.length) return second;
    throw TranslationException(
        tr('The AI returned a different number of lines, so the subtitles cannot be aligned'));
  }

  /// How Chinese reads well, added to the built-in prompts when the
  /// translation is into Chinese.
  static const chineseStyle =
      'In the Chinese, put a space between Chinese characters and Latin letters or digits; '
      'address the listener as 你, not 您, unless the original is formal; leave out filler words such as um, uh and you know; '
      'and keep well-known English terms, product names and brand names in English. '
      'Read the whole sentence a line belongs to before choosing its words, and write natural Chinese, not English word order.';

  /// Replaces the line rule of a prompt when lines go as JSON segments.
  static const segmentRule =
      'The user sends a JSON object {"segments": [{"id": "1", "text": "..."}]}: each text is one subtitle line. '
      'Translate each with the lines around it in mind, as part of the sentence it belongs to, but keep the segments apart: '
      'do not merge, split, leave out or reorder them. Reply with only a JSON object {"segments": [{"id": "1", "text": "..."}]}, '
      'every id copied exactly and only the texts translated, with no code fence or remark.';

  /// The system prompt with the target, line count, style and the terms
  /// [text] uses filled in.
  String systemPrompt(String target, int count, List<String> context,
      [String text = '', String? from]) {
    final terms = glossaryFor(text);
    final parts = [
      prompt
          .replaceAll('{target}', TranslationLanguage.byCode(target).englishName)
          .replaceAll('{lines}', '$count'),
      if (target.toLowerCase().startsWith('zh') && promptPresets.any((p) => p.text == prompt))
        chineseStyle,
      if (tone.isNotEmpty) tone,
      if (from != null)
        'The text is in ${TranslationLanguage.ofTag(from)?.englishName ?? from}, even where a word looks like another language.',
      if (terms.isNotEmpty)
        'Always translate these terms as given (original = translation):\n${terms.join('\n')}',
      if (context.isNotEmpty)
        'For context only, these lines came just before; do not translate or repeat them:\n${context.join('\n')}',
    ];
    return parts.join('\n\n');
  }

  List<String> get glossaryLines => [
        for (final line in glossary.split(RegExp(r'[\n;；]')))
          if (line.contains(RegExp('[=＝]')) && line.trim().length > 2) line.trim(),
      ];

  /// The [glossaryLines] whose original appears in [text], ignoring case,
  /// so a long glossary costs nothing on lines that use none of it.
  List<String> glossaryFor(String text) {
    final lower = text.toLowerCase();
    return [
      for (final line in glossaryLines)
        if (lower.contains(line.split(RegExp('[=＝]')).first.trim().toLowerCase())) line,
    ];
  }

  static List<String> _split(String reply) => reply.split('\n');

  Future<String> _askSegments(
      List<String> lines, String target, List<String> context, String? from) {
    final input = lines.join('\n');
    final rule = _lineRule.replaceAll('{lines}', '${lines.length}');
    final system = systemPrompt(target, lines.length, context, input, from).replaceAll(rule, '');
    return _chat([
      {'role': 'system', 'content': '$system\n\n$segmentRule'},
      {
        'role': 'user',
        'content': jsonEncode({
          'segments': [
            for (final (i, line) in lines.indexed) {'id': '${i + 1}', 'text': line}
          ],
        }),
      },
    ], temperature, const Duration(seconds: 60));
  }

  /// The [count] translations in [reply], by their ids 1 to [count]; null
  /// when it is no such JSON or one is missing.
  static List<String>? _segments(String reply, int count) {
    final start = reply.indexOf('{');
    final end = reply.lastIndexOf('}');
    if (start < 0 || end <= start) return null;
    final Object? json;
    try {
      json = jsonDecode(reply.substring(start, end + 1));
    } on FormatException {
      return null;
    }
    final segments = json is Map ? json['segments'] : null;
    if (segments is! List) return null;
    final byId = <String, String>{
      for (final s in segments)
        if (s is Map && s['text'] is String)
          '${s['id']}': (s['text'] as String).replaceAll('\n', ' ').trim(),
    };
    final out = [for (var i = 1; i <= count; i++) byId['$i']];
    return out.contains(null) ? null : out.cast<String>();
  }

  Future<String> _ask(String input, int count, String target, String? note, List<String> context,
          String? from) =>
      _chat([
        {'role': 'system', 'content': systemPrompt(target, count, context, input, from)},
        {'role': 'user', 'content': input},
        if (note != null) {'role': 'user', 'content': note},
      ], temperature, const Duration(seconds: 60));

  /// One answer to [user] under [system], such as AI 总结's; not cached.
  Future<String> complete(String system, String user, {double temperature = 0.3}) => _chat([
        {'role': 'system', 'content': system},
        {'role': 'user', 'content': user},
      ], temperature, const Duration(seconds: 120));

  Future<String> _chat(
      List<Map<String, String>> messages, double temperature, Duration timeout) async {
    final uri = aiEndpoint(baseUrl, 'chat/completions');
    if (uri == null) {
      throw TranslationException(tr('The AI endpoint address or model name is wrong'));
    }
    final body = {'model': model, 'temperature': temperature, 'messages': messages};
    // A model on this computer shares its processor or graphics card with
    // the video and answers requests one after another: it gets longer.
    if (_isLocalUrl(baseUrl)) timeout *= 3;
    final reply = await _post(
      client,
      uri,
      {
        'Content-Type': 'application/json',
        if (key.trim().isNotEmpty) 'Authorization': 'Bearer ${key.trim()}',
      },
      jsonEncode(body),
      {
        401: tr('The AI API key is not valid'),
        404: tr('The AI endpoint address or model name is wrong')
      },
      timeout,
    );
    final data = _decode(reply);
    if (data is Map && data['choices'] is List && (data['choices'] as List).isNotEmpty) {
      final choice = (data['choices'] as List).first;
      final message = choice is Map ? choice['message'] : null;
      final content = message is Map ? message['content'] : null;
      if (content is String) return cleanReply(content);
    }
    throw _unrecognized();
  }

  /// [path] under [baseUrl], or null when it is no web address. Plain http
  /// is kept only for servers on this computer or the local network; the
  /// key goes to any other over https.
  static Uri? aiEndpoint(String baseUrl, String path) {
    final base = baseUrl.trim().replaceAll(RegExp(r'/+$'), '');
    final uri = Uri.tryParse('$base/$path');
    if (uri == null || !(uri.scheme == 'http' || uri.scheme == 'https') || uri.host.isEmpty) {
      return null;
    }
    if (uri.scheme == 'http' && !isLocalHost(uri.host)) {
      return uri.replace(scheme: 'https', port: uri.hasPort && uri.port != 80 ? uri.port : 443);
    }
    return uri;
  }

  /// The models [baseUrl] lists at `/models`, for picking one.
  static Future<List<String>> listModels(http.Client client, String baseUrl, String key) async {
    final uri = aiEndpoint(baseUrl, 'models');
    if (uri == null) {
      throw TranslationException(tr('The AI endpoint address or model name is wrong'));
    }
    final http.Response response;
    try {
      response = await client.get(uri, headers: {
        if (key.trim().isNotEmpty) 'Authorization': 'Bearer ${key.trim()}'
      }).timeout(const Duration(seconds: 20));
    } catch (_) {
      throw TranslationException(tr('Translation failed. Check your network or proxy.'));
    }
    if (response.statusCode == 401) throw TranslationException(tr('The AI API key is not valid'));
    if (response.statusCode != 200) {
      throw TranslationException(
          tr('Translation service temporarily unavailable ({0})', [response.statusCode]));
    }
    final data = _decode(utf8.decode(response.bodyBytes));
    final list = data is Map ? data['data'] ?? data['models'] : data;
    if (list is! List) throw _unrecognized();
    final ids = <String>{
      for (final item in list)
        if (item is Map && item['id'] is String)
          item['id'] as String
        else if (item is Map && item['name'] is String)
          (item['name'] as String).replaceFirst('models/', ''),
    }.toList()
      ..sort();
    return ids;
  }

  /// [reply] without a surrounding ``` fence and trailing line breaks.
  static String cleanReply(String reply) {
    var text = reply.replaceAll('\r\n', '\n').trim();
    if (text.startsWith('```') && text.endsWith('```') && text.length >= 6) {
      final firstBreak = text.indexOf('\n');
      if (firstBreak >= 0 && firstBreak < text.length - 3) {
        text = text.substring(firstBreak + 1, text.length - 3);
      } else {
        text = text.substring(3, text.length - 3);
      }
    }
    return text.replaceAll(RegExp(r'\n+$'), '');
  }
}

/// The settings of the translation service that are not secret. API keys are
/// kept apart from these.
class TranslationConfig {
  factory TranslationConfig.fromJson(Object? json) {
    if (json is! Map) return const TranslationConfig();
    String text(String name, String fallback) =>
        json[name] is String ? json[name] as String : fallback;
    final service = TranslationService.values
        .firstWhere((s) => s.name == json['service'], orElse: () => TranslationService.google);
    final aiPreset = text('aiPreset', 'openai');
    final promptPreset = text('promptPreset', 'subtitle');
    final temperature = json['aiTemperature'];
    final context = json['aiContext'];
    return TranslationConfig(
      service: service,
      libreServer: text('libreServer', ''),
      microsoftRegion: text('microsoftRegion', ''),
      deeplxServer: text('deeplxServer', ''),
      baiduAppId: text('baiduAppId', ''),
      aiPreset: AiTranslator.aiPresets.any((p) => p.id == aiPreset) ? aiPreset : 'openai',
      aiBaseUrl: text('aiBaseUrl', ''),
      aiModel: text('aiModel', ''),
      promptPreset:
          promptPreset == 'custom' || AiTranslator.promptPresets.any((p) => p.id == promptPreset)
              ? promptPreset
              : 'subtitle',
      customPrompt: text('customPrompt', ''),
      aiTone: AiTone.byId(text('aiTone', 'default')).id,
      aiGlossary: text('aiGlossary', ''),
      aiTemperature: temperature is num ? temperature.toDouble().clamp(0.0, 1.5) : 0.2,
      aiContext: context is int ? context.clamp(0, 10) : 3,
      speechPreset: SpeechPreset.byId(text('speechPreset', 'groq')).id,
      speechBaseUrl: text('speechBaseUrl', ''),
      speechModel: text('speechModel', ''),
    );
  }

  const TranslationConfig({
    this.service = TranslationService.google,
    this.libreServer = '',
    this.microsoftRegion = '',
    this.deeplxServer = '',
    this.baiduAppId = '',
    this.aiPreset = 'openai',
    this.aiBaseUrl = '',
    this.aiModel = '',
    this.promptPreset = 'subtitle',
    this.customPrompt = '',
    this.aiTone = 'default',
    this.aiGlossary = '',
    this.aiTemperature = 0.2,
    this.aiContext = 3,
    this.speechPreset = 'groq',
    this.speechBaseUrl = '',
    this.speechModel = '',
  });

  final TranslationService service;
  final String libreServer;
  final String microsoftRegion;
  final String deeplxServer;
  final String baiduAppId;
  final String aiPreset;
  final String aiBaseUrl;
  final String aiModel;
  final String promptPreset;
  final String customPrompt;

  /// An [AiTone.id].
  final String aiTone;

  /// One `原文=译文` per line.
  final String aiGlossary;
  final double aiTemperature;

  /// Earlier subtitle lines sent along as context, 0 for none.
  final int aiContext;

  /// 语音识别: a [SpeechPreset.id], and the address and model typed over it.
  final String speechPreset;
  final String speechBaseUrl;
  final String speechModel;

  SpeechPreset get speech => SpeechPreset.byId(speechPreset);

  String get effectiveSpeechBaseUrl =>
      speechBaseUrl.trim().isNotEmpty ? speechBaseUrl.trim() : speech.baseUrl;

  String get effectiveSpeechModel =>
      speechModel.trim().isNotEmpty ? speechModel.trim() : speech.model;

  AiPreset get _aiPreset => AiTranslator.aiPresets
      .firstWhere((p) => p.id == aiPreset, orElse: () => AiTranslator.aiPresets.first);

  String get effectiveAiBaseUrl =>
      aiBaseUrl.trim().isNotEmpty ? aiBaseUrl.trim() : _aiPreset.baseUrl;

  String get effectiveAiModel => aiModel.trim().isNotEmpty ? aiModel.trim() : _aiPreset.model;

  String get effectivePrompt {
    if (promptPreset == 'custom' && customPrompt.trim().isNotEmpty) return customPrompt;
    return AiTranslator.promptPresets
        .firstWhere((p) => p.id == promptPreset, orElse: () => AiTranslator.promptPresets.first)
        .text;
  }

  TranslationConfig copyWith({
    TranslationService? service,
    String? libreServer,
    String? microsoftRegion,
    String? deeplxServer,
    String? baiduAppId,
    String? aiPreset,
    String? aiBaseUrl,
    String? aiModel,
    String? promptPreset,
    String? customPrompt,
    String? aiTone,
    String? aiGlossary,
    double? aiTemperature,
    int? aiContext,
    String? speechPreset,
    String? speechBaseUrl,
    String? speechModel,
  }) =>
      TranslationConfig(
        service: service ?? this.service,
        libreServer: libreServer ?? this.libreServer,
        microsoftRegion: microsoftRegion ?? this.microsoftRegion,
        deeplxServer: deeplxServer ?? this.deeplxServer,
        baiduAppId: baiduAppId ?? this.baiduAppId,
        aiPreset: aiPreset ?? this.aiPreset,
        aiBaseUrl: aiBaseUrl ?? this.aiBaseUrl,
        aiModel: aiModel ?? this.aiModel,
        promptPreset: promptPreset ?? this.promptPreset,
        customPrompt: customPrompt ?? this.customPrompt,
        aiTone: aiTone ?? this.aiTone,
        aiGlossary: aiGlossary ?? this.aiGlossary,
        aiTemperature: aiTemperature ?? this.aiTemperature,
        aiContext: aiContext ?? this.aiContext,
        speechPreset: speechPreset ?? this.speechPreset,
        speechBaseUrl: speechBaseUrl ?? this.speechBaseUrl,
        speechModel: speechModel ?? this.speechModel,
      );

  Map<String, Object?> toJson() => {
        'service': service.name,
        'libreServer': libreServer,
        'microsoftRegion': microsoftRegion,
        'deeplxServer': deeplxServer,
        'baiduAppId': baiduAppId,
        'aiPreset': aiPreset,
        'aiBaseUrl': aiBaseUrl,
        'aiModel': aiModel,
        'promptPreset': promptPreset,
        'customPrompt': customPrompt,
        'aiTone': aiTone,
        'aiGlossary': aiGlossary,
        'aiTemperature': aiTemperature,
        'aiContext': aiContext,
        'speechPreset': speechPreset,
        'speechBaseUrl': speechBaseUrl,
        'speechModel': speechModel,
      };

  List<Object?> get _fields => [
        service, libreServer, microsoftRegion, deeplxServer, baiduAppId, aiPreset, aiBaseUrl,
        aiModel, //
        promptPreset, customPrompt, aiTone, aiGlossary, aiTemperature, aiContext,
      ];

  /// Names the service and every setting that changes its answers, so
  /// cached translations are kept apart.
  String get cacheScope => jsonEncode(service == TranslationService.google
      ? ['google']
      : _fields.map((f) => f is TranslationService ? f.name : f).toList());

  /// Translation settings and the 语音识别 ones, which change no translation.
  List<Object?> get _all => [..._fields, speechPreset, speechBaseUrl, speechModel];

  @override
  bool operator ==(Object other) => other is TranslationConfig && _listEquals(other._all, _all);

  @override
  int get hashCode => Object.hashAll(_all);
}

bool _listEquals(List<Object?> a, List<Object?> b) {
  if (a.length != b.length) return false;
  for (var i = 0; i < a.length; i++) {
    if (a[i] != b[i]) return false;
  }
  return true;
}

/// [first], and [then] when [first] fails: two services, so one refusing
/// (or out of reach) does not leave the text untranslated.
class FallbackTranslator implements Translator {
  const FallbackTranslator(this.first, this.then);
  final Translator first;
  final Translator then;

  @override
  Future<String> translate(String text, String target, {String? from}) async {
    final String result;
    try {
      result = await first.translate(text, target, from: from);
    } on TranslationException catch (e) {
      _tell(first, e);
      if (first is! FallbackTranslator) _note(first, answered: false);
      final answer = await then.translate(text, target, from: from);
      if (then is! FallbackTranslator) _note(then, answered: true);
      return answer;
    }
    if (first is! FallbackTranslator) _note(first, answered: true);
    return result;
  }

  /// The free services that refused their last text, such as Google's
  /// while it says it is busy; another one translates meanwhile. Changes
  /// only when a service starts or stops refusing.
  static final refusing = ValueNotifier<Set<Type>>(const {});

  /// The free service that answered last, by [nameOf].
  static String? lastAnswered;

  /// The name of [service] when it is one of the free ones these chains
  /// are made of, as 翻译服务 lists it.
  static String? nameOf(Translator service) => switch (service) {
        GoogleTranslator() => TranslationService.google.label,
        MicrosoftTranslator() => TranslationService.microsoft.label,
        MyMemoryTranslator() => TranslationService.mymemory.label,
        _ => null,
      };

  /// The free service [service] stands for when chosen under 翻译服务.
  static Type? typeOf(TranslationService service) => switch (service) {
        TranslationService.google => GoogleTranslator,
        TranslationService.mymemory => MyMemoryTranslator,
        _ => null,
      };

  static Type _kind(Translator service) => switch (service) {
        GoogleTranslator() => GoogleTranslator,
        MicrosoftTranslator() => MicrosoftTranslator,
        MyMemoryTranslator() => MyMemoryTranslator,
        _ => service.runtimeType,
      };

  static void _note(Translator service, {required bool answered}) {
    final type = _kind(service);
    if (answered) lastAnswered = nameOf(service) ?? lastAnswered;
    final now = refusing.value;
    if (now.contains(type) != answered) return;
    refusing.value = answered ? ({...now}..remove(type)) : {...now, type};
  }

  /// When each service's refusal was last written down: once a minute is
  /// enough to see in the log why another service took the text.
  static final _told = <Type, DateTime>{};

  static void _tell(Translator service, TranslationException e) {
    final now = DateTime.now();
    final last = _told[service.runtimeType];
    if (last != null && now.difference(last) < const Duration(minutes: 1)) return;
    _told[service.runtimeType] = now;
    logInfo('${service.runtimeType} could not translate, passing on: $e');
  }
}

class _FailingTranslator implements Translator {
  const _FailingTranslator(this.message);
  final String message;

  @override
  Future<String> translate(String text, String target, {String? from}) async {
    if (text.trim().isEmpty) return text;
    throw TranslationException(message);
  }
}

bool _isLocalUrl(String url) {
  final host = Uri.tryParse(url)?.host ?? '';
  return host == 'localhost' || host == '127.0.0.1' || host == '::1' || host == '[::1]';
}

/// The translator [config] asks for, with its secret from [keys] (by
/// [TranslationService.name]). Google's is [fallback], which MyMemory
/// leaves subtitles to (see [TranslationService.subtitlesOnGoogle]).
Translator translatorFor(TranslationConfig config, Map<String, String> keys, http.Client client,
    {required Translator fallback}) {
  final service = config.service;
  final key =
      (service == TranslationService.ai ? aiKeyFor(config, keys) : keys[service.name] ?? '').trim();
  switch (service) {
    case TranslationService.google:
    case TranslationService.mymemory:
      return fallback;
    case TranslationService.deepl:
      if (key.isEmpty) {
        return _FailingTranslator(tr('Fill in the key for {0} in Settings first', [service.label]));
      }
      return DeepLTranslator(client, key: key);
    case TranslationService.microsoft:
      return MicrosoftTranslator(client, key: key, region: config.microsoftRegion);
    case TranslationService.deeplx:
      return DeepLXTranslator(client, server: config.deeplxServer, key: key);
    case TranslationService.hunyuan:
      return HunyuanTranslator(client);
    case TranslationService.baidu:
      if (key.isEmpty) {
        return _FailingTranslator(tr('Fill in the key for {0} in Settings first', [service.label]));
      }
      return BaiduTranslator(client, appId: config.baiduAppId, key: key);
    case TranslationService.libre:
      return LibreTranslator(client, server: config.libreServer, key: key);
    case TranslationService.ai:
      final baseUrl = config.effectiveAiBaseUrl;
      final keyOptional =
          config.aiPreset == 'ollama' || config.aiPreset == 'custom' || _isLocalUrl(baseUrl);
      if (key.isEmpty && !keyOptional) {
        return _FailingTranslator(tr('Fill in the key for {0} in Settings first', [service.label]));
      }
      return AiTranslator(
        client,
        baseUrl: baseUrl,
        key: key,
        model: config.effectiveAiModel,
        prompt: config.effectivePrompt,
        tone: AiTone.byId(config.aiTone).instruction,
        glossary: config.aiGlossary,
        temperature: config.aiTemperature,
        contextLines: config.aiContext,
      );
  }
}

/// The AI service set up under 翻译服务, whichever service translates;
/// null when it still needs its key.
AiTranslator? aiServiceFor(TranslationConfig config, Map<String, String> keys, http.Client client) {
  final key = aiKeyFor(config, keys);
  final baseUrl = config.effectiveAiBaseUrl;
  final keyOptional =
      config.aiPreset == 'ollama' || config.aiPreset == 'custom' || _isLocalUrl(baseUrl);
  if (key.isEmpty && !keyOptional || baseUrl.isEmpty || config.effectiveAiModel.isEmpty) {
    return null;
  }
  return AiTranslator(client,
      baseUrl: baseUrl, key: key, model: config.effectiveAiModel, prompt: config.effectivePrompt);
}

/// A 语音识别 service: how it is asked ([kind]), where and with what model.
/// Each answers with times, which subtitles need.
class SpeechPreset {
  const SpeechPreset(this.id, this.label, this.baseUrl, this.model,
      {this.kind = SpeechKind.whisper, this.sameKeyAs, this.keysAt = ''});
  final String id;
  final String label;
  final String baseUrl;
  final String model;
  final SpeechKind kind;

  /// The AI 接口 preset whose key works here too.
  final String? sameKeyAs;

  /// Where a key is made.
  final String keysAt;

  /// Whether the service picks a model itself when none is named.
  bool get modelOptional => kind == SpeechKind.assemblyai;

  static const all = [
    SpeechPreset('groq', 'Groq (Whisper, free tier)', 'https://api.groq.com/openai/v1',
        'whisper-large-v3-turbo',
        keysAt: 'console.groq.com'),
    SpeechPreset('openai', 'OpenAI (Whisper)', 'https://api.openai.com/v1', 'whisper-1',
        sameKeyAs: 'openai', keysAt: 'platform.openai.com'),
    SpeechPreset('soniox', 'Soniox', 'https://api.soniox.com/v1', 'stt-async-v6',
        kind: SpeechKind.soniox, keysAt: 'console.soniox.com'),
    SpeechPreset('deepgram', 'Deepgram (Nova-3)', 'https://api.deepgram.com/v1', 'nova-3',
        kind: SpeechKind.deepgram, keysAt: 'console.deepgram.com'),
    SpeechPreset('assemblyai', 'AssemblyAI', 'https://api.assemblyai.com/v2', '',
        kind: SpeechKind.assemblyai, keysAt: 'assemblyai.com/dashboard'),
    SpeechPreset('elevenlabs', 'ElevenLabs (Scribe)', 'https://api.elevenlabs.io/v1', 'scribe_v2',
        kind: SpeechKind.elevenlabs, keysAt: 'elevenlabs.io/app/settings/api-keys'),
    SpeechPreset('mistral', 'Mistral (Voxtral)', 'https://api.mistral.ai/v1', 'voxtral-mini-latest',
        kind: SpeechKind.mistral, keysAt: 'console.mistral.ai'),
    SpeechPreset('gemini', 'Google Gemini', 'https://generativelanguage.googleapis.com/v1beta',
        'gemini-flash-latest',
        kind: SpeechKind.gemini, sameKeyAs: 'gemini', keysAt: 'aistudio.google.com/apikey'),
    SpeechPreset('custom', 'Custom (OpenAI-compatible)', '', 'whisper-1'),
  ];

  static SpeechPreset byId(String id) => all.firstWhere((p) => p.id == id, orElse: () => all.first);
}

/// `host:port` of [url], lower case, or empty when it has no host: what an
/// API key is kept for, so that it is only ever sent where it was entered.
String keyHostOf(String url) {
  final uri = Uri.tryParse(url.trim());
  if (uri == null || uri.host.isEmpty) return '';
  return uri.hasPort ? '${uri.host.toLowerCase()}:${uri.port}' : uri.host.toLowerCase();
}

/// The name the AI interface's key is kept under: for the host of its
/// current address; empty while it has none.
String aiKeyName(TranslationConfig config) {
  final host = keyHostOf(config.effectiveAiBaseUrl);
  return host.isEmpty ? '' : '${TranslationService.ai.name}@$host';
}

/// The name 语音识别's own key is kept under, for the host of its address.
String speechKeyName(TranslationConfig config) {
  final host = keyHostOf(config.effectiveSpeechBaseUrl);
  return host.isEmpty ? '' : 'speech@$host';
}

/// The key saved for the AI interface's current host.
String aiKeyFor(TranslationConfig config, Map<String, String> keys) {
  final name = aiKeyName(config);
  return name.isEmpty ? '' : (keys[name] ?? '').trim();
}

/// [keys] with the single AI and 语音识别 keys older versions kept moved to
/// the hosts [config] sends them to now: the host they were saved for.
Map<String, String> migrateKeyHosts(TranslationConfig config, Map<String, String> keys) {
  const ai = 'ai', speech = 'speech';
  if (!keys.containsKey(ai) && !keys.containsKey(speech)) return keys;
  final next = {...keys}
    ..remove(ai)
    ..remove(speech);
  final aiName = aiKeyName(config), speechName = speechKeyName(config);
  if (keys[ai] != null && aiName.isNotEmpty) next.putIfAbsent(aiName, () => keys[ai]!);
  if (keys[speech] != null && speechName.isNotEmpty) {
    next.putIfAbsent(speechName, () => keys[speech]!);
  }
  return next;
}

/// The key 语音识别 uses: its own for its host, else the AI interface's
/// key for that same host.
String speechKeyFor(TranslationConfig config, Map<String, String> keys) {
  final host = keyHostOf(config.effectiveSpeechBaseUrl);
  if (host.isEmpty) return '';
  final own = (keys['speech@$host'] ?? '').trim();
  return own.isNotEmpty ? own : (keys['${TranslationService.ai.name}@$host'] ?? '').trim();
}

/// Whether 语音识别 has what it needs to be asked.
bool speechReady(TranslationConfig config, Map<String, String> keys) {
  final url = config.effectiveSpeechBaseUrl;
  return url.isNotEmpty &&
      (config.effectiveSpeechModel.isNotEmpty || config.speech.modelOptional) &&
      (speechKeyFor(config, keys).isNotEmpty || _isLocalUrl(url));
}

/// How many characters of text to hand [translator] at a time.
int chunkLengthOf(Translator translator) {
  if (translator is CachingTranslator) return chunkLengthOf(translator.inner);
  if (translator is FallbackTranslator) return chunkLengthOf(translator.first);
  // A model writes its answer a word at a time: half as much text starts
  // subtitles twice as soon, and the lines before go along anyway.
  if (translator is AiTranslator) return 1500;
  // A large model, DeepL's web page through DeepLX, or a server on a small
  // CPU answers each request in seconds: smaller pieces start subtitles
  // sooner.
  if (translator is HunyuanTranslator ||
      translator is DeepLXTranslator ||
      translator is LibreTranslator) {
    return 1000;
  }
  if (translator is BaiduTranslator) return 2000;
  if (translator is DeepLTranslator || translator is MicrosoftTranslator) return 5000;
  return GoogleTranslator.chunkLength;
}
