import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import 'explore_filters.dart';
import 'native_core.dart';

/// Searches put into a language as far as the translations known go: their
/// [words], and the phrases still wanted, in English first and then in the
/// language ([translate]).
typedef SearchWords = ({List<String> words, List<String> english, List<String> translate});

typedef _Ask = Pointer<Utf8> Function(Pointer<Uint8> request, int length);

final _words = _bind('lumtub_search_words');
final _wider = _bind('lumtub_search_wider');
final _listedIn = NativeCore.instance?.library
    .lookupFunction<Bool Function(Pointer<Uint8>, Size), bool Function(Pointer<Uint8>, int)>(
        'lumtub_listed_in');

_Ask? _bind(String name) => NativeCore.instance?.library
    .lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size), _Ask>(name);

Object? _answer(_Ask? ask, Map<String, Object?> request) {
  final core = NativeCore.instance;
  if (core == null || ask == null) return null;
  return jsonDecode(core.take(core.withText(jsonEncode(request), ask)) ?? 'null');
}

List<String> _texts(Object? list) => [
      if (list is List)
        for (final text in list)
          if (text is String) text
    ];

/// [queries] in [language], or in [traditional] Chinese characters, with the
/// phrases already put into [english] and into the language ([translated]).
/// Which words are translated and how they are cut is the Rust core's
/// (crates/lumtub-discover/src/search_words.rs, docs/specs/explore-language.md);
/// without it the queries stay as they are.
SearchWords searchWordsIn(List<String> queries, ExploreLanguage language,
    {bool traditional = false,
    Map<String, String> english = const {},
    Map<String, String> translated = const {}}) {
  final answer = _answer(_words, {
    'queries': queries,
    'language': language.index,
    'traditional': traditional,
    'english': english,
    'translated': translated,
  });
  if (answer is! Map) return (words: queries, english: const [], translate: const []);
  return (
    words: _texts(answer['words']),
    english: _texts(answer['english']),
    translate: _texts(answer['translate'])
  );
}

/// The wider searches a zone goes on with once [query] runs out, the
/// narrowest first: the words of the sub-category [sub] around the one
/// shown, the zone's ([topic]), and those of its sub-categories ([subs])
/// where a language [picked] may leave the zone's own words with nothing.
/// [filters] are the words of the type and viewpoint filters.
List<String> widerSearches(
        {required String query,
        required String topic,
        required String filters,
        required bool picked,
        String? sub,
        List<String> subs = const []}) =>
    _texts(_answer(_wider, {
      'query': query,
      'topic': topic,
      if (sub != null) 'sub': sub,
      'subs': subs,
      'filters': filters,
      'language': picked,
    }));

/// Whether a video that cannot be asked about, as YouTube refuses, is taken
/// to be in [language] by the [title] and the [channel] its listing shows.
bool listedIn(ExploreLanguage language, {required String title, required String channel}) {
  final core = NativeCore.instance;
  final ask = _listedIn;
  if (core == null || ask == null) return false;
  final request = jsonEncode({'title': title, 'channel': channel, 'language': language.index});
  return core.withText(request, ask);
}
