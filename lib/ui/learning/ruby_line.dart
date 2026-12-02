import 'dart:io' show Platform;

import 'package:material_ui/material_ui.dart';

import '../../device.dart';
import '../../learning/word_token.dart';
import '../theme.dart';
import 'learning_style.dart';

/// A line as words, each with its reading (pinyin, kana, or romanization)
/// above it when [pinyin] is on. Tapping a word calls [onWord] with where
/// the word is on screen; on the video, where the controls lie above the
/// line, [hits] keeps where each word is instead.
class ChineseRubyLine extends StatelessWidget {
  const ChineseRubyLine({
    super.key,
    required this.tokens,
    required this.style,
    this.pinyin = true,
    this.onWord,
    this.textScaler,
    this.outline = 0,
    this.alignment = WrapAlignment.start,
    this.hits,
    this.highlight,
    this.hard,
    this.hardColor = const Color(0xFFFFC23D),
    this.known,
    this.learning,
    this.learningColor = const Color(0xFF5EE0A0),
    this.unknown,
    this.unknownColor,
    this.shown,
  });

  final List<WordToken> tokens;
  final TextStyle style;
  final bool pinyin;
  final void Function(WordToken token, Rect? anchor)? onWord;
  final TextScaler? textScaler;
  final double outline;
  final WrapAlignment alignment;
  final RubyHits? hits;

  /// A word drawn marked, such as one in the vocabulary book.
  final bool Function(WordToken token)? highlight;

  /// Words above the learner's level, drawn in [hardColor].
  final bool Function(WordToken token)? hard;
  final Color hardColor;

  /// Words the learner knows: no reading above them.
  final bool Function(WordToken token)? known;

  /// With word states on ([Learning.wordStates]): words being learnt,
  /// drawn in [learningColor].
  final bool Function(WordToken token)? learning;
  final Color learningColor;

  /// Words not known yet, underlined with quiet dots in [unknownColor],
  /// or in the word's own colour without one.
  final bool Function(WordToken token)? unknown;
  final Color? unknownColor;

  /// 只显示难词: the indexes of [tokens] shown; the other words keep their
  /// place, unseen, and can still be tapped. Null shows every word.
  final Set<int>? shown;

  // Hoisted regular expressions avoid recompiling patterns on every caption build.
  static final RegExp _nonWordPieces = RegExp(r'\S+\s*|\s+');
  static final RegExp _newlines = RegExp(r'\s*\n\s*');
  static final RegExp _trailingSpace = RegExp(r'\s$');
  static final RegExp _leadingSpace = RegExp(r'^\s');
  static final Paint _transparentPaint = Paint()..color = const Color(0x00000000);

