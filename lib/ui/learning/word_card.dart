import 'dart:async';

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
import '../app_icons.dart';
import '../motion.dart';
import '../theme.dart' show Radii, Space;
import 'learning_page.dart' show learningPresaleDeadline, showLearningLocked;
import 'learning_style.dart';
import 'line_explanation.dart' show showLineExplanation;

/// The dictionary entries for [token], from a line heard at [at]: its
/// readings and meanings, its characters, and a button that keeps it in
/// the vocabulary book with the line. The video waits while it is open.
/// On a computer it opens beside the word, at [anchor] on screen, so the
/// picture and the line stay in sight; without one, in the middle.
Future<void> showWordCard(BuildContext context, AppController controller, WordToken token,
    {required String sentence, String? translation, Duration? at, Rect? anchor}) async {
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
  // A saved word opened again while watching was not remembered after all:
  // it comes back in today's review.
  if (learning.book case final book?) {
    // Opening a meaning says the word was not quite known: for the
    // learner model only, never for the review schedule.
    unawaited(learnerModelOf(book).note(KnownWords.tokenKey(token), LearnerSign.lookup));
  }
  if (learning.book case final book? when learning.unlocked) {
    final reviews = reviewStoreOf(book);
    for (final word in {token.text, token.key, token.key.toLowerCase()}) {
      if (book.contains(language, word)) {
        unawaited(
            reviews.load().then((_) => reviews.lookedUpAgain('$language:$word', DateTime.now())));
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
  final here = WordContext.of(learning, token, sentence,
      translation: translation,
      around: neighbouringLines(controller.learningLines, sentence, when));
  Widget card(BuildContext context) => switch (language) {
        'zh' => _WordCard(
            controller: controller,
            dictionary: learning.chinese!,
            token: token,
            sentence: sentence,
            translation: translation,
            at: when),
        'ja' => _JapaneseCard(
            controller: controller,
            dictionary: learning.japanese!,
            token: token,
            sentence: sentence,
            translation: translation,
            at: when),
        'en' => _EnglishCard(
            controller: controller,
            dictionary: learning.english!,
            token: token,
            sentence: sentence,
            translation: translation,
            wordContext: here,
            at: when),
        _ => _WiktionaryCard(
            controller: controller,
            dictionary: learning.wiktionary(language)!,
            token: token,
            sentence: sentence,
            translation: translation,
            wordContext: here,
            at: when),
      };
  if (Device.phone(context)) {
    // On a phone the card rises from the bottom, within the thumb's
    // reach, and stops short of the top so the paused picture stays in
    // sight; back, a tap above it, a swipe down or Close puts it away.
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      useSafeArea: true,
      constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.62),
      builder: card,
    );
  } else if (anchor != null) {
    await showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: tr('Close'),
      barrierColor: const Color(0x1F000000),
      transitionDuration: Motion.of(Ease.fade),
      transitionBuilder: (context, animation, _, child) {
        final eased = CurvedAnimation(parent: animation, curve: Ease.curve, reverseCurve: Ease.out);
        return FadeTransition(
            opacity: eased,
            child: ScaleTransition(
                scale: Tween(begin: 0.96, end: 1.0).animate(eased),
                alignment: Alignment.bottomCenter,
                child: child));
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
    await showDialog<void>(context: context, builder: card);
  }
  if (learning.closeTrialCard() && context.mounted) {
    // Told once, as it happens, rather than at the next lookup.
    await showLearningLocked(context, learning,
        title: tr('The free trial is over'),
        lead: tr('From now on, {0} free word lookups a day.', [Learning.trialPerDay]));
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
  static const _edge = 8.0;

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

/// A word card's frame: a card beside the word or a dialog in the middle
/// on a computer or tablet, the body of a bottom sheet on a phone.
class _CardShell extends StatelessWidget {
  const _CardShell({required this.title, required this.content, required this.actions});

  final Widget title;
  final Widget content;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    if (_Anchored.of(context)) {
      // Beside the word, as both drawings have it: compact, the word and a
      // close button on top, the meanings folded to a few lines, and one
      // row of small buttons; Close is the corner's ×.
      final colors = theme.colorScheme;
      final row = [
        for (final a in actions)
          if (a is! _CloseAction) a
      ];
      final pointer = _Anchored.pointerOf(context)!;
      return CustomPaint(
        foregroundPainter: _Pointer(
            pointer, colors.surfaceContainerHigh, colors.outlineVariant.withValues(alpha: 0.6)),
        child: DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(Radii.xl),
            boxShadow: const [
              BoxShadow(color: Color(0x66000000), blurRadius: 28, offset: Offset(0, 10)),
            ],
          ),
          child: Material(
            color: colors.surfaceContainerHigh,
            clipBehavior: Clip.antiAlias,
            shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(Radii.xl),
                side: BorderSide(color: colors.outlineVariant.withValues(alpha: 0.6))),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 440),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(Space.l, Space.s, Space.s, Space.m),
                child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Row(children: [
                        Expanded(
                            child: DefaultTextStyle.merge(
                                style: theme.textTheme.titleLarge, child: title)),
                        IconButton(
                          tooltip: tr('Close'),
                          visualDensity: VisualDensity.compact,
                          icon: Icon(AppIcons.x, size: 16),
                          onPressed: () => Navigator.pop(context),
                        ),
                      ]),
                      Flexible(
                          child: Padding(
                              padding: const EdgeInsetsDirectional.only(end: Space.s),
                              child: content is _BesideMeanings ? content : _Fold(child: content))),
                      const SizedBox(height: Space.s),
                      Padding(
                        padding: const EdgeInsetsDirectional.only(end: Space.s),
                        child: Theme(
                          data: theme.copyWith(
                            visualDensity: VisualDensity.compact,
                            textButtonTheme: TextButtonThemeData(
                              style: TextButton.styleFrom(
                                foregroundColor: colors.onSurface,
                                side: BorderSide(color: colors.outlineVariant),
                                shape: RoundedRectangleBorder(
                                    borderRadius: BorderRadius.circular(Radii.m)),
                                padding: const EdgeInsets.symmetric(horizontal: Space.m),
                              ),
                            ),
                          ),
                          child: Wrap(spacing: Space.s, runSpacing: Space.s, children: row),
                        ),
                      ),
                    ]),
              ),
            ),
          ),
        ),
      );
    }
    if (!Device.phone(context)) {
      return AlertDialog(title: title, content: content, actions: actions);
    }
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 0, 12, 8),
      child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            DefaultTextStyle.merge(style: theme.textTheme.headlineSmall, child: title),
            const SizedBox(height: 8),
            Flexible(child: Padding(padding: const EdgeInsets.only(right: 8), child: content)),
            const SizedBox(height: 8),
            OverflowBar(
                alignment: MainAxisAlignment.end,
                spacing: 8,
                overflowAlignment: OverflowBarAlignment.end,
                children: actions),
          ]),
    );
  }
}

