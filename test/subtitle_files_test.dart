import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/scripts.dart';
import 'package:lumtub/subtitle_cues.dart';
import 'package:lumtub/subtitle_files.dart';
import 'package:lumtub/translation.dart';
import 'package:lumtub/translation_services.dart';

class _Upper implements Translator {
  final asked = <String>[];
  final targets = <String>[];
  final froms = <String?>[];
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    asked.add(text);
    targets.add(target);
    froms.add(from);
    return text.toUpperCase();
  }
}

/// Answers each line with [answer], with no punctuation at all.
class _Fixed implements Translator {
  _Fixed(this.answer);
  final String answer;
  @override
  Future<String> translate(String text, String target, {String? from}) async =>
      text.split('\n').map((_) => answer).join('\n');
}

/// Moves the second line's words into the first and leaves it empty, as
/// machine translation sometimes does with a sentence over two lines.
class _Emptying implements Translator {
  final asked = <String>[];
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    asked.add(text);
    final lines = text.split('\n');
    if (lines.length < 2) return text.toUpperCase();
    return [lines.take(2).join(' ').toUpperCase(), '', ...lines.skip(2).map((l) => l.toUpperCase())]
        .join('\n');
  }
}

/// Joins every two lines into one, as machine translation does with short
/// caption fragments.
class _Joining implements Translator {
  final asked = <String>[];
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    asked.add(text);
    final lines = text.split('\n');
    return [for (var i = 0; i < lines.length; i += 2) lines.skip(i).take(2).join(' ').toUpperCase()]
        .join('\n');
  }
}

/// Answers that it has too many requests [busy] times, then uppercases.
class _Busy implements Translator {
  _Busy(this.busy);
  int busy;
  int asked = 0;
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    asked++;
    if (busy-- > 0) throw TranslationException.busy();
    return text.toUpperCase();
  }
}

/// Uppercases after a short wait, recording how many requests overlap.
class _Slow implements Translator {
  _Slow(this.running, this.set);
  final int Function() running;
  final void Function(int) set;
  @override
  Future<String> translate(String text, String target, {String? from}) async {
    set(running() + 1);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    set(running() - 1);
    return text.toUpperCase();
  }
}

const _auto = '''WEBVTT
Kind: captions
Language: en

00:00:00.000 --> 00:00:02.000 align:start position:0%
hello<00:00:00.500><c> world</c>

00:00:02.000 --> 00:00:02.010 align:start position:0%
hello world

00:00:02.010 --> 00:00:04.000 align:start position:0%
hello world
how &amp; why
''';

