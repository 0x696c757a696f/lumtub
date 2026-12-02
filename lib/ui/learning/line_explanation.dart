import 'dart:async';
import 'dart:io';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../appearance_settings.dart' show languageStyle;
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../learning/learning.dart' show Learning;
import '../../learning/sentence_explainer.dart';
import '../../learning/vocabulary.dart';
import '../app_icons.dart';
import '../common.dart';
import '../haptics.dart';
import '../theme.dart';
import '../video_notes.dart' show showNoteEditor;
import 'anki_send.dart';
import 'learning_page.dart' show showLearningLocked;
import 'learning_style.dart';

/// AI 讲这句: a subtitle line taken apart, read with the lines around it.
/// On desktop and tablets it slides in beside the video from the end edge;
/// on phones it rises as a bottom sheet; on TV it opens centred with large
/// typography and clear D-pad focus. While docked ([ExplanationDock]) the
/// video plays on and tapping another line updates the panel in place.
Future<void> showLineExplanation(
  BuildContext context,
  AppController controller, {
  required String text,
  required Duration at,
  List<String> before = const [],
  List<String> after = const [],
  ({String id, String title})? video,
  VoidCallback? onHear,
}) async {
  final panel = LineExplanationPanel(
    key: ValueKey('$text|$at'),
    controller: controller,
    text: text,
    at: at,
    video: video,
    onHear: onHear,
    explain: ({bool fresh = false}) =>
        controller.explainSentence(text, before: before, after: after, fresh: fresh),
  );
  if (ExplanationDock.showing) {
    ExplanationDock.panel.value = panel;
    return;
  }
  final player = controller.player;
  if (player?.state.playing ?? false) unawaited(player!.pause());
  await showExplanationPanel(context, panel);
}

/// 固定: the explanation panel docked beside the video, without a barrier,
/// so the video plays on and its lines can be tapped; tapping another
/// line explains that one here. It never follows playback by itself.
/// Unpinned while docked, it is a passing panel again: a tap outside
/// closes it. What is pinned is the panel, not the line or playback.
abstract final class ExplanationDock {
  static final pinned = ValueNotifier(false);
  static final panel = ValueNotifier<LineExplanationPanel?>(null);
  static OverlayEntry? _entry;
  static VoidCallback? _stop;

  static bool get showing => _entry != null;

  /// Docks [shown] in [overlay]; it closes by itself when another video
  /// plays.
  static void dock(OverlayState overlay, LineExplanationPanel shown) {
    panel.value = shown;
    pinned.value = true;
    if (_entry != null) return;
    final controller = shown.controller;
    final video = controller.playing?.id;
    void check() {
      if (controller.playing?.id != video) close();
    }

    controller.addListener(check);
    _stop = () => controller.removeListener(check);
    _entry = OverlayEntry(builder: (context) => const _Dock());
    overlay.insert(_entry!);
  }

  static void close() {
    _stop?.call();
    _stop = null;
    _entry?.remove();
    _entry = null;
    panel.value = null;
    pinned.value = false;
  }
}

class _Dock extends StatelessWidget {
  const _Dock();

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([ExplanationDock.pinned, ExplanationDock.panel]),
        builder: (context, _) {
          final shown = ExplanationDock.panel.value;
          if (shown == null) return const SizedBox.shrink();
          return Stack(
            children: [
              if (!ExplanationDock.pinned.value)
                Positioned.fill(
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: ExplanationDock.close,
                  ),
                ),
              SafeArea(
                child: Align(
                  alignment: AlignmentDirectional.centerEnd,
                  child: Padding(
                    padding: const EdgeInsets.all(Space.m),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 480),
                      child: _PanelSurface(child: shown),
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      );
}

/// The panel's card: raised calmly over the page with a crisp hairline border.
class _PanelSurface extends StatelessWidget {
  const _PanelSurface({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => Material(
        color: context.colors.surfaceContainerLow,
        elevation: 16,
        shadowColor: const Color(0x8A000000),
        clipBehavior: Clip.antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(Radii.xxl),
          side: BorderSide(color: context.colors.outlineVariant),
        ),
        child: AnimatedSwitcher(duration: learningMotion(context, 200), child: child),
      );
}

/// Shows [panel] adapted to the current device: bottom sheet on phone,
/// centred wide dialog on TV, and end-edge slide-over on tablet and desktop.
Future<void> showExplanationPanel(BuildContext context, Widget panel) {
  if (Device.phone(context)) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      showDragHandle: true,
      constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.88),
      builder: (_) => panel,
    );
  }
  final tv = Device.tv;
  return showGeneralDialog<void>(
    context: context,
    barrierDismissible: true,
    barrierLabel: tr('Close'),
    barrierColor: tv ? const Color(0x80000000) : const Color(0x2E000000),
    transitionDuration: learningMotion(context, 240),
    transitionBuilder: (context, animation, _, child) {
      final eased = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInCubic,
      );
      if (tv) return FadeTransition(opacity: eased, child: child);
      return FadeTransition(
        opacity: eased,
        child: SlideTransition(
          position: Tween(begin: const Offset(0.06, 0), end: Offset.zero).animate(eased),
          child: child,
        ),
      );
    },
    pageBuilder: (context, _, __) {
      final height = MediaQuery.sizeOf(context).height;
      return SafeArea(
        child: Align(
          alignment: tv ? Alignment.center : AlignmentDirectional.centerEnd,
          child: Padding(
            padding: EdgeInsets.all(tv ? Space.xl : Space.m),
            child: ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: tv ? 820 : 620,
                maxHeight: tv ? height * 0.88 : double.infinity,
              ),
              child: _PanelSurface(child: panel),
            ),
          ),
        ),
      );
    },
  );
}

