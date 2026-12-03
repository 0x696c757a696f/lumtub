import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/rendering.dart' show RenderProxyBox;
import 'package:flutter/scheduler.dart' show SchedulerBinding;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../appearance_settings.dart' show languageStyle;
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../learning/chinese_dictionary.dart';
import '../../learning/english_dictionary.dart';
import '../../learning/japanese_dictionary.dart';
import '../../learning/known_words.dart';
import '../../learning/learner_model.dart' show LearnerSign, learnerModelOf;
import '../../learning/learning.dart';
import '../../learning/review.dart' show reviewStoreOf;
import '../../learning/video_difficulty.dart' show videoDifficulty;
import '../../learning/vocabulary.dart';
import '../../learning/wiktionary_dictionary.dart';
import '../../learning/word_context.dart';
import '../../models.dart' show VideoItem;
import '../app_icons.dart';
import '../common.dart' show dialogWidth, textGrowth;
import '../dialog_growth.dart';
import '../haptics.dart';
import '../motion.dart';
import '../theme.dart';
import 'learning_page.dart' show learningPresaleDeadline, showLearningLocked;
import 'learning_style.dart';
import 'line_explanation.dart' show showLineExplanation;

/// The dictionary entries for [token], from a line heard at [at]: its
/// readings and meanings, its characters, and a button that keeps it in
/// the vocabulary book with the line. The video waits while it is open.
/// On a computer or tablet it opens beside the word at [anchor] on screen so
/// the picture and the line stay in sight; on a phone it rises as a bottom
/// sheet; on TV it opens centred with large controls for the remote.
Future<void> showWordCard(
  BuildContext context,
  AppController controller,
  WordToken token, {
  required String sentence,
  String? translation,
  Duration? at,
  Rect? anchor,
}) async {
  final learning = controller.learning;
  final language = Learning.languageOf(token);
  // A face for the word's character forms where the system has none.
  unawaited(controller.ensureCjkFont(language));
  final ready = switch (language) {
    'zh' => learning.chinese != null,
    'ja' => learning.japanese != null,
    'en' => learning.english != null,
    _ => learning.wiktionary(language) != null,
  };
  if (!ready) return;
  if (!await learning.takeLookup('$language:${token.key.toLowerCase()}')) {
    if (context.mounted) await _trialUsedUp(context, controller);
    return;
  }
  if (!context.mounted) return;
  // Opening a meaning says the word was not quite known: for the learner
  // model only, never for the review schedule.
  if (learning.book case final book?) {
    unawaited(learnerModelOf(book).note(KnownWords.tokenKey(token), LearnerSign.lookup));
  }
  // A saved word opened again while watching was not remembered after all:
  // it comes back in today's review.
  if (learning.book case final book? when learning.unlocked) {
    final reviews = reviewStoreOf(book);
    for (final word in {token.text, token.key, token.key.toLowerCase()}) {
      if (book.contains(language, word)) {
        unawaited(
          reviews.load().then((_) => reviews.lookedUpAgain('$language:$word', DateTime.now())),
        );
        break;
      }
    }
  }
  final player = controller.player;
  final wasPlaying = (player?.state.playing ?? false) | controller.takeHoverPause();
  if (wasPlaying) unawaited(player!.pause());
  final when = at ?? player?.state.position ?? Duration.zero;
  // The line around the word: the multi-word entries it is part of, and
  // the senses that fit the line first.
  final here = WordContext.of(
    learning,
    token,
    sentence,
    translation: translation,
    around: neighbouringLines(controller.learningLines, sentence, when),
  );
  Widget card(BuildContext context) => switch (language) {
        'zh' => _WordCard(
            controller: controller,
            dictionary: learning.chinese!,
            token: token,
            sentence: sentence,
            translation: translation,
            at: when,
          ),
        'ja' => _JapaneseCard(
            controller: controller,
            dictionary: learning.japanese!,
            token: token,
            sentence: sentence,
            translation: translation,
            at: when,
          ),
        'en' => _EnglishCard(
            controller: controller,
            dictionary: learning.english!,
            token: token,
            sentence: sentence,
            translation: translation,
            wordContext: here,
            at: when,
          ),
        _ => _WiktionaryCard(
            controller: controller,
            dictionary: learning.wiktionary(language)!,
            token: token,
            sentence: sentence,
            translation: translation,
            wordContext: here,
            at: when,
          ),
      };
  if (Device.phone(context)) {
    // On a phone the card rises from the bottom within thumb reach while
    // leaving the paused frame visible above it.
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      useSafeArea: true,
      constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.68),
      builder: card,
    );
  } else if (anchor != null && !Device.tv) {
    await showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: tr('Close'),
      barrierColor: const Color(0x1F000000),
      transitionDuration: learningMotion(context, 200),
      transitionBuilder: (context, animation, _, child) {
        final eased = CurvedAnimation(
          parent: animation,
          curve: Curves.easeOutCubic,
          reverseCurve: Curves.easeInCubic,
        );
        return FadeTransition(
          opacity: eased,
          child: ScaleTransition(
            scale: Tween(begin: 0.96, end: 1.0).animate(eased),
            alignment: Alignment.bottomCenter,
            child: child,
          ),
        );
      },
      pageBuilder: (context, _, __) {
        final pointer = ValueNotifier<(double, bool)?>(null);
        return SafeArea(
          child: CustomSingleChildLayout(
            delegate: _BesideWord(anchor, pointer),
            child: _Anchored(pointer: pointer, child: Builder(builder: card)),
          ),
        );
      },
    );
  } else {
    await showAppDialog<void>(context: context, builder: card);
  }
  if (learning.closeTrialCard() && context.mounted) {
    // Told once, as it happens, rather than at the next lookup.
    await showLearningLocked(
      context,
      learning,
      title: tr('The free trial is over'),
      lead: tr('From now on, {0} free word lookups a day.', [Learning.trialPerDay]),
    );
  }
  if (wasPlaying && controller.player == player) unawaited(player?.play());
}

/// Lays a word card out above the word at [anchor] (global), or below it
/// when there is no room above, centred on it and kept inside the window.
class _BesideWord extends SingleChildLayoutDelegate {
  const _BesideWord(this.anchor, this.pointer);

  final Rect anchor;

  /// Where the word is along the card's edge, and whether the card is
  /// above it, for the little arrow pointing at it.
  final ValueNotifier<(double, bool)?> pointer;

  static const _gap = 10.0;
  static const _edge = Space.s;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) {
    final size = constraints.biggest;
    final above = anchor.top - _gap - _edge;
    final below = size.height - anchor.bottom - _gap - _edge;
    return BoxConstraints(
      maxWidth: (size.width - 2 * _edge).clamp(0, 480),
      maxHeight: (above > 260 || above > below ? above : below).clamp(0, size.height - 2 * _edge),
    );
  }

  @override
  Offset getPositionForChild(Size size, Size child) {
    final x = (anchor.center.dx - child.width / 2)
        .clamp(_edge, (size.width - child.width - _edge).clamp(_edge, double.infinity));
    final above = anchor.top - _gap - child.height;
    final y = (above >= _edge ? above : anchor.bottom + _gap)
        .clamp(_edge, (size.height - child.height - _edge).clamp(_edge, double.infinity));
    // Pointed only where the card sits clear of the word.
    final isAbove = y + child.height <= anchor.top;
    final isBelow = y >= anchor.bottom;
    pointer.value = isAbove || isBelow ? (anchor.center.dx - x, isAbove) : null;
    return Offset(x, y);
  }

  @override
  bool shouldRelayout(_BesideWord oldDelegate) => anchor != oldDelegate.anchor;
}