/// The card's Close button; beside the word it becomes the corner's ×.
class _CloseAction extends StatelessWidget {
  const _CloseAction();

  @override
  Widget build(BuildContext context) =>
      TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Close')));
}

/// A card's meanings folded to a few lines beside the word, so it stays
/// small over the video; a tap opens them all.
class _Fold extends StatefulWidget {
  const _Fold({required this.child});
  final Widget child;

  @override
  State<_Fold> createState() => _FoldState();
}

class _FoldState extends State<_Fold> {
  static const _folded = 132.0;
  bool _open = false;
  double? _height;

  void _measured() => setState(() {});

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    if (_open) return widget.child;
    return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: _folded),
            child: ShaderMask(
              blendMode: BlendMode.dstIn,
              shaderCallback: (rect) => LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                stops: [0, rect.height < _folded ? 1 : 0.7, 1],
                colors: [
                  Colors.white,
                  Colors.white,
                  Colors.white.withValues(alpha: rect.height < _folded ? 1 : 0)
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
          Builder(builder: (context) {
            final tall = (_Measured.heightOf(context) ?? 0) > _folded;
            if (!tall) return const SizedBox.shrink();
            return TextButton.icon(
              style: TextButton.styleFrom(
                  padding: EdgeInsets.zero,
                  side: BorderSide.none,
                  foregroundColor: colors.onSurfaceVariant,
                  visualDensity: VisualDensity.compact),
              onPressed: () => setState(() => _open = true),
              icon: Icon(AppIcons.caretDown, size: 14),
              label: Text(tr('All meanings')),
            );
          }),
        ]);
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

/// Today's free word cards are used up: the moment a learner most wants
/// the pack, so its price and the way to buy it are right here.
Future<void> _trialUsedUp(BuildContext context, AppController controller) =>
    showLearningLocked(context, controller.learning,
        title: tr("Today's {0} free word lookups are used up", [Learning.trialPerDay]),
        lead: tr('More tomorrow.'));

/// Without the pack: how many free word cards today has left, so the
/// last one is no surprise.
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
            padding: const EdgeInsets.only(top: 8),
            child: Text(tr('Heard in {0} videos', [videos]),
                style: TextStyle(fontSize: 12, color: Theme.of(context).colorScheme.outline)),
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
    final colors = Theme.of(context).colorScheme;
    // Near the end of the trial the note says so plainly, with the
    // pre-sale's last day, while the learner is in the middle of using it.
    final ending = learning.unlocked && learning.trialTotalLeft <= 10;
    final until = learningPresaleDeadline();
    final note = Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Text(
        [
          learning.unlocked
              ? learning.trialTotalLeft == 0
                  ? tr('This is the last free trial lookup')
                  : tr('Free trial: {0} word lookups left with everything on',
                      [learning.trialTotalLeft])
              : tr('{0} free lookups left today · the learning pack has no limit',
                  [learning.trialLeft]),
          if (ending && until != null) until,
        ].join(' · '),
        style: TextStyle(
            fontSize: 11,
            color: ending ? colors.primary : colors.outline,
            fontWeight: ending ? FontWeight.w600 : null),
      ),
    );
    return ending ? Entrance(scale: 0.96, child: note) : note;
  }
}