/// The explanation of [text], said at [at] in [video] (the playing one
/// without it), as [explain] gives it (asked again with fresh). Words of
/// it go to the vocabulary book, and from there to Anki on a computer.
/// [onHear] plays the line, the player's moment without it.
class LineExplanationPanel extends StatefulWidget {
  const LineExplanationPanel({
    super.key,
    required this.controller,
    required this.text,
    required this.at,
    required this.explain,
    this.video,
    this.onHear,
  });

  final AppController controller;
  final String text;
  final Duration at;
  final ({String id, String title})? video;
  final VoidCallback? onHear;
  final Future<SentenceExplanation> Function({bool fresh}) explain;

  @override
  State<LineExplanationPanel> createState() => _LineExplanationPanelState();
}

/// The parts of an explanation that have a heading, in the order they
/// are shown: what the section rail on a wide panel lists.
enum _Part {
  parts,
  grammar,
  why,
  others,
  mistakes,
  words;

  IconData get icon => switch (this) {
        parts => AppIcons.puzzlePiece,
        grammar => AppIcons.textAa,
        why => AppIcons.chatCenteredText,
        others => AppIcons.arrowsLeftRight,
        mistakes => AppIcons.warningCircle,
        words => AppIcons.bookOpenText,
      };

  String get title => switch (this) {
        parts => tr('Its parts'),
        grammar => tr('How it is built'),
        why => tr('Why it is said this way'),
        others => tr('Other ways to say it'),
        mistakes => tr('Common mistakes'),
        words => tr('Words to learn'),
      };

  /// The parts [answer] has; none when it is plain text.
  static List<_Part> of(SentenceExplanation answer) => [
        if (answer.text.isEmpty) ...[
          if (answer.parts.isNotEmpty) parts,
          if (answer.grammar.isNotEmpty) grammar,
          if (answer.why.isNotEmpty) why,
          if (answer.others.isNotEmpty) others,
          if (answer.mistakes.isNotEmpty) mistakes,
          if (answer.words.isNotEmpty) words,
        ],
      ];
}

class _LineExplanationPanelState extends State<LineExplanationPanel> {
  /// Where each part of an answer stands, to scroll to it; one set for
  /// each answer, as two answers show at once while one fades into the
  /// other.
  final _anchors = Map<SentenceExplanation, Map<_Part, GlobalKey>>.identity();

  Map<_Part, GlobalKey> _anchorsOf(SentenceExplanation answer) =>
      _anchors.putIfAbsent(answer, () => {for (final p in _Part.values) p: GlobalKey()});

  SentenceExplanation? _answer;
  String? _error;

  /// The words of the answer put in the vocabulary book from this panel.
  final _added = <String, VocabularyWord>{};
  bool _sending = false;

  /// The line kept as a sentence card from this panel, or found in the
  /// book already.
  VocabularyWord? _line;