/// Marks a word card shown beside its word rather than as a dialog.
class _Anchored extends InheritedWidget {
  const _Anchored({required this.pointer, required super.child});

  final ValueNotifier<(double, bool)?> pointer;

  static bool of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_Anchored>() != null;

  static ValueNotifier<(double, bool)?>? pointerOf(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_Anchored>()?.pointer;

  @override
  bool updateShouldNotify(_Anchored oldWidget) => false;
}

/// A word card's adaptive container: an anchored popover beside the word on
/// desktop/tablet, a thumb-reachable bottom sheet on phones, a wide remote-
/// friendly dialog on TV, or a centred dialog otherwise.
class _CardShell extends StatelessWidget {
  const _CardShell({
    required this.title,
    required this.content,
    required this.actions,
    this.tvQuickActions = const [],
  });

  final Widget title;
  final Widget content;
  final List<Widget> actions;

  /// Labelled speak and known buttons surfaced in the footer on TV so the
  /// remote never relies on tiny header icons.
  final List<Widget> tvQuickActions;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;

    if (_Anchored.of(context)) {
      final row = [
        for (final a in actions)
          if (a is! _CloseAction) a,
      ];
      final pointer = _Anchored.pointerOf(context)!;
      final maxWidth = math.min(456.0, MediaQuery.sizeOf(context).width - Space.l);
      return FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: CustomPaint(
          foregroundPainter: _Pointer(pointer, colors.surfaceContainerHigh, colors.outlineVariant),
          child: DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(Radii.xl),
              boxShadow: const [
                BoxShadow(color: Color(0x59000000), blurRadius: 28, offset: Offset(0, 10)),
              ],
            ),
            child: Material(
              color: colors.surfaceContainerHigh,
              clipBehavior: Clip.antiAlias,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(Radii.xl),
                side: BorderSide(color: colors.outlineVariant),
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: maxWidth),
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(Space.l, Space.s, Space.s, Space.m),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Expanded(
                            child: Padding(
                              padding: const EdgeInsets.only(top: Space.xs),
                              child: DefaultTextStyle.merge(
                                style: theme.textTheme.titleLarge,
                                child: title,
                              ),
                            ),
                          ),
                          LearningFocusFrame(
                            child: IconButton(
                              tooltip: tr('Close'),
                              visualDensity: VisualDensity.compact,
                              icon: Icon(AppIcons.x, size: 16),
                              onPressed: () => Navigator.pop(context),
                            ),
                          ),
                        ],
                      ),
                      Flexible(
                        child: Padding(
                          padding: const EdgeInsetsDirectional.only(end: Space.s),
                          child: content is _BesideMeanings ? content : _Fold(child: content),
                        ),
                      ),
                      const SizedBox(height: Space.m),
                      Padding(
                        padding: const EdgeInsetsDirectional.only(end: Space.s),
                        child: Theme(
                          data: theme.copyWith(
                            visualDensity: VisualDensity.compact,
                            textButtonTheme: TextButtonThemeData(
                              style: TextButton.styleFrom(
                                foregroundColor: colors.onSurface,
                                side: BorderSide(color: colors.outlineVariant),
                                shape: RoundedRectangleBorder(borderRadius: context.controlRadius),
                                padding: const EdgeInsets.symmetric(horizontal: Space.m),
                              ),
                            ),
                          ),
                          child: Wrap(spacing: Space.s, runSpacing: Space.s, children: row),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    }

    if (Device.phone(context)) {
      return FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(Space.l, 0, Space.l, Space.m),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              DefaultTextStyle.merge(style: theme.textTheme.headlineSmall, child: title),
              const SizedBox(height: Space.s),
              Flexible(child: content),
              const SizedBox(height: Space.m),
              Divider(height: 1, color: colors.outlineVariant),
              const SizedBox(height: Space.s),
              Wrap(
                alignment: WrapAlignment.end,
                spacing: Space.s,
                runSpacing: Space.s,
                children: actions,
              ),
            ],
          ),
        ),
      );
    }

    if (Device.tv) {
      final height = MediaQuery.sizeOf(context).height;
      return Dialog(
        backgroundColor: colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(Radii.xxl),
          side: BorderSide(color: colors.outlineVariant),
        ),
        child: FocusTraversalGroup(
          policy: ReadingOrderTraversalPolicy(),
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: dialogWidth(context, 660),
              maxHeight: height * 0.84,
            ),
            child: Padding(
              padding: const EdgeInsets.all(Space.xl),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                mainAxisSize: MainAxisSize.min,
                children: [
                  DefaultTextStyle.merge(style: theme.textTheme.headlineSmall, child: title),
                  const SizedBox(height: Space.m),
                  Flexible(child: content),
                  const SizedBox(height: Space.l),
                  Divider(height: 1, color: colors.outlineVariant),
                  const SizedBox(height: Space.m),
                  Wrap(
                    spacing: Space.m,
                    runSpacing: Space.m,
                    children: [...tvQuickActions, ...actions],
                  ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: AlertDialog(
        title: title,
        content: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: dialogWidth(context, 460)),
          child: content,
        ),
        actions: actions,
      ),
    );
  }
}

/// Shared word header combining the word, optional reading, state/level chips,
/// and pointer/touch quick icons (hidden on TV in favour of labelled buttons).
class _CardHeader extends StatelessWidget {
  const _CardHeader({
    required this.controller,
    required this.token,
    required this.speakText,
    required this.copyTextValue,
    required this.language,
    required this.wordWidget,
    this.above,
    this.level = '',
  });

  final AppController controller;
  final WordToken token;
  final String speakText;
  final String copyTextValue;
  final String language;
  final Widget wordWidget;
  final Widget? above;
  final String level;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final beside = _Anchored.of(context);
    final head = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (above != null) ...[
          above!,
          const SizedBox(height: Space.xxs),
        ],
        _WordHead(
          controller: controller,
          token: token,
          level: level,
          child: wordWidget,
        ),
      ],
    );

    if (tv) return head;

    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Expanded(child: head),
        const SizedBox(width: Space.xs),
        _SpeakButton(controller: controller, text: speakText, language: language),
        _KnownButton(controller: controller, token: token),
        if (!beside)
          LearningFocusFrame(
            child: IconButton(
              tooltip: tr('Copy'),
              icon: Icon(AppIcons.copy, size: 18),
              onPressed: () {
                Haptics.select();
                unawaited(Clipboard.setData(ClipboardData(text: copyTextValue)));
              },
            ),
          ),
      ],
    );
  }
}

/// The card's Close button; beside the word it becomes the corner's ×.
class _CloseAction extends StatelessWidget {
  const _CloseAction();

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    return LearningFocusFrame(
      child: TextButton(
        style: tv ? TextButton.styleFrom(minimumSize: const Size(0, Space.huge)) : null,
        onPressed: () => Navigator.pop(context),
        child: Text(tr('Close')),
      ),
    );
  }
}

/// A card's meanings folded to a few lines beside the word so it stays
/// compact over the video; a tap opens them all. The folded height grows
/// proportionally with system text scale.
class _Fold extends StatefulWidget {
  const _Fold({required this.child});

  final Widget child;

  @override
  State<_Fold> createState() => _FoldState();
}

class _FoldState extends State<_Fold> {
  static const _baseFolded = 136.0;
  bool _open = false;
  double? _height;

