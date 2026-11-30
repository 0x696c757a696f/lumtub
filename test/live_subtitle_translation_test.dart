// Live check of every keyless translation service on automatic captions,
// the way the player translates them. Sends real requests, so it runs only
// with LUMTUB_LIVE_TRANSLATION=1 (the probe workflow sets it).
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:lumtub/models.dart';
import 'package:lumtub/subtitle_files.dart';
import 'package:lumtub/translation.dart';
import 'package:lumtub/translation_cache.dart';
import 'package:lumtub/translation_services.dart';

const _sentences = [
  'allora ragazzi oggi siamo finalmente arrivati a Kabul dopo un viaggio lunghissimo',
  'e devo dire che la città è molto diversa da come me la immaginavo',
  'ci sono tantissime persone per strada e i telegiornali non raccontano mai queste cose',
  'adesso andiamo a cercare un posto dove dormire perché è già quasi sera',
  'qui con il buio non conviene girare troppo quindi ci muoviamo velocemente',
  'il nostro autista si chiama Ahmed ed è una persona davvero gentile',
  'mi ha raccontato che la sua famiglia vive in questo quartiere da tre generazioni',
  'guardate questo mercato è pieno di frutta di spezie e di tappeti colorati',
  'i prezzi sono bassissimi rispetto all Italia ma bisogna sempre contrattare',
  'domani mattina andremo a visitare la moschea blu che si trova a nord della città',
  'grazie a tutti per essere qui con me iscrivetevi al canale e lasciate un like',
  'ci vediamo nel prossimo video ciao a tutti',
];

/// Automatic captions the way YouTube writes them: lines of a few words
/// that roll up, each word with its time.
String _asrVtt({int rounds = 6}) {
  final words = [
    for (var r = 0; r < rounds; r++)
      for (final s in _sentences) ...s.split(' ')
  ];
  String stamp(int ms) {
    final d = Duration(milliseconds: ms);
    String two(int n) => n.toString().padLeft(2, '0');
    return '${two(d.inHours)}:${two(d.inMinutes % 60)}:${two(d.inSeconds % 60)}.'
        '${(ms % 1000).toString().padLeft(3, '0')}';
  }

  final out = StringBuffer('WEBVTT\nKind: captions\nLanguage: it\n\n');
  var previous = '';
  var t = 0;
  for (var i = 0; i < words.length; i += 6) {
    final line = words.sublist(i, (i + 6).clamp(0, words.length));
    final timed = StringBuffer(line.first);
    for (var k = 1; k < line.length; k++) {
      timed.write('<${stamp(t + k * 300)}><c> ${line[k]}</c>');
    }
    out
      ..write('${stamp(t)} --> ${stamp(t + 1990)} align:start position:0%\n')
      ..write(previous.isEmpty ? '' : '$previous\n')
      ..write('$timed\n\n')
      ..write('${stamp(t + 1990)} --> ${stamp(t + 2000)} align:start position:0%\n')
      ..write(previous.isEmpty ? '' : '$previous\n')
      ..write('${line.join(' ')}\n\n');
    previous = line.join(' ');
    t += 2000;
  }
  return out.toString();
}

/// Serves the captions for live.test and sends everything else out.
class _Client extends http.BaseClient {
  _Client(this.vtt);
  final String vtt;
  final _real = http.Client();

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    if (request.url.host == 'live.test') {
      return http.StreamedResponse(Stream.value(vtt.codeUnits), 200);
    }
    return _real.send(request);
  }
}

final _cjk = RegExp(r'[一-鿿]');