  /// Counts the asks, so an answer that comes after a newer ask is let go.
  int _asked = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_run());
  }

  Future<void> _run({bool fresh = false}) async {
    final ask = ++_asked;
    setState(() {
      _answer = null;
      _error = null;
    });
    try {
      final answer = await widget.explain(fresh: fresh);
      if (mounted && ask == _asked) setState(() => _answer = answer);
    } catch (e) {
      if (mounted && ask == _asked) setState(() => _error = '$e');
    }
  }

  /// The language of the line, as its words were cut; null when no
  /// dictionary reads it, and then its words are not offered for the book.
  late final String? _language = () {
    final tokens = widget.controller.learning.wordsOf(widget.text);
    final word = tokens?.where((t) => t.isWord).firstOrNull;
    return word == null ? null : Learning.languageOf(word);
  }();

  Future<void> _addWord(ExplainedWord word, String language) async {
    final learning = widget.controller.learning;
    final book = learning.book;
    if (book == null || _added.containsKey(word.word)) return;
    if (!learning.unlocked) return showLearningLocked(context, learning);
    Haptics.select();
    final item = widget.controller.playing;
    final video = widget.video ?? (id: item?.id ?? '', title: item?.title ?? '');
    final saved = VocabularyWord(
      word: word.word,
      language: language,
      added: DateTime.now(),
      reading: word.reading,
      meaning: word.meaning,
      sentence: widget.text,
      translation: _answer?.translation ?? '',
      videoId: video.id,
      videoTitle: video.title,
      at: widget.at,
    );
    setState(() => _added[word.word] = saved);
    await book.add(saved);
    // The frame and sound are taken from the player, so only from the
    // video playing.
    if (widget.video == null || widget.video!.id == item?.id) {
      await widget.controller.keepWordFrame(saved.key, widget.at);
      await widget.controller.keepWordSound(saved.key, widget.at);
    }
  }

  VocabularyWord _lineCard({bool reviewOff = false}) {
    final item = widget.controller.playing;
    final video = widget.video ?? (id: item?.id ?? '', title: item?.title ?? '');
    return VocabularyWord.line(
      text: widget.text.trim(),
      language: _language ?? 'en',
      added: DateTime.now(),
      translation: _answer?.translation ?? '',
      explanation: _answer?.meaning ?? '',
      videoId: video.id,
      videoTitle: video.title,
      at: widget.at,
      reviewOff: reviewOff,
    );
  }

  /// The line as it stands in the book now, when it is there.
  VocabularyWord? get _kept {
    final book = widget.controller.learning.book;
    if (book == null) return null;
    final key = _line?.key ?? _lineCard().key;
    return book.words.where((w) => w.key == key).firstOrNull;
  }

  Future<void> _saveLine() async {
    final learning = widget.controller.learning;
    final book = learning.book;
    if (book == null || _kept != null || widget.text.trim().isEmpty) return;
    if (!learning.unlocked) return showLearningLocked(context, learning);
    Haptics.select();
    final saved = _lineCard();
    setState(() => _line = saved);
    await book.add(saved);
    final item = widget.controller.playing;
    if (widget.video == null || widget.video!.id == item?.id) {
      await widget.controller.keepWordFrame(saved.key, widget.at);
      await widget.controller.keepWordSound(saved.key, widget.at);
    }
  }

  Future<void> _sendToAnki() async {
    final book = widget.controller.learning.book;
    if (book == null || _added.isEmpty || _sending) return;
    setState(() => _sending = true);
    try {
      await sendWordsToAnki(context, widget.controller, book, [..._added.values]);
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  /// An English word's CEFR level, from the offline dictionary.
  String _cefrOf(String word) {
    final dictionary = widget.controller.learning.english;
    if (dictionary == null || word.contains(' ')) return '';
    for (final e in dictionary.lookup(word.toLowerCase())) {
      if (e.cefr.isNotEmpty) return e.cefr;
    }
    return '';
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final answer = _answer;
    final phone = Device.phone(context);
    final tv = Device.tv;
    final language = _language;
    final horizontalPad = tv
        ? Space.xxl
        : phone
            ? Space.l
            : Space.xl;

    final hear = widget.onHear ??
        (widget.video == null &&
                widget.controller.player != null &&
                widget.controller.learningLines.isNotEmpty
            ? () => unawaited(widget.controller.playLineOnce(widget.at))
            : null);

    final header = Padding(
      padding: EdgeInsetsDirectional.fromSTEB(
        horizontalPad,
        phone ? 0 : Space.m,
        Space.s,
        Space.xs,
      ),
      child: Row(
        children: [
          _Badge(icon: AppIcons.sparkle, color: colors.primary),
          const SizedBox(width: Space.m),
          Expanded(
            child: Semantics(
              header: true,
              child: Text(
                tr('AI explanation'),
                style: (tv ? theme.textTheme.titleLarge : theme.textTheme.titleMedium)?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
          ),
          if (hear != null)
            LearningFocusFrame(
              child: IconButton(
                tooltip: tr('Hear the line'),
                icon: Icon(AppIcons.speakerHigh, size: tv ? 22 : 20),
                onPressed: hear,
              ),
            ),
          LearningFocusFrame(
            child: IconButton(
              tooltip: tr('Ask again'),
              icon: Icon(AppIcons.arrowClockwise, size: tv ? 22 : 20),
              onPressed:
                  answer == null && _error == null ? null : () => unawaited(_run(fresh: true)),
            ),
          ),
          if (!phone && !tv)
            ValueListenableBuilder<bool>(
              valueListenable: ExplanationDock.pinned,
              builder: (context, pinned, _) {
                final docked = ExplanationDock.panel.value == widget;
                final on = docked && pinned;
                return LearningFocusFrame(
                  child: IconButton(
                    tooltip: on ? tr('Unpin') : tr('Pin beside the video'),
                    isSelected: on,
                    icon: Icon(
                      on ? AppIcons.pushPinFill : AppIcons.pushPin,
                      size: 20,
                      color: on ? colors.primary : null,
                    ),
                    onPressed: () {
                      if (docked) {
                        ExplanationDock.pinned.value = !pinned;
                        return;
                      }
                      final overlay = Navigator.of(context, rootNavigator: true).overlay!;
                      Navigator.pop(context);
                      ExplanationDock.dock(overlay, widget);
                    },
                  ),
                );
              },
            ),
          if (!phone)
            LearningFocusFrame(
              child: IconButton(
                autofocus: tv,
                tooltip: tr('Close'),
                icon: Icon(AppIcons.x, size: tv ? 22 : 20),
                onPressed: () => ExplanationDock.panel.value == widget
                    ? ExplanationDock.close()
                    : Navigator.pop(context),
              ),
            ),
        ],
      ),
    );

    final line = Padding(
      padding: EdgeInsets.symmetric(horizontal: horizontalPad),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.m),
            decoration: BoxDecoration(
              color: colors.surfaceContainer,
              borderRadius: context.cardRadius,
              border: Border.all(color: colors.outlineVariant),
            ),
            child: Text.rich(
              _litLine(
                widget.text,
                [for (final w in answer?.words ?? const <ExplainedWord>[]) w.word],
                LearningStyle.learning(colors),
              ),
              style: (tv ? theme.textTheme.headlineSmall : theme.textTheme.titleLarge)
                  ?.copyWith(fontWeight: FontWeight.w700, height: 1.4)
                  .merge(language == null ? null : languageStyle(language)),
            ),
          ),
          AnimatedSize(
            duration: learningMotion(context, 200),
            curve: Curves.easeOutCubic,
            alignment: AlignmentDirectional.topStart,
            child: answer == null || answer.translation.isEmpty
                ? const SizedBox(width: double.infinity)
                : Padding(
                    padding: const EdgeInsets.only(top: Space.s),
                    child: Text(
                      answer.translation,
                      style: (tv ? theme.textTheme.titleLarge : theme.textTheme.titleMedium)
                          ?.copyWith(color: colors.onSurfaceVariant, height: 1.5),
                    ),
                  ),
          ),
          if (widget.controller.learning.book case final book?)
            ListenableBuilder(
              listenable: book,
              builder: (context, _) => _SaveLine(
                kept: _kept,
                onSave: () => unawaited(_saveLine()),
                onReviewOff: (off) {
                  if (_kept case final kept?) unawaited(book.setReviewOff(kept, off));
                },
              ),
            ),
        ],
      ),
    );

    final Widget body;
    if (answer != null) {
      body = _ExplanationBody(
        answer: answer,
        anchors: _anchorsOf(answer),
        added: _added.keys.toSet(),
        language: language,
        onAdd: language == null ? null : (word) => unawaited(_addWord(word, language)),
        levelOf: language == 'en' ? _cefrOf : null,
      );
    } else if (_error case final error?) {
      body = ErrorBanner(error, onRetry: _run);
    } else {
      body = const _Waiting();
    }

    final footer = answer == null
        ? null
        : Padding(
            padding: EdgeInsetsDirectional.fromSTEB(
              phone ? Space.m : Space.l,
              Space.s,
              phone ? Space.m : Space.l,
              Space.m,
            ),
            child: Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              alignment: WrapAlignment.end,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(AppIcons.info, size: 14, color: colors.onSurfaceVariant),
                    const SizedBox(width: Space.xs),
                    Flexible(
                      child: Text(
                        tr('Explained from this line and the lines around it'),
                        style: theme.textTheme.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                      ),
                    ),
                  ],
                ),
                LearningFocusFrame(
                  child: OutlinedButton.icon(
                    style: tv ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                    icon: Icon(AppIcons.copy, size: 16),
                    label: Text(tr('Copy')),
                    onPressed: () => unawaited(copyText(context, answer.plain, tr('Copied'))),
                  ),
                ),
                LearningFocusFrame(
                  child: OutlinedButton.icon(
                    style: tv ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                    icon: Icon(AppIcons.notePencil, size: 16),
                    label: Text(tr('Save as note')),
                    onPressed: () async {
                      final navigator = Navigator.of(context);
                      final saved = await showNoteEditor(
                        context,
                        widget.controller,
                        at: widget.at,
                        quote: widget.text,
                        body: answer.plain,
                      );
                      if (saved) navigator.pop();
                    },
                  ),
                ),
                if (!Platform.isAndroid && !Platform.isIOS && _added.isNotEmpty)
                  LearningFocusFrame(
                    child: FilledButton.icon(
                      style: LearningStyle.action(context),
                      icon: _sending
                          ? const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : Icon(AppIcons.cards, size: 16),
                      label: Text(tr('Send {0} words to Anki', [_added.length])),
                      onPressed: _sending ? null : () => unawaited(_sendToAnki()),
                    ),
                  ),
              ],
            ),
          );

    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          header,
          Flexible(
            child: LayoutBuilder(
              builder: (context, constraints) {
                final scroll = SingleChildScrollView(
                  padding: const EdgeInsets.only(top: Space.s, bottom: Space.l),
                  child: SelectionArea(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        line,
                        const SizedBox(height: Space.m),
                        Padding(
                          padding: EdgeInsets.symmetric(horizontal: horizontalPad),
                          child: AnimatedSwitcher(
                            duration: learningMotion(context, 200),
                            switchInCurve: Curves.easeOutCubic,
                            child: KeyedSubtree(key: ValueKey(answer ?? _error), child: body),
                          ),
                        ),
                      ],
                    ),
                  ),
                );
                // Show a slim section-jump rail on wide pointer panels where
                // enlarged text does not crowd the content column.
                final parts = answer == null ? const <_Part>[] : _Part.of(answer);
                if (tv ||
                    answer == null ||
                    constraints.maxWidth < 560 ||
                    textGrowth(context) > 1.35 ||
                    parts.length < 2) {
                  return scroll;
                }
                final anchors = _anchorsOf(answer);
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _SectionRail(
                      parts: parts,
                      onTap: (part) {
                        final target = anchors[part]?.currentContext;
                        if (target == null) return;
                        unawaited(
                          Scrollable.ensureVisible(
                            target,
                            duration: learningMotion(context, 240),
                            curve: Curves.easeOutCubic,
                          ),
                        );
                      },
                    ),
                    Expanded(child: scroll),
                  ],
                );
              },
            ),
          ),
          if (footer != null) ...[
            Divider(height: 1, color: colors.outlineVariant),
            footer,
          ],
        ],
      ),
    );
  }
}