  void _measured() => setState(() {});

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    if (_open) return widget.child;
    final folded = _baseFolded * math.min(textGrowth(context), 1.6);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        ConstrainedBox(
          constraints: BoxConstraints(maxHeight: folded),
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: (rect) => LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              stops: [0, rect.height < folded ? 1 : 0.72, 1],
              colors: [
                Colors.white,
                Colors.white,
                Colors.white.withValues(alpha: rect.height < folded ? 1 : 0),
              ],
            ).createShader(rect),
            child: ClipRect(
              child: OverflowBox(
                alignment: Alignment.topCenter,
                maxHeight: double.infinity,
                child: _Measured(child: widget.child),
              ),
            ),
          ),
        ),
        Builder(
          builder: (context) {
            final tall = (_Measured.heightOf(context) ?? 0) > folded;
            if (!tall) return const SizedBox.shrink();
            return LearningFocusFrame(
              child: TextButton.icon(
                style: TextButton.styleFrom(
                  padding: EdgeInsets.zero,
                  side: BorderSide.none,
                  foregroundColor: colors.onSurfaceVariant,
                  visualDensity: VisualDensity.compact,
                ),
                onPressed: () => setState(() => _open = true),
                icon: Icon(AppIcons.caretDown, size: 14),
                label: Text(tr('All meanings')),
              ),
            );
          },
        ),
      ],
    );
  }
}

/// Reports its child's height to the [_Fold] above it.
class _Measured extends SingleChildRenderObjectWidget {
  const _Measured({super.child});

  static double? heightOf(BuildContext context) =>
      context.findAncestorStateOfType<_FoldState>()?._height;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderMeasured(context.findAncestorStateOfType<_FoldState>()!);

  @override
  void updateRenderObject(BuildContext context, _RenderMeasured renderObject) =>
      renderObject.fold = context.findAncestorStateOfType<_FoldState>()!;
}

class _RenderMeasured extends RenderProxyBox {
  _RenderMeasured(this.fold);

  _FoldState fold;

  @override
  void performLayout() {
    super.performLayout();
    final height = size.height;
    if (fold._height != height) {
      fold._height = height;
      // Known only after layout: the button under the fold follows.
      SchedulerBinding.instance.addPostFrameCallback((_) {
        if (fold.mounted) fold._measured();
      });
    }
  }
}

/// Context line quoted inside the card, styled as a quiet inset note.
class _SentenceContext extends StatelessWidget {
  const _SentenceContext({
    required this.controller,
    required this.sentence,
    required this.language,
    this.translation,
  });

  final AppController controller;
  final String sentence;
  final String language;
  final String? translation;

  @override
  Widget build(BuildContext context) {
    if (sentence.isEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final tv = Device.tv;
    return Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colors.surfaceContainer,
          borderRadius: context.controlRadius,
          border: BorderDirectional(start: BorderSide(color: colors.primary, width: 3)),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                sentence,
                style: (tv ? context.text.bodyLarge : context.text.bodyMedium)
                    ?.merge(languageStyle(language)),
              ),
              if (controller.mainSubtitleAutomatic) ...[
                const SizedBox(height: Space.xxs),
                Text(
                  tr('Auto-generated subtitles: a word may be misheard'),
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ],
              if (translation != null && translation!.isNotEmpty) ...[
                const SizedBox(height: Space.xs),
                Text(
                  translation!,
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Today's free word cards are used up: the moment a learner most wants
/// the pack, so its price and the way to buy it are right here.
Future<void> _trialUsedUp(BuildContext context, AppController controller) => showLearningLocked(
      context,
      controller.learning,
      title: tr("Today's {0} free word lookups are used up", [Learning.trialPerDay]),
      lead: tr('More tomorrow.'),
    );

/// How many videos the word, being learnt, was heard in: seeing it
/// come up again is part of learning it.
class _SeenNote extends StatelessWidget {
  const _SeenNote({required this.token});

  final WordToken token;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: videoDifficulty,
        builder: (context, _) {
          final videos = videoDifficulty.videosWith(KnownWords.tokenKey(token));
          if (videos < 2) return const SizedBox.shrink();
          return Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Text(
              tr('Heard in {0} videos', [videos]),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
            ),
          );
        },
      );
}

class _TrialNote extends StatelessWidget {
  const _TrialNote({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    if (learning.licensed) return const SizedBox.shrink();
    final colors = context.colors;
    // Near the end of the trial the note says so plainly, with the
    // pre-sale's last day, while the learner is in the middle of using it.
    final ending = learning.unlocked && learning.trialTotalLeft <= 10;
    final until = learningPresaleDeadline();
    final note = Padding(
      padding: const EdgeInsets.only(top: Space.m),
      child: Text(
        [
          learning.unlocked
              ? learning.trialTotalLeft == 0
                  ? tr('This is the last free trial lookup')
                  : tr('Free trial: {0} word lookups left with everything on',
                      [learning.trialTotalLeft])
              : tr(
                  '{0} free lookups left today · the learning pack has no limit',
                  [learning.trialLeft],
                ),
          if (ending && until != null) until,
        ].join(' · '),
        style: context.text.bodySmall?.copyWith(
          color: ending ? colors.primary : colors.onSurfaceVariant,
          fontWeight: ending ? FontWeight.w600 : null,
        ),
      ),
    );
    return ending ? Entrance(scale: 0.98, child: note) : note;
  }
}

class _WordCard extends StatelessWidget {
  const _WordCard({
    required this.controller,
    required this.dictionary,
    required this.token,
    required this.sentence,
    required this.translation,
    required this.at,
  });

  final AppController controller;
  final ChineseDictionary dictionary;
  final WordToken token;
  final String sentence;
  final String? translation;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final word = token.text;
    // The reading shown above the word first: 看 kàn before kān.
    final found = dictionary.lookup(word);
    String plain(String s) => s.toLowerCase().replaceAll(' ', '');
    final heard = token.reading == null ? null : plain(token.reading!);
    final entries = heard == null
        ? found
        : [
            ...found.where((e) => plain(e.marked) == heard),
            ...found.where((e) => plain(e.marked) != heard),
          ];
    final chars = word.runes.map(String.fromCharCode).toList();
    final book = controller.learning.book;

    Widget entryWidget(ChineseEntry e, {int senses = 8}) {
      final other = word == e.simplified ? e.traditional : e.simplified;
      return Padding(
        padding: const EdgeInsets.only(bottom: Space.m),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: e.marked,
                    style: theme.textTheme.titleSmall!.copyWith(color: colors.onSurfaceVariant),
                  ),
                  if (other != word)
                    TextSpan(
                      text: '  $other',
                      style: theme.textTheme.bodySmall!.copyWith(color: colors.onSurfaceVariant),
                    ),
                ],
              ),
            ),
            const SizedBox(height: Space.xxs),
            for (final (i, sense) in e.senses.take(senses).indexed)
              Text('${i + 1}. $sense', style: _meaningBodyStyle(context)),
          ],
        ),
      );
    }

    return _CardShell(
      title: _CardHeader(
        controller: controller,
        token: token,
        speakText: word,
        copyTextValue: word,
        language: 'zh',
        wordWidget: SelectableText(word, style: _headStyle(theme, 'zh')),
      ),
      tvQuickActions: [
        _SpeakButton(controller: controller, text: word, language: 'zh', labelled: true),
        _KnownButton(controller: controller, token: token, labelled: true),
      ],
      content: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (entries.isEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.m),
                child: Text(
                  tr('Not in the dictionary'),
                  style: TextStyle(color: colors.onSurfaceVariant),
                ),
              ),
            for (final e in entries) entryWidget(e),
            if (chars.length > 1) ...[
              const Divider(height: Space.l),
              for (final c in chars)
                for (final e in dictionary.lookup(c).take(2))
                  Padding(
                    padding: const EdgeInsets.only(bottom: Space.s),
                    child: Text.rich(
                      TextSpan(
                        children: [
                          TextSpan(text: '$c  ', style: theme.textTheme.titleMedium),
                          TextSpan(
                            text: '${e.marked}  ',
                            style: TextStyle(color: colors.onSurfaceVariant),
                          ),
                          TextSpan(
                            text: e.senses.take(3).join('; '),
                            style: theme.textTheme.bodySmall,
                          ),
                        ],
                      ),
                    ),
                  ),
            ],
            _SentenceContext(
              controller: controller,
              sentence: sentence,
              translation: translation,
              language: 'zh',
            ),
            _SeenNote(token: token),
            _TrialNote(learning: controller.learning),
          ],
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null)
          _AddToBookAction(
            controller: controller,
            book: book,
            language: 'zh',
            head: word,
            at: at,
            buildWord: (playing) => VocabularyWord(
              word: word,
              language: 'zh',
              reading: token.reading ?? (entries.isEmpty ? '' : entries.first.marked),
              meaning: entries.isEmpty ? '' : entries.first.senses.take(4).join('; '),
              sentence: sentence,
              translation: translation ?? '',
              videoId: playing?.id ?? '',
              videoTitle: playing?.title ?? '',
              at: at,
              added: DateTime.now(),
            ),
          ),
      ],
    );
  }
}