class _WordCard extends StatelessWidget {
  const _WordCard(
      {required this.controller,
      required this.dictionary,
      required this.token,
      required this.sentence,
      required this.translation,
      required this.at});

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
            ...found.where((e) => plain(e.marked) != heard)
          ];
    final chars = word.runes.map(String.fromCharCode).toList();
    final book = controller.learning.book;
    Widget entry(ChineseEntry e, {int senses = 8}) {
      final other = word == e.simplified ? e.traditional : e.simplified;
      return Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text.rich(TextSpan(children: [
            TextSpan(
                text: e.marked,
                style: theme.textTheme.titleSmall!.copyWith(color: colors.onSurfaceVariant)),
            if (other != word)
              TextSpan(
                  text: '  $other',
                  style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
          ])),
          const SizedBox(height: 2),
          for (final (i, sense) in e.senses.take(senses).indexed)
            Text('${i + 1}. $sense', style: theme.textTheme.bodyMedium),
        ]),
      );
    }

    return _CardShell(
      title: Row(children: [
        Expanded(
            child: _WordHead(
                controller: controller,
                token: token,
                child: SelectableText(word, style: _headStyle(theme, 'zh')))),
        _SpeakButton(controller: controller, text: word, language: 'zh'),
        _KnownButton(controller: controller, token: token),
        IconButton(
          tooltip: tr('Copy'),
          icon: Icon(AppIcons.copy, size: 18),
          onPressed: () => unawaited(Clipboard.setData(ClipboardData(text: word))),
        ),
      ]),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (entries.isEmpty)
                  Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: Text(tr('Not in the dictionary'),
                          style: TextStyle(color: colors.outline))),
                for (final e in entries) entry(e),
                if (chars.length > 1) ...[
                  const Divider(),
                  for (final c in chars)
                    for (final e in dictionary.lookup(c).take(2))
                      Padding(
                        padding: const EdgeInsets.only(bottom: 6),
                        child: Text.rich(TextSpan(children: [
                          TextSpan(text: '$c  ', style: theme.textTheme.titleMedium),
                          TextSpan(
                              text: '${e.marked}  ',
                              style: TextStyle(color: colors.onSurfaceVariant)),
                          TextSpan(
                              text: e.senses.take(3).join('; '), style: theme.textTheme.bodySmall),
                        ])),
                      ),
                ],
                if (sentence.isNotEmpty) ...[
                  const Divider(),
                  Text(sentence, style: theme.textTheme.bodyMedium?.merge(languageStyle('zh'))),
                  if (controller.mainSubtitleAutomatic)
                    Text(tr('Auto-generated subtitles: a word may be misheard'),
                        style: TextStyle(fontSize: 11, color: colors.outline)),
                  if (translation != null && translation!.isNotEmpty)
                    Text(translation!,
                        style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                ],
                _SeenNote(token: token),
                _TrialNote(learning: controller.learning),
              ]),
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null)
          ListenableBuilder(
            listenable: book,
            builder: (context, _) {
              final kept = book.contains('zh', word);
              return _KeptSwitch(
                  child: FilledButton.icon(
                key: ValueKey(kept),
                style: _addStyle(context),
                icon: Icon(kept ? AppIcons.check : AppIcons.plus, size: 18),
                label: Text(kept ? tr('In vocabulary book') : tr('Add to vocabulary book')),
                onPressed: kept
                    ? null
                    : () {
                        final playing = controller.playing;
                        unawaited(_addWord(
                            controller,
                            book,
                            at,
                            VocabularyWord(
                              word: word,
                              language: 'zh',
                              reading:
                                  token.reading ?? (entries.isEmpty ? '' : entries.first.marked),
                              meaning:
                                  entries.isEmpty ? '' : entries.first.senses.take(4).join('; '),
                              sentence: sentence,
                              translation: translation ?? '',
                              videoId: playing?.id ?? '',
                              videoTitle: playing?.title ?? '',
                              at: at,
                              added: DateTime.now(),
                            )));
                      },
              ));
            },
          ),
      ],
    );
  }
}

