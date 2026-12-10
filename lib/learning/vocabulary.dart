import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import 'package:flutter/foundation.dart';

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';

/// [VocabularyWord.key] of sentence cards, hashed once each.
final _sentenceKeys = Expando<String>('sentence key');

/// A word kept in the vocabulary book, with the line it was heard in and
/// where in which video.
@immutable
class VocabularyWord {
  const VocabularyWord({
    required this.word,
    required this.language,
    required this.added,
    this.reading = '',
    this.meaning = '',
    this.sentence = '',
    this.translation = '',
    this.videoId = '',
    this.videoTitle = '',
    this.at = Duration.zero,
    this.edited,
    this.kind = '',
    this.reviewOff = false,
    this.id = '',
    this.extra = const {},
  });

  /// A whole subtitle line kept as a card: the line is [word] and
  /// [sentence], [meaning] holds the AI explanation's summary.
  factory VocabularyWord.line({
    required String text,
    required String language,
    required DateTime added,
    String translation = '',
    String explanation = '',
    String videoId = '',
    String videoTitle = '',
    Duration at = Duration.zero,
    bool reviewOff = false,
  }) =>
      VocabularyWord(
        word: text,
        language: language,
        added: added,
        meaning: explanation,
        sentence: text,
        translation: translation,
        videoId: videoId,
        videoTitle: videoTitle,
        at: at,
        kind: sentenceKind,
        reviewOff: reviewOff,
      );

  /// [kind] of a sentence card; a word has none.
  static const sentenceKind = 'sentence';

  final String word;
  final String language;
  final String reading;
  final String meaning;
  final String sentence;
  final String translation;
  final String videoId;
  final String videoTitle;
  final Duration at;
  final DateTime added;

  /// When the entry last changed, for merging two devices' books: the
  /// later edit wins. Null for entries written before it was kept.
  final DateTime? edited;

  /// `'sentence'` for a saved line; empty for a word.
  final String kind;

  /// Saved to keep, never asked in review. Only read for sentence cards.
  final bool reviewOff;

  /// The key a sentence card carries in the file, as another device wrote
  /// it; empty for words and for cards made here ([key] forms it).
  final String id;

  bool get isSentence => kind == sentenceKind;

  /// Fields this version does not read, kept as they came so a newer
  /// version's data survives being saved here.
  final Map<String, Object?> extra;

  static const _fields = {
    'word',
    'language',
    'reading',
    'meaning',
    'sentence',
    'translation',
    'video',
    'title',
    'ms',
    'added',
    'edited',
    'kind',
    'reviewOff',
    'key',
  };

  /// This entry changed at [time].
  VocabularyWord editedAt(DateTime time) => VocabularyWord(
        word: word,
        language: language,
        added: added,
        reading: reading,
        meaning: meaning,
        sentence: sentence,
        translation: translation,
        videoId: videoId,
        videoTitle: videoTitle,
        at: at,
        edited: time,
        kind: kind,
        reviewOff: reviewOff,
        id: id,
        extra: extra,
      );

  /// This card with its review switched [off] or on.
  VocabularyWord withReviewOff(bool off) => VocabularyWord(
        word: word,
        language: language,
        added: added,
        reading: reading,
        meaning: meaning,
        sentence: sentence,
        translation: translation,
        videoId: videoId,
        videoTitle: videoTitle,
        at: at,
        edited: edited,
        kind: kind,
        reviewOff: off,
        id: id,
        extra: extra,
      );

  /// What a card is kept and reviewed under: `language:word` for a word,
  /// `language:s:` and a hash of the line for a sentence card.
  String get key => !isSentence
      ? '$language:$word'
      : id.isNotEmpty
          ? id
          : _sentenceKeys[this] ??=
              '$language:s:${sha1.convert(utf8.encode(word.trim())).toString().substring(0, 16)}';

  /// A sentence card's key, hashed once: lists of the book ask for every
  /// card's key on each pass.

