import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'anki_card.dart';
import 'vocabulary.dart';

/// Why words could not go to Anki.
class AnkiException implements Exception {
  const AnkiException(this.notRunning, [this.detail = '']);

  /// Anki is not open, or AnkiConnect is not installed.
  final bool notRunning;
  final String detail;

  @override
  String toString() => notRunning ? 'Anki is not reachable' : detail;
}

/// A video's picture for a card: its bytes, and whether they are WebP.
typedef AnkiPictureFile = ({List<int> bytes, bool webp});

/// The picture of the video [videoId], or null when there is none.
typedef AnkiPicture = Future<AnkiPictureFile?> Function(String videoId);

/// Sends vocabulary words straight into Anki through the AnkiConnect
/// add-on (code 2055492159), which listens on this computer only. Each
/// word becomes a note of the Lumtub note type ([AnkiCard]) in the deck
/// [deck], with the line it was heard in as sound and the frame it was
/// seen in as picture, where the book kept them.
class AnkiConnect {
  AnkiConnect({http.Client? client}) : _client = client ?? http.Client();

  static final _address = Uri.parse('http://127.0.0.1:8765');
  final http.Client _client;

  Future<Object?> _call(String action, [Map<String, Object?> params = const {}]) async {
    final http.Response response;
    try {
      response = await _client
          .post(_address,
              headers: {'Content-Type': 'application/json'},
              body: jsonEncode({'action': action, 'version': 6, 'params': params}))
          .timeout(const Duration(seconds: 30));
    } on SocketException {
      throw const AnkiException(true);
    } on http.ClientException {
      throw const AnkiException(true);
    }
    if (response.statusCode != 200 || response.bodyBytes.length > 4 << 20) {
      throw AnkiException(false, 'AnkiConnect HTTP ${response.statusCode}');
    }
    final answer = jsonDecode(utf8.decode(response.bodyBytes));
    if (answer is! Map) throw const AnkiException(false, 'AnkiConnect answered oddly');
    if (answer['error'] case final String error) throw AnkiException(false, error);
    return answer['result'];
  }

  /// Makes sure Anki has the Lumtub note type with every field, and
  /// brings its style and templates up to date unless someone changed
  /// them (they deleted [AnkiCard.styleMarker]).
  Future<void> _noteType() async {
    final names = await _call('modelNames');
    if (names is! List) throw const AnkiException(false, 'No note types');
    if (!names.contains(AnkiCard.modelName)) {
      await _call('createModel', {
        'modelName': AnkiCard.modelName,
        'inOrderFields': AnkiCard.fields,
        'css': AnkiCard.css,
        'isCloze': false,
        'cardTemplates': [
          {'Name': AnkiCard.cardName, 'Front': AnkiCard.front, 'Back': AnkiCard.back},
        ],
      });
      return;
    }
    final fields = await _call('modelFieldNames', {'modelName': AnkiCard.modelName});
    if (fields is! List) throw const AnkiException(false, 'The Lumtub note type has no fields');
    for (final (i, field) in AnkiCard.fields.indexed) {
      if (!fields.contains(field)) {
        await _call(
            'modelFieldAdd', {'modelName': AnkiCard.modelName, 'fieldName': field, 'index': i});
      }
    }
    final styling = await _call('modelStyling', {'modelName': AnkiCard.modelName});
    final css = styling is Map ? styling['css'] : null;
    if (css is String &&
        css != AnkiCard.css &&
        css.startsWith(AnkiCard.styleMarker.substring(0, 21))) {
      await _call('updateModelStyling', {
        'model': {'name': AnkiCard.modelName, 'css': AnkiCard.css},
      });
      final templates = await _call('modelTemplates', {'modelName': AnkiCard.modelName});
      if (templates is Map && templates.length == 1) {
        await _call('updateModelTemplates', {
          'model': {
            'name': AnkiCard.modelName,
            'templates': {
              templates.keys.first: {'Front': AnkiCard.front, 'Back': AnkiCard.back},
            },
          },
        });
      }
    }
  }