class _EnglishCard extends StatelessWidget {
  const _EnglishCard(
      {required this.controller,
      required this.dictionary,
      required this.token,
      required this.sentence,
      required this.translation,
      required this.wordContext,
      required this.at});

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
      for (final p in wordContext.phrases) (head: p.head, entry: EnglishEntry.parse(p.line))
    ];
    final head = entries.isEmpty ? token.key : entries.last.word;
    final book = controller.learning.book;
    final beside = _Anchored.of(context);
    final phonetic =
        entries.map((e) => e.phonetic).firstWhere((p) => p.isNotEmpty, orElse: () => '');
    return _CardShell(
      title: Row(children: [
        Expanded(
            child: _WordHead(
                controller: controller,
                token: token,
                level: entries.map((e) => e.cefr).firstWhere((c) => c.isNotEmpty, orElse: () => ''),
                child: !beside || phonetic.isEmpty
                    ? SelectableText(token.text, style: _headStyle(theme, 'en'))
                    : Text.rich(TextSpan(children: [
                        TextSpan(text: token.text, style: _headStyle(theme, 'en')),
                        TextSpan(
                            text: '  /$phonetic/',
                            style: theme.textTheme.bodyMedium!
                                .copyWith(color: colors.onSurfaceVariant)),
                      ])))),
        _SpeakButton(controller: controller, text: token.key, language: 'en'),
        _KnownButton(controller: controller, token: token),
        if (!beside)
          IconButton(
            tooltip: tr('Copy'),
            icon: Icon(AppIcons.copy, size: 18),
            onPressed: () => unawaited(Clipboard.setData(ClipboardData(text: token.key))),
          ),
      ]),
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
                          controller.learning.meanings, p.entry.meanings, p.entry.english)
                    )
                ])
          : SizedBox(
              width: 420,
              child: SingleChildScrollView(
                child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      for (final p in phrases)
                        _PhraseBlock(
                            head: p.head,
                            meanings: controller.learning.meanings,
                            chinese: p.entry.meanings,
                            english: p.entry.english),
                      if (entries.isEmpty && phrases.isEmpty)
                        Padding(
                            padding: const EdgeInsets.only(bottom: 10),
                            child: Text(tr('Not in the dictionary'),
                                style: TextStyle(color: colors.outline))),
                      for (final e in entries)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 10),
                          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                            Text.rich(TextSpan(children: [
                              if (!_sameHead(entries.length, e.word, token.text))
                                TextSpan(text: '${e.word}  ', style: theme.textTheme.titleMedium),
                              if (e.phonetic.isNotEmpty)
                                TextSpan(
                                    text: '/${e.phonetic}/',
                                    style: TextStyle(color: colors.onSurfaceVariant)),
                            ])),
                            if (e.tags.isNotEmpty || e.cefr.isNotEmpty || e.collins > 0)
                              Padding(
                                padding: const EdgeInsets.only(top: 4, bottom: 2),
                                child: Wrap(
                                    spacing: 4,
                                    runSpacing: 4,
                                    crossAxisAlignment: WrapCrossAlignment.center,
                                    children: [
                                      if (EnglishEntry.preferCefr && e.cefr.isNotEmpty)
                                        _Tag('CEFR ${e.cefr}')
                                      else
                                        for (final tag in e.tags) _Tag(englishLevelName(tag)),
                                      if (e.collins > 0)
                                        Text('${'★' * e.collins}${'☆' * (5 - e.collins)}',
                                            style: TextStyle(color: colors.outline, fontSize: 12)),
                                    ]),
                              ),
                            const SizedBox(height: 2),
                            ..._meaningLines(
                                theme, controller.learning.meanings, e.meanings, e.english,
                                chineseNote: e.chineseReference
                                    ? tr(
                                        'Reference translation, matched by spelling: may not fit this sense')
                                    : null),
                            if (e.namedForms.isNotEmpty)
                              Padding(
                                padding: const EdgeInsets.only(top: 4),
                                child: Text(
                                    e.namedForms.map((f) => '${tr(f.$1)} ${f.$2}').join(' · '),
                                    style:
                                        theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                              ),
                          ]),
                        ),
                      if (sentence.isNotEmpty) ...[
                        const Divider(),
                        Text(sentence,
                            style: theme.textTheme.bodyMedium?.merge(languageStyle('en'))),
                        if (controller.mainSubtitleAutomatic)
                          Text(tr('Auto-generated subtitles: a word may be misheard'),
                              style: TextStyle(fontSize: 11, color: colors.outline)),
                        if (translation != null && translation!.isNotEmpty)
                          Text(translation!,
                              style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                      ],
                      _SeenNote(token: token),
                      _TrialNote(learning: controller.learning),
                    ]),
              ),
            ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          ListenableBuilder(
            listenable: book,
            builder: (context, _) {
              final kept = book.contains('en', head);
              final entry = entries.last;
              return _KeptSwitch(
                  child: FilledButton.icon(
                key: ValueKey(kept),
                style: _addStyle(context),
                icon: Icon(kept ? AppIcons.check : AppIcons.plus, size: 18),
                label: Text(kept ? tr('In vocabulary book') : tr('Add to vocabulary book')),
                onPressed: kept
                    ? null
                    : () {
                        final playing = controller.playing;
                        unawaited(_addWord(
                            controller,
                            book,
                            at,
                            VocabularyWord(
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
                            )));
                      },
              ));
            },
          ),
      ],
    );
  }
}