  /// The video at the moment the line was spoken, a little before it.
  String get link {
    if (videoId.isEmpty) return '';
    final seconds = at.inSeconds > 1 ? at.inSeconds - 1 : 0;
    return 'https://www.youtube.com/watch?v=$videoId&t=${seconds}s';
  }

  Map<String, Object?> toJson() => {
        ...extra,
        'word': word,
        'language': language,
        if (reading.isNotEmpty) 'reading': reading,
        if (meaning.isNotEmpty) 'meaning': meaning,
        if (sentence.isNotEmpty) 'sentence': sentence,
        if (translation.isNotEmpty) 'translation': translation,
        if (videoId.isNotEmpty) 'video': videoId,
        if (videoTitle.isNotEmpty) 'title': videoTitle,
        'ms': at.inMilliseconds,
        'added': added.toUtc().toIso8601String(),
        if (edited != null) 'edited': edited!.toUtc().toIso8601String(),
        if (kind.isNotEmpty) 'kind': kind,
        if (isSentence) 'key': key,
        if (reviewOff) 'reviewOff': true,
      };

  static VocabularyWord? fromJson(Object? json) {
    if (json is! Map) return null;
    final word = json['word'];
    if (word is! String || word.isEmpty) return null;
    String text(String name) => json[name] is String ? json[name] as String : '';
    return VocabularyWord(
      word: word,
      language: text('language').isEmpty ? 'zh' : text('language'),
      reading: text('reading'),
      meaning: text('meaning'),
      sentence: text('sentence'),
      translation: text('translation'),
      videoId: text('video'),
      videoTitle: text('title'),
      at: Duration(milliseconds: json['ms'] is int ? json['ms'] as int : 0),
      added: DateTime.tryParse(text('added')) ?? DateTime.now(),
      edited: DateTime.tryParse(text('edited')),
      kind: text('kind'),
      reviewOff: json['reviewOff'] == true,
      id: text('kind') == sentenceKind ? text('key') : '',
      extra: {
        for (final MapEntry(:key, :value) in json.entries)
          if (key is String && !_fields.contains(key)) key: value
      },
    );
  }
}

/// The vocabulary book, newest first, kept in `vocabulary.json` in the
/// data folder. One entry per word: adding a word again keeps the newer
/// line and moves it to the top.
class VocabularyBook extends ChangeNotifier {
  VocabularyBook(this.file);

  final File file;
  final List<VocabularyWord> _words = [];

  /// Words taken out, by key, with when: so a sync does not bring them
  /// back from a device that still has them.
  final Map<String, int> _removed = {};

  /// Goes up with every change, so a sync can tell the book changed while
  /// it ran.
  int get revision => _revision;
  int _revision = 0;

  /// [VocabularyWord.key] of every word, so [contains] is one lookup
  /// however big the book grows: subtitles ask it for every word drawn.
  final Set<String> _keys = {};

  /// A copy made once per change, so reading it is free and a caller
  /// holding it is never surprised by a later change.
  List<VocabularyWord> get words => _view ??= List.unmodifiable(_words);
  List<VocabularyWord>? _view;

  /// How many entries are words; saved lines are not counted.
  int get wordCount => words.where((w) => !w.isSentence).length;

  @override
  void notifyListeners() {
    _view = null;
    _revision++;
    super.notifyListeners();
  }

  /// Where the line [key] was heard in is kept, for Anki: a WAV file in
  /// `vocabulary-sounds` beside the book.
  File soundOf(String key) => _beside('vocabulary-sounds', key, 'wav');

  /// The frame of the video the word [key] was seen in, as it stood when
  /// the word was saved: a JPEG in `vocabulary-frames` beside the book.
  File frameOf(String key) => _beside('vocabulary-frames', key, 'jpg');

  File _beside(String folder, String key, String extension) => File(
      '${file.parent.path}${Platform.pathSeparator}$folder${Platform.pathSeparator}${sha1.convert(utf8.encode(key)).toString().substring(0, 16)}.$extension');

  bool contains(String language, String word) => _keys.contains('$language:$word');

