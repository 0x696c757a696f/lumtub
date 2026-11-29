import 'word_token.dart';

/// 只显示难词 (partial and synchronized captions, Mirzaei & Kawahara): of
/// a line, only the words likely to be missed by ear are shown, the rest
/// left as space, so the learner listens and still has help where it
/// is needed.
///
/// Without word timings only what the learner knows of each word counts:
/// a word is shown when its chance of being caught by ear is under
/// [showBelow], or when it is a name or a word no list knows (terms are
/// hard to catch). At most [maxShare] of a line's words are shown, the
/// least known first, so a hard line never turns back into the whole
/// line.
Set<int> wordsToShow(
  List<WordToken> tokens, {
  required double Function(WordToken token) chance,
  required bool Function(WordToken token) term,
  double showBelow = 0.70,
  double maxShare = 0.4,
}) {
  final words = <(int, double)>[];
  for (final (i, t) in tokens.indexed) {
    if (!t.isWord) continue;
    final p = chance(t);
    words.add((i, term(t) ? -1 : p));
  }
  if (words.isEmpty) return const {};
  final wanted = words.where((w) => w.$2 < showBelow).toList()
    ..sort((a, b) => a.$2.compareTo(b.$2));
  final room = (words.length * maxShare).floor().clamp(1, words.length);
  return {for (final w in wanted.take(room)) w.$1};
}