class _JapaneseCard extends StatelessWidget {
  const _JapaneseCard(
      {required this.controller,
      required this.dictionary,
      required this.token,
      required this.sentence,
      required this.translation,
      required this.at});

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
        for (final e in list) (match.base, e)
    ].take(6).toList();
    // Entries the word is the usual spelling of come in full; others, such
    // as 嘱する that JMdict lists 属する as a rare spelling of, in one grey
    // line below, so the word meant is not lost among them.
    bool usual(String base, JapaneseEntry e) =>
        e.headword == base || (e.kanji.isEmpty && e.kana.first == base);
    final entries = [
      for (final (base, e) in all)
        if (usual(base, e)) e
    ];
    final aside = entries.isEmpty
        ? const <JapaneseEntry>[]
        : [
            for (final (base, e) in all)
              if (!usual(base, e)) e
          ];
    if (entries.isEmpty) entries.addAll([for (final (_, e) in all) e]);
    final firstMatch = matches.isEmpty ? null : matches.first.$1;
    final head = entries.isEmpty ? token.key : entries.first.headword;
    final book = controller.learning.book;
    return _CardShell(
      title: Row(children: [
        Expanded(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (token.reading != null)
                  Text(token.reading!,
                      style: theme.textTheme.bodyMedium!.copyWith(color: colors.onSurfaceVariant)),
                _WordHead(
                    controller: controller,
                    token: token,
                    child: SelectableText(token.text, style: _headStyle(theme, 'ja'))),
              ]),
        ),
        _SpeakButton(controller: controller, text: head, language: 'ja'),
        _KnownButton(controller: controller, token: token),
        IconButton(
          tooltip: tr('Copy'),
          icon: Icon(AppIcons.copy, size: 18),
          onPressed: () => unawaited(Clipboard.setData(ClipboardData(text: head))),
        ),
      ]),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (firstMatch != null && firstMatch.steps.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Text('${firstMatch.base} ← ${firstMatch.steps.reversed.join(' · ')}',
                        style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                  ),
                if (entries.isEmpty)
                  Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: Text(tr('Not in the dictionary'),
                          style: TextStyle(color: colors.outline))),
                for (final e in entries)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      // One entry spelt and read as the title says: nothing to add.
                      if (!_sameHead(entries.length, e.headword, token.text) ||
                          e.kana.take(3).join('・') != (token.reading ?? e.kana.first))
                        Text.rich(TextSpan(children: [
                          TextSpan(text: e.headword, style: theme.textTheme.titleMedium),
                          TextSpan(
                              text: '  ${e.kana.take(3).join('・')}',
                              style: TextStyle(color: colors.onSurfaceVariant)),
                        ])),
                      const SizedBox(height: 2),
                      ..._meaningLines(theme, controller.learning.meanings, e.chinese,
                          [for (final (i, sense) in e.senses.indexed) '${i + 1}. $sense']),
                    ]),
                  ),
                for (final e in aside)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 6),
                    child: Text(
                      '${e.headword} ${e.kana.first} · ${(e.chinese.isNotEmpty && controller.learning.meanings != MeaningLanguage.english ? e.chinese : e.senses).firstOrNull ?? ''}',
                      style: theme.textTheme.bodySmall!.copyWith(color: colors.outline),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                if (sentence.isNotEmpty) ...[
                  const Divider(),
                  Text(sentence, style: theme.textTheme.bodyMedium?.merge(languageStyle('ja'))),
                  if (controller.mainSubtitleAutomatic)
                    Text(tr('Auto-generated subtitles: a word may be misheard'),
                        style: TextStyle(fontSize: 11, color: colors.outline)),
                  if (translation != null && translation!.isNotEmpty)
                    Text(translation!,
                        style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                ],
                const SizedBox(height: 8),
                Text(
                  entries.any((e) => e.chinese.isNotEmpty)
                      ? tr('From JMdict (EDRDG) with Chinese from Wiktionary and WikDict, CC BY-SA')
                      : tr('From JMdict (EDRDG), CC BY-SA 4.0'),
                  style: TextStyle(fontSize: 11, color: colors.outline),
                ),
                _SeenNote(token: token),
                _TrialNote(learning: controller.learning),
              ]),
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          ListenableBuilder(
            listenable: book,
            builder: (context, _) {
              final kept = book.contains('ja', head);
              final entry = entries.first;
              return _KeptSwitch(
                  child: FilledButton.icon(
                key: ValueKey(kept),
                style: _addStyle(context),
                icon: Icon(kept ? AppIcons.check : AppIcons.plus, size: 18),
                label: Text(kept ? tr('In vocabulary book') : tr('Add to vocabulary book')),
                onPressed: kept
                    ? null
                    : () {
                        final playing = controller.playing;
                        unawaited(_addWord(
                            controller,
                            book,
                            at,
                            VocabularyWord(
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
                            )));
                      },
              ));
            },
          ),
      ],
    );
  }
}

/// An exam list's name on a word card.
class _Tag extends StatelessWidget {
  const _Tag(this.text);
  final String text;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
      decoration: BoxDecoration(
          border: Border.all(color: colors.outlineVariant), borderRadius: BorderRadius.circular(4)),
      child: Text(text, style: TextStyle(fontSize: 11, color: colors.onSurfaceVariant)),
    );
  }
}