class _EnglishCard extends StatelessWidget {
  const _EnglishCard({
    required this.controller,
    required this.dictionary,
    required this.token,
    required this.sentence,
    required this.translation,
    required this.wordContext,
    required this.at,
  });

  final AppController controller;
  final EnglishDictionary dictionary;
  final WordToken token;
  final String sentence;
  final String? translation;
  final WordContext wordContext;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final entries = [for (final e in dictionary.lookup(token.key)) wordContext.rankedEnglish(e)];
    final phrases = [
      for (final p in wordContext.phrases) (head: p.head, entry: EnglishEntry.parse(p.line)),
    ];
    final head = entries.isEmpty ? token.key : entries.last.word;
    final book = controller.learning.book;
    final beside = _Anchored.of(context);
    final phonetic =
        entries.map((e) => e.phonetic).firstWhere((p) => p.isNotEmpty, orElse: () => '');

    return _CardShell(
      title: _CardHeader(
        controller: controller,
        token: token,
        speakText: token.key,
        copyTextValue: token.key,
        language: 'en',
        level: entries.map((e) => e.cefr).firstWhere((c) => c.isNotEmpty, orElse: () => ''),
        wordWidget: !beside || phonetic.isEmpty
            ? SelectableText(token.text, style: _headStyle(theme, 'en'))
            : Text.rich(
                TextSpan(
                  children: [
                    TextSpan(text: token.text, style: _headStyle(theme, 'en')),
                    TextSpan(
                      text: '  /$phonetic/',
                      style: theme.textTheme.bodyMedium!.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ],
                ),
              ),
      ),
      tvQuickActions: [
        _SpeakButton(controller: controller, text: token.key, language: 'en', labelled: true),
        _KnownButton(controller: controller, token: token, labelled: true),
      ],
      content: beside && entries.isNotEmpty
          ? _BesideMeanings(
              entries: entries,
              meanings: controller.learning.meanings,
              token: token,
              phrases: [
                for (final p in phrases)
                  (
                    head: p.head,
                    lines: _firstMeanings(
                      controller.learning.meanings,
                      p.entry.meanings,
                      p.entry.english,
                    ),
                  ),
              ],
            )
          : SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final p in phrases)
                    _PhraseBlock(
                      head: p.head,
                      meanings: controller.learning.meanings,
                      chinese: p.entry.meanings,
                      english: p.entry.english,
                    ),
                  if (entries.isEmpty && phrases.isEmpty)
                    Padding(
                      padding: const EdgeInsets.only(bottom: Space.m),
                      child: Text(
                        tr('Not in the dictionary'),
                        style: TextStyle(color: colors.onSurfaceVariant),
                      ),
                    ),
                  for (final e in entries)
                    Padding(
                      padding: const EdgeInsets.only(bottom: Space.m),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          if (!_sameHead(entries.length, e.word, token.text) ||
                              e.phonetic.isNotEmpty)
                            Text.rich(
                              TextSpan(
                                children: [
                                  if (!_sameHead(entries.length, e.word, token.text))
                                    TextSpan(
                                      text: '${e.word}  ',
                                      style: theme.textTheme.titleMedium,
                                    ),
                                  if (e.phonetic.isNotEmpty)
                                    TextSpan(
                                      text: '/${e.phonetic}/',
                                      style: TextStyle(color: colors.onSurfaceVariant),
                                    ),
                                ],
                              ),
                            ),
                          if (e.tags.isNotEmpty || e.cefr.isNotEmpty || e.collins > 0)
                            Padding(
                              padding: const EdgeInsets.only(top: Space.xs, bottom: Space.xxs),
                              child: Wrap(
                                spacing: Space.xs,
                                runSpacing: Space.xs,
                                crossAxisAlignment: WrapCrossAlignment.center,
                                children: [
                                  if (EnglishEntry.preferCefr && e.cefr.isNotEmpty)
                                    _Tag('CEFR ${e.cefr}')
                                  else
                                    for (final tag in e.tags) _Tag(englishLevelName(tag)),
                                  if (e.collins > 0)
                                    ExcludeSemantics(
                                      child: Text(
                                        '${'★' * e.collins}${'☆' * (5 - e.collins)}',
                                        style: TextStyle(
                                          color: colors.onSurfaceVariant,
                                          fontSize: 12,
                                        ),
                                      ),
                                    ),
                                ],
                              ),
                            ),
                          const SizedBox(height: Space.xxs),
                          ..._meaningLines(
                            context,
                            controller.learning.meanings,
                            e.meanings,
                            e.english,
                            chineseNote: e.chineseReference
                                ? tr(
                                    'Reference translation, matched by spelling: may not fit this sense',
                                  )
                                : null,
                          ),
                          if (e.namedForms.isNotEmpty)
                            Padding(
                              padding: const EdgeInsets.only(top: Space.xs),
                              child: Text(
                                e.namedForms.map((f) => '${tr(f.$1)} ${f.$2}').join(' · '),
                                style: theme.textTheme.bodySmall!.copyWith(
                                  color: colors.onSurfaceVariant,
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  _SentenceContext(
                    controller: controller,
                    sentence: sentence,
                    translation: translation,
                    language: 'en',
                  ),
                  _SeenNote(token: token),
                  _TrialNote(learning: controller.learning),
                ],
              ),
            ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          _AddToBookAction(
            controller: controller,
            book: book,
            language: 'en',
            head: head,
            at: at,
            buildWord: (playing) {
              final entry = entries.last;
              return VocabularyWord(
                word: head,
                language: 'en',
                reading: entry.phonetic.isEmpty ? '' : '/${entry.phonetic}/',
                meaning: (entry.meanings.isNotEmpty &&
                            controller.learning.meanings != MeaningLanguage.english
                        ? entry.meanings
                        : entry.english)
                    .take(3)
                    .join('; '),
                sentence: sentence,
                translation: translation ?? '',
                videoId: playing?.id ?? '',
                videoTitle: playing?.title ?? '',
                at: at,
                added: DateTime.now(),
              );
            },
          ),
      ],
    );
  }
}

class _JapaneseCard extends StatelessWidget {
  const _JapaneseCard({
    required this.controller,
    required this.dictionary,
    required this.token,
    required this.sentence,
    required this.translation,
    required this.at,
  });