  @override
  Widget build(BuildContext context) {
    hits?.clear(tokens);
    // A subtitle background goes once behind the whole line, not behind each
    // word as a box of its own.
    final back = this.style.backgroundColor ?? this.style.background?.color;
    final style = back == null
        ? this.style
        : (this.style.background != null
            ? this.style.copyWith(background: _transparentPaint)
            : this.style.copyWith(backgroundColor: const Color(0x00000000)));
    final size = style.fontSize ?? 14.0;
    final alpha = style.color?.a ?? 1.0;

    // Ruby sits compactly above the main line without crowding adjacent lines.
    // Half the word, as before, but never under 9 px unless the word itself is.
    final rubyFontSize = size < 9 ? size : (size * 0.5 < 9 ? 9.0 : size * 0.5);
    final rubyGap = (size * 0.07).clamp(1.0, 3.0);
    final rubyStyle = style.copyWith(
      fontSize: rubyFontSize,
      height: 1.08,
      fontWeight: FontWeight.w500,
      color: (style.color ?? Colors.white).withValues(alpha: 0.92 * alpha),
    );

    // Build shared stroke paints once per line rather than once per token.
    final wordStroke = outline <= 0
        ? null
        : (Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = outline * 2
          ..strokeJoin = StrokeJoin.round
          ..strokeCap = StrokeCap.round
          ..color = const Color(0xFF000000).withValues(alpha: alpha));
    final rubyStroke = outline <= 0
        ? null
        : (Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = outline * 1.15
          ..strokeJoin = StrokeJoin.round
          ..strokeCap = StrokeCap.round
          ..color = const Color(0xFF000000).withValues(alpha: 0.92 * alpha));

    bool hasRuby(int i) =>
        i >= 0 &&
        i < tokens.length &&
        tokens[i].isWord &&
        pinyin &&
        tokens[i].reading != null &&
        !(known?.call(tokens[i]) ?? false);

    bool spaced(int j, {required bool before}) =>
        j >= 0 &&
        j < tokens.length &&
        !tokens[j].isWord &&
        (before ? _trailingSpace : _leadingSpace).hasMatch(tokens[j].text);

    final children = <Widget>[];
    for (final (i, token) in tokens.indexed) {
      if (!token.isWord) {
        // Text between words wraps at its spaces; line breaks fold into spaces.
        for (final piece in _nonWordPieces.allMatches(token.text.replaceAll(_newlines, ' '))) {
          children.add(_outlinedText(piece[0]!, style, wordStroke));
        }
        continue;
      }

      final marked = highlight?.call(token) ?? false;
      final studying = learning?.call(token) ?? false;
      final isHard = !studying && (hard?.call(token) ?? false);
      final isUnknown = !studying && (unknown?.call(token) ?? false);
      final isSelected = (hits?.chosen(i) ?? false) || (hits?.isActive(i) ?? false);

      var wordStyle = studying
          ? style.copyWith(color: learningColor.withValues(alpha: alpha))
          : isHard
              ? style.copyWith(color: hardColor.withValues(alpha: alpha))
              : style;

      if (isUnknown) {
        final dotColor = (unknownColor ?? wordStyle.color ?? Colors.white).withValues(
          alpha: 0.78 * alpha,
        );
        wordStyle = wordStyle.copyWith(
          decoration: TextDecoration.underline,
          decorationStyle: TextDecorationStyle.dotted,
          decorationColor: dotColor,
          decorationThickness: 1.8,
        );
      } else if (marked && !studying) {
        wordStyle = wordStyle.copyWith(
          decoration: TextDecoration.underline,
          decorationColor: (wordStyle.color ?? Colors.white).withValues(alpha: 0.85 * alpha),
          decorationThickness: 1.8,
        );
      }

      final japanese = token.language == 'ja';
      final showRuby = hasRuby(i);

      var wordBody = _outlinedText(token.text, wordStyle, wordStroke);
      if (studying) {
        // Calm green tint with a subtle bottom hairline marks words being learnt
        // without turning the caption into a loud highlighter bar.
        wordBody = DecoratedBox(
          decoration: BoxDecoration(
            color: learningColor.withValues(alpha: 0.14 * alpha),
            borderRadius: BorderRadius.circular((size * 0.18).clamp(3.0, Radii.m)),
            border: Border(
              bottom: BorderSide(
                color: learningColor.withValues(alpha: 0.62 * alpha),
                width: (size * 0.06).clamp(1.2, 2.0),
              ),
            ),
          ),
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: (size * 0.12).clamp(2.0, 4.0)),
            child: wordBody,
          ),
        );
      }