/// A word from a Wiktionary dictionary: Chinese meanings where the
/// Chinese Wiktionary has them, then English ones.
class _WiktionaryCard extends StatelessWidget {
  const _WiktionaryCard(
      {required this.controller,
      required this.dictionary,
      required this.token,
      required this.sentence,
      required this.translation,
      required this.wordContext,
      required this.at});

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
        if (e.hasMeanings) wordContext.rankedWiktionary(e)
    ];
    final phrases = [for (final p in wordContext.phrases) WiktionaryEntry.parse(p.line)]
        .where((e) => e.hasMeanings)
        .toList();
    final formOf = {
      ...all.where((e) => e.form && e.hasMeanings).map((e) => e.word),
      ...all.where((e) => !e.hasMeanings).expand((e) => e.lemmas)
    };
    final head = entries.isEmpty ? token.key : entries.first.word;
    final book = controller.learning.book;
    return _CardShell(
      title: Row(children: [
        Expanded(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (token.reading != null)
                  Text(token.reading!,
                      style: TextStyle(color: colors.onSurfaceVariant, fontSize: 13)),
                _WordHead(
                    controller: controller,
                    token: token,
                    child: SelectableText(token.text, style: _headStyle(theme, language))),
              ]),
        ),
        _SpeakButton(controller: controller, text: token.key, language: language),
        _KnownButton(controller: controller, token: token),
        IconButton(
          tooltip: tr('Copy'),
          icon: Icon(AppIcons.copy, size: 18),
          onPressed: () => unawaited(Clipboard.setData(ClipboardData(text: token.key))),
        ),
      ]),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                for (final p in phrases)
                  _PhraseBlock(
                      head: p.word,
                      meanings: controller.learning.meanings,
                      chinese: p.chinese,
                      english: p.english),
                if (entries.isEmpty && phrases.isEmpty)
                  Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: Text(tr('Not in the dictionary'),
                          style: TextStyle(color: colors.outline))),
                if (formOf.isNotEmpty && entries.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Text(tr('A form of {0}', [formOf.join(', ')]),
                        style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                  ),
                for (final e in entries)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Text.rich(TextSpan(children: [
                        if (!_sameHead(entries.length, e.word, token.text))
                          TextSpan(text: '${e.word}  ', style: theme.textTheme.titleMedium),
                        if (e.reading.isNotEmpty && e.reading != e.word)
                          TextSpan(
                              text: '${e.reading}  ',
                              style: TextStyle(color: colors.onSurfaceVariant)),
                        if (e.ipa.isNotEmpty)
                          TextSpan(text: '/${e.ipa}/', style: TextStyle(color: colors.outline)),
                      ])),
                      if (e.level > 0)
                        Padding(
                          padding: const EdgeInsets.only(top: 2),
                          child: _Tag(switch (e.level) {
                            1 => tr('Korean beginner'),
                            2 => tr('Korean intermediate'),
                            _ => tr('Korean advanced'),
                          }),
                        ),
                      const SizedBox(height: 2),
                      ..._meaningLines(theme, controller.learning.meanings, e.chinese, e.english),
                    ]),
                  ),
                if (sentence.isNotEmpty) ...[
                  const Divider(),
                  Text(sentence, style: theme.textTheme.bodyMedium?.merge(languageStyle(language))),
                  if (controller.mainSubtitleAutomatic)
                    Text(tr('Auto-generated subtitles: a word may be misheard'),
                        style: TextStyle(fontSize: 11, color: colors.outline)),
                  if (translation != null && translation!.isNotEmpty)
                    Text(translation!,
                        style: theme.textTheme.bodySmall!.copyWith(color: colors.outline)),
                ],
                const SizedBox(height: 8),
                Text(
                  entries.isNotEmpty && entries.every((e) => e.source == 'krdict')
                      ? tr(
                          'From the Korean Basic Dictionary (National Institute of Korean Language), CC BY-SA 2.0 KR')
                      : entries.any((e) => e.source == 'krdict')
                          ? tr(
                              'From the Korean Basic Dictionary (CC BY-SA 2.0 KR) and Wiktionary (CC BY-SA 4.0)')
                          : tr('From Wiktionary, CC BY-SA 4.0'),
                  style: TextStyle(fontSize: 11, color: colors.outline),
                ),
                _SeenNote(token: token),
                _TrialNote(learning: controller.learning),
              ]),
        ),
      ),
      actions: [
        _LineButton(controller: controller, at: at),
        const _CloseAction(),
        if (!controller.learning.unlocked)
          _LockedAdd(learning: controller.learning)
        else if (book != null && entries.isNotEmpty)
          ListenableBuilder(
            listenable: book,
            builder: (context, _) {
              final kept = book.contains(language, head);
              final entry = entries.first;
              return _KeptSwitch(
                  child: FilledButton.icon(
                key: ValueKey(kept),
                style: _addStyle(context),
                icon: Icon(kept ? AppIcons.check : AppIcons.plus, size: 18),
                label: Text(kept ? tr('In vocabulary book') : tr('Add to vocabulary book')),
                onPressed: kept
                    ? null
                    : () {
                        final playing = controller.playing;
                        unawaited(_addWord(
                            controller,
                            book,
                            at,
                            VocabularyWord(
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
                            )));
                      },
              ));
            },
          ),
      ],
    );
  }
}

/// The word at the top of a card: plain letters, as a skin's title face
/// may set every letter as a capital.
/// The word looked up, in its own language's character forms.
TextStyle _headStyle(ThemeData theme, String language) => theme.textTheme.bodyLarge!
    .copyWith(fontSize: 26, fontWeight: FontWeight.w600, height: 1.25)
    .merge(languageStyle(language));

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
  const _PhraseBlock(
      {required this.head, required this.meanings, required this.chinese, required this.english});

  final String head;
  final MeaningLanguage meanings;
  final List<String> chinese;
  final List<String> english;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Wrap(spacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
          Text(head, style: theme.textTheme.titleMedium),
          _Tag(tr('Phrase')),
        ]),
        const SizedBox(height: 2),
        ..._meaningLines(theme, meanings, chinese, english),
        const Divider(height: 20),
      ]),
    );
  }
}