void main() {
  final live = Platform.environment['LUMTUB_LIVE_TRANSLATION'] == '1';
  final vtt = _asrVtt();
  final client = _Client(vtt);
  final google = FallbackTranslator(GoogleTranslator(client), MicrosoftTranslator(client));
  final services = <String, Translator Function()>{
    'google': () => google,
    'microsoft': () => MicrosoftTranslator(client),
    'hunyuan': () => HunyuanTranslator(client),
    'mymemory': () => translatorFor(
        const TranslationConfig(service: TranslationService.mymemory), {}, client,
        fallback: google),
    for (final server in (Platform.environment['LUMTUB_LIVE_LIBRE'] ?? '').split(' '))
      if (server.isNotEmpty) 'libre $server': () => LibreTranslator(client, server: server),
    for (final server in (Platform.environment['LUMTUB_LIVE_DEEPLX'] ?? '').split(' '))
      if (server.isNotEmpty) 'deeplx $server': () => DeepLXTranslator(client, server: server),
    if (Platform.environment['LUMTUB_LIVE_OLLAMA_MODEL'] case final model? when model.isNotEmpty)
      'ai ollama $model': () => translatorFor(
          TranslationConfig(service: TranslationService.ai, aiPreset: 'ollama', aiModel: model),
          {},
          client,
          fallback: google),
  };

  test('which topics Tencent Hunyuan refuses', () async {
    final hunyuan = HunyuanTranslator(client);
    for (final text in [
      'Nel 1989 a piazza Tienanmen l esercito ha ucciso centinaia di studenti',
      'Il Dalai Lama vive in esilio in India dal 1959',
      'I talebani hanno preso il potere a Kabul nel 2021',
      'Il Falun Gong è perseguitato in Cina',
      'Gesù Cristo è risorto dai morti',
    ]) {
      try {
        // ignore: avoid_print
        print('LIVE hunyuan topic: ${await hunyuan.translate(text, 'zh-CN')}');
      } on TranslationException catch (e) {
        // ignore: avoid_print
        print('LIVE hunyuan topic refused: $text: $e');
      }
    }
  }, skip: live ? false : 'live requests');

  for (final MapEntry(key: name, value: make) in services.entries) {
    test('$name translates automatic captions quickly and fully', () async {
      final inner = make();
      final cached =
          CachingTranslator(inner, TranslationCache(), name, batch: inner is! AiTranslator);
      // As the app does: Google stands in for a stretch another service fails.
      final translator =
          name == 'google' || name == 'mymemory' ? cached : FallbackTranslator(cached, google);
      final folder = await Directory.systemTemp.createTemp('lumtub-live');
      final files = SubtitleFiles(client, folder, () => translator, byTranslator: () => true);
      const option = SubtitleOption(
          language: 'zh-Hans',
          name: 'Chinese (Simplified)',
          url: 'https://live.test/api/timedtext?v=x&lang=it&kind=asr&tlang=zh-Hans',
          kind: SubtitleKind.translated);
      final watch = Stopwatch()..start();
      final first = await File(await files.pathFor(option)).readAsString();
      final firstSeconds = watch.elapsedMilliseconds / 1000;
      final whole = await File(await files.wholePathFor(option)).readAsString();
      final wholeSeconds = watch.elapsedMilliseconds / 1000;
      final lines = [
        for (final line in whole.split('\n'))
          if (line.trim().isNotEmpty &&
              !line.contains('-->') &&
              !line.startsWith('WEBVTT') &&
              !line.contains(':'))
            line
      ];
      final chinese = lines.where(_cjk.hasMatch).length;
      final untranslated = lines.where((l) => !_cjk.hasMatch(l)).take(5).toList();
      // ignore: avoid_print
      print('LIVE $name: first ${firstSeconds}s (${first.split('-->').length - 1} cues), '
          'whole ${wholeSeconds}s, $chinese of ${lines.length} lines in Chinese; '
          'not: $untranslated');
      // A model on the runner's CPU is slow; only the services are timed.
      if (!name.startsWith('ai ')) expect(firstSeconds, lessThan(20));
      expect(chinese, greaterThanOrEqualTo((lines.length * 0.95).floor()));
    }, skip: live ? false : 'live requests', timeout: const Timeout(Duration(minutes: 20)));
  }
}