  /// Reads the file once; every caller waits for the same read, so none
  /// goes on before the data is in.
  Future<void> load() => _loading ??= _load();
  Future<void>? _loading;

  Future<void> _load() async {
    try {
      if (!await file.exists()) return;
      _read(jsonDecode(await file.readAsString()));
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the vocabulary book: $e');
    }
  }

  void _read(Object? json) {
    _words.clear();
    _keys.clear();
    _removed.clear();
    if (json is! Map) return;
    final list = json['words'];
    if (list is List) {
      for (final word in list.map(VocabularyWord.fromJson).whereType<VocabularyWord>()) {
        if (_keys.add(word.key)) _words.add(word);
      }
    }
    if (json['removed'] case final Map<Object?, Object?> removed) {
      for (final MapEntry(:key, :value) in removed.entries) {
        if (key is String && value is int) _removed[key] = value;
      }
    }
    _view = null;
  }

  Future<void> add(VocabularyWord word) async {
    await load();
    if (!_keys.add(word.key)) _words.removeWhere((w) => w.key == word.key);
    _words.insert(0, word.editedAt(DateTime.now()));
    notifyListeners();
    await _save();
  }

  /// Keeps or stops asking the sentence card [word] in review, in place.
  Future<void> setReviewOff(VocabularyWord word, bool off) async {
    final at = _words.indexWhere((w) => w.key == word.key);
    if (at < 0 || _words[at].reviewOff == off) return;
    _words[at] = _words[at].withReviewOff(off).editedAt(DateTime.now());
    notifyListeners();
    await _save();
  }

  Future<void> remove(VocabularyWord word) async {
    if (_keys.remove(word.key)) _words.removeWhere((w) => w.key == word.key);
    _removed[word.key] = DateTime.now().millisecondsSinceEpoch;
    for (final media in [soundOf(word.key), frameOf(word.key)]) {
      if (await media.exists()) await media.delete().catchError((Object _) => media);
    }
    notifyListeners();
    await _save();
  }

  /// The book as it is kept on disk, for a backup or a sync.
  Map<String, Object?> snapshot() => {
        'version': 2,
        'words': [for (final w in _words) w.toJson()],
        if (_removed.isNotEmpty) 'removed': _removed,
      };

  /// Takes [doc], the book merged with another device's, as the book.
  Future<void> absorb(Object? doc) async {
    await load();
    _read(doc);
    notifyListeners();
    await _save();
  }

  Future<void> _save() async {
    try {
      await writeFileAtomic(file, jsonEncode(snapshot()));
    } catch (e) {
      logError('Could not save the vocabulary book', e);
    }
  }
}

/// [words] as CSV with a header row, for spreadsheets. Starts with a byte
/// order mark, so spreadsheet programs read it as UTF-8.
String vocabularyCsv(List<VocabularyWord> words) {
  String field(String text) {
    final clean = text.replaceAll('\r\n', '\n');
    return RegExp(r'[",\n\r]').hasMatch(clean) || clean != clean.trim()
        ? '"${clean.replaceAll('"', '""')}"'
        : clean;
  }

  final out = StringBuffer('﻿word,reading,meaning,sentence,translation,video,time,link\r\n');
  for (final w in words) {
    out.write([
      w.word,
      w.reading,
      w.meaning,
      w.isSentence ? '' : w.sentence,
      w.translation,
      w.videoTitle,
      clockOf(w.at),
      w.link
    ].map(field).join(','));
    out.write('\r\n');
  }
  return out.toString();
}