/// A word's meanings as [meanings] asks: the chosen language's, and below
/// Chinese ones a few English ones in grey; the other language's when the
/// word has none in the chosen one.
List<Widget> _meaningLines(
    ThemeData theme, MeaningLanguage meanings, List<String> chinese, List<String> english,
    {String? chineseNote}) {
  final main = theme.textTheme.bodyMedium;
  final aside = theme.textTheme.bodySmall!.copyWith(color: theme.colorScheme.outline);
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
  const _SpeakButton({required this.controller, required this.text, required this.language});
  final AppController controller;
  final String text;
  final String language;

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
      await showDialog<void>(
        context: context,
        builder: (dialog) => AlertDialog(
          content: Text(message),
          actions: [TextButton(onPressed: () => Navigator.pop(dialog), child: Text(tr('OK')))],
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) => !widget.controller.learning.unlocked
      ? IconButton(
          tooltip: tr('Read aloud: a learning pack feature'),
          icon: Icon(AppIcons.lock, size: 18),
          onPressed: () => unawaited(showLearningLocked(context, widget.controller.learning)),
        )
      : IconButton(
          tooltip: tr('Read aloud'),
          icon: _busy
              ? const SizedBox(
                  width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2))
              : Icon(AppIcons.speakerHigh, size: 20),
          onPressed: _busy || widget.text.isEmpty ? null : () => unawaited(_speak()),
        );
}

/// 听原句: the line the word is from, once more from the video.
class _LineButton extends StatelessWidget {
  const _LineButton({required this.controller, required this.at});
  final AppController controller;
  final Duration at;

  @override
  Widget build(BuildContext context) {
    if (controller.learningLines.isEmpty) return const SizedBox.shrink();
    final lines = controller.learningLines;
    // The line said at [at], with three before and after it for the AI.
    final i = lines.indexWhere((l) =>
        l.start - const Duration(milliseconds: 300) <= at &&
        at <= l.end + const Duration(milliseconds: 300));
    return Wrap(spacing: Space.s, runSpacing: Space.s, children: [
      if (controller.player != null)
        TextButton.icon(
          icon: Icon(AppIcons.playCircle, size: 16),
          label: Text(tr('Hear the line')),
          onPressed: () => unawaited(controller.playLineOnce(at)),
        ),
      if (i >= 0)
        FilledButton.icon(
          style: _Anchored.of(context)
              ? _besideButton(Theme.of(context).colorScheme, ai: true)
              : LearningStyle.soft(context),
          icon: Icon(AppIcons.sparkle, size: 16),
          label: Text(tr('Explain this line with AI')),
          onPressed: () => unawaited(showLineExplanation(context, controller,
              text: lines[i].text,
              at: lines[i].start,
              before: [
                for (final l in lines.sublist(i < 3 ? 0 : i - 3, i)) l.text
              ],
              after: [
                for (final l in lines.sublist(i + 1, i + 4 < lines.length ? i + 4 : lines.length))
                  l.text
              ])),
        ),
    ]);
  }
}

/// Keeps [word] in [book], and the frame and line it was seen and heard
/// in, for review and Anki. The frame goes first: it is the screen now.
Future<void> _addWord(
    AppController controller, VocabularyBook book, Duration at, VocabularyWord word) async {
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
  Widget build(BuildContext context) => FilledButton.tonalIcon(
        icon: Icon(AppIcons.lock, size: 16),
        label: Text(tr('Add to vocabulary book')),
        onPressed: () => unawaited(showLearningLocked(context, learning)),
      );
}

/// 加入生词本 turning into 已在生词本: the new button grows in, so the
/// tap is seen to have kept the word.
class _KeptSwitch extends StatelessWidget {
  const _KeptSwitch({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
        duration: Motion.of(Ease.move),
        switchInCurve: Ease.curve,
        transitionBuilder: (child, animation) => FadeTransition(
          opacity: animation,
          child:
              ScaleTransition(scale: Tween(begin: 0.85, end: 1.0).animate(animation), child: child),
        ),
        child: child,
      );
}

/// 我认识这个词: a known word loses its reading above the subtitles and
/// counts as understood in a video's difficulty.
/// The word as the card's heading, with where the learner stands with
/// it: new, being learnt (in the vocabulary book) or known.
class _WordHead extends StatelessWidget {
  const _WordHead(
      {required this.controller, required this.token, required this.child, this.level = ''});
  final AppController controller;
  final WordToken token;
  final Widget child;