  final AppController controller;
  final JapaneseDictionary dictionary;
  final WordToken token;
  final String sentence;
  final String? translation;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final matches = dictionary.lookUpInflected(token.key);
    final all = [
      for (final (match, list) in matches)
        for (final e in list) (match.base, e),
    ].take(6).toList();
    // Entries the word is the usual spelling of come in full; rare spellings
    // sit as one quiet line below so the word meant is not lost among them.
    bool usual(String base, JapaneseEntry e) =>
        e.headword == base || (e.kanji.isEmpty && e.kana.first == base);
    final entries = [
      for (final (base, e) in all)
        if (usual(base, e)) e,
    ];
    final aside = entries.isEmpty
        ? const <JapaneseEntry>[]
        : [
            for (final (base, e) in all)
              if (!usual(base, e)) e,
          ];
    if (entries.isEmpty) entries.addAll([for (final (_, e) in all) e]);
    final firstMatch = matches.isEmpty ? null : matches.first.$1;
    final head = entries.isEmpty ? token.key : entries.first.headword;
    final book = controller.learning.book;

    return _CardShell(
      title: _CardHeader(
        controller: controller,
        token: token,
        speakText: head,
        copyTextValue: head,
        language: 'ja',
        above: token.reading == null
            ? null
            : Text(
                token.reading!,
                style: theme.textTheme.bodyMedium!.copyWith(color: colors.onSurfaceVariant),
              ),
        wordWidget: SelectableText(token.text, style: _headStyle(theme, 'ja')),
      ),
      tvQuickActions: [
        _SpeakButton(controller: controller, text: head, language: 'ja', labelled: true),
        _KnownButton(controller: controller, token: token, labelled: true),
      ],
      content: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (firstMatch != null && firstMatch.steps.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.s),
                child: Text(
                  '${firstMatch.base} ← ${firstMatch.steps.reversed.join(' · ')}',
                  style: theme.textTheme.bodySmall!.copyWith(color: colors.onSurfaceVariant),
                ),
              ),
            if (entries.isEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.m),
                child: Text(
                  tr('Not in the dictionary'),
                  style: TextStyle(color: colors.onSurfaceVariant),
                ),
              ),
            for (final e in entries)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.m),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    // One entry spelt and read as the title says: nothing to add.
                    if (!_sameHead(entries.length, e.headword, token.text) ||
                        e.kana.take(3).join('・') != (token.reading ?? e.kana.first))
                      Text.rich(
                        TextSpan(
                          children: [
                            TextSpan(text: e.headword, style: theme.textTheme.titleMedium),
                            TextSpan(
                              text: '  ${e.kana.take(3).join('・')}',
                              style: TextStyle(color: colors.onSurfaceVariant),
                            ),
                          ],
                        ),
                      ),
                    const SizedBox(height: Space.xxs),
                    ..._meaningLines(
                      context,
                      controller.learning.meanings,
                      e.chinese,
                      [for (final (i, sense) in e.senses.indexed) '${i + 1}. $sense'],
                    ),
                  ],
                ),
              ),
            for (final e in aside)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.s),
                child: Text(
                  '${e.headword} ${e.kana.first} · ${(e.chinese.isNotEmpty && controller.learning.meanings != MeaningLanguage.english ? e.chinese : e.senses).firstOrNull ?? ''}',
                  style: theme.textTheme.bodySmall!.copyWith(color: colors.onSurfaceVariant),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            _SentenceContext(
              controller: controller,
              sentence: sentence,
              translation: translation,
              language: 'ja',
            ),
            const SizedBox(height: Space.s),
            Text(
              entries.any((e) => e.chinese.isNotEmpty)
                  ? tr('From JMdict (EDRDG) with Chinese from Wiktionary and WikDict, CC BY-SA')
                  : tr('From JMdict (EDRDG), CC BY-SA 4.0'),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            _SeenNote(token: token),
            _TrialNote(learning: controller.learning),
          ],
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          _AddToBookAction(
            controller: controller,
            book: book,
            language: 'ja',
            head: head,
            at: at,
            buildWord: (playing) {
              final entry = entries.first;
              return VocabularyWord(
                word: head,
                language: 'ja',
                reading: entry.kana.first,
                meaning: (entry.chinese.isNotEmpty &&
                            controller.learning.meanings != MeaningLanguage.english
                        ? entry.chinese
                        : entry.senses)
                    .take(3)
                    .join('; '),
                sentence: sentence,
                translation: translation ?? '',
                videoId: playing?.id ?? '',
                videoTitle: playing?.title ?? '',
                at: at,
                added: DateTime.now(),
              );
            },
          ),
      ],
    );
  }
}

/// An exam list's name or level on a word card.
class _Tag extends StatelessWidget {
  const _Tag(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: Space.xs + Space.xxs, vertical: 1),
      decoration: BoxDecoration(
        color: colors.onSurface.withValues(alpha: 0.05),
        border: Border.all(color: colors.outlineVariant),
        borderRadius: BorderRadius.circular(Radii.s),
      ),
      child: Text(
        text,
        style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant),
      ),
    );
  }
}

/// A word from a Wiktionary dictionary: Chinese meanings where the
/// Chinese Wiktionary has them, then English ones.
class _WiktionaryCard extends StatelessWidget {
  const _WiktionaryCard({
    required this.controller,
    required this.dictionary,
    required this.token,
    required this.sentence,
    required this.translation,
    required this.wordContext,
    required this.at,
  });

  final AppController controller;
  final WiktionaryDictionary dictionary;
  final WordToken token;
  final String sentence;
  final String? translation;
  final WordContext wordContext;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final language = dictionary.language;
    final all = dictionary.lookup(token.key);
    // A form with no meaning of its own shows only as a note on its word.
    final entries = [
      for (final e in all)
        if (e.hasMeanings) wordContext.rankedWiktionary(e),
    ];
    final phrases = [for (final p in wordContext.phrases) WiktionaryEntry.parse(p.line)]
        .where((e) => e.hasMeanings)
        .toList();
    final formOf = {
      ...all.where((e) => e.form && e.hasMeanings).map((e) => e.word),
      ...all.where((e) => !e.hasMeanings).expand((e) => e.lemmas),
    };
    final head = entries.isEmpty ? token.key : entries.first.word;
    final book = controller.learning.book;