/// While the AI answers: a calm skeleton and a live screen-reader notice.
class _Waiting extends StatelessWidget {
  const _Waiting();

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    Widget bar(double width) => ExcludeSemantics(
          child: Container(
            height: 12,
            margin: const EdgeInsets.only(bottom: Space.s),
            decoration: BoxDecoration(
              color: colors.onSurface.withValues(alpha: 0.08),
              borderRadius: BorderRadius.circular(Radii.s),
            ),
            child: FractionallySizedBox(widthFactor: width),
          ),
        );
    return Semantics(
      liveRegion: true,
      label: tr('Asking AI…'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const SizedBox(
                width: 16,
                height: 16,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
              const SizedBox(width: Space.s),
              ExcludeSemantics(
                child: Text(tr('Asking AI…'), style: TextStyle(color: colors.onSurfaceVariant)),
              ),
            ],
          ),
          const SizedBox(height: Space.m),
          for (final width in const [0.9, 0.75, 0.82, 0.5]) bar(width),
        ],
      ),
    );
  }
}

/// A round mark with [icon] in [color], on a faint wash of it.
class _Badge extends StatelessWidget {
  const _Badge({required this.icon, required this.color});

  final IconData icon;
  final Color color;
  static const size = 32.0;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
        child: Container(
          width: size,
          height: size,
          decoration: BoxDecoration(
            color: color.withValues(alpha: 0.14),
            borderRadius: BorderRadius.circular(size / 2),
          ),
          child: Icon(icon, size: size * 0.55, color: color),
        ),
      );
}