  /// The word's CEFR level, as Gemini's card shows it beside the state.
  final String level;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book;
    if (book == null || !controller.learning.unlocked) return child;
    final known = knownWordsOf(book);
    final colors = Theme.of(context).colorScheme;
    return ListenableBuilder(
      listenable: Listenable.merge([book, known]),
      builder: (context, _) {
        final (label, color) = known.knows(token)
            ? (tr('Known'), LearningStyle.known(colors))
            : known.learning(token)
                ? (tr('Being learnt'), LearningStyle.learning(colors))
                : (tr('New word'), LearningStyle.unknown(colors));
        return Row(mainAxisSize: MainAxisSize.min, children: [
          Flexible(child: child),
          const SizedBox(width: Space.s),
          if (level.isNotEmpty) ...[
            StateChip(level, color: colors.onSurfaceVariant),
            const SizedBox(width: Space.xs),
          ],
          AnimatedSwitcher(
              duration: Motion.of(Ease.fade),
              child: StateChip(label, key: ValueKey(label), color: color)),
        ]);
      },
    );
  }
}

class _KnownButton extends StatelessWidget {
  const _KnownButton({required this.controller, required this.token});
  final AppController controller;
  final WordToken token;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book;
    if (book == null || !controller.learning.unlocked) return const SizedBox.shrink();
    final known = knownWordsOf(book);
    return ListenableBuilder(
      listenable: known,
      builder: (context, _) {
        final marked = known.marks(token);
        return IconButton(
          tooltip: marked
              ? tr('Known: tap to learn it again')
              : tr('I know this word: no reading above it any more'),
          isSelected: marked,
          icon: AnimatedSwitcher(
            duration: Motion.of(Ease.fade),
            transitionBuilder: (child, animation) =>
                ScaleTransition(scale: animation, child: child),
            child: Icon(
              marked ? AppIcons.checkCircleFill : AppIcons.checkCircle,
              key: ValueKey(marked),
              size: 20,
              color: marked ? Theme.of(context).colorScheme.primary : null,
            ),
          ),
          onPressed: () => unawaited(known.mark(token, !marked)),
        );
      },
    );
  }
}

/// Beside the word, as both mockups have it: a 释义 tag and the first
/// meanings on one line, the exam levels after; the rest under 全部释义.
class _BesideMeanings extends StatefulWidget {
  const _BesideMeanings(
      {required this.entries,
      required this.meanings,
      required this.token,
      this.phrases = const []});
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
        }
    ];
    final e = widget.entries.last;
    final levels = [
      if (EnglishEntry.preferCefr && e.cefr.isNotEmpty)
        'CEFR ${e.cefr}'
      else
        for (final tag in e.tags) englishLevelName(tag),
    ];
    final short = lines.take(3).join('；');
    return SizedBox(
      width: 400,
      child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            const SizedBox(height: Space.xs),
            for (final p in widget.phrases)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.xs),
                child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Padding(
                      padding: const EdgeInsetsDirectional.only(top: 1, end: Space.s),
                      child: _Tag(tr('Phrase'))),
                  Expanded(
                      child: Text.rich(
                          TextSpan(children: [
                            TextSpan(
                                text: '${p.head}  ',
                                style: const TextStyle(fontWeight: FontWeight.w600)),
                            TextSpan(text: p.lines.take(2).join('；')),
                          ]),
                          maxLines: _all ? null : 2,
                          overflow: _all ? null : TextOverflow.ellipsis,
                          style: theme.textTheme.bodyMedium)),
                ]),
              ),
            Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Container(
                margin: const EdgeInsetsDirectional.only(top: 1, end: Space.s),
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                decoration: BoxDecoration(
                    color: colors.onSurface.withValues(alpha: 0.08),
                    borderRadius: BorderRadius.circular(Radii.s)),
                child: Text(tr('Meaning'),
                    style: theme.textTheme.labelSmall?.copyWith(color: colors.onSurfaceVariant)),
              ),
              Expanded(
                  child: Text(short,
                      maxLines: _all ? null : 2,
                      overflow: _all ? null : TextOverflow.ellipsis,
                      style: theme.textTheme.bodyMedium)),
            ]),
            if (_all)
              for (final line in lines.skip(3))
                Padding(
                  padding: const EdgeInsets.only(top: 2),
                  child: Text(line,
                      style: theme.textTheme.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                ),
            const SizedBox(height: Space.xs),
            Row(children: [
              for (final l in levels) ...[_Tag(l), const SizedBox(width: 4)],
              const Spacer(),
              if (lines.length > 3)
                TextButton(
                  style: TextButton.styleFrom(
                      visualDensity: VisualDensity.compact,
                      side: BorderSide.none,
                      foregroundColor: colors.onSurfaceVariant),
                  onPressed: () => setState(() => _all = !_all),
                  child: Text(_all ? tr('Fewer meanings') : tr('All meanings')),
                ),
            ]),
            _SeenNote(token: widget.token),
          ]),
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
          ..strokeWidth = 1);
  }

  @override
  bool shouldRepaint(_Pointer old) => old.fill != fill || old.edge != edge;
}

/// 加入生词本: the screen's one main action in a dialog; beside the word,
/// one of the row of equal outlined buttons the mockups draw.
ButtonStyle _addStyle(BuildContext context) {
  final colors = Theme.of(context).colorScheme;
  return _Anchored.of(context) ? _besideButton(colors) : LearningStyle.action(context);
}

/// A button in the row under a card beside the word: outlined, neutral,
/// the AI one edged in the learning green as GPT drew it.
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