    return _CardShell(
      title: _CardHeader(
        controller: controller,
        token: token,
        speakText: token.key,
        copyTextValue: token.key,
        language: language,
        above: token.reading == null
            ? null
            : Text(
                token.reading!,
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
              ),
        wordWidget: SelectableText(token.text, style: _headStyle(theme, language)),
      ),
      tvQuickActions: [
        _SpeakButton(controller: controller, text: token.key, language: language, labelled: true),
        _KnownButton(controller: controller, token: token, labelled: true),
      ],
      content: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final p in phrases)
              _PhraseBlock(
                head: p.word,
                meanings: controller.learning.meanings,
                chinese: p.chinese,
                english: p.english,
              ),
            if (entries.isEmpty && phrases.isEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.m),
                child: Text(
                  tr('Not in the dictionary'),
                  style: TextStyle(color: colors.onSurfaceVariant),
                ),
              ),
            if (formOf.isNotEmpty && entries.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.s),
                child: Text(
                  tr('A form of {0}', [formOf.join(', ')]),
                  style: theme.textTheme.bodySmall!.copyWith(color: colors.onSurfaceVariant),
                ),
              ),
            for (final e in entries)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.m),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (!_sameHead(entries.length, e.word, token.text) ||
                        (e.reading.isNotEmpty && e.reading != e.word) ||
                        e.ipa.isNotEmpty)
                      Text.rich(
                        TextSpan(
                          children: [
                            if (!_sameHead(entries.length, e.word, token.text))
                              TextSpan(text: '${e.word}  ', style: theme.textTheme.titleMedium),
                            if (e.reading.isNotEmpty && e.reading != e.word)
                              TextSpan(
                                text: '${e.reading}  ',
                                style: TextStyle(color: colors.onSurfaceVariant),
                              ),
                            if (e.ipa.isNotEmpty)
                              TextSpan(
                                text: '/${e.ipa}/',
                                style: TextStyle(color: colors.onSurfaceVariant),
                              ),
                          ],
                        ),
                      ),
                    if (e.level > 0)
                      Padding(
                        padding: const EdgeInsets.only(top: Space.xs),
                        child: _Tag(
                          switch (e.level) {
                            1 => tr('Korean beginner'),
                            2 => tr('Korean intermediate'),
                            _ => tr('Korean advanced'),
                          },
                        ),
                      ),
                    const SizedBox(height: Space.xxs),
                    ..._meaningLines(context, controller.learning.meanings, e.chinese, e.english),
                  ],
                ),
              ),
            _SentenceContext(
              controller: controller,
              sentence: sentence,
              translation: translation,
              language: language,
            ),
            const SizedBox(height: Space.s),
            Text(
              entries.isNotEmpty && entries.every((e) => e.source == 'krdict')
                  ? tr(
                      'From the Korean Basic Dictionary (National Institute of Korean Language), CC BY-SA 2.0 KR',
                    )
                  : entries.any((e) => e.source == 'krdict')
                      ? tr(
                          'From the Korean Basic Dictionary (CC BY-SA 2.0 KR) and Wiktionary (CC BY-SA 4.0)',
                        )
                      : tr('From Wiktionary, CC BY-SA 4.0'),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            _SeenNote(token: token),
            _TrialNote(learning: controller.learning),
          ],
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          _AddToBookAction(
            controller: controller,
            book: book,
            language: language,
            head: head,
            at: at,
            buildWord: (playing) {
              final entry = entries.first;
              return VocabularyWord(
                word: head,
                language: language,
                reading: entry.reading.isNotEmpty
                    ? entry.reading
                    : (entry.ipa.isEmpty ? '' : '/${entry.ipa}/'),
                meaning: (entry.chinese.isNotEmpty &&
                            controller.learning.meanings != MeaningLanguage.english
                        ? entry.chinese
                        : entry.english)
                    .take(3)
                    .join('; '),
                sentence: sentence,
                translation: translation ?? '',
                videoId: playing?.id ?? '',
                videoTitle: playing?.title ?? '',
                at: at,
                added: DateTime.now(),
              );
            },
          ),
      ],
    );
  }
}

/// Shared primary button that saves the looked-up word with its frame and
/// audio clip and transitions smoothly to "In vocabulary book".
class _AddToBookAction extends StatelessWidget {
  const _AddToBookAction({
    required this.controller,
    required this.book,
    required this.language,
    required this.head,
    required this.at,
    required this.buildWord,
  });

  final AppController controller;
  final VocabularyBook book;
  final String language;
  final String head;
  final Duration at;
  final VocabularyWord Function(VideoItem? playing) buildWord;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final phone = Device.phone(context);
    return ListenableBuilder(
      listenable: book,
      builder: (context, _) {
        final kept = book.contains(language, head);
        final baseStyle = _addStyle(context);
        final style = (tv || phone)
            ? baseStyle.copyWith(minimumSize: const WidgetStatePropertyAll(Size(0, Space.huge)))
            : baseStyle;
        return _KeptSwitch(
          child: LearningFocusFrame(
            key: ValueKey(kept),
            child: FilledButton.icon(
              autofocus: tv && !kept,
              style: style,
              icon: Icon(kept ? AppIcons.check : AppIcons.plus, size: tv ? 20 : 18),
              label: Text(kept ? tr('In vocabulary book') : tr('Add to vocabulary book')),
              onPressed: kept
                  ? null
                  : () {
                      Haptics.select();
                      unawaited(_addWord(controller, book, at, buildWord(controller.playing)));
                    },
            ),
          ),
        );
      },
    );
  }
}

/// The word at the top of a card: plain letters in its own script, avoiding
/// display fonts that may force all-caps.
TextStyle _headStyle(ThemeData theme, String language) => theme.textTheme.bodyLarge!
    .copyWith(fontSize: Device.tv ? 30 : 24, fontWeight: FontWeight.w700, height: 1.25)
    .merge(languageStyle(language));

TextStyle? _meaningBodyStyle(BuildContext context) =>
    Device.tv ? context.text.bodyLarge : context.text.bodyMedium;

/// Whether the only entry is spelt as the card's title already shows it.
bool _sameHead(int entries, String headword, String title) =>
    entries == 1 && headword.toLowerCase() == title.toLowerCase();

/// The meanings [meanings] puts first: the chosen language's, or the
/// other's when the word has none in it.
List<String> _firstMeanings(MeaningLanguage meanings, List<String> chinese, List<String> english) =>
    switch (meanings) {
      MeaningLanguage.english => english.isNotEmpty ? english : chinese,
      _ => chinese.isNotEmpty ? chinese : english,
    };

/// A multi-word entry the clicked word is part of, above the word's own
/// meanings: its headword, a small tag, and its meanings.
class _PhraseBlock extends StatelessWidget {
  const _PhraseBlock({
    required this.head,
    required this.meanings,
    required this.chinese,
    required this.english,
  });

  final String head;
  final MeaningLanguage meanings;
  final List<String> chinese;
  final List<String> english;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.m),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: Space.s,
            runSpacing: Space.xs,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(head, style: theme.textTheme.titleMedium),
              _Tag(tr('Phrase')),
            ],
          ),
          const SizedBox(height: Space.xxs),
          ..._meaningLines(context, meanings, chinese, english),
          const Divider(height: Space.l),
        ],
      ),
    );
  }
}

/// A word's meanings as [meanings] asks: the chosen language's, and below
/// Chinese ones a few English ones in muted text; the other language's when
/// the word has none in the chosen one.
List<Widget> _meaningLines(
  BuildContext context,
  MeaningLanguage meanings,
  List<String> chinese,
  List<String> english, {
  String? chineseNote,
}) {
  final main = _meaningBodyStyle(context);
  final aside = context.text.bodySmall!.copyWith(color: context.colors.onSurfaceVariant);
  final first = switch (meanings) {
    MeaningLanguage.english => english.isNotEmpty ? english : chinese,
    _ => chinese.isNotEmpty ? chinese : english,
  };
  final more = meanings == MeaningLanguage.chineseFirst && identical(first, chinese)
      ? english.take(3)
      : const <String>[];
  return [
    if (chineseNote != null && identical(first, chinese) && chinese.isNotEmpty)
      Text(chineseNote, style: aside),
    for (final line in first.take(8)) Text(line, style: main),
    for (final line in more) Text(line, style: aside),
  ];
}

/// 读这个词: the word in the voice chosen in the learning pack's settings.
class _SpeakButton extends StatefulWidget {
  const _SpeakButton({
    required this.controller,
    required this.text,
    required this.language,
    this.labelled = false,
  });

  final AppController controller;
  final String text;
  final String language;
  final bool labelled;

  @override
  State<_SpeakButton> createState() => _SpeakButtonState();
}

class _SpeakButtonState extends State<_SpeakButton> {
  bool _busy = false;