      Widget block = Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (showRuby) ...[
            japanese
                ? _furigana(
                    token.text,
                    wordStyle,
                    token.reading!,
                    rubyStyle,
                    rubyStroke,
                    left: !hasRuby(i - 1),
                    right: !hasRuby(i + 1),
                  )
                : _outlinedText(token.reading!, rubyStyle, rubyStroke),
            SizedBox(height: rubyGap),
          ],
          wordBody,
        ],
      );

      if (shown != null && !shown!.contains(i)) {
        block = Opacity(opacity: 0, child: block);
      }

      if (isSelected) {
        // High-contrast translucent selection pill shows exactly which word or
        // phrase triggered the word card, independent of skin colours.
        block = DecoratedBox(
          decoration: BoxDecoration(
            color: const Color(0x5C38BDF8),
            borderRadius: BorderRadius.circular((size * 0.2).clamp(4.0, Radii.l)),
            border: Border.all(
              color: const Color(0xE67DD3FC),
              width: (size * 0.055).clamp(1.2, 2.0),
            ),
          ),
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: (size * 0.08).clamp(1.5, 3.0),
              vertical: 0.5,
            ),
            child: block,
          ),
        );
      }

      if (hits != null) {
        final key = GlobalKey();
        hits!._add(key, i);
        block = KeyedSubtree(key: key, child: block);
      }

      if (onWord != null) {
        block = _InteractiveRubyWord(
          token: token,
          radius: (size * 0.18).clamp(3.0, Radii.m),
          onWord: onWord!,
          child: block,
        );
      }

      // Leave room for the stroke outline, except next to spaces that already
      // separate neighbouring words.
      final room = (japanese ? 0.0 : 1.0) + outline / 2;
      children.add(
        Padding(
          padding: EdgeInsetsDirectional.only(
            start: spaced(i - 1, before: true) ? 0 : room,
            end: spaced(i + 1, before: false) ? 0 : room,
          ),
          child: block,
        ),
      );
    }

    final line = Wrap(
      alignment: alignment,
      crossAxisAlignment: WrapCrossAlignment.end,
      runSpacing: (size * 0.14).clamp(2.0, 6.0),
      children: children,
    );

    if (back == null || back.a == 0) return line;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: back,
        borderRadius: BorderRadius.circular((size * 0.24).clamp(Radii.s, Radii.xl)),
        border: Border.all(color: Colors.white.withValues(alpha: 0.10 * alpha)),
      ),
      child: Padding(
        padding: EdgeInsets.symmetric(
          horizontal: (size * 0.36).clamp(Space.s, Space.m),
          vertical: (size * 0.14).clamp(Space.xxs, Space.xs + Space.xxs),
        ),
        child: line,
      ),
    );
  }

  /// [reading] over [word], as wide as the word and, on a side with no
  /// reading next to it, up to half a letter more; shrunk when longer.
  Widget _furigana(
    String word,
    TextStyle wordStyle,
    String reading,
    TextStyle style,
    Paint? stroke, {
    required bool left,
    required bool right,
  }) {
    final scaler = textScaler ?? TextScaler.noScaling;
    (double, double) measure(String text, TextStyle s) {
      final painter = TextPainter(
        text: TextSpan(text: text, style: s),
        textDirection: TextDirection.ltr,
        textScaler: scaler,
        maxLines: 1,
      )..layout();
      final size = (painter.width, painter.height);
      painter.dispose();
      return size;
    }

    final (width, _) = measure(word, wordStyle);
    final (needed, height) = measure(reading, style);
    final reach = needed <= width ? 0.0 : (wordStyle.fontSize ?? 14.0) * scaler.scale(1) * 0.5;
    final before = left ? reach : 0.0;
    final after = right ? reach : 0.0;
    return SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned(
            left: -before,
            width: width + before + after,
            top: 0,
            height: height,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: _outlinedText(reading, style, stroke),
            ),
          ),
        ],
      ),
    );
  }

  Widget _outlinedText(String text, TextStyle style, Paint? stroke) {
    final letters = Text(text, style: style, textScaler: textScaler, softWrap: false);
    if (stroke == null) return letters;
    return Stack(
      children: [
        Text(
          text,
          style: style.copyWith(
            foreground: stroke,
            shadows: const <Shadow>[],
            decoration: TextDecoration.none,
          ),
          textScaler: textScaler,
          softWrap: false,
        ),
        letters,
      ],
    );
  }
}

/// Gives tappable list words subtle desktop hover feedback without rebuilding
/// the surrounding subtitle line.
class _InteractiveRubyWord extends StatefulWidget {
  const _InteractiveRubyWord({
    required this.token,
    required this.radius,
    required this.onWord,
    required this.child,
  });

  final WordToken token;
  final double radius;
  final void Function(WordToken token, Rect? anchor) onWord;
  final Widget child;

  @override
  State<_InteractiveRubyWord> createState() => _InteractiveRubyWordState();
}

class _InteractiveRubyWordState extends State<_InteractiveRubyWord> {
  bool _hovered = false;

  void _tap() => widget.onWord(widget.token, _rectOf(context));

  @override
  Widget build(BuildContext context) {
    // Over the video, not the skin: a light veil reads on any frame.
    final hoverColor = Colors.white.withValues(alpha: 0.12);
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: Device.tv ? null : (_) => setState(() => _hovered = true),
      onExit: Device.tv ? null : (_) => setState(() => _hovered = false),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        excludeFromSemantics: true,
        onTap: _tap,
        child: Semantics(
          button: true,
          label: widget.token.text,
          onTap: _tap,
          child: AnimatedContainer(
            duration: learningMotion(context, 160),
            decoration: BoxDecoration(
              color: _hovered ? hoverColor : Colors.transparent,
              borderRadius: BorderRadius.circular(widget.radius),
            ),
            child: widget.child,
          ),
        ),
      ),
    );
  }
}

/// Where the widget of [context] is on screen, if laid out.
Rect? _rectOf(BuildContext context) {
  final box = context.findRenderObject();
  if (box is! RenderBox || !box.attached || !box.hasSize) return null;
  return box.localToGlobal(Offset.zero) & box.size;
}

/// Where each word of a [ChineseRubyLine] is, to find the one under a
/// pointer that something above it took, and the words a tap or drag
/// across the line has chosen.
class RubyHits {
  final _words = <(GlobalKey, int)>[];
  var _tokens = const <WordToken>[];

  /// The line the words are from.
  String line = '';

  /// The words chosen, first and last index into the line's tokens, while
  /// a press is drawn across them.
  final selection = ValueNotifier<(int, int)?>(null);