  /// Sends [words]; the number added. Words already in the deck are left.
  /// [picture] gives the picture of a video, when there is one.
  Future<int> send(List<VocabularyWord> words, VocabularyBook book,
      {String deck = AnkiCard.deckName, AnkiPicture? picture}) async {
    if (words.isEmpty) return 0;
    await _call('version');
    await _call('createDeck', {'deck': deck});
    await _noteType();
    final notes = <Map<String, Object?>>[
      for (final w in words)
        {
          'deckName': deck,
          'modelName': AnkiCard.modelName,
          'fields': AnkiCard.noteFields(w),
          'tags': AnkiCard.tags(w),
          'options': {'allowDuplicate': false, 'duplicateScope': 'deck'},
        },
    ];
    final can = await _call('canAddNotes', {'notes': notes});
    final fresh = [
      for (final (i, note) in notes.indexed)
        if (can is List && i < can.length && can[i] == true) (words[i], note)
    ];
    if (fresh.isEmpty) return 0;
    // Sounds are read only for the words Anki does not have yet.
    for (final (w, note) in fresh) {
      final sound = book.soundOf(w.key);
      if (!await sound.exists()) continue;
      note['audio'] = [
        {
          'data': base64Encode(await sound.readAsBytes()),
          'filename': AnkiCard.soundName(w),
          'fields': ['Audio']
        },
      ];
    }
    // The frame the word was seen in, else the video's picture, shared by
    // the words of one video.
    final pictures = <String, AnkiPictureFile?>{};
    for (final (w, note) in fresh) {
      final frame = book.frameOf(w.key);
      if (await frame.exists()) {
        note['picture'] = [
          {
            'data': base64Encode(await frame.readAsBytes()),
            'filename': AnkiCard.frameName(w),
            'fields': ['Picture']
          },
        ];
        continue;
      }
      if (picture == null || w.videoId.isEmpty) continue;
      final file = pictures.containsKey(w.videoId)
          ? pictures[w.videoId]
          : pictures[w.videoId] = await picture(w.videoId);
      if (file == null) continue;
      note['picture'] = [
        {
          'data': base64Encode(file.bytes),
          'filename': AnkiCard.pictureName(w.videoId, webp: file.webp),
          'fields': ['Picture']
        },
      ];
    }
    final added = await _call('addNotes', {
      'notes': [for (final (_, note) in fresh) note]
    });
    return added is List ? added.where((id) => id != null).length : 0;
  }

  /// Anki's decks, by name.
  Future<List<String>> decks() async {
    await _call('version');
    final names = await _call('deckNames');
    return names is List ? (names.whereType<String>().toList()..sort()) : const [];
  }

  /// The search that finds the notes of [deck] (and its subdecks) the
  /// learner has studied: every card past new, or with [mature] only those
  /// shown at least three weeks apart (what Anki calls mature).
  static String studiedQuery(String deck, {required bool mature}) {
    return '${deckTerm(deck)} ${mature ? 'prop:ivl>=21' : '-is:new'}';
  }

  /// The search term for [deck]: quotes and Anki's wildcards in its name
  /// are taken as they are.
  static String deckTerm(String deck) =>
      'deck:"${deck.replaceAllMapped(RegExp(r'["*_\\]'), (m) => '\\${m[0]}')}"';

  /// The field names of the notes in [deck], first note's order; the
  /// word is usually the first.
  Future<List<String>> fieldsOf(String deck) async {
    final ids = await _call('findNotes', {'query': deckTerm(deck)});
    if (ids is! List || ids.isEmpty) return const [];
    final notes = await _call('notesInfo', {
      'notes': [ids.first]
    });
    if (notes case [{'fields': final Map<Object?, Object?> fields}, ...]) {
      final named = [
        for (final MapEntry(:key, :value) in fields.entries)
          if (key is String)
            (key, value is Map && value['order'] is int ? value['order'] as int : 0)
      ]..sort((a, b) => a.$2.compareTo(b.$2));
      return [for (final (name, _) in named) name];
    }
    return const [];
  }

  /// The text of [field] (else each note's first field) in the studied
  /// notes of [deck] ([studiedQuery]), at most [limit] notes, read
  /// [_chunk] at a time so no answer grows past what [_call] takes.
  Future<List<String>> studiedFields(String deck,
      {required String field, required bool mature, int limit = 50000}) async {
    await _call('version');
    final ids = await _call('findNotes', {'query': studiedQuery(deck, mature: mature)});
    if (ids is! List) return const [];
    final out = <String>[];
    final wanted = ids.whereType<int>().take(limit).toList();
    for (var at = 0; at < wanted.length; at += _chunk) {
      final notes = await _call('notesInfo',
          {'notes': wanted.sublist(at, at + _chunk > wanted.length ? wanted.length : at + _chunk)});
      if (notes is! List) continue;
      for (final note in notes) {
        if (note case {'fields': final Map<Object?, Object?> fields}) {
          final chosen = fields[field] ??
              fields.values
                  .whereType<Map<Object?, Object?>>()
                  .where((f) => f['order'] == 0)
                  .firstOrNull;
          if (chosen case {'value': final String value}) out.add(value);
        }
      }
    }
    return out;
  }

  static const _chunk = 200;

  void close() => _client.close();
}