/// An explanation's parts, each under its heading; the plain answer when
/// the model wrote no parts. A word to learn can go to the vocabulary book
/// with [onAdd].
class _ExplanationBody extends StatelessWidget {
  const _ExplanationBody({
    required this.answer,
    required this.anchors,
    required this.added,
    required this.language,
    this.onAdd,
    this.levelOf,
  });

  final SentenceExplanation answer;
  final Map<_Part, GlobalKey> anchors;
  final Set<String> added;
  final String? language;
  final ValueChanged<ExplainedWord>? onAdd;

  /// A word's CEFR level from the dictionary, or ''.
  final String Function(String word)? levelOf;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final tv = Device.tv;
    final body = (tv ? theme.textTheme.bodyLarge : theme.textTheme.bodyMedium)!.copyWith(
      height: 1.6,
    );
    final foreign = language == null ? null : languageStyle(language!);
    if (answer.text.isNotEmpty) return Text(answer.text, style: body);

    final sections = <Widget>[
      if (answer.meaning.isNotEmpty)
        Padding(
          padding: const EdgeInsets.only(bottom: Space.m),
          child: Text(answer.meaning, style: body),
        ),
      if (answer.parts.isNotEmpty)
        _Section(
          anchor: anchors[_Part.parts],
          icon: AppIcons.puzzlePiece,
          title: tr('Its parts'),
          child: _Parts(parts: answer.parts, foreign: foreign),
        ),
      if (answer.grammar.isNotEmpty)
        _Section(
          anchor: anchors[_Part.grammar],
          icon: AppIcons.textAa,
          title: tr('How it is built'),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final g in answer.grammar)
                Padding(
                  padding: const EdgeInsets.only(bottom: Space.xs),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      ExcludeSemantics(
                        child: Padding(
                          padding: const EdgeInsetsDirectional.only(top: Space.s, end: Space.s),
                          child: Container(
                            width: 5,
                            height: 5,
                            decoration: BoxDecoration(
                              color: colors.onSurfaceVariant,
                              shape: BoxShape.circle,
                            ),
                          ),
                        ),
                      ),
                      Expanded(child: Text(g, style: body)),
                    ],
                  ),
                ),
            ],
          ),
        ),
      if (answer.why.isNotEmpty)
        _Section(
          anchor: anchors[_Part.why],
          icon: AppIcons.chatCenteredText,
          title: tr('Why it is said this way'),
          child: Container(
            padding: const EdgeInsets.all(Space.m),
            decoration: BoxDecoration(
              color: colors.surfaceContainer,
              borderRadius: context.controlRadius,
              border: BorderDirectional(start: BorderSide(color: colors.primary, width: 3)),
            ),
            child: Text(answer.why, style: body),
          ),
        ),
      if (answer.others.isNotEmpty)
        _Section(
          anchor: anchors[_Part.others],
          icon: AppIcons.arrowsLeftRight,
          title: tr('Other ways to say it'),
          child: _Tiles(
            children: [
              for (final o in answer.others)
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      o.text,
                      style:
                          body.copyWith(fontWeight: FontWeight.w600, height: 1.45).merge(foreign),
                    ),
                    if (o.note.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: Space.xxs),
                        child: Text(
                          o.note,
                          style: theme.textTheme.bodySmall?.copyWith(
                            color: colors.onSurfaceVariant,
                            height: 1.5,
                          ),
                        ),
                      ),
                  ],
                ),
            ],
          ),
        ),
      if (answer.mistakes.isNotEmpty)
        _Section(
          anchor: anchors[_Part.mistakes],
          icon: AppIcons.warningCircle,
          title: tr('Common mistakes'),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final m in answer.mistakes) _Mistake(mistake: m, foreign: foreign),
            ],
          ),
        ),
      if (answer.words.isNotEmpty)
        _Section(
          anchor: anchors[_Part.words],
          icon: AppIcons.bookOpenText,
          title: tr('Words to learn'),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final w in answer.words)
                _WordRow(
                  word: w,
                  foreign: foreign,
                  added: added.contains(w.word),
                  onAdd: onAdd == null ? null : () => onAdd!(w),
                  level: levelOf?.call(w.word) ?? '',
                ),
            ],
          ),
        ),
    ];

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: sections);
  }
}