  /// The word or phrase last tapped on [line], so the caption stays visibly
  /// highlighted while the word card is open. Bound to the line string so
  /// moving to another subtitle clears the highlight without mutating a
  /// notifier during build.
  final active = ValueNotifier<(String, int, int)?>(null);

  int? _anchor;

  static bool get _touchScreen => (Platform.isAndroid || Platform.isIOS) && !Device.tv;

  void clear(List<WordToken> tokens) {
    _words.clear();
    _tokens = tokens;
    line = tokens.map((t) => t.text).join();
  }

  void _add(GlobalKey key, int index) => _words.add((key, index));

  int? _indexAt(Offset global) {
    // Prefer an exact glyph hit first; fall back to an inflated touch target
    // and pick the nearest centre so small words stay easy to tap on phones.
    final padX = _touchScreen ? 5.0 : 2.0;
    final padY = _touchScreen ? 8.0 : 2.0;
    int? bestIndex;
    var bestDistance = double.infinity;

    for (final (key, index) in _words) {
      final rect = key.currentContext == null ? null : _rectOf(key.currentContext!);
      if (rect == null) continue;
      if (rect.contains(global)) return index;
      final hit = Rect.fromLTRB(
        rect.left - padX,
        rect.top - padY,
        rect.right + padX,
        rect.bottom + padY,
      );
      if (hit.contains(global)) {
        final distance = (rect.center - global).distanceSquared;
        if (distance < bestDistance) {
          bestDistance = distance;
          bestIndex = index;
        }
      }
    }
    return bestIndex;
  }

  /// Where the words [from] to [to] (token indexes) are on screen, as one
  /// box; null when none of them is laid out.
  Rect? rectOf(int from, int to) {
    Rect? all;
    for (final (key, index) in _words) {
      if (index < from || index > to) continue;
      final rect = key.currentContext == null ? null : _rectOf(key.currentContext!);
      if (rect != null) all = all?.expandToInclude(rect) ?? rect;
    }
    return all;
  }

  /// Where the word tapped or the words last chosen are on screen: a word
  /// card opens beside them.
  Rect? anchor;

  /// Where the word at [global] is, kept as [anchor].
  Rect? anchorAt(Offset global) {
    final index = _indexAt(global);
    return anchor = index == null ? null : rectOf(index, index);
  }

  /// Marks the word at [global] as the active lookup on the current [line].
  void markActiveAt(Offset global) {
    final index = _indexAt(global);
    active.value = index == null ? null : (line, index, index);
  }

  /// Clears any active lookup highlight.
  void clearActive() => active.value = null;

  /// The word at [global], with touch-friendly slop on phones.
  WordToken? wordAt(Offset global) {
    final index = _indexAt(global);
    return index == null ? null : _tokens[index];
  }

  /// Whether the token at [index] is currently being dragged over.
  bool chosen(int index) {
    final range = selection.value;
    return range != null && index >= range.$1 && index <= range.$2;
  }

  /// Whether the token at [index] is the active tapped word or phrase on the
  /// current [line].
  bool isActive(int index) {
    final current = active.value;
    return current != null && current.$1 == line && index >= current.$2 && index <= current.$3;
  }

  /// Follows a press drawn across the line: [from] is where it began,
  /// [to] where the finger is. Lifted, it answers the words chosen as one
  /// token to look up (a single word as it is), keeps them marked as active,
  /// and clears the drag selection.
  WordToken? select(Offset from, Offset to, {required bool done}) {
    if (!done) {
      _anchor ??= _indexAt(from);
      final end = _indexAt(to);
      final start = _anchor;
      if (start != null && end != null) {
        selection.value = start <= end ? (start, end) : (end, start);
      }
      return null;
    }
    final range = selection.value;
    _anchor = null;
    anchor = range == null ? null : rectOf(range.$1, range.$2);
    selection.value = null;
    if (range == null || range.$2 >= _tokens.length) {
      active.value = null;
      return null;
    }
    active.value = (line, range.$1, range.$2);
    return phrase(range.$1, range.$2);
  }

  /// Tokens [first] to [last] of the line as one, with what stands between
  /// them, such as spaces, kept; one word comes back as it is.
  WordToken phrase(int first, int last) {
    if (first == last) return _tokens[first];
    final parts = _tokens.sublist(first, last + 1);
    final text = parts.map((t) => t.text).join().replaceAll(RegExp(r'\s+'), ' ').trim();
    final lower = parts.any((t) => t.lookup != null);
    return WordToken(
      text,
      null,
      isWord: true,
      lookup: lower ? text.toLowerCase() : null,
      language: parts.first.language,
    );
  }
}