  Future<void> _speak() async {
    setState(() => _busy = true);
    final said = await widget.controller.sayAloud(widget.text, widget.language);
    if (!mounted) return;
    setState(() => _busy = false);
    // A snack bar would sit behind the word card, unseen.
    final message = said.problem ?? said.note;
    if (message != null) {
      await showAppDialog<void>(
        context: context,
        builder: (dialog) => AlertDialog(
          content: Text(message),
          actions: [TextButton(onPressed: () => Navigator.pop(dialog), child: Text(tr('OK')))],
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final unlocked = widget.controller.learning.unlocked;
    if (widget.labelled) {
      return LearningFocusFrame(
        child: OutlinedButton.icon(
          style: OutlinedButton.styleFrom(minimumSize: const Size(0, Space.huge)),
          onPressed: !unlocked
              ? () => unawaited(showLearningLocked(context, widget.controller.learning))
              : (_busy || widget.text.isEmpty ? null : () => unawaited(_speak())),
          icon: _busy
              ? const SizedBox(
                  width: 18,
                  height: 18,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : Icon(unlocked ? AppIcons.speakerHigh : AppIcons.lock, size: 20),
          label: Text(tr('Read aloud')),
        ),
      );
    }

    if (!unlocked) {
      return LearningFocusFrame(
        child: IconButton(
          tooltip: tr('Read aloud: a learning pack feature'),
          icon: Icon(AppIcons.lock, size: 18),
          onPressed: () => unawaited(showLearningLocked(context, widget.controller.learning)),
        ),
      );
    }
    return LearningFocusFrame(
      child: IconButton(
        tooltip: tr('Read aloud'),
        icon: _busy
            ? const SizedBox(
                width: 18,
                height: 18,
                child: CircularProgressIndicator(strokeWidth: 2),
              )
            : Icon(AppIcons.speakerHigh, size: 20),
        onPressed: _busy || widget.text.isEmpty ? null : () => unawaited(_speak()),
      ),
    );
  }
}

/// 听原句 & AI 讲这句: replays the line from the video or opens the AI panel.
class _LineButton extends StatelessWidget {
  const _LineButton({required this.controller, required this.at});

  final AppController controller;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    if (controller.learningLines.isEmpty) return const SizedBox.shrink();
    final tv = Device.tv;
    final phone = Device.phone(context);
    final minHeight = tv || phone ? Space.huge : 0.0;
    final lines = controller.learningLines;
    // The line said at [at], with three before and after it for the AI.
    final i = lines.indexWhere(
      (l) =>
          l.start - const Duration(milliseconds: 300) <= at &&
          at <= l.end + const Duration(milliseconds: 300),
    );
    return Wrap(
      spacing: tv ? Space.m : Space.s,
      runSpacing: tv ? Space.m : Space.s,
      children: [
        if (controller.player != null)
          LearningFocusFrame(
            child: tv
                ? OutlinedButton.icon(
                    style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
                    icon: Icon(AppIcons.playCircle, size: 20),
                    label: Text(tr('Hear the line')),
                    onPressed: () => unawaited(controller.playLineOnce(at)),
                  )
                : TextButton.icon(
                    style: phone ? TextButton.styleFrom(minimumSize: Size(0, minHeight)) : null,
                    icon: Icon(AppIcons.playCircle, size: 16),
                    label: Text(tr('Hear the line')),
                    onPressed: () => unawaited(controller.playLineOnce(at)),
                  ),
          ),
        if (i >= 0)
          LearningFocusFrame(
            child: FilledButton.icon(
              style: (_Anchored.of(context)
                      ? _besideButton(Theme.of(context).colorScheme, ai: true)
                      : LearningStyle.soft(context))
                  .copyWith(
                minimumSize: minHeight > 0 ? WidgetStatePropertyAll(Size(0, minHeight)) : null,
              ),
              icon: Icon(AppIcons.sparkle, size: tv ? 20 : 16),
              label: Text(tr('Explain this line with AI')),
              onPressed: () => unawaited(
                showLineExplanation(
                  context,
                  controller,
                  text: lines[i].text,
                  at: lines[i].start,
                  before: [
                    for (final l in lines.sublist(i < 3 ? 0 : i - 3, i)) l.text,
                  ],
                  after: [
                    for (final l in lines.sublist(
                      i + 1,
                      i + 4 < lines.length ? i + 4 : lines.length,
                    ))
                      l.text,
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// Keeps [word] in [book], and the frame and line it was seen and heard
/// in, for review and Anki. The frame goes first: it is the screen now.
Future<void> _addWord(
  AppController controller,
  VocabularyBook book,
  Duration at,
  VocabularyWord word,
) async {
  await book.add(word);
  await controller.keepWordFrame(word.key, at);
  await controller.keepWordSound(word.key, at);
}

/// An English level as the learner knows it: the Chinese exam with a
/// Chinese interface, else about where it sits on the CEFR scale.
String englishLevelName(EnglishLevel level) =>
    currentLanguage.isChinese || level == EnglishLevel.beyond ? tr(level.label) : '≈ ${level.cefr}';

/// The learner's own English level: where it sits on the CEFR scale,
/// with the Chinese exam beside it for a Chinese interface ("B1+（约四级）").
String englishLearnerLevel(EnglishLevel level) {
  if (level == EnglishLevel.beyond) return tr(level.label);
  return currentLanguage.isChinese
      ? tr('{0} (about {1})', [level.cefr, tr(level.label)])
      : level.cefr;
}

/// 加入生词本, locked: the free trial is over and the pack is not bought.
class _LockedAdd extends StatelessWidget {
  const _LockedAdd({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final phone = Device.phone(context);
    return LearningFocusFrame(
      child: FilledButton.tonalIcon(
        autofocus: tv,
        style: tv || phone ? FilledButton.styleFrom(minimumSize: const Size(0, Space.huge)) : null,
        icon: Icon(AppIcons.lock, size: tv ? 20 : 16),
        label: Text(tr('Add to vocabulary book')),
        onPressed: () => unawaited(showLearningLocked(context, learning)),
      ),
    );
  }
}

/// 加入生词本 turning into 已在生词本: the new button settles gently so the
/// tap is seen to have kept the word.
class _KeptSwitch extends StatelessWidget {
  const _KeptSwitch({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
        duration: learningMotion(context, 200),
        switchInCurve: Curves.easeOutCubic,
        transitionBuilder: (child, animation) => FadeTransition(
          opacity: animation,
          child: ScaleTransition(
            scale: Tween(begin: 0.92, end: 1.0).animate(animation),
            child: child,
          ),
        ),
        child: child,
      );
}

/// The word as the card's heading, with its CEFR level and learning state
/// wrapping gracefully when system text is enlarged.
class _WordHead extends StatelessWidget {
  const _WordHead({
    required this.controller,
    required this.token,
    required this.child,
    this.level = '',
  });

  final AppController controller;
  final WordToken token;
  final Widget child;

  /// The word's CEFR level, shown beside the state chip when available.
  final String level;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book;
    if (book == null || !controller.learning.unlocked) return child;
    final known = knownWordsOf(book);
    final colors = context.colors;
    return ListenableBuilder(
      listenable: Listenable.merge([book, known]),
      builder: (context, _) {
        final (label, color) = known.knows(token)
            ? (tr('Known'), LearningStyle.known(colors))
            : known.learning(token)
                ? (tr('Being learnt'), LearningStyle.learning(colors))
                : (tr('New word'), LearningStyle.unknown(colors));
        return Wrap(
          spacing: Space.s,
          runSpacing: Space.xs,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            child,
            if (level.isNotEmpty) StateChip(level, color: colors.onSurfaceVariant),
            AnimatedSwitcher(
              duration: learningMotion(context, 180),
              child: StateChip(label, key: ValueKey(label), color: color),
            ),
          ],
        );
      },
    );
  }
}

/// 我认识这个词: a known word loses its reading above the subtitles and
/// counts as understood in a video's difficulty.
class _KnownButton extends StatelessWidget {
  const _KnownButton({
    required this.controller,
    required this.token,
    this.labelled = false,
  });

  final AppController controller;
  final WordToken token;
  final bool labelled;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book;
    if (book == null || !controller.learning.unlocked) return const SizedBox.shrink();
    final known = knownWordsOf(book);
    return ListenableBuilder(
      listenable: known,
      builder: (context, _) {
        final marked = known.marks(token);
        if (labelled) {
          return LearningFocusFrame(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(minimumSize: const Size(0, Space.huge)),
              icon: Icon(
                marked ? AppIcons.checkCircleFill : AppIcons.checkCircle,
                size: 20,
                color: marked ? context.colors.primary : null,
              ),
              label: Text(marked ? tr('Known') : tr('Mark as known')),
              onPressed: () {
                Haptics.select();
                unawaited(known.mark(token, !marked));
              },
            ),
          );
        }
        return LearningFocusFrame(
          child: IconButton(
            tooltip: marked
                ? tr('Known: tap to learn it again')
                : tr('I know this word: no reading above it any more'),
            isSelected: marked,
            icon: AnimatedSwitcher(
              duration: learningMotion(context, 180),
              transitionBuilder: (child, animation) =>
                  ScaleTransition(scale: animation, child: child),
              child: Icon(
                marked ? AppIcons.checkCircleFill : AppIcons.checkCircle,
                key: ValueKey(marked),
                size: 20,
                color: marked ? context.colors.primary : null,
              ),
            ),
            onPressed: () {
              Haptics.select();
              unawaited(known.mark(token, !marked));
            },
          ),
        );
      },
    );
  }
}

/// Compact anchored English meanings: a Meaning tag and the first meanings
/// on two lines, exam levels after, and an expand toggle for the rest.
class _BesideMeanings extends StatefulWidget {
  const _BesideMeanings({
    required this.entries,
    required this.meanings,
    required this.token,
    this.phrases = const [],
  });

  final List<EnglishEntry> entries;
  final MeaningLanguage meanings;
  final WordToken token;

  /// The multi-word entries the word is part of, each with its meanings.
  final List<({String head, List<String> lines})> phrases;

  @override
  State<_BesideMeanings> createState() => _BesideMeaningsState();
}

class _BesideMeaningsState extends State<_BesideMeanings> {
  bool _all = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final lines = [
      for (final e in widget.entries)
        ...switch (widget.meanings) {
          MeaningLanguage.english => e.english.isNotEmpty ? e.english : e.meanings,
          _ => e.meanings.isNotEmpty ? e.meanings : e.english,
        },
    ];
    final e = widget.entries.last;
    final levels = [
      if (EnglishEntry.preferCefr && e.cefr.isNotEmpty)
        'CEFR ${e.cefr}'
      else
        for (final tag in e.tags) englishLevelName(tag),
    ];
    final short = lines.take(3).join('；');

    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          const SizedBox(height: Space.xs),
          for (final p in widget.phrases)
            Padding(
              padding: const EdgeInsets.only(bottom: Space.xs),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: Space.xxs, end: Space.s),
                    child: _Tag(tr('Phrase')),
                  ),
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        children: [
                          TextSpan(
                            text: '${p.head}  ',
                            style: const TextStyle(fontWeight: FontWeight.w600),
                          ),
                          TextSpan(text: p.lines.take(2).join('；')),
                        ],
                      ),
                      maxLines: _all ? null : 2,
                      overflow: _all ? null : TextOverflow.ellipsis,
                      style: theme.textTheme.bodyMedium,
                    ),
                  ),
                ],
              ),
            ),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Container(
                margin: const EdgeInsetsDirectional.only(top: Space.xxs, end: Space.s),
                padding: const EdgeInsets.symmetric(
                  horizontal: Space.xs + Space.xxs,
                  vertical: Space.xxs,
                ),
                decoration: BoxDecoration(
                  color: colors.onSurface.withValues(alpha: 0.08),
                  borderRadius: BorderRadius.circular(Radii.s),
                ),
                child: Text(
                  tr('Meaning'),
                  style: theme.textTheme.labelSmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ),
              Expanded(
                child: Text(
                  short,
                  maxLines: _all ? null : 2,
                  overflow: _all ? null : TextOverflow.ellipsis,
                  style: theme.textTheme.bodyMedium,
                ),
              ),
            ],
          ),
          if (_all)
            for (final line in lines.skip(3))
              Padding(
                padding: const EdgeInsets.only(top: Space.xxs),
                child: Text(
                  line,
                  style: theme.textTheme.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ),
          const SizedBox(height: Space.s),
          Wrap(
            spacing: Space.xs,
            runSpacing: Space.xs,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final l in levels) _Tag(l),
              if (lines.length > 3)
                LearningFocusFrame(
                  child: TextButton(
                    style: TextButton.styleFrom(
                      visualDensity: VisualDensity.compact,
                      side: BorderSide.none,
                      foregroundColor: colors.onSurfaceVariant,
                    ),
                    onPressed: () => setState(() => _all = !_all),
                    child: Text(_all ? tr('Fewer meanings') : tr('All meanings')),
                  ),
                ),
            ],
          ),
          _SeenNote(token: widget.token),
        ],
      ),
    );
  }
}