/// A slim column of the parts' icons beside the explanation, each with
/// its name as a tooltip, that scrolls to the part.
class _SectionRail extends StatelessWidget {
  const _SectionRail({required this.parts, required this.onTap});

  final List<_Part> parts;
  final ValueChanged<_Part> onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      key: const ValueKey('section-rail'),
      width: Space.huge,
      margin: const EdgeInsets.only(top: Space.s),
      child: SingleChildScrollView(
        child: Column(
          children: [
            for (final part in parts)
              LearningFocusFrame(
                child: IconButton(
                  tooltip: part.title,
                  onPressed: () => onTap(part),
                  icon: Icon(part.icon, size: 20, color: colors.onSurfaceVariant),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// A part of the explanation under a clear heading with [icon].
class _Section extends StatelessWidget {
  const _Section({required this.icon, required this.title, required this.child, this.anchor});

  /// Marks the part, to scroll to it from the section rail.
  final GlobalKey? anchor;
  final IconData icon;
  final String title;
  final Widget child;

  static const _labelWidth = 120.0;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final growth = textGrowth(context);

    Widget heading({required bool side}) => Semantics(
          header: true,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: Space.xxs),
                child: Icon(icon, size: 18, color: colors.onSurfaceVariant),
              ),
              const SizedBox(width: Space.s),
              Flexible(
                child: Text(
                  title,
                  style: theme.textTheme.titleSmall?.copyWith(
                    fontWeight: FontWeight.w700,
                    color: side ? colors.onSurfaceVariant : colors.onSurface,
                  ),
                ),
              ),
            ],
          ),
        );

    return DecoratedBox(
      key: anchor,
      decoration: BoxDecoration(border: Border(top: BorderSide(color: colors.outlineVariant))),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: Space.m),
        child: LayoutBuilder(
          builder: (context, constraints) {
            if (constraints.maxWidth >= 500 * math.min(growth, 1.35)) {
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Container(
                    width: _labelWidth,
                    padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs),
                    decoration: BoxDecoration(
                      color: colors.surfaceContainer,
                      borderRadius: context.controlRadius,
                    ),
                    child: heading(side: true),
                  ),
                  const SizedBox(width: Space.m),
                  Expanded(child: child),
                ],
              );
            }
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                heading(side: false),
                const SizedBox(height: Space.s),
                child,
              ],
            );
          },
        ),
      ),
    );
  }
}

/// The line's parts in order, each a card: its words with what they are
/// in the sentence, what they mean, and a note when there is one.
class _Parts extends StatelessWidget {
  const _Parts({required this.parts, required this.foreign});

