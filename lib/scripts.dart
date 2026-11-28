/// Writing systems that do not put spaces between words: Chinese,
/// Japanese, Korean (whose words are spaced but whose syllables join
/// without one when a line runs on), Thai, Lao, Khmer, Burmese and
/// Tibetan. Lines of them join without a space and break between
/// letters, not only at spaces.
final unspacedScript = RegExp(r'[฀-໿ༀ-࿿က-႟ក-៿᧠-᧿぀-ヿㇰ-ㇿ㐀-鿿ꩠ-ꩿ가-힯豈-﫿]');

/// A letter outside the Latin alphabet.
final nonLatinLetter = RegExp(r'(?!\p{Script=Latin})\p{L}', unicode: true);

/// Languages written in another script than Latin, by their first tag.
const _otherScripts = {
  'zh', 'yue', 'ja', 'ko', 'ru', 'uk', 'be', 'bg', 'mk', 'el', 'ar', 'fa', 'ur', 'ps', 'he',
  'yi', //
  'hi', 'bn', 'pa', 'gu', 'mr', 'ne', 'ta', 'te', 'kn', 'ml', 'si', 'th', 'lo', 'km', 'my', 'ka', //
  'hy', 'am', 'ti', 'mn', 'kk', 'ky', 'tg', 'bo', 'dv',
};

/// Whether [language] (a tag such as zh-Hans) is written in another script
/// than Latin.
bool inOtherScript(String language) =>
    _otherScripts.contains(language.toLowerCase().split(RegExp('[-_]')).first);

/// Whether [text] may be in [language]: false only when [language] is
/// written in another script than Latin and next to none of the letters of
/// [text] are, as in a subtitle labelled Chinese that holds English.
bool mayBeWrittenIn(String text, String language) {
  if (!inOtherScript(language)) return true;
  final letters = RegExp(r'\p{L}', unicode: true).allMatches(text).length;
  if (letters < 40) return true;
  return nonLatinLetter.allMatches(text).length * 10 >= letters;
}