/// The little arrow from a word card to its word: under the card when it
/// is above the word, over it when below, in the card's own colours.
class _Pointer extends CustomPainter {
  _Pointer(this.at, this.fill, this.edge) : super(repaint: at);

  final ValueNotifier<(double, bool)?> at;
  final Color fill;
  final Color edge;

  static const _half = 9.0;
  static const _depth = 8.0;

  @override
  void paint(Canvas canvas, Size size) {
    final value = at.value;
    if (value == null) return;
    final (x0, above) = value;
    if (size.width < 2 * (Radii.xl + _half)) return;
    final x = x0.clamp(Radii.xl + _half, size.width - Radii.xl - _half);
    final y = above ? size.height : 0.0;
    final tip = above ? y + _depth : y - _depth;
    final edgePath = Path()
      ..moveTo(x - _half, y)
      ..lineTo(x, tip)
      ..lineTo(x + _half, y);
    canvas.drawPath(Path.from(edgePath)..close(), Paint()..color = fill);
    canvas.drawPath(
      edgePath,
      Paint()
        ..color = edge
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1,
    );
  }

  @override
  bool shouldRepaint(_Pointer old) => old.fill != fill || old.edge != edge;
}

/// 加入生词本: the screen's one main action in a dialog or sheet; beside the
/// word, one of the row of equal outlined buttons.
ButtonStyle _addStyle(BuildContext context) {
  final colors = Theme.of(context).colorScheme;
  return _Anchored.of(context) ? _besideButton(colors) : LearningStyle.action(context);
}

/// A button in the row under a card beside the word: outlined, neutral,
/// the AI one edged in the learning green.
ButtonStyle _besideButton(ColorScheme colors, {bool ai = false}) {
  final edge = ai ? LearningStyle.learning(colors) : colors.outlineVariant;
  return FilledButton.styleFrom(
    backgroundColor:
        ai ? LearningStyle.learning(colors).withValues(alpha: 0.10) : Colors.transparent,
    foregroundColor: colors.onSurface,
    disabledBackgroundColor: Colors.transparent,
    disabledForegroundColor: colors.onSurfaceVariant,
    side: BorderSide(color: edge, width: ai ? 1.5 : 1),
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(Radii.m)),
    padding: const EdgeInsets.symmetric(horizontal: Space.m),
    visualDensity: VisualDensity.compact,
  );
}