  final List<LinePart> parts;
  final TextStyle? foreign;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, p) in parts.indexed)
          Container(
            margin: EdgeInsets.only(bottom: i == parts.length - 1 ? 0 : Space.s),
            padding: const EdgeInsets.all(Space.m),
            decoration: BoxDecoration(
              color: colors.surfaceContainer,
              borderRadius: context.cardRadius,
              border: Border.all(color: colors.outlineVariant),
            ),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                ExcludeSemantics(
                  child: Container(
                    width: 24,
                    height: 24,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      border: Border.all(color: colors.outlineVariant),
                    ),
                    child: Text(
                      '${i + 1}',
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: colors.onSurfaceVariant,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: Space.m),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Wrap(
                        spacing: Space.s,
                        runSpacing: Space.xxs,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          Text(
                            p.text,
                            style: theme.textTheme.bodyLarge
                                ?.copyWith(fontWeight: FontWeight.w700)
                                .merge(foreign),
                          ),
                          if (p.role.isNotEmpty) _Tag(p.role),
                        ],
                      ),
                      if (p.meaning.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: Space.xxs),
                          child: Text(p.meaning, style: theme.textTheme.bodyMedium),
                        ),
                      if (p.note.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: Space.xxs),
                          child: Text(
                            p.note,
                            style: theme.textTheme.bodySmall?.copyWith(
                              color: colors.onSurfaceVariant,
                              height: 1.5,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// A small neutral label: a part's role, a word's class or level.
class _Tag extends StatelessWidget {
  const _Tag(this.label);

  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: Space.xs + Space.xxs, vertical: 1),
      decoration: BoxDecoration(
        color: colors.onSurface.withValues(alpha: 0.06),
        borderRadius: BorderRadius.circular(Radii.s),
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Text(
        label,
        style: context.text.labelSmall?.copyWith(
          color: colors.onSurfaceVariant,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }
}

/// Tiles two to a row where there is room, else one.
class _Tiles extends StatelessWidget {
  const _Tiles({required this.children});

  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final growth = textGrowth(context);
    return LayoutBuilder(
      builder: (context, constraints) {
        final two = constraints.maxWidth >= 420 * math.min(growth, 1.35);
        final width = two ? (constraints.maxWidth - Space.s) / 2 : constraints.maxWidth;
        return Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          children: [
            for (final child in children)
              Container(
                width: width,
                padding: const EdgeInsets.all(Space.m),
                decoration: BoxDecoration(
                  color: colors.surfaceContainer,
                  borderRadius: context.cardRadius,
                  border: Border.all(color: colors.outlineVariant),
                ),
                child: child,
              ),
          ],
        );
      },
    );
  }
}

/// A mistake: the wrong way struck through, the right way, and why.
class _Mistake extends StatelessWidget {
  const _Mistake({required this.mistake, required this.foreign});

  final LineMistake mistake;
  final TextStyle? foreign;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final good = LearningStyle.learning(colors);

    Widget way(IconData icon, Color color, String text, {bool wrong = false}) => Padding(
          padding: const EdgeInsets.only(bottom: Space.xs),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: Space.xxs),
                child: Icon(
                  icon,
                  size: 16,
                  color: color,
                  semanticLabel: wrong ? tr('Wrong') : tr('Right'),
                ),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  text,
                  style: theme.textTheme.bodyMedium
                      ?.copyWith(
                        fontWeight: FontWeight.w600,
                        decoration: wrong ? TextDecoration.lineThrough : null,
                        decorationColor: color.withValues(alpha: 0.7),
                        color: wrong ? colors.onSurfaceVariant : null,
                      )
                      .merge(foreign),
                ),
              ),
            ],
          ),
        );

    return Container(
      margin: const EdgeInsets.only(bottom: Space.s),
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: colors.surfaceContainer,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (mistake.wrong.isNotEmpty) way(AppIcons.x, colors.error, mistake.wrong, wrong: true),
          if (mistake.right.isNotEmpty) way(AppIcons.check, good, mistake.right),
          if (mistake.note.isNotEmpty)
            Padding(
              padding: EdgeInsets.only(
                top: mistake.wrong.isEmpty && mistake.right.isEmpty ? 0 : Space.xs,
              ),
              child: Text(
                mistake.note,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: colors.onSurfaceVariant,
                  height: 1.5,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// 收藏该句: keeps the whole line as a sentence card in the vocabulary
/// book; once kept, a switch leaves it out of review.
class _SaveLine extends StatelessWidget {
  const _SaveLine({required this.kept, required this.onSave, required this.onReviewOff});

  final VocabularyWord? kept;
  final VoidCallback onSave;
  final ValueChanged<bool> onReviewOff;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final green = LearningStyle.learning(theme.colorScheme);
    final card = kept;
    return Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: AnimatedSwitcher(
        duration: learningMotion(context, 180),
        child: card == null
            ? Align(
                key: const ValueKey('save'),
                alignment: AlignmentDirectional.centerStart,
                child: LearningFocusFrame(
                  child: FilledButton.icon(
                    style: LearningStyle.soft(context).copyWith(
                      visualDensity: Device.tv ? VisualDensity.standard : VisualDensity.compact,
                    ),
                    icon: Icon(AppIcons.plus, size: 16),
                    label: Text(tr('Save this line')),
                    onPressed: onSave,
                  ),
                ),
              )
            : Wrap(
                key: const ValueKey('saved'),
                spacing: Space.m,
                runSpacing: Space.xs,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(AppIcons.check, size: 16, color: green),
                      const SizedBox(width: Space.xs),
                      Text(
                        tr('Line saved'),
                        style: theme.textTheme.labelLarge?.copyWith(color: green),
                      ),
                    ],
                  ),
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(tr("Save only, don't review"), style: theme.textTheme.bodySmall),
                      const SizedBox(width: Space.xs),
                      SizedBox(
                        height: 28,
                        child: FittedBox(
                          child: Switch(value: card.reviewOff, onChanged: onReviewOff),
                        ),
                      ),
                    ],
                  ),
                ],
              ),
      ),
    );
  }
}