void main() {
  late Directory folder;
  setUp(() async => folder = await Directory.systemTemp.createTemp('lumtub-subs'));
  tearDown(() async {
    if (await folder.exists()) await folder.delete(recursive: true);
  });

  test('reads cues without word timings or repeated lines', () {
    expect(WebVtt.cues(_auto).map((c) => c.text), ['hello world', 'how & why']);
    expect(WebVtt.cues(_auto).last.timing, '00:00:02.010 --> 00:00:04.000 align:start position:0%');
  });

  test('skips cues with no text, as automatic captions have between lines', () {
    const vtt =
        'WEBVTT\n\n00:00:00.000 --> 00:00:01.000\n \n\n00:00:01.000 --> 00:00:02.000\nhello\n\n00:00:02.000 --> 00:00:02.010\n&nbsp;\n';
    expect(WebVtt.cues(vtt).map((c) => c.text), ['hello']);
  });

  test('says which translations the chosen service makes rather than YouTube', () {
    var byService = false;
    final files = SubtitleFiles(http.Client(), folder, _Upper.new, byTranslator: () => byService);
    SubtitleOption of(String url) => SubtitleOption(language: 'zh-Hans', name: 'Chinese', url: url);
    const base = 'https://www.youtube.com/api/timedtext?v=a&lang=it';
    expect(files.translatesItself(of('$base&kind=asr&tlang=zh-Hans')), isTrue);
    expect(files.translatesItself(of('$base&tlang=zh-Hans')), isFalse);
    expect(files.translatesItself(of('file:///tmp/speech.vtt?tlang=zh-Hans')), isTrue);
    expect(files.translatesItself(of(base)), isFalse);
    byService = true;
    expect(files.translatesItself(of('$base&tlang=zh-Hans')), isTrue);
  });

  test('retries a 429 and saves the track to a file', () async {
    var calls = 0;
    // The automatic captions it is matched with aside.
    final client = MockClient((request) async => request.url.queryParameters['kind'] == 'asr'
        ? http.Response('', 404)
        : ++calls < 3
            ? http.Response('', 429)
            : http.Response('WEBVTT\n', 200));
    final files =
        SubtitleFiles(client, folder, _Upper.new, pauses: const [Duration.zero, Duration.zero]);
    final path = await files.pathFor(const SubtitleOption(
        language: 'en', name: 'English', url: 'https://www.youtube.com/api/timedtext?v=a&lang=en'));
    expect(calls, 3);
    expect(await File(path).readAsString(), 'WEBVTT\n');
  });

  test('a channel\'s own captions ahead of the speech are moved to it, translations too', () async {
    if (NativeCore.instance == null) return markTestSkipped('needs LUMTUB_CORE_DLL');
    const said = 'the asian american community has been crying loudly for people to hear and '
        'for the media frankly to publicize in the last few years during covid there was a '
        'massive spike in anti asian hate crimes right we saw that and i want to point out '
        'something i welcome that the victims are not the victims they care about';
    final words = said.split(' ');
    String at(int ms) {
      String two(int n, [int w = 2]) => '$n'.padLeft(w, '0');
      return '${two(ms ~/ 3600000)}:${two(ms ~/ 60000 % 60)}:${two(ms ~/ 1000 % 60)}.'
          '${two(ms % 1000, 3)}';
    }

    // Automatic captions: a word every 400 ms from 10 s, six to a line.
    final speech = StringBuffer('WEBVTT\n\n');
    // The channel's TV captions, 4 s ahead.
    final track = StringBuffer('WEBVTT\n\n');
    for (var n = 0; n * 6 < words.length; n++) {
      final line = words.skip(n * 6).take(6).toList();
      final start = 10000 + 2400 * n;
      speech.write('${at(start)} --> ${at(start + 2400)}\n${line.first}');
      for (var k = 1; k < line.length; k++) {
        speech.write('<${at(start + 400 * k)}><c> ${line[k]}</c>');
      }
      speech.write('\n\n');
      track.write('${at(start - 4000)} --> ${at(start - 1600)}\n'
          '${line.join(' ').toUpperCase()}\n\n');
    }
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      final q = request.url.queryParameters;
      if (q['kind'] == 'asr') return http.Response(speech.toString(), 200);
      return http.Response(
          q.containsKey('tlang') ? track.toString().toLowerCase() : track.toString(), 200);
    });
    final files = SubtitleFiles(client, folder, _Upper.new, pauses: const [Duration.zero]);
    const url = 'https://www.youtube.com/api/timedtext?v=f&lang=en&name=CC1&fmt=vtt';
    for (final option in [
      const SubtitleOption(language: 'en', name: 'CC1', url: url),
      const SubtitleOption(
          language: 'zh-Hans', name: '', url: '$url&tlang=zh-Hans', kind: SubtitleKind.translated),
    ]) {
      final cues = WebVtt.cues(await File(await files.pathFor(option)).readAsString());
      expect(WebVtt.startOf(cues.first.timing), const Duration(seconds: 10), reason: option.url);
      expect(WebVtt.startOf(cues[1].timing), const Duration(milliseconds: 12400));
    }
    final speechAsks = [
      for (final u in asked)
        if (u.queryParameters['kind'] == 'asr') u
    ];
    expect(speechAsks, hasLength(1), reason: 'the translation moves by what the original did');
    expect(speechAsks.single.queryParameters['name'], isNull);
    expect(speechAsks.single.queryParameters['lang'], 'en');
  });

  test('captions on time and automatic captions stay as they are', () async {
    const auto = 'WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nhello\n';
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return http.Response(auto, 200);
    });
    final files = SubtitleFiles(client, folder, _Upper.new, pauses: const [Duration.zero]);
    final path = await files.pathFor(const SubtitleOption(
        language: 'en',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=g&lang=en&kind=asr',
        kind: SubtitleKind.automatic));
    expect(asked, hasLength(1));
    expect(await File(path).readAsString(), contains('00:00:01.000'));
  });

  test('a long sentence translated with no punctuation shows each piece with its own line',
      () async {
    // TV captions: one sentence over five short lines.
    const lines = [
      'THE ASIAN AMERICAN COMMUNITY HAS',
      'BEEN CRYING LOUDLY FOR PEOPLE TO',
      'HEAR AND FOR THE MEDIA FRANKLY',
      'TO PUBLICIZE IN THE LAST FEW',
      'YEARS DURING COVID AND AFTER.',
    ];
    final track = StringBuffer('WEBVTT\n\n');
    for (final (n, line) in lines.indexed) {
      track.write('00:04:${30 + 2 * n}.000 --> 00:04:${32 + 2 * n}.000\n$line\n\n');
    }
    final client = MockClient((request) async => request.url.queryParameters['kind'] == 'asr'
        ? http.Response('', 404)
        : http.Response(track.toString(), 200));
    for (final (target, answer) in [
      ('zh-Hans', '过去几年里亚裔美国人社区一直大声疾呼希望人们听到也希望媒体坦率地公开关注此事在新冠期间和之后都是如此'),
      ('ja', 'アジア系アメリカ人のコミュニティはここ数年人々とメディアに率直に知ってもらうために大きな声を上げてきました'),
      (
        'th',
        'ชุมชนชาวเอเชียอเมริกันได้ร้องเรียนอย่างดังมาหลายปีเพื่อให้ผู้คนได้ยินและให้สื่อเผยแพร่อย่างตรงไปตรงมา'
      ),
    ]) {
      final files = SubtitleFiles(client, Directory('${folder.path}/$target'), () => _Fixed(answer),
          byTranslator: () => true);
      final path = await files.pathFor(SubtitleOption(
          language: target,
          name: '',
          url: 'https://www.youtube.com/api/timedtext?v=h&lang=en&name=CC1&tlang=$target',
          kind: SubtitleKind.translated));
      final cues = WebVtt.cues(await File(path).readAsString());
      // Never one piece from the first line on, ahead of the lines it says.
      expect([
        for (final c in cues) WebVtt.startOf(c.timing).inSeconds
      ], [
        for (var n = 0; n < lines.length; n++) 270 + 2 * n
      ], reason: target);
      expect(cues.map((c) => c.text).join(), answer, reason: target);
    }
  });

  group('broadcast captions that roll up half a sentence a line', () {
    final original = File('crates/lumtub-subtitle/testdata/rollup-captions.vtt').readAsStringSync();
    const url = 'https://www.youtube.com/api/timedtext?v=h&lang=en&name=CC1';
    MockClient serving(String Function(Uri) translated) =>
        MockClient((request) async => request.url.queryParameters['kind'] == 'asr'
            ? http.Response('', 404)
            : request.url.queryParameters.containsKey('tlang')
                ? http.Response.bytes(utf8.encode(translated(request.url)), 200)
                : http.Response(original, 200));
    final lines = WebVtt.cues(WebVtt.asLines(original));

    test('are told from the cues of other tracks', () {
      expect(WebVtt.rolls(original), isTrue);
      expect(WebVtt.dartRolls(original), isTrue);
      expect(WebVtt.dartRolls(_auto), isFalse, reason: 'too short to tell');
      const uploaded =
          'WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nWhat we have seen\nis a soft bigotry\n\n'
          '00:00:03.000 --> 00:00:05.000\nof low expectations\nin our communities.\n\n'
          '00:00:05.000 --> 00:00:07.000\nOne in which everyone\nshould be outraged.\n\n'
          '00:00:07.000 --> 00:00:09.000\nI follow you\non social media.\n';
      expect(WebVtt.dartRolls(uploaded), isFalse);
      if (NativeCore.instance != null) {
        for (final vtt in [original, _auto, uploaded, '']) {
          expect(WebVtt.rolls(vtt), WebVtt.dartRolls(vtt));
        }
      }
    });

    test('show in whole lines, not the half sentences of their cues', () async {
      final files = SubtitleFiles(serving((_) => ''), folder, _Upper.new);
      final path = await files.pathFor(const SubtitleOption(language: 'en', name: '', url: url));
      final shown = WebVtt.cues(await File(path).readAsString());
      expect([for (final c in shown) c.text], contains('DEATH OF JACKY LIANG.'));
      expect([for (final c in shown) c.text],
          contains('WHAT WE REALLY HAVE SEEN IS A SOFT BIGOTRY OF LOW EXPECTATIONS'));
      expect([for (final c in shown) c.timing], [for (final l in lines) l.timing]);
    });

    test('are translated line by line, each translation at its own line', () async {
      final translator = _Upper();
      final files =
          SubtitleFiles(serving((_) => ''), folder, () => translator, byTranslator: () => true);
      final path = await files.pathFor(const SubtitleOption(
          language: 'zh-Hans', name: '', url: '$url&tlang=zh-Hans', kind: SubtitleKind.translated));
      final shown = WebVtt.cues(await File(path).readAsString());
      // Every line asked as itself, so its translation says what it says.
      expect(translator.asked.expand((a) => a.split('\n')), [for (final l in lines) l.text]);
      expect([for (final c in shown) c.timing], [for (final l in lines) l.timing]);
      expect([for (final c in shown) c.text], [for (final l in lines) l.text.toUpperCase()]);
    });

    test('get YouTube\'s translation in their own lines', () async {
      // A translation cut like the cues, its words in another order:
      // joined in whole lines, the pieces of each line go together.
      final cues = WebVtt.dartCues(original);
      final translated = WebVtt.write([
        for (final (n, c) in cues.indexed) (timing: c.timing, text: '译$n'),
      ]);
      final files = SubtitleFiles(serving((_) => translated), folder, _Upper.new);
      final path = await files.pathFor(const SubtitleOption(
          language: 'zh-Hans', name: '', url: '$url&tlang=zh-Hans', kind: SubtitleKind.translated));
      final shown = WebVtt.cues(await File(path).readAsString());
      expect([for (final c in shown) c.timing], [for (final l in lines) l.timing]);
      expect(shown.map((c) => c.text).join().replaceAll(' ', ''),
          [for (var n = 0; n < cues.length; n++) '译$n'].join());
    });
  });

  test('translates the original itself when YouTube refuses the translation', () async {
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return request.url.queryParameters.containsKey('tlang')
          ? http.Response('', 429)
          : http.Response(_auto, 200);
    });
    final translator = _Upper();
    final files = SubtitleFiles(client, folder, () => translator, pauses: const [Duration.zero]);
    final path = await files.pathFor(const SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated));
    expect(asked.last.queryParameters.containsKey('tlang'), isFalse);
    expect(translator.asked, ['hello world how & why']);
    expect(translator.targets, ['zh-CN']);
    expect(translator.froms, ['en'], reason: 'the track says its language; nothing guesses it');
    // Translated as one sentence, shown in the lines the original shows.
    final cues = WebVtt.cues(await File(path).readAsString());
    expect([for (final c in cues) c.text], ['HELLO WORLD', 'HOW & WHY']);
    expect(WebVtt.startOf(cues.last.timing), const Duration(milliseconds: 2010));
  });

  test('translates the original itself when YouTube gives its translation back untranslated',
      () async {
    const english =
        'WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nYet in his infinite wisdom, he can draw\n\n'
        '00:00:03.000 --> 00:00:05.000\ngood even from the wickedness of men.\n';
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return http.Response(english, 200);
    });
    final translator = _Upper();
    final files = SubtitleFiles(client, folder, () => translator, pauses: const [Duration.zero]);
    final path = await files.pathFor(const SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=u&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated));
    expect(asked.last.queryParameters.containsKey('tlang'), isFalse);
    expect(translator.targets, isNotEmpty);
    final cues = WebVtt.cues(await File(path).readAsString());
    expect(cues.first.text, 'YET IN HIS INFINITE WISDOM, HE CAN DRAW');
  });

  test('a translation into a Latin-script language that keeps the original words is done here',
      () async {
    final english = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 6; i++) {
      english.write('00:00:0$i.000 --> 00:00:0${i + 1}.000\n'
          'Yet in his infinite wisdom he can draw good even from the wickedness of men $i\n\n');
    }
    final italian = english.toString().replaceAll(
        'Yet in his infinite wisdom he can draw good even from the wickedness of men',
        'Eppure nella sua infinita sapienza egli sa trarre il bene persino dalla malvagità');
    expect(italian, isNot(english.toString()));
    for (final (answer, translatedHere) in [(english.toString(), true), (italian, false)]) {
      final asked = <Uri>[];
      final client = MockClient((request) async {
        asked.add(request.url);
        return http.Response.bytes(
            utf8.encode(
                request.url.queryParameters.containsKey('tlang') ? answer : english.toString()),
            200);
      });
      final translator = _Upper();
      final files = SubtitleFiles(client, await folder.createTemp(), () => translator,
          pauses: const [Duration.zero]);
      await files.pathFor(SubtitleOption(
          language: 'it',
          name: '',
          url:
              'https://www.youtube.com/api/timedtext?v=${translatedHere ? 'x' : 'y'}&lang=en&tlang=it',
          kind: SubtitleKind.translated));
      expect(translator.targets.isNotEmpty, translatedHere);
    }
    expect(
        WebVtt.sameWords('WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nhello\n', 'WEBVTT\n'), isFalse);
  });

  test('a subtitle labelled in a script it is not written in is told', () {
    const english = 'Yet in his infinite wisdom, he can draw good even from the wickedness of men.';
    expect(mayBeWrittenIn(english, 'zh-Hans'), isFalse);
    expect(mayBeWrittenIn('但以他无穷的智慧，他能从人的邪恶中引出善来。Amen, God, Jesus Christ, Holy Spirit', 'zh-Hans'),
        isTrue);
    expect(mayBeWrittenIn(english, 'fr'), isTrue);
    expect(mayBeWrittenIn('Short', 'ja'), isTrue);
  });

  test('hands translations, and only translations, to the last words', () async {
    final client = MockClient((request) async => http.Response(
        request.url.queryParameters.containsKey('tlang')
            ? 'WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nyoutube\n'
            : _auto,
        200));
    final seen = <String>[];
    final files = SubtitleFiles(client, folder, _Upper.new, pauses: const [Duration.zero],
        wording: (text, target, original) {
      seen.add(target);
      return text.replaceAll('youtube', 'worded');
    });
    final own = await files.pathFor(const SubtitleOption(
        language: 'en', name: '', url: 'https://www.youtube.com/api/timedtext?v=b&lang=en'));
    expect(await File(own).readAsString(), isNot(contains('worded')));
    expect(seen, isEmpty);
    final translated = await files.pathFor(const SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=b&lang=fr&tlang=zh-Hans',
        kind: SubtitleKind.translated));
    expect(await File(translated).readAsString(), contains('worded'));
    expect(seen, ['zh-Hans']);
  });

  test('gives each translated cue its own original for the last words', () async {
    final client = MockClient((request) async => request.url.queryParameters.containsKey('tlang')
        ? http.Response('', 429)
        : http.Response(_auto, 200));
    final seen = <(String, String)>[];
    final translator = _Upper();
    final files = SubtitleFiles(client, folder, () => translator, pauses: const [Duration.zero],
        wording: (text, target, original) {
      seen.add((text, original));
      return text;
    });
    await files.pathFor(const SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=c&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated));
    expect(seen, isNotEmpty);
    for (final (text, original) in seen) {
      expect(text, original.toUpperCase());
    }
  });

  test('asks again in halves when a translation joins lines', () async {
    final vtt = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 5; i++) {
      vtt.write('00:00:0$i.000 --> 00:00:0$i.900\nline $i.\n\n');
    }
    final client = MockClient((request) async => request.url.queryParameters.containsKey('tlang')
        ? http.Response('', 429)
        : http.Response('$vtt', 200));
    final translator = _Joining();
    final files = SubtitleFiles(client, folder, () => translator, pauses: const [Duration.zero]);
    final path = await files.pathFor(const SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated));
    expect(WebVtt.cues(await File(path).readAsString()).map((c) => c.text),
        ['LINE 0.', 'LINE 1.', 'LINE 2.', 'LINE 3.', 'LINE 4.']);
    expect(translator.asked.first, 'line 0.\nline 1.\nline 2.\nline 3.\nline 4.');
  });

  test('translates a long track a few requests at a time, in order', () async {
    final vtt = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 40; i++) {
      vtt.write(
          '00:00:${i.toString().padLeft(2, '0')}.000 --> 00:00:${i.toString().padLeft(2, '0')}.900\n${'word$i ' * 300}\n\n');
    }
    final client = MockClient((request) async => request.url.queryParameters.containsKey('tlang')
        ? http.Response('', 429)
        : http.Response('$vtt', 200));
    var running = 0, most = 0;
    final translator = _Slow(() => running, (n) {
      running = n;
      if (n > most) most = n;
    });
    final updated = <String>[];
    final files = SubtitleFiles(client, folder, () => translator,
        pauses: const [Duration.zero],
        position: () => const Duration(seconds: 20),
        onUpdated: (path) async {
          updated.add(path);
          return true;
        });
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    final path = await files.pathFor(option);
    // First the pieces from where playback is.
    final first = WebVtt.cues(await File(path).readAsString());
    expect(first, isNotEmpty);
    expect(first.length, lessThan(40));
    expect(first.first.text, startsWith('WORD20'));
    expect(await files.wholePathFor(option), path);
    final cues = WebVtt.cues(await File(path).readAsString());
    expect(cues, hasLength(40));
    expect(
        [for (final c in cues) c.text.split(' ').first], [for (var i = 0; i < 40; i++) 'WORD$i']);
    expect(most, 3);
    expect(updated, [path]);
  });

  test('translates only near playback, follows it, and all of it when asked whole', () async {
    String stamp(int minute) =>
        '${(minute ~/ 60).toString().padLeft(2, '0')}:${(minute % 60).toString().padLeft(2, '0')}:00.000';
    final vtt = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 60; i++) {
      vtt.write(
          '${stamp(i)} --> ${stamp(i).replaceFirst(':00.000', ':05.000')}\n${'word$i ' * 300}.\n\n');
    }
    final client = MockClient((request) async => request.url.queryParameters.containsKey('tlang')
        ? http.Response('', 429)
        : http.Response('$vtt', 200));
    final translator = _Upper();
    var position = Duration.zero;
    final updated = <String>[];
    final files = SubtitleFiles(client, folder, () => translator,
        pauses: const [Duration.zero],
        position: () => position,
        poll: const Duration(milliseconds: 10),
        onUpdated: (path) async {
          updated.add(path);
          return true;
        });
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=b&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    final path = await files.pathFor(option);
    Future<List<int>> shown() async => [
          for (final c in WebVtt.cues(await File(path).readAsString()))
            int.parse(c.text.split(' ').first.substring(4))
        ];
    await Future<void>.delayed(const Duration(milliseconds: 100));
    // Five minutes ahead of the start, nothing further.
    expect(await shown(), [0, 1, 2, 3, 4, 5]);
    position = const Duration(minutes: 30);
    await Future<void>.delayed(const Duration(milliseconds: 100));
    expect(await shown(), [0, 1, 2, 3, 4, 5, 30, 31, 32, 33, 34, 35]);
    expect(translator.asked, hasLength(12));
    expect(await files.wholePathFor(option), path);
    expect(await shown(), [for (var i = 0; i < 60; i++) i]);
    expect(updated.last, path);
  });

  test('stops following a track once another video plays', () async {
    String stamp(int minute) =>
        '${(minute ~/ 60).toString().padLeft(2, '0')}:${(minute % 60).toString().padLeft(2, '0')}:00.000';
    final vtt = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 60; i++) {
      vtt.write(
          '${stamp(i)} --> ${stamp(i).replaceFirst(':00.000', ':05.000')}\n${'word$i ' * 300}.\n\n');
    }
    final client = MockClient((request) async => request.url.queryParameters.containsKey('tlang')
        ? http.Response('', 429)
        : http.Response('$vtt', 200));
    final translator = _Upper();
    var position = Duration.zero;
    var playing = 'a';
    final files = SubtitleFiles(client, folder, () => translator,
        pauses: const [Duration.zero],
        position: () => position,
        playing: () => playing,
        poll: const Duration(milliseconds: 10),
        onUpdated: (path) async => true);
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    await files.pathFor(option);
    await Future<void>.delayed(const Duration(milliseconds: 100));
    final asked = translator.asked.length;
    // Another video, at a place this track has not reached.
    playing = 'b';
    position = const Duration(minutes: 30);
    await Future<void>.delayed(const Duration(milliseconds: 100));
    expect(translator.asked, hasLength(asked));
  });

  test('lines an AI model cannot keep apart are asked of the service standing in', () async {
    final vtt = StringBuffer('WEBVTT\n\n');
    for (var i = 0; i < 120; i++) {
      final s = i.toString().padLeft(2, '0');
      vtt.write('00:${(i ~/ 60).toString().padLeft(2, '0')}:${(i % 60).toString().padLeft(2, '0')}'
          '.000 --> 00:${(i ~/ 60).toString().padLeft(2, '0')}:'
          '${(i % 60).toString().padLeft(2, '0')}.900\nline number $s here.\n\n');
    }
    final client = MockClient((request) async {
      if (request.url.host == 'ai.test') {
        // Always one line, however many were sent.
        return http.Response(
            jsonEncode({
              'choices': [
                {
                  'message': {'content': 'x'}
                }
              ]
            }),
            200);
      }
      return http.Response(vtt.toString(), 200);
    });
    final ai = AiTranslator(client,
        baseUrl: 'https://ai.test/v1', key: 'k', model: 'm', prompt: 'p', contextLines: 3);
    final standIn = _Upper();
    final translator = FallbackTranslator(ai, standIn);
    final files = SubtitleFiles(client, folder, () => translator, pauses: const [Duration.zero]);
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    final whole = await File(await files.wholePathFor(option)).readAsString();
    for (final n in ['00', '59', '119']) {
      expect(whole, contains('LINE NUMBER $n HERE.'));
    }
  });

  test('joins caption fragments into sentences for translation', () {
    ({String timing, String text}) cue(String from, String to, String text) =>
        (timing: '00:00:$from --> 00:00:$to align:start', text: text);
    final joined = WebVtt.sentences([
      cue('00.000', '01.500', 'so today we are'),
      cue('01.500', '03.000', 'going to talk about'),
      cue('03.000', '04.000', 'subtitles.'),
      cue('04.100', '05.000', 'Next one'),
      cue('09.000', '10.000', 'after a pause'),
      cue('10.000', '11.000', '我们今天'),
      cue('11.000', '12.000', '来聊字幕。'),
    ]);
    expect([for (final c in joined) c.text],
        ['so today we are going to talk about subtitles.', 'Next one', 'after a pause 我们今天来聊字幕。']);
    expect(joined.first.timing, '00:00:00.000 --> 00:00:04.000');
    expect(joined[1].timing, '00:00:04.100 --> 00:00:05.000 align:start');
  });

  test('a sentence stops growing past what can be read at once', () {
    final cues = [
      for (var i = 0; i < 10; i++)
        (timing: '00:00:0$i.000 --> 00:00:0$i.900', text: 'and then some more words')
    ];
    final joined = WebVtt.sentences(cues);
    expect(joined.length, greaterThan(1));
    expect(
        joined.every(
            (c) => WebVtt.endOf(c.timing) - WebVtt.startOf(c.timing) <= const Duration(seconds: 7)),
        isTrue);
    expect(joined.every((c) => c.text.length <= 90), isTrue);
  });

  test('automatic captions show as sentences, a long one in lines broken at commas', () {
    final vtt = StringBuffer('WEBVTT\n\n');
    const words = [
      'Io conoscevo tutte le parole,',
      'tutte, ma ho pensato così tanto alla',
      'risposta',
      'che lui ha ripetuto la domanda',
      'più lentamente,',
      'molto più lentamente,',
      'come se stesse parlando con una bambina.',
      'Io ho sorriso.'
    ];
    for (final (i, w) in words.indexed) {
      // Each fragment runs on over the next, as YouTube's do.
      vtt.write(
          '00:01:${(17 + i * 2).toString().padLeft(2, '0')}.000 --> 00:01:${(20 + i * 2).toString().padLeft(2, '0')}.000\n$w\n\n');
    }
    final lines = WebVtt.cues(WebVtt.asLines('$vtt'));
    expect([
      for (final l in lines) l.text
    ], [
      'Io conoscevo tutte le parole, tutte, ma ho pensato così tanto alla risposta',
      'che lui ha ripetuto la domanda più lentamente,',
      'molto più lentamente, come se stesse parlando con una bambina.',
      'Io ho sorriso.',
    ]);
    // One line at a time: a line ends where the next begins.
    for (var k = 0; k + 1 < lines.length; k++) {
      expect(WebVtt.endOf(lines[k].timing), WebVtt.startOf(lines[k + 1].timing));
    }
  });

  test('translates automatic captions line by line, each translation at the times of its original',
      () async {
    const asr = '''WEBVTT

00:00:00.000 --> 00:00:04.000
ma Kennedy non ci crede e sospetta

00:00:04.000 --> 00:00:08.000
che stiano sviluppando armi.

00:00:08.000 --> 00:00:10.000
Ok, finita la chicca.
''';
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return http.Response(asr, 200);
    });
    final translator = _Upper();
    final files = SubtitleFiles(client, folder, () => translator);
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=c&lang=it&kind=asr&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    final cues = WebVtt.cues(await File(await files.pathFor(option)).readAsString());
    // YouTube's own translation is not asked for, the sentence goes whole.
    expect(asked.map((u) => u.queryParameters.containsKey('tlang')), [false]);
    expect(translator.asked.single.split('\n'), [
      'ma Kennedy non ci crede e sospetta',
      'che stiano sviluppando armi.',
      'Ok, finita la chicca.'
    ]);
    expect([
      for (final c in cues) (WebVtt.startOf(c.timing).inSeconds, WebVtt.endOf(c.timing).inSeconds)
    ], [
      (0, 4),
      (4, 8),
      (8, 10)
    ]);
    expect([
      for (final c in cues) c.text
    ], [
      'MA KENNEDY NON CI CREDE E SOSPETTA',
      'CHE STIANO SVILUPPANDO ARMI.',
      'OK, FINITA LA CHICCA.'
    ]);
    // Each line of the original has its translation at the same times.
    final original = WebVtt.cues(WebVtt.asLines(asr));
    expect([for (final c in original) c.timing], [for (final c in cues) c.timing]);
  });

  test('a roll-up line scrolling up alone leaves no gap', () {
    const rollUp =
        'WEBVTT\n\n00:01:27.119 --> 00:01:29.421 align:start line:76%\nPUMMELED, IT\nSICKENED ME TO\n\n'
        '00:01:29.421 --> 00:01:29.555 align:start line:76%\nSICKENED ME TO\n \n\n'
        '00:01:29.555 --> 00:01:30.823 align:start line:76%\nSICKENED ME TO\nDISCUSS SOMETHING\n';
    for (final cues in [WebVtt.dartCues(rollUp), WebVtt.cues(rollUp)]) {
      expect([
        for (final c in cues) c.timing
      ], [
        '00:01:27.119 --> 00:01:29.555',
        '00:01:29.555 --> 00:01:30.823 align:start line:76%',
      ]);
    }
  });

  test('cuts a translation like the lines of its original', () {
    expect(WebVtt.splitLike('one two, three four five six', [8, 20]),
        ['one two,', 'three four five six']);
    expect(WebVtt.splitLike('我们今天去公园，然后回家吃饭', [10, 10]), ['我们今天去公园，', '然后回家吃饭']);
    // Where a word likely ends rather than inside one, and piece by piece
    // with its lines even with no punctuation: a sentence shown whole from
    // its first line on runs lines ahead of the speech.
    expect(WebVtt.splitLike('能够提起公诉的执法部门。', [24, 10]), ['能够提起公诉的', '执法部门。']);
    expect(WebVtt.splitLike('我的意思是那种可以逮捕人而不用担心，遭到训斥', [10, 10, 10]),
        ['我的意思是那种', '可以逮捕人而不用担心，', '遭到训斥']);
    expect(WebVtt.splitLike('我的意思是那种可以逮捕人而不用担心遭到训斥的执法部门', [30, 30, 30]),
        ['我的意思是那种可以逮捕人', '而不用担心', '遭到训斥的执法部门']);
    expect(WebVtt.splitLike('昨日の夜、東京でとても大きな地震がありましたが被害はありませんでした', [20, 20, 20]),
        ['昨日の夜、東京でとても', '大きな地震がありましたが', '被害はありませんでした']);
    // Inside a word only where nothing better is near.
    expect(WebVtt.splitLike('一二三四五六七八', [1, 1]), ['一二三四', '五六七八']);
    expect(WebVtt.splitLike('abcdef', [1, 1]), ['abcdef']);
    final long = 'parola ' * 60;
    final parts = WebVtt.splitLike(long, [30, 30, 30, 30]);
    expect(parts.length, 4);
    for (final p in parts) {
      expect(p.length, inInclusiveRange(80, 120));
    }
  });

  test('cuts a long translation in linear time', () {
    // 100 000 letters in 5 000 pieces with nowhere to cut: looking at every
    // place for every piece took seconds.
    final weights = List.filled(5000, 1);
    for (final text in ['我' * 100000, '${'字' * 100000} 尾']) {
      final watch = Stopwatch()..start();
      WebVtt.splitLike(text, weights);
      expect(watch.elapsedMilliseconds, lessThan(1000));
    }
  });

  test('a line left empty by the translation is asked alone', () async {
    const asr =
        'WEBVTT\n\n00:00:00.000 --> 00:00:04.000\nma Kennedy non ci crede e sospetta\n\n00:00:04.000 --> 00:00:08.000\nche stiano sviluppando armi.\n';
    final client = MockClient((request) async => http.Response(asr, 200));
    final translator = _Emptying();
    final files = SubtitleFiles(client, folder, () => translator);
    const option = SubtitleOption(
        language: 'zh-Hans',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=e&lang=it&kind=asr&tlang=zh-Hans',
        kind: SubtitleKind.translated);
    final cues = WebVtt.cues(await File(await files.pathFor(option)).readAsString());
    expect(cues.length, 2);
    expect(cues.every((c) => c.text.trim().isNotEmpty), isTrue);
    expect(translator.asked.last, 'che stiano sviluppando armi.');
  });

  // Automatic captions in many scripts, fragment by fragment as YouTube
  // rolls them on: the original and every translation of it show in the
  // same lines at the same times, none of them empty.
  const samples = {
    'it': [
      'Quella culla vinta con la pipì',
      'è progettata per durare meno',
      'del tempo che servirà a tuo figlio',
      'per imparare a camminare.',
      'Poi basta.'
    ],
    'en': [
      'so today we are going',
      'to talk about subtitles',
      'and how they work, which',
      'is a long story.',
      'Okay.'
    ],
    'zh': ['今天我们', '来聊一聊字幕', '它是怎么工作的，', '这是个很长的故事。', '好。'],
    'ja': ['今日は', '字幕について話します', 'どう動くのか、', 'それは長い話です。', 'はい。'],
    'ko': ['오늘은 자막에', '대해 이야기하겠습니다', '어떻게 작동하는지,', '긴 이야기입니다.', '네.'],
    'th': ['วันนี้เราจะ', 'พูดถึงคำบรรยาย', 'ว่ามันทำงานอย่างไร', 'เป็นเรื่องยาว', 'โอเค'],
    'ar': ['اليوم سنتحدث', 'عن الترجمة', 'وكيف تعمل،', 'إنها قصة طويلة؟', 'حسنا.'],
    'hi': ['आज हम', 'उपशीर्षक के बारे में', 'बात करेंगे,', 'यह लंबी कहानी है।', 'ठीक है।'],
    'ru': [
      'сегодня мы',
      'поговорим о субтитрах',
      'и как они работают,',
      'это долгая история.',
      'Ладно.'
    ],
  };
  String rolling(List<String> fragments) {
    final vtt = StringBuffer('WEBVTT\n\n');
    for (final (i, f) in fragments.indexed) {
      final previous = i == 0 ? '' : '${fragments[i - 1]}\n';
      vtt.write(
          '00:00:${(i * 2).toString().padLeft(2, '0')}.000 --> 00:00:${(i * 2 + 2).toString().padLeft(2, '0')}.000\n$previous<00:00:0$i.100><c>$f</c>\n\n');
    }
    return '$vtt';
  }

  for (final MapEntry(key: lang, value: fragments) in samples.entries) {
    for (final second in ['zh-Hans', 'en', 'ar']) {
      test('automatic $lang captions and their $second translation show in the same lines',
          () async {
        final asr = rolling(fragments);
        final client = MockClient((request) async => http.Response.bytes(utf8.encode(asr), 200,
            headers: {'content-type': 'text/vtt; charset=utf-8'}));
        final files = SubtitleFiles(client, folder, _Upper.new);
        final original = WebVtt.cues(await File(await files.pathFor(SubtitleOption(
                language: lang,
                name: '',
                url: 'https://www.youtube.com/api/timedtext?v=$lang&lang=$lang&kind=asr')))
            .readAsString());
        final translated = WebVtt.cues(await File(await files.pathFor(SubtitleOption(
                language: second,
                name: '',
                url:
                    'https://www.youtube.com/api/timedtext?v=$lang&lang=$lang&kind=asr&tlang=$second',
                kind: SubtitleKind.translated)))
            .readAsString());
        // A first subtitle that is itself a translation goes with the second too.
        final other = WebVtt.cues(await File(await files.pathFor(SubtitleOption(
                language: 'fr',
                name: '',
                url: 'https://www.youtube.com/api/timedtext?v=$lang&lang=$lang&kind=asr&tlang=fr',
                kind: SubtitleKind.translated)))
            .readAsString());
        expect([for (final c in translated) c.timing], [for (final c in original) c.timing]);
        expect([for (final c in other) c.timing], [for (final c in original) c.timing]);
        expect(
            [for (final c in translated) c.text], [for (final c in original) c.text.toUpperCase()]);
        expect(original.every((c) => c.text.trim().isNotEmpty), isTrue);
        // The subtitle list: one row per line, each with its translation,
        // none repeated, also when the first subtitle is YouTube's own track
        // as mpv reads it.
        final originalText = await File(await files.pathFor(SubtitleOption(
                language: lang,
                name: '',
                url: 'https://www.youtube.com/api/timedtext?v=$lang&lang=$lang&kind=asr')))
            .readAsString();
        final translatedText = await File(await files.pathFor(SubtitleOption(
                language: second,
                name: '',
                url:
                    'https://www.youtube.com/api/timedtext?v=$lang&lang=$lang&kind=asr&tlang=$second',
                kind: SubtitleKind.translated)))
            .readAsString();
        for (final main in [parseSubtitleCues(originalText), parseSubtitleCues(asr)]) {
          final rows = pairSubtitleCues(main, parseSubtitleCues(translatedText));
          expect(
              rows.every(
                  (r) => r.cue.text.trim().isNotEmpty && (r.second?.trim().isNotEmpty ?? false)),
              isTrue,
              reason: '$rows');
          expect([for (final r in rows) r.second], [for (final c in translated) c.text],
              reason: '$rows');
        }
        // Every word of the track, in order, each once.
        final joined = original.map((c) => c.text).join(' ').replaceAll(' ', '');
        expect(joined, fragments.join().replaceAll(' ', ''));
      });
    }
  }

  test('Korean fragments join with a space, Chinese and Japanese without', () {
    final ko = WebVtt.cues(WebVtt.asLines(rolling(samples['ko']!)));
    expect(ko.first.text, startsWith('오늘은 자막에 대해'));
    final zh = WebVtt.cues(WebVtt.asLines(rolling(samples['zh']!)));
    expect(zh.first.text, startsWith('今天我们来聊一聊字幕'));
  });

  test('sentence ends of other scripts end a line', () {
    final ar = WebVtt.cues(WebVtt.asLines(rolling(samples['ar']!)));
    expect(ar.last.text, 'حسنا.');
    final hi = WebVtt.cues(WebVtt.asLines(rolling(samples['hi']!)));
    expect(hi.last.text, 'ठीक है।');
  });

  test('the native core lays out automatic captions as the Dart code does', () {
    final tracks = [
      for (final fragments in samples.values) rolling(fragments),
      // A long track with every kind of end, pause and width.
      () {
        const words = [
          'ciao',
          'mondo,',
          'questo è',
          'un test.',
          '今天我们',
          '来聊，',
          '字幕。',
          '오늘은',
          '자막에',
          'वाह।',
          'حسنا،',
          'longer words here and there',
          'ok?'
        ];
        final vtt = StringBuffer('WEBVTT\n\n');
        var at = 0;
        for (var i = 0; i < 600; i++) {
          final length = 300 + (i * 7919) % 2500;
          final gap = i % 17 == 0 ? 1500 : 0;
          String stamp(int ms) =>
              '${(ms ~/ 3600000).toString().padLeft(2, '0')}:${(ms ~/ 60000 % 60).toString().padLeft(2, '0')}:${(ms ~/ 1000 % 60).toString().padLeft(2, '0')}.${(ms % 1000).toString().padLeft(3, '0')}';
          vtt.write(
              '${stamp(at + gap)} --> ${stamp(at + gap + length)}\n${words[(i * 31) % words.length]}\n\n');
          at += gap + length;
        }
        return '$vtt';
      }(),
    ];
    for (final vtt in tracks) {
      expect(WebVtt.captionLines(vtt), WebVtt.dartCaptionLines(vtt));
    }
    final original = rolling(samples['it']!);
    final translated = rolling(['那张', '设计用来', '比你孩子需要的时间', '学会走路短。', '就这样。']);
    expect(WebVtt.asLinesOf(original, translated), WebVtt.dartAsLinesOf(original, translated));
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('YouTube\'s own translation, when the service is busy, shows in the original\'s lines', () {
    final original = rolling(samples['it']!);
    final translated = rolling(['那张', '设计用来', '比你孩子需要的时间', '学会走路短。', '就这样。']);
    final lines = WebVtt.cues(WebVtt.asLinesOf(original, translated));
    final shown = WebVtt.cues(WebVtt.asLines(original));
    expect([for (final c in lines) c.timing], [for (final c in shown) c.timing]);
  });

  test('reads when a cue starts', () {
    expect(WebVtt.startOf('00:01:02.500 --> 00:01:04.000 align:start'),
        const Duration(minutes: 1, seconds: 2, milliseconds: 500));
    expect(WebVtt.startOf('1:00:00.000 --> 1:00:01.000'), const Duration(hours: 1));
    expect(WebVtt.startOf('02.250 --> 03.000'), const Duration(seconds: 2, milliseconds: 250));
  });

  test('a track that cannot be fetched fails and is asked again next time', () async {
    var calls = 0;
    final client = MockClient((request) async {
      if (request.url.queryParameters['kind'] != 'asr') calls++;
      return http.Response('', 403);
    });
    final files = SubtitleFiles(client, folder, _Upper.new);
    const option = SubtitleOption(
        language: 'en', name: '', url: 'https://www.youtube.com/api/timedtext?v=a&lang=en');
    await expectLater(files.pathFor(option), throwsA(anything));
    await expectLater(files.pathFor(option), throwsA(anything));
    expect(calls, 2);
  });

  test('asks the chosen translator instead of YouTube when told to', () async {
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return http.Response(_auto, 200);
    });
    var translator = _Upper();
    final files = SubtitleFiles(client, folder, () => translator, byTranslator: () => true);
    const option = SubtitleOption(
        language: 'ja',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=a&lang=en&tlang=ja',
        kind: SubtitleKind.translated);
    final path = await files.pathFor(option);
    expect(
        asked
            .where((u) => u.queryParameters['kind'] != 'asr')
            .map((u) => u.queryParameters.containsKey('tlang')),
        [false]);
    expect(translator.targets, ['ja']);
    expect(await File(path).readAsString(), contains('HELLO WORLD'));
    await files.pathFor(option);
    expect(translator.asked, hasLength(1));
    // Another translator, chosen in the settings, translates it again.
    translator = _Upper();
    await files.pathFor(option);
    expect(translator.asked, hasLength(1));
  });

  test('asks a busy translation service again after a pause', () async {
    final client = MockClient((request) async => http.Response(_auto, 200));
    final translator = _Busy(2);
    final files = SubtitleFiles(client, folder, () => translator,
        busyPauses: const [Duration.zero, Duration.zero, Duration.zero]);
    const option = SubtitleOption(
        language: 'ja',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=b&lang=en&kind=asr&tlang=ja',
        kind: SubtitleKind.translated);
    expect(await File(await files.pathFor(option)).readAsString(), contains('HELLO WORLD'));
    expect(translator.asked, 3);
  });

  test("falls back to YouTube's translation while the service stays busy", () async {
    final asked = <Uri>[];
    final client = MockClient((request) async {
      asked.add(request.url);
      return http.Response(
          request.url.queryParameters.containsKey('tlang')
              ? _auto.replaceAll('hello', 'konnichiwa')
              : _auto,
          200);
    });
    final translator = _Busy(99);
    final files =
        SubtitleFiles(client, folder, () => translator, busyPauses: const [Duration.zero]);
    const option = SubtitleOption(
        language: 'ja',
        name: '',
        url: 'https://www.youtube.com/api/timedtext?v=c&lang=en&kind=asr&tlang=ja',
        kind: SubtitleKind.translated);
    expect(await File(await files.pathFor(option)).readAsString(), contains('konnichiwa'));
    expect(asked.map((u) => u.queryParameters.containsKey('tlang')), [false, true]);
    expect(translator.asked, 2);
  });
}