/// [words] as a file Anki imports (File › Import): the word on the front;
/// the reading, meaning, the line with the word in bold, its translation
/// and a link back to that moment of the video on the back.
String vocabularyAnki(List<VocabularyWord> words) {
  String html(String text) => const HtmlEscape(HtmlEscapeMode.element)
      .convert(text)
      .replaceAll('\t', ' ')
      .replaceAll(RegExp(r'\r?\n'), '<br>');
  final out =
      StringBuffer('#separator:tab\n#html:true\n#columns:Front\tBack\tTags\n#tags column:3\n');
  for (final w in words) {
    final sentence = html(w.sentence).replaceAll(html(w.word), '<b>${html(w.word)}</b>');
    final back = w.isSentence
        ? [
            if (w.translation.isNotEmpty) '<i>${html(w.translation)}</i>',
            if (w.meaning.isNotEmpty) html(w.meaning),
            if (w.link.isNotEmpty)
              '<a href="${html(w.link)}">${html(w.videoTitle.isEmpty ? w.link : '${w.videoTitle} ${clockOf(w.at)}')}</a>',
          ].join('<br>')
        : [
            if (w.reading.isNotEmpty) html(w.reading),
            if (w.meaning.isNotEmpty) html(w.meaning),
            if (w.sentence.isNotEmpty) '<br>$sentence',
            if (w.translation.isNotEmpty) '<i>${html(w.translation)}</i>',
            if (w.link.isNotEmpty)
              '<a href="${html(w.link)}">${html(w.videoTitle.isEmpty ? w.link : '${w.videoTitle} ${clockOf(w.at)}')}</a>',
          ].join('<br>');
    out.write('${html(w.word)}\t$back\tlumtub lumtub::${w.language}\n');
  }
  return out.toString();
}

String clockOf(Duration d) {
  final s = d.inSeconds;
  final clock = '${(s ~/ 60) % 60}:${(s % 60).toString().padLeft(2, '0')}';
  return s >= 3600 ? '${s ~/ 3600}:${clock.padLeft(5, '0')}' : clock;
}

/// The last [seconds] of the 16-bit WAV file [bytes], as a WAV file;
/// [bytes] unchanged when it is not one it can read.
List<int> wavTail(List<int> bytes, double seconds) {
  final data = bytes is Uint8List ? bytes : Uint8List.fromList(bytes);
  if (data.length < 44 ||
      String.fromCharCodes(data.sublist(0, 4)) != 'RIFF' ||
      String.fromCharCodes(data.sublist(8, 12)) != 'WAVE') {
    return bytes;
  }
  final view = ByteData.sublistView(data);
  int? rate, align, dataAt, dataLength, fmtAt, fmtSize;
  var at = 12;
  while (at + 8 <= data.length) {
    final id = String.fromCharCodes(data.sublist(at, at + 4));
    final size = view.getUint32(at + 4, Endian.little);
    if (id == 'fmt ' && at + 24 <= data.length && at + 8 + size <= data.length) {
      fmtAt = at + 8;
      fmtSize = size;
      rate = view.getUint32(at + 12, Endian.little);
      align = view.getUint16(at + 20, Endian.little);
    } else if (id == 'data') {
      dataAt = at + 8;
      // A file written while it played may say 0 or too much.
      dataLength = size == 0 || dataAt + size > data.length ? data.length - dataAt : size;
      break;
    }
    at += 8 + size + (size.isOdd ? 1 : 0);
  }
  if (rate == null ||
      align == null ||
      align == 0 ||
      dataAt == null ||
      dataLength == null ||
      fmtAt == null ||
      fmtSize == null) {
    return bytes;
  }
  final keep = ((seconds * rate).round() * align).clamp(0, dataLength - dataLength % align);
  final pcm = data.sublist(dataAt + dataLength - keep, dataAt + dataLength);
  final out = BytesBuilder(copy: false)
    ..add(data.sublist(0, 12))
    ..add(_chunk('fmt ', data.sublist(fmtAt, fmtAt + fmtSize)))
    ..add(_chunk('data', pcm));
  final result = out.toBytes();
  ByteData.sublistView(result).setUint32(4, result.length - 8, Endian.little);
  return result;
}

Uint8List _chunk(String id, List<int> body) {
  final head = ByteData(8)..setUint32(4, body.length, Endian.little);
  final bytes = head.buffer.asUint8List()..setAll(0, id.codeUnits);
  return Uint8List.fromList([...bytes, ...body, if (body.length.isOdd) 0]);
}