/// A word worth learning, with its reading and meaning, and a button
/// that keeps it in the vocabulary book.
class _WordRow extends StatelessWidget {
  const _WordRow({
    required this.word,
    required this.foreign,
    required this.added,
    required this.onAdd,
    this.level = '',
  });

  final ExplainedWord word;

  /// Its CEFR level, when a dictionary gives one.
  final String level;
  final TextStyle? foreign;
  final bool added;
  final VoidCallback? onAdd;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final stack = textGrowth(context) > 1.35;

    final info = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Wrap(
          spacing: Space.s,
          runSpacing: Space.xxs,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: word.word,
                    style: theme.textTheme.titleSmall
                        ?.copyWith(fontWeight: FontWeight.w700)
                        .merge(foreign),
                  ),
                  if (word.reading.isNotEmpty)
                    TextSpan(
                      text: '  ${word.reading}',
                      style: theme.textTheme.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                    ),
                ],
              ),
            ),
            if (word.pos.isNotEmpty) _Tag(word.pos),
            if (level.isNotEmpty) _Tag(level),
          ],
        ),
        if (word.meaning.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: Space.xxs),
            child: Text(
              word.meaning,
              style: theme.textTheme.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
          ),
      ],
    );

    final action = onAdd == null
        ? null
        : AnimatedSwitcher(
            duration: learningMotion(context, 180),
            child: added
                ? Padding(
                    key: const ValueKey('added'),
                    padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(AppIcons.check, size: 16, color: LearningStyle.learning(colors)),
                        const SizedBox(width: Space.xs),
                        Text(
                          tr('Added'),
                          style: theme.textTheme.labelLarge?.copyWith(
                            color: LearningStyle.learning(colors),
                          ),
                        ),
                      ],
                    ),
                  )
                : LearningFocusFrame(
                    key: const ValueKey('add'),
                    child: FilledButton.icon(
                      style: LearningStyle.soft(context).copyWith(
                        visualDensity: Device.tv ? VisualDensity.standard : VisualDensity.compact,
                      ),
                      icon: Icon(AppIcons.plus, size: 16),
                      label: Text(tr('Vocabulary book')),
                      onPressed: onAdd,
                    ),
                  ),
          );

    return Container(
      margin: const EdgeInsets.only(bottom: Space.s),
      padding: const EdgeInsetsDirectional.fromSTEB(Space.m, Space.s, Space.s, Space.s),
      decoration: BoxDecoration(
        color: colors.surfaceContainer,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: stack
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                info,
                if (action != null) ...[const SizedBox(height: Space.s), action],
              ],
            )
          : Row(
              children: [
                Expanded(child: info),
                if (action != null) ...[const SizedBox(width: Space.s), action],
              ],
            ),
    );
  }
}

/// [line] with each of [words] in it lit in [color], first match each.
TextSpan _litLine(String line, List<String> words, Color color) {
  final lower = line.toLowerCase();
  final marks = <(int, int)>[];
  for (final w in words) {
    if (w.trim().isEmpty) continue;
    final at = lower.indexOf(w.toLowerCase());
    if (at < 0 || marks.any((m) => at < m.$2 && at + w.length > m.$1)) continue;
    marks.add((at, at + w.length));
  }
  marks.sort((a, b) => a.$1.compareTo(b.$1));
  final spans = <TextSpan>[];
  var from = 0;
  for (final (a, b) in marks) {
    if (a > from) spans.add(TextSpan(text: line.substring(from, a)));
    spans.add(TextSpan(text: line.substring(a, b), style: TextStyle(color: color)));
    from = b;
  }
  if (from < line.length) spans.add(TextSpan(text: line.substring(from)));
  return TextSpan(children: spans);
}
