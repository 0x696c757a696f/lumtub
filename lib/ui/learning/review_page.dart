import 'dart:async';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' show ImageFilter;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../appearance_settings.dart' show languageStyle;
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../learning/review.dart';
import '../../learning/vocabulary.dart';
import '../../models.dart';
import '../accessibility.dart';
import '../app_icons.dart';
import '../common.dart' show textGrowth;
import '../dialog_growth.dart';
import '../frame_pressure.dart';
import '../haptics.dart';
import '../motion.dart';
import '../skin_paint.dart';
import '../theme.dart';
import '../video_card.dart' show thumbnailFor;
import 'anki_send.dart';
import 'learning_page.dart' show LearningPriceTag, buyLearningPack;
import 'learning_style.dart';
import 'line_explanation.dart' show showLineExplanation;
import 'line_sound.dart';

/// 复习生词: the vocabulary book's words that are due, one at a time, each
/// in the line it was heard in, with that line's own sound; only those
/// heard in [video] when given.
Future<void> openReview(BuildContext context, AppController controller, {String? video}) async {
  final book = controller.learning.book;
  if (book == null) return;
  await book.load();
  await reviewStoreOf(book).load();
  if (!context.mounted) return;
  await Navigator.of(context).push(
    MaterialPageRoute<void>(builder: (context) => ReviewPage(controller: controller, video: video)),
  );
}

/// Plays [word]'s video from a second before the moment it was saved.
void watchVocabularyMoment(BuildContext context, AppController controller, VocabularyWord word) {
  if (word.videoId.isEmpty) return;
  final start =
      word.at > const Duration(seconds: 1) ? word.at - const Duration(seconds: 1) : Duration.zero;
  unawaited(
    controller.play(
      VideoItem(
        id: word.videoId,
        title: word.videoTitle,
        channel: '',
        url: 'https://www.youtube.com/watch?v=${word.videoId}',
      ),
      at: start,
    ),
  );
  Navigator.of(context).popUntil((route) => route.isFirst);
}

/// A saved word's card: the word in its line, reading, meaning and
/// translation, the line's own sound, and a way back to its moment.
Future<void> showSavedWord(
  BuildContext context,
  AppController controller,
  VocabularyWord word,
) async {
  final book = controller.learning.book;
  final sound = book?.soundOf(word.key);
  final hasSound = sound != null && await sound.exists();
  if (hasSound) unawaited(controller.playSoundFile(sound));
  if (!context.mounted) return;
  await showAppDialog<void>(
    context: context,
    builder: (dialog) => Dialog(
      backgroundColor: Colors.transparent,
      elevation: 0,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560, maxHeight: 580),
        child: Entrance(
          scale: 0.97,
          child: SavedWordCard(
            word: word,
            shown: true,
            sound: hasSound,
            onReplay: () => unawaited(controller.playSoundFile(sound!)),
            onOpenVideo: () => watchVocabularyMoment(dialog, controller, word),
          ),
        ),
      ),
    ),
  );
}

class ReviewPage extends StatefulWidget {
  const ReviewPage({super.key, required this.controller, this.video});

  final AppController controller;

  /// Only the words heard in this video (empty: those saved without one).
  final String? video;

  @override
  State<ReviewPage> createState() => _ReviewPageState();
}

class _ReviewPageState extends State<ReviewPage> {
  late final VocabularyBook _book = widget.controller.learning.book!;
  late final ReviewStore _store = reviewStoreOf(_book);
  late List<VocabularyWord> _queue = [
    for (final w in _store.due(_book.words, DateTime.now()))
      if (widget.video == null || w.videoId == widget.video) w,
  ];
  late final int _total = _queue.length;
  final _focus = FocusNode(debugLabel: 'review-keys');
  final _primaryActionFocus = FocusNode(debugLabel: 'review-primary');
  int _done = 0;
  bool _shown = false;
  bool _sound = false;
  // A second tap, swipe or repeated key while a grade is saved is let go.
  bool _grading = false;
  DateTime _since = DateTime.now();

  VocabularyWord? get _word => _queue.firstOrNull;

  @override
  void initState() {
    super.initState();
    unawaited(_playLine());
    _focusTvPrimary();
  }

  @override
  void dispose() {
    _focus.dispose();
    _primaryActionFocus.dispose();
    super.dispose();
  }

  /// Keeps D-pad focus anchored on the primary review button on TV after each
  /// reveal or transition so the learner never loses their place.
  void _focusTvPrimary() {
    if (!Device.tv) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (_primaryActionFocus.canRequestFocus && _primaryActionFocus.context != null) {
        _primaryActionFocus.requestFocus();
      } else {
        Device.focusFirstOnTv();
      }
    });
  }

  /// Plays the word's line, when the learner leaves it to play by itself
  /// or asks ([force]); otherwise only finds out whether there is one.
  Future<void> _playLine({bool force = false}) async {
    final word = _word;
    if (word == null) return;
    final file = _book.soundOf(word.key);
    final there = force || _store.autoplay
        ? await widget.controller.playSoundFile(file)
        : await file.exists();
    if (mounted && word == _word) setState(() => _sound = there);
  }

  void _reveal() {
    if (_shown) return;
    Haptics.select();
    setState(() => _shown = true);
    _focusTvPrimary();
  }

  Future<void> _grade(ReviewGrade grade) async {
    final word = _word;
    if (word == null || !_shown || _grading) return;
    Haptics.select();
    _grading = true;
    final now = DateTime.now();
    try {
      await _store.grade(
        word.key,
        grade,
        now,
        seconds: now.difference(_since).inMilliseconds / 1000,
      );
    } finally {
      _grading = false;
    }
    if (!mounted) return;
    setState(() {
      _queue = [..._queue.skip(1)];
      // Forgotten: once more at the end of this session.
      if (grade == ReviewGrade.again) {
        _queue.add(word);
      } else {
        _done++;
      }
      _shown = false;
      _sound = false;
      _since = DateTime.now();
    });
    unawaited(_playLine());
    _focusTvPrimary();
  }

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final tv = Device.tv;
    if (!tv && !_shown && (key == LogicalKeyboardKey.space || key == LogicalKeyboardKey.enter)) {
      _reveal();
      return KeyEventResult.handled;
    }
    if (_shown) {
      final grade = switch (key) {
        LogicalKeyboardKey.digit1 || LogicalKeyboardKey.numpad1 => ReviewGrade.again,
        LogicalKeyboardKey.digit2 || LogicalKeyboardKey.numpad2 => ReviewGrade.hard,
        LogicalKeyboardKey.digit3 ||
        LogicalKeyboardKey.numpad3 ||
        LogicalKeyboardKey.space ||
        LogicalKeyboardKey.enter when !tv =>
          ReviewGrade.good,
        LogicalKeyboardKey.digit4 || LogicalKeyboardKey.numpad4 => ReviewGrade.easy,
        _ => null,
      };
      if (grade != null) {
        unawaited(_grade(grade));
        return KeyEventResult.handled;
      }
    }
    if (key == LogicalKeyboardKey.keyF) {
      unawaited(_store.setFocus(!_store.focus));
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.keyR) {
      unawaited(_playLine(force: true));
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  static bool get _touch => (Platform.isAndroid || Platform.isIOS) && !Device.tv;

  void _openVideo(VocabularyWord word) => watchVocabularyMoment(context, widget.controller, word);

  Future<void> _explain(VocabularyWord word) async {
    await showLineExplanation(
      context,
      widget.controller,
      text: word.sentence,
      at: word.at,
      video: (id: word.videoId, title: word.videoTitle),
      onHear: _sound ? () => unawaited(_playLine(force: true)) : null,
    );
    if (mounted) {
      if (Device.tv) {
        _focusTvPrimary();
      } else {
        _focus.requestFocus();
      }
    }
  }

  Future<void> _toAnki(VocabularyWord word) =>
      sendWordsToAnki(context, widget.controller, _book, [word]);

  @override
  Widget build(BuildContext context) =>
      ListenableBuilder(listenable: _store, builder: (context, _) => _page(context));

  Widget _page(BuildContext context) {
    final learning = widget.controller.learning;
    final word = _word;
    final focus = _store.focus;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final scene = word != null && word.videoId.isNotEmpty;
    final touchHint = tr('Tap the card for the answer · swipe right: remembered, left: forgot');
    final keyHint =
        tr('Space shows the answer · 1 2 3 4 grade · R plays the line again · F focus mode');

    Widget answerArea(VocabularyWord word) => AnimatedSwitcher(
          duration: learningMotion(context, 180),
          child: _shown
              ? _GradeButtons(
                  key: const ValueKey('grades'),
                  store: _store,
                  word: word,
                  quiet: focus,
                  vertical: phone,
                  primaryFocusNode: _primaryActionFocus,
                  onGrade: (g) => unawaited(_grade(g)),
                )
              : LearningFocusFrame(
                  key: const ValueKey('show'),
                  child: SizedBox(
                    height: tv ? 60 : 56,
                    width: double.infinity,
                    child: FilledButton(
                      focusNode: _primaryActionFocus,
                      style: LearningStyle.action(context),
                      onPressed: _reveal,
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(AppIcons.eye, size: tv ? 22 : 18),
                          const SizedBox(width: Space.s),
                          Text(tr('Show the answer')),
                          if (!_touch && !tv) ...[
                            const SizedBox(width: Space.s),
                            _KeyCap('Space', color: context.colors.onPrimary),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
        );

    Widget? lineSound(VocabularyWord word, {required bool record}) => _sound
        ? LineSoundStrip(
            key: ValueKey('sound-${word.key}-$record'),
            controller: widget.controller,
            word: word,
            book: _book,
            record: record,
          )
        : null;

    Widget card(VocabularyWord word) => GestureDetector(
          key: ValueKey('${word.key}#$_done#${_queue.length}#$scene'),
          // On a touch screen the card itself answers: a tap turns it over,
          // then a swipe right is Remembered and a swipe left Forgot.
          behavior: HitTestBehavior.translucent,
          onTap: _touch && !_shown ? _reveal : null,
          onHorizontalDragEnd: !_touch || !_shown
              ? null
              : (details) {
                  final speed = details.primaryVelocity ?? 0;
                  if (speed.abs() < 300) return;
                  unawaited(HapticFeedback.selectionClick());
                  unawaited(_grade(speed > 0 ? ReviewGrade.good : ReviewGrade.again));
                },
          child: scene
              ? ReviewScenePanel(
                  word: word,
                  shown: _shown,
                  sound: _sound,
                  thumbnails: widget.controller.thumbnailDirectory,
                  frame: _book.frameOf(word.key),
                  onReplay: () => unawaited(_playLine(force: true)),
                  onOpenVideo: () => _openVideo(word),
                  onExplain: word.sentence.isEmpty ? null : () => unawaited(_explain(word)),
                  onAnki: _touch || tv ? null : () => unawaited(_toAnki(word)),
                  lineSound: _shown ? lineSound(word, record: true) : null,
                )
              : SavedWordCard(
                  word: word,
                  shown: _shown,
                  sound: _sound,
                  onReplay: () => unawaited(_playLine(force: true)),
                  onOpenVideo: () => _openVideo(word),
                  lineSound: _shown ? lineSound(word, record: true) : null,
                ),
        );

    final stage = learning.unlocked && word != null && scene
        ? GestureDetector(
            key: ValueKey('${word.key}#$_done#${_queue.length}'),
            behavior: HitTestBehavior.translucent,
            onHorizontalDragEnd: !_touch || !_shown
                ? null
                : (details) {
                    final speed = details.primaryVelocity ?? 0;
                    if (speed.abs() < 300) return;
                    unawaited(HapticFeedback.selectionClick());
                    unawaited(_grade(speed > 0 ? ReviewGrade.good : ReviewGrade.again));
                  },
            child: _SceneStage(
              plain: widget.controller.appearance.lowResource ||
                  Accessibility.reduceTransparency ||
                  FramePressure.on,
              word: word,
              store: _store,
              shown: _shown,
              sound: _sound,
              done: _done,
              total: _total,
              left: _queue.length,
              thumbnails: widget.controller.thumbnailDirectory,
              frame: _book.frameOf(word.key),
              touch: _touch,
              primaryFocusNode: _primaryActionFocus,
              onShow: _reveal,
              onGrade: (g) => unawaited(_grade(g)),
              onReplay: () => unawaited(_playLine(force: true)),
              onOpenVideo: () => _openVideo(word),
              onExplain: word.sentence.isEmpty ? null : () => unawaited(_explain(word)),
              onAnki: _touch || tv ? null : () => unawaited(_toAnki(word)),
              lineSound: lineSound(word, record: true),
              lineWave: lineSound(word, record: false),
            ),
          )
        : null;

    return Scaffold(
      appBar: SkinAppBar(
        AppBar(
          title: Text(tr('Review words')),
          actions: [
            if (learning.unlocked)
              Padding(
                padding: const EdgeInsetsDirectional.only(end: Space.s),
                child: LearningFocusFrame(
                  child: IconButton(
                    tooltip: focus ? tr('Leave focus mode (F)') : tr('Focus mode: no numbers (F)'),
                    isSelected: focus,
                    icon: Icon(AppIcons.filmStrip),
                    selectedIcon: Icon(AppIcons.filmStrip, color: context.colors.primary),
                    onPressed: () => unawaited(_store.setFocus(!focus)),
                  ),
                ),
              ),
          ],
        ),
      ),
      body: Focus(
        focusNode: _focus,
        autofocus: !tv,
        onKeyEvent: _key,
        child: FocusTraversalGroup(
          policy: ReadingOrderTraversalPolicy(),
          child: stage ??
              Center(
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: scene ? 860 : 660),
                  child: Padding(
                    padding: EdgeInsets.all(
                      tv
                          ? Space.xxl
                          : phone
                              ? Space.m
                              : Space.xl,
                    ),
                    child: !learning.unlocked
                        ? const Center(child: ReviewPlate(child: _ReviewLocked()))
                        : word == null
                            ? Center(
                                child: SingleChildScrollView(
                                  child: ReviewPlate(
                                    child: _ReviewDone(store: _store, book: _book, done: _done),
                                  ),
                                ),
                              )
                            : Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: [
                                  // Focus mode drops the count: only the words.
                                  if (!focus) ...[
                                    ReviewPlate(
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: Space.l,
                                        vertical: Space.s,
                                      ),
                                      child: _Progress(
                                        done: _done,
                                        total: _total,
                                        left: _queue.length,
                                      ),
                                    ),
                                    const SizedBox(height: Space.m),
                                  ],
                                  Expanded(
                                    child: AnimatedSwitcher(
                                      duration: learningMotion(context, 220),
                                      switchInCurve: Curves.easeOutCubic,
                                      transitionBuilder: (child, animation) => FadeTransition(
                                        opacity: animation,
                                        child: SlideTransition(
                                          position: Tween(
                                            begin: const Offset(0.04, 0),
                                            end: Offset.zero,
                                          ).animate(animation),
                                          child: child,
                                        ),
                                      ),
                                      layoutBuilder: (current, previous) => Stack(
                                        alignment: Alignment.topCenter,
                                        children: [...previous, if (current != null) current],
                                      ),
                                      child: card(word),
                                    ),
                                  ),
                                  const SizedBox(height: Space.m),
                                  ReviewPlate(
                                    padding: const EdgeInsets.fromLTRB(
                                      Space.m,
                                      Space.m,
                                      Space.m,
                                      Space.s,
                                    ),
                                    child: Column(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        answerArea(word),
                                        if (!tv) ...[
                                          const SizedBox(height: Space.s),
                                          Text(
                                            _touch ? touchHint : keyHint,
                                            textAlign: TextAlign.center,
                                            style: context.text.bodySmall?.copyWith(
                                              color: context.colors.onSurfaceVariant,
                                            ),
                                          ),
                                        ],
                                      ],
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
}

/// What a review's parts sit on: the skin's panel (its colours, gradient,
/// glass and border), so text reads over any skin's picture; [LearningSurface]
/// without a skin.
class ReviewPlate extends StatelessWidget {
  const ReviewPlate({super.key, required this.child, this.padding = const EdgeInsets.all(Space.l)});

  final Widget child;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final panel = context.skin?.panel;
    if (panel != null) {
      return SkinBox(
        surface: panel,
        radius: context.cardRadius.topLeft.x,
        padding: padding,
        child: child,
      );
    }
    return LearningSurface(child: Padding(padding: padding, child: child));
  }
}

/// What a review card's front asks of a word.
enum _Ask { meaning, listen, cloze }

/// Where in [sentence] the word of [word] stands, to light it up; none in
/// a sentence card, whose whole line is the front.
int _litAt(VocabularyWord word, String sentence) =>
    word.isSentence ? -1 : sentence.toLowerCase().indexOf(word.word.toLowerCase());

/// 专注复习's card: the frame the word was seen in (else its video's
/// picture) as a screen, its line over the picture as the subtitle it was
/// (the word lit up in it), the line's translation under it as a second
/// subtitle once shown, and the word's reading and meaning below.
class ReviewScenePanel extends StatelessWidget {
  const ReviewScenePanel({
    super.key,
    required this.word,
    required this.shown,
    required this.sound,
    required this.thumbnails,
    required this.onReplay,
    required this.onOpenVideo,
    this.frame,
    this.onExplain,
    this.onAnki,
    this.lineSound,
  });

  final VocabularyWord word;
  final bool shown;
  final bool sound;
  final Directory? thumbnails;

  /// The frame the word was seen in, when one was kept; the video's
  /// picture stands in while it is missing.
  final File? frame;
  final VoidCallback onReplay;
  final VoidCallback onOpenVideo;

  /// AI 讲这句 of the word's line; null without one.
  final VoidCallback? onExplain;

  /// Sends the word to Anki; null where Anki cannot be reached.
  final VoidCallback? onAnki;

  /// The line's waveform and recording (LineSoundStrip); null without.
  final Widget? lineSound;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final sentence = word.sentence.isEmpty ? word.word : word.sentence;
    final at = _litAt(word, sentence);
    const outline = [
      Shadow(blurRadius: 4),
      Shadow(blurRadius: 2),
      Shadow(offset: Offset(0, 1), blurRadius: 1),
    ];
    final width = MediaQuery.sizeOf(context).width;
    final narrow = width < 600;
    final line = TextStyle(
      color: Colors.white,
      fontSize: (width / 34).clamp(16, 24),
      height: 1.4,
      fontWeight: FontWeight.w600,
      shadows: outline,
    );
    const lit = Color(0xFF5EE0A0);

    final cover = Image(
      image: thumbnailFor(
        ReviewScene(word.videoId, word.videoTitle, const []).video,
        thumbnails,
        width: 1280,
        size: 'maxresdefault',
      ),
      fit: BoxFit.cover,
      gaplessPlayback: true,
      excludeFromSemantics: true,
      errorBuilder: (context, error, stack) => const SizedBox.shrink(),
    );

    final screen = ClipRRect(
      borderRadius: context.cardRadius,
      child: AspectRatio(
        aspectRatio: 16 / 9,
        child: Stack(
          fit: StackFit.expand,
          children: [
            const ColoredBox(color: Colors.black),
            if (frame case final frame?)
              Image.file(
                frame,
                key: ValueKey(frame.path),
                fit: BoxFit.cover,
                gaplessPlayback: true,
                excludeFromSemantics: true,
                errorBuilder: (context, error, stack) => cover,
              )
            else
              cover,
            const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  stops: [0.35, 1],
                  colors: [Color(0x14000000), Color(0xCC000000)],
                ),
              ),
            ),
            Positioned(
              left: narrow ? Space.m : Space.xl,
              right: narrow ? Space.m : Space.xl,
              bottom: narrow ? Space.s : Space.l,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text.rich(
                    at < 0
                        ? TextSpan(text: sentence)
                        : TextSpan(
                            children: [
                              TextSpan(text: sentence.substring(0, at)),
                              TextSpan(
                                text: sentence.substring(at, at + word.word.length),
                                style: const TextStyle(
                                  color: lit,
                                  decoration: TextDecoration.underline,
                                  decorationColor: lit,
                                  decorationThickness: 2,
                                ),
                              ),
                              TextSpan(text: sentence.substring(at + word.word.length)),
                            ],
                          ),
                    textAlign: TextAlign.center,
                    style: line.merge(languageStyle(word.language)),
                  ),
                  AnimatedSize(
                    duration: learningMotion(context, 220),
                    curve: Curves.easeOutCubic,
                    child: shown && word.translation.isNotEmpty
                        ? Padding(
                            padding: const EdgeInsets.only(top: Space.xs),
                            child: Text(
                              word.translation,
                              textAlign: TextAlign.center,
                              style: line.copyWith(
                                fontSize: narrow ? 13 : 16,
                                fontWeight: FontWeight.w400,
                                color: Colors.white.withValues(alpha: 0.92),
                              ),
                            ),
                          )
                        : const SizedBox(width: double.infinity),
                  ),
                ],
              ),
            ),
            Positioned(
              left: Space.s,
              top: Space.s,
              right: Space.s,
              child: Row(
                children: [
                  Flexible(
                    child: LearningFocusFrame(
                      child: Semantics(
                        button: true,
                        label: word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle,
                        child: Material(
                          color: const Color(0x8A000000),
                          borderRadius: context.controlRadius,
                          clipBehavior: Clip.antiAlias,
                          child: InkWell(
                            onTap: onOpenVideo,
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: Space.s,
                                vertical: Space.xs,
                              ),
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Icon(AppIcons.playCircle, size: 16, color: Colors.white),
                                  const SizedBox(width: Space.xs),
                                  Flexible(
                                    child: Text(
                                      '${word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle} · ${clockOf(word.at)}',
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: const TextStyle(color: Colors.white, fontSize: 12),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  const Spacer(),
                  if (sound)
                    LearningFocusFrame(
                      child: IconButton.filled(
                        style: IconButton.styleFrom(
                          backgroundColor: const Color(0x8A000000),
                          foregroundColor: Colors.white,
                        ),
                        tooltip: tr('Play the line again'),
                        onPressed: onReplay,
                        icon: Icon(AppIcons.speakerHigh, size: 18),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );

    final answer = ReviewPlate(
      padding: EdgeInsets.all(narrow ? Space.m : Space.l),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: Space.m,
            runSpacing: Space.xs,
            children: [
              if (!word.isSentence)
                SelectableText(
                  word.word,
                  style: theme.textTheme.headlineMedium
                      ?.copyWith(fontWeight: FontWeight.w700)
                      .merge(languageStyle(word.language)),
                ),
              if (word.reading.isNotEmpty)
                Text(
                  word.reading,
                  style: theme.textTheme.titleMedium?.copyWith(color: colors.onSurfaceVariant),
                ),
              StateChip(tr('Being learnt'), color: LearningStyle.learning(colors)),
            ],
          ),
          if (word.meaning.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: Space.s),
              child: Text(word.meaning, style: theme.textTheme.bodyLarge?.copyWith(height: 1.5)),
            ),
          if (sound || onExplain != null || onAnki != null) ...[
            const SizedBox(height: Space.m),
            Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              children: [
                if (sound)
                  LearningFocusFrame(
                    child: FilledButton.icon(
                      style: LearningStyle.soft(context),
                      onPressed: onReplay,
                      icon: Icon(AppIcons.speakerHigh, size: 16),
                      label: Text(tr('Hear the line')),
                    ),
                  ),
                if (onExplain != null)
                  LearningFocusFrame(
                    child: FilledButton.icon(
                      style: LearningStyle.soft(context),
                      onPressed: onExplain,
                      icon: Icon(AppIcons.sparkle, size: 16),
                      label: Text(tr('Explain this line with AI')),
                    ),
                  ),
                if (onAnki != null)
                  LearningFocusFrame(
                    child: FilledButton.icon(
                      style: LearningStyle.soft(context),
                      onPressed: onAnki,
                      icon: Icon(AppIcons.cards, size: 16),
                      label: Text(tr('Send to Anki')),
                    ),
                  ),
              ],
            ),
          ],
          if (lineSound != null) ...[const SizedBox(height: Space.m), lineSound!],
        ],
      ),
    );

    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          screen,
          AnimatedSize(
            duration: learningMotion(context, 220),
            curve: Curves.easeOutCubic,
            alignment: Alignment.topCenter,
            child: !shown
                ? const SizedBox(width: double.infinity)
                : Padding(
                    padding: const EdgeInsets.only(top: Space.m),
                    child: Entrance(scale: 0.98, child: answer),
                  ),
          ),
        ],
      ),
    );
  }
}

class _Progress extends StatelessWidget {
  const _Progress({required this.done, required this.total, required this.left});

  final int done;
  final int total;
  final int left;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final value = total == 0 ? 0.0 : done / total;
    return Semantics(
      label: tr('{0} left', [left]),
      child: ExcludeSemantics(
        child: Row(
          children: [
            Expanded(
              child: TweenAnimationBuilder<double>(
                tween: Tween(end: value),
                duration: learningMotion(context, 220),
                curve: Curves.easeOutCubic,
                builder: (context, v, _) => ClipRRect(
                  borderRadius: BorderRadius.circular(Radii.xs),
                  child: LinearProgressIndicator(
                    value: v,
                    minHeight: 6,
                    color: colors.primary,
                    backgroundColor: colors.onSurface.withValues(alpha: 0.08),
                  ),
                ),
              ),
            ),
            const SizedBox(width: Space.m),
            Text(
              tr('{0} left', [left]),
              style: context.text.labelMedium?.copyWith(
                color: colors.onSurfaceVariant,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The word in its line: the line and its sound first, the word lit up in
/// it; the reading, meaning and translation once shown.
class SavedWordCard extends StatelessWidget {
  const SavedWordCard({
    super.key,
    required this.word,
    required this.shown,
    required this.sound,
    required this.onReplay,
    required this.onOpenVideo,
    this.lineSound,
  });

  final VocabularyWord word;
  final bool shown;
  final bool sound;
  final VoidCallback onReplay;
  final VoidCallback onOpenVideo;

  /// The line's waveform and recording (LineSoundStrip); null without.
  final Widget? lineSound;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final sentence = word.sentence;
    final at = _litAt(word, sentence);
    final lineStyle = theme.textTheme.titleMedium
        ?.copyWith(height: 1.6, fontWeight: FontWeight.w400)
        .merge(languageStyle(word.language));

    return ReviewPlate(
      child: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: word.isSentence
                      ? const SizedBox.shrink()
                      : SelectableText(
                          word.word,
                          style: theme.textTheme.headlineMedium
                              ?.copyWith(fontWeight: FontWeight.w700)
                              .merge(languageStyle(word.language)),
                        ),
                ),
                if (sound)
                  LearningFocusFrame(
                    child: IconButton(
                      tooltip: tr('Play the line again'),
                      onPressed: onReplay,
                      icon: Icon(AppIcons.speakerHigh, color: colors.primary),
                    ),
                  ),
              ],
            ),
            if (sentence.isNotEmpty) ...[
              const SizedBox(height: Space.m),
              Text.rich(
                at < 0
                    ? TextSpan(text: sentence)
                    : TextSpan(
                        children: [
                          TextSpan(text: sentence.substring(0, at)),
                          TextSpan(
                            text: sentence.substring(at, at + word.word.length),
                            style: TextStyle(
                              color: LearningStyle.learning(colors),
                              fontWeight: FontWeight.w700,
                              decoration: TextDecoration.underline,
                              decorationColor: LearningStyle.learning(colors),
                            ),
                          ),
                          TextSpan(text: sentence.substring(at + word.word.length)),
                        ],
                      ),
                style: lineStyle,
              ),
            ],
            AnimatedSize(
              duration: learningMotion(context, 220),
              curve: Curves.easeOutCubic,
              alignment: Alignment.topLeft,
              child: !shown
                  ? const SizedBox(width: double.infinity)
                  : Entrance(
                      scale: 0.98,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Divider(height: Space.xxl, color: colors.outlineVariant),
                          if (word.reading.isNotEmpty)
                            Text(
                              word.reading,
                              style: theme.textTheme.titleMedium?.copyWith(color: colors.primary),
                            ),
                          if (word.meaning.isNotEmpty)
                            Padding(
                              padding: const EdgeInsets.only(top: Space.xs),
                              child: Text(word.meaning, style: theme.textTheme.bodyLarge),
                            ),
                          if (word.translation.isNotEmpty)
                            Padding(
                              padding: const EdgeInsets.only(top: Space.m),
                              child: Text(
                                word.translation,
                                style: theme.textTheme.bodyMedium?.copyWith(
                                  color: colors.onSurfaceVariant,
                                ),
                              ),
                            ),
                          if (lineSound != null)
                            Padding(padding: const EdgeInsets.only(top: Space.m), child: lineSound),
                          if (word.videoId.isNotEmpty)
                            Padding(
                              padding: const EdgeInsets.only(top: Space.m),
                              child: LearningFocusFrame(
                                child: TextButton.icon(
                                  style: TextButton.styleFrom(
                                    padding: EdgeInsets.zero,
                                    alignment: AlignmentDirectional.centerStart,
                                  ),
                                  onPressed: onOpenVideo,
                                  icon: Icon(AppIcons.playCircle, size: 18),
                                  label: Text(
                                    '${word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle} · ${clockOf(word.at)}',
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
            ),
          ],
        ),
      ),
    );
  }
}

class _GradeButtons extends StatelessWidget {
  const _GradeButtons({
    super.key,
    required this.store,
    required this.word,
    required this.onGrade,
    this.quiet = false,
    this.vertical = false,
    this.primaryFocusNode,
  });

  final ReviewStore store;
  final VocabularyWord word;

  /// On a phone (or enlarged text): full-width rows with interval on the right.
  final bool vertical;

  /// Focus mode: the grades without the intervals they give.
  final bool quiet;
  final FocusNode? primaryFocusNode;
  final ValueChanged<ReviewGrade> onGrade;

  static bool get _touch => (Platform.isAndroid || Platform.isIOS) && !Device.tv;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final now = DateTime.now();
    final useVertical = vertical || textGrowth(context) > 1.35;

    Widget buildButton(ReviewGrade grade, String label, Color color, String keyCap) {
      final next = store.preview(word.key, grade, now).due.difference(now);
      final intervalText = reviewIntervalLabel(next);
      final node = grade == ReviewGrade.good ? primaryFocusNode : null;

      final style = ButtonStyle(
        padding: WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: Space.m, vertical: tv ? Space.m : Space.s),
        ),
        foregroundColor: WidgetStatePropertyAll(colors.onSurface),
        backgroundColor: WidgetStateProperty.resolveWith(
          (states) => states.contains(WidgetState.hovered) || states.contains(WidgetState.pressed)
              ? color.withValues(alpha: 0.16)
              : color.withValues(alpha: 0.08),
        ),
        overlayColor: WidgetStatePropertyAll(color.withValues(alpha: 0.10)),
        side: WidgetStateProperty.resolveWith(
          (states) => BorderSide(
            width: states.contains(WidgetState.focused) ? 2 : 1.5,
            color: states.contains(WidgetState.hovered) ||
                    states.contains(WidgetState.pressed) ||
                    states.contains(WidgetState.focused)
                ? color
                : color.withValues(alpha: 0.6),
          ),
        ),
        shape: WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: context.controlRadius),
        ),
      );

      if (useVertical) {
        return Padding(
          padding: const EdgeInsets.only(bottom: Space.s),
          child: LearningFocusFrame(
            child: Semantics(
              button: true,
              label: quiet ? label : '$label, $intervalText',
              child: ConstrainedBox(
                constraints: BoxConstraints(minHeight: tv ? 58 : 52),
                child: OutlinedButton(
                  focusNode: node,
                  style: style,
                  onPressed: () => onGrade(grade),
                  child: Row(
                    children: [
                      ExcludeSemantics(
                        child: Container(
                          width: 8,
                          height: 8,
                          decoration: BoxDecoration(color: color, shape: BoxShape.circle),
                        ),
                      ),
                      const SizedBox(width: Space.s),
                      Expanded(
                        child: Text(
                          label,
                          style: (tv ? context.text.titleMedium : context.text.titleSmall)
                              ?.copyWith(fontWeight: FontWeight.w700),
                        ),
                      ),
                      if (!quiet) ...[
                        const SizedBox(width: Space.s),
                        Icon(AppIcons.clock, size: 15, color: colors.onSurfaceVariant),
                        const SizedBox(width: Space.xs),
                        Text(
                          intervalText,
                          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      }

      return Expanded(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.xs),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(
                child: LearningFocusFrame(
                  child: Semantics(
                    button: true,
                    label: quiet ? label : '$label, $intervalText',
                    child: OutlinedButton(
                      focusNode: node,
                      style: style,
                      onPressed: () => onGrade(grade),
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            ExcludeSemantics(
                              child: Container(
                                width: 8,
                                height: 8,
                                decoration: BoxDecoration(color: color, shape: BoxShape.circle),
                              ),
                            ),
                            const SizedBox(width: Space.xs + Space.xxs),
                            Text(
                              label,
                              maxLines: 1,
                              style: (tv ? context.text.titleMedium : context.text.titleSmall)
                                  ?.copyWith(fontWeight: FontWeight.w700),
                            ),
                            if (!_touch && !tv) ...[
                              const SizedBox(width: Space.xs + Space.xxs),
                              _KeyCap(keyCap, color: colors.onSurfaceVariant),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              if (!quiet) ...[
                const SizedBox(height: Space.xs),
                ExcludeSemantics(
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(AppIcons.clock, size: 13, color: colors.onSurfaceVariant),
                        const SizedBox(width: Space.xs),
                        Text(
                          intervalText,
                          maxLines: 1,
                          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      );
    }

    final buttons = [
      buildButton(ReviewGrade.again, tr('Forgot'), LearningStyle.forgot(colors), '1'),
      buildButton(ReviewGrade.hard, tr('Hard'), LearningStyle.hardGrade(colors), '2'),
      buildButton(ReviewGrade.good, tr('Remembered'), LearningStyle.good(colors), '3'),
      buildButton(ReviewGrade.easy, tr('Easy'), LearningStyle.easy(colors), '4'),
    ];
    if (useVertical) return Column(mainAxisSize: MainAxisSize.min, children: buttons);
    return SizedBox(
      height: quiet ? (tv ? 62 : 54) : (tv ? 86 : 78),
      child: Row(children: buttons),
    );
  }
}

/// A key to press, drawn as a small key cap.
class _KeyCap extends StatelessWidget {
  const _KeyCap(this.label, {required this.color});

  final String label;
  final Color color;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: Space.xs, vertical: 1),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(Radii.s),
            border: Border.all(color: color.withValues(alpha: 0.5)),
          ),
          child: Text(
            label,
            style: TextStyle(fontSize: 11, height: 1.3, color: color, fontWeight: FontWeight.w600),
          ),
        ),
      );
}

/// All done for now: what today did, the streak, and words learnt.
class _ReviewDone extends StatelessWidget {
  const _ReviewDone({required this.store, required this.book, required this.done});

  final ReviewStore store;
  final VocabularyBook book;
  final int done;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final tv = Device.tv;
    final now = DateTime.now();
    final streak = store.streak(now);
    final next = [for (final w in book.words) store.of(w.key)?.due]
        .whereType<DateTime>()
        .where((d) => d.isAfter(now))
        .fold<DateTime?>(null, (a, b) => a == null || b.isBefore(a) ? b : a);

    Widget stat(String number, String label) => Column(
          children: [
            Text(
              number,
              style: theme.textTheme.headlineMedium?.copyWith(
                fontWeight: FontWeight.w800,
                color: colors.primary,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
            const SizedBox(height: Space.xxs),
            Text(
              label,
              textAlign: TextAlign.center,
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
          ],
        );

    return Entrance(
      child: Padding(
        padding: EdgeInsets.all(tv ? Space.xl : Space.m),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(AppIcons.checkCircle, size: tv ? 64 : 56, color: colors.primary),
            const SizedBox(height: Space.m),
            Semantics(
              header: true,
              liveRegion: true,
              child: Text(
                book.words.isEmpty
                    ? tr('No words yet')
                    : (done > 0 ? tr('Done for today') : tr('Nothing to review right now')),
                textAlign: TextAlign.center,
                style: (tv ? theme.textTheme.headlineSmall : theme.textTheme.titleLarge)?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
            const SizedBox(height: Space.s),
            Text(
              book.words.isEmpty
                  ? tr(
                      'Tap words in subtitles and add them to the vocabulary book; they come back here when it is time.',
                    )
                  : next == null
                      ? ''
                      : tr(
                          'The next words come back in {0}.',
                          [reviewIntervalLabel(next.difference(now))],
                        ),
              textAlign: TextAlign.center,
              style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                color: colors.onSurfaceVariant,
              ),
            ),
            if (book.words.isNotEmpty) ...[
              const SizedBox(height: Space.xl),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: Space.xxl,
                runSpacing: Space.l,
                children: [
                  stat('$done', tr('reviewed now')),
                  stat('$streak', tr('days in a row')),
                  stat('${store.knownCount(book.words)}', tr('words learnt')),
                ],
              ),
            ],
            const SizedBox(height: Space.xl),
            LearningFocusFrame(
              child: OutlinedButton(
                autofocus: tv,
                style: OutlinedButton.styleFrom(minimumSize: Size(0, tv ? 52 : 44)),
                onPressed: () => Navigator.of(context).maybePop(),
                child: Text(tr('Back')),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ReviewLocked extends StatelessWidget {
  const _ReviewLocked();

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final tv = Device.tv;
    return Padding(
      padding: EdgeInsets.all(tv ? Space.xl : Space.m),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(AppIcons.lock, size: tv ? 48 : 40, color: theme.colorScheme.onSurfaceVariant),
          const SizedBox(height: Space.m),
          Semantics(
            header: true,
            child: Text(
              tr('Review is part of the learning pack'),
              textAlign: TextAlign.center,
              style: theme.textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
            ),
          ),
          const SizedBox(height: Space.s),
          Text(
            tr(
              'Words come back just before you would forget them, each with the line it was said in.',
            ),
            textAlign: TextAlign.center,
            style: TextStyle(color: theme.colorScheme.onSurfaceVariant),
          ),
          const SizedBox(height: Space.m),
          const LearningPriceTag(),
          const SizedBox(height: Space.l),
          LearningFocusFrame(
            child: FilledButton(
              autofocus: tv,
              style: LearningStyle.action(context).copyWith(
                minimumSize: WidgetStatePropertyAll(Size(0, tv ? 52 : Space.huge)),
              ),
              onPressed: () => unawaited(buyLearningPack()),
              child: Text(tr('Buy the learning pack')),
            ),
          ),
        ],
      ),
    );
  }
}

/// The part of a dictionary meaning that names the word class ("n.",
/// "vt.", "adj."), and the rest; empty when it names none.
({String pos, String rest}) _wordClass(String meaning) {
  final m = RegExp(r'^\s*((?:[a-z]{1,5}\.\s*)+)(.*)$', dotAll: true).firstMatch(meaning);
  if (m == null) return (pos: '', rest: meaning);
  return (pos: m.group(1)!.trim(), rest: m.group(2)!.trim());
}

/// Full-stage scene review: the video frame fills wide windows with a calm
/// translucent review card centred above the highlighted subtitle line; on
/// phones and enlarged text scales the frame sits cleanly above the card.
class _SceneStage extends StatelessWidget {
  const _SceneStage({
    required this.plain,
    required this.word,
    required this.store,
    required this.shown,
    required this.sound,
    required this.done,
    required this.total,
    required this.left,
    required this.thumbnails,
    required this.frame,
    required this.touch,
    required this.primaryFocusNode,
    required this.onShow,
    required this.onGrade,
    required this.onReplay,
    required this.onOpenVideo,
    this.onExplain,
    this.onAnki,
    this.lineSound,
    this.lineWave,
  });

  /// No blur behind the card: Low resource mode, Reduce transparency, or
  /// frames already running late.
  final bool plain;
  final VocabularyWord word;
  final ReviewStore store;
  final bool shown;
  final bool sound;
  final int done;
  final int total;
  final int left;
  final Directory? thumbnails;
  final File frame;
  final bool touch;
  final FocusNode primaryFocusNode;
  final VoidCallback onShow;
  final ValueChanged<ReviewGrade> onGrade;
  final VoidCallback onReplay;
  final VoidCallback onOpenVideo;
  final VoidCallback? onExplain;
  final VoidCallback? onAnki;

  /// The line's waveform and recording for the back; null without a clip.
  final Widget? lineSound;

  /// The waveform alone, for the front.
  final Widget? lineWave;

  bool get _focus => store.focus;

  /// What the front asks, by how well the word already stays: its
  /// meaning while new, then to catch it by ear in its line, then to
  /// fill it into its line, so a word that stays is asked harder.
  _Ask get _ask {
    if (word.isSentence) return _Ask.meaning;
    final sentence = word.sentence.isEmpty ? word.word : word.sentence;
    final stability = store.of(word.key)?.stability ?? 0;
    final inLine = word.sentence.isNotEmpty && _litAt(word, sentence) >= 0;
    if (stability >= 21 && inLine) return _Ask.cloze;
    if (stability >= 7 && sound) return _Ask.listen;
    return _Ask.meaning;
  }

  Widget _picture() {
    final cover = Image(
      image: thumbnailFor(
        ReviewScene(word.videoId, word.videoTitle, const []).video,
        thumbnails,
        width: 1280,
        size: 'maxresdefault',
      ),
      fit: BoxFit.cover,
      gaplessPlayback: true,
      excludeFromSemantics: true,
      errorBuilder: (context, error, stack) => const SizedBox.shrink(),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        const ColoredBox(color: Colors.black),
        Image.file(
          frame,
          key: ValueKey(frame.path),
          fit: BoxFit.cover,
          gaplessPlayback: true,
          excludeFromSemantics: true,
          errorBuilder: (context, error, stack) => cover,
        ),
      ],
    );
  }

  /// The line as its subtitle, the word lit as a word being learnt is.
  Widget _line(BuildContext context, double size) {
    final sentence = word.sentence.isEmpty ? word.word : word.sentence;
    final at = _litAt(word, sentence);
    const lit = Color(0xFF5EE0A0);
    final style = TextStyle(
      color: Colors.white,
      fontSize: size,
      height: 1.4,
      fontWeight: FontWeight.w600,
      shadows: const [Shadow(blurRadius: 4), Shadow(offset: Offset(0, 1), blurRadius: 2)],
    );
    final ask = shown ? _Ask.meaning : _ask;

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (ask == _Ask.listen)
          Icon(AppIcons.speakerHigh, size: size * 1.4, color: Colors.white, shadows: style.shadows)
        else
          Text.rich(
            at < 0
                ? TextSpan(text: sentence)
                : ask == _Ask.cloze
                    ? TextSpan(
                        children: [
                          TextSpan(text: sentence.substring(0, at)),
                          TextSpan(
                            text:
                                ' ${'＿' * math.max(2, math.min(word.word.characters.length, 6))} ',
                            style: const TextStyle(color: lit),
                          ),
                          TextSpan(text: sentence.substring(at + word.word.length)),
                        ],
                      )
                    : TextSpan(
                        children: [
                          TextSpan(text: sentence.substring(0, at)),
                          TextSpan(
                            text: sentence.substring(at, at + word.word.length),
                            style: const TextStyle(
                              color: lit,
                              decoration: TextDecoration.underline,
                              decorationColor: lit,
                              decorationThickness: 2,
                            ),
                          ),
                          TextSpan(text: sentence.substring(at + word.word.length)),
                        ],
                      ),
            textAlign: TextAlign.center,
            style: style.merge(languageStyle(word.language)),
          ),
        AnimatedSize(
          duration: learningMotion(context, 220),
          curve: Curves.easeOutCubic,
          child: shown && word.translation.isNotEmpty
              ? Padding(
                  padding: const EdgeInsets.only(top: Space.xxs),
                  child: Text(
                    word.translation,
                    textAlign: TextAlign.center,
                    style: style.copyWith(
                      fontSize: size * 0.68,
                      fontWeight: FontWeight.w400,
                      color: Colors.white.withValues(alpha: 0.92),
                    ),
                  ),
                )
              : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }

  /// A small rounded label over the card's top: where it is from, and
  /// whether the line plays by itself.
  Widget _pill(BuildContext context, {required Widget child, VoidCallback? onTap, String? label}) {
    final colors = context.colors;
    return LearningFocusFrame(
      radius: context.controlRadius,
      child: Semantics(
        button: onTap != null,
        label: label,
        child: Material(
          color: colors.onSurface.withValues(alpha: 0.06),
          shape: RoundedRectangleBorder(
            borderRadius: context.controlRadius,
            side: BorderSide(color: colors.outlineVariant),
          ),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: onTap,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
              child: DefaultTextStyle.merge(
                style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
                child: child,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _top(BuildContext context) {
    final colors = context.colors;
    final fromLabel = tr(
      'From: {0}',
      [word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle],
    );

    return Row(
      children: [
        Expanded(
          child: Wrap(
            spacing: Space.s,
            runSpacing: Space.xs,
            children: [
              _pill(
                context,
                onTap: onOpenVideo,
                label: fromLabel,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(AppIcons.monitorPlay, size: 14, color: colors.onSurfaceVariant),
                    const SizedBox(width: Space.xs + Space.xxs),
                    ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 220),
                      child: Text(fromLabel, maxLines: 1, overflow: TextOverflow.ellipsis),
                    ),
                  ],
                ),
              ),
              _pill(
                context,
                onTap: () => unawaited(store.setAutoplay(!store.autoplay)),
                label: tr('Play the line by itself'),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(AppIcons.speakerHigh, size: 14, color: colors.onSurfaceVariant),
                    const SizedBox(width: Space.xs + Space.xxs),
                    Text(tr('Play the line by itself')),
                    const SizedBox(width: Space.xs + Space.xxs),
                    ExcludeSemantics(
                      child: SizedBox(
                        height: 18,
                        child: FittedBox(
                          child: Switch(
                            value: store.autoplay,
                            onChanged: (v) => unawaited(store.setAutoplay(v)),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        if (!_focus)
          Padding(
            padding: const EdgeInsetsDirectional.only(start: Space.m),
            child: Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: '${math.min(done + 1, total)}',
                    style: const TextStyle(fontWeight: FontWeight.w700),
                  ),
                  TextSpan(text: ' / $total', style: TextStyle(color: colors.onSurfaceVariant)),
                ],
              ),
              style: context.text.titleSmall?.copyWith(
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ),
      ],
    );
  }

  /// The word, its reading and a button to hear the line.
  Widget _head(BuildContext context, {required bool big}) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final tv = Device.tv;
    final title = (big
            ? (tv ? theme.textTheme.displayLarge : theme.textTheme.displayMedium)
            : theme.textTheme.headlineMedium)
        ?.copyWith(fontWeight: FontWeight.w800, color: colors.onSurface)
        .merge(languageStyle(word.language));

    final children = [
      // A sentence card's line is already on the picture.
      if (!word.isSentence)
        SelectableText(word.word, style: title, textAlign: big ? TextAlign.center : null),
      if (word.reading.isNotEmpty)
        Text(
          word.reading,
          style: theme.textTheme.titleMedium?.copyWith(color: colors.onSurfaceVariant),
        ),
      if (sound)
        LearningFocusFrame(
          child: IconButton.outlined(
            tooltip: tr('Play the line again (R)'),
            onPressed: onReplay,
            icon: Icon(AppIcons.speakerHigh, size: tv ? 22 : 18),
          ),
        ),
      if (!big) StateChip(tr('Being learnt'), color: LearningStyle.learning(colors)),
    ];

    return big && !word.isSentence
        ? Column(
            children: [
              children.first,
              const SizedBox(height: Space.xs),
              Wrap(
                alignment: WrapAlignment.center,
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: Space.m,
                runSpacing: Space.xs,
                children: children.skip(1).toList(),
              ),
            ],
          )
        : Wrap(
            alignment: big ? WrapAlignment.center : WrapAlignment.start,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: Space.m,
            runSpacing: Space.xs,
            children: children,
          );
  }

  /// One labelled line of the back: 意思, 词性, 原句, 译文.
  Widget _row(BuildContext context, String label, Widget value) {
    final colors = context.colors;
    final stack = textGrowth(context) > 1.45;
    final badge = Container(
      constraints: const BoxConstraints(minWidth: 52),
      padding: const EdgeInsets.symmetric(vertical: Space.xxs, horizontal: Space.s),
      decoration: BoxDecoration(
        color: colors.onSurface.withValues(alpha: 0.08),
        borderRadius: BorderRadius.circular(Radii.m),
      ),
      child: Text(
        label,
        style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant),
      ),
    );
    if (stack) {
      return Padding(
        padding: const EdgeInsets.only(bottom: Space.m),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            badge,
            const SizedBox(height: Space.xs),
            value,
          ],
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.s),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.only(top: Space.xxs, end: Space.m),
            child: badge,
          ),
          Expanded(child: value),
        ],
      ),
    );
  }

  Widget _back(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final (:pos, :rest) = word.isSentence ? (pos: '', rest: '') : _wordClass(word.meaning);
    final sentence = word.isSentence ? '' : word.sentence;
    final at = _litAt(word, sentence);
    final green = LearningStyle.learning(colors);
    final body = theme.textTheme.bodyLarge?.copyWith(height: 1.5);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _head(context, big: false),
        const SizedBox(height: Space.m),
        if (rest.isNotEmpty || pos.isNotEmpty)
          _row(context, tr('Meaning'), Text(rest.isEmpty ? word.meaning : rest, style: body)),
        if (pos.isNotEmpty) _row(context, tr('Word class'), Text(pos, style: body)),
        if (sentence.isNotEmpty)
          _row(
            context,
            tr('Line'),
            Text.rich(
              at < 0
                  ? TextSpan(text: sentence)
                  : TextSpan(
                      children: [
                        TextSpan(text: sentence.substring(0, at)),
                        TextSpan(
                          text: sentence.substring(at, at + word.word.length),
                          style: TextStyle(color: green, fontWeight: FontWeight.w700),
                        ),
                        TextSpan(text: sentence.substring(at + word.word.length)),
                      ],
                    ),
              style: body?.merge(languageStyle(word.language)),
            ),
          ),
        if (lineSound != null)
          Padding(padding: const EdgeInsets.only(bottom: Space.s), child: lineSound),
        if (word.translation.isNotEmpty)
          _row(
            context,
            tr('Translation'),
            Text(word.translation, style: body?.copyWith(color: colors.onSurfaceVariant)),
          ),
        if (word.isSentence && word.meaning.isNotEmpty)
          _row(context, tr('Explanation'), Text(word.meaning, style: body)),
        const SizedBox(height: Space.xs),
        LearningFocusFrame(
          radius: context.cardRadius,
          child: Semantics(
            button: true,
            label:
                '${word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle}, ${tr('Heard at {0}', [
                  clockOf(word.at)
                ])}',
            child: Material(
              color: colors.onSurface.withValues(alpha: 0.05),
              shape: RoundedRectangleBorder(
                borderRadius: context.cardRadius,
                side: BorderSide(color: colors.outlineVariant),
              ),
              clipBehavior: Clip.antiAlias,
              child: InkWell(
                onTap: onOpenVideo,
                child: Padding(
                  padding: const EdgeInsets.all(Space.s),
                  child: Row(
                    children: [
                      ClipRRect(
                        borderRadius: BorderRadius.circular(Radii.m),
                        child: SizedBox(
                          width: 112,
                          child: AspectRatio(
                            aspectRatio: 16 / 9,
                            child: Stack(
                              fit: StackFit.expand,
                              children: [
                                _picture(),
                                ExcludeSemantics(
                                  child: Center(
                                    child: Icon(
                                      AppIcons.playCircle,
                                      color: Colors.white,
                                      size: 28,
                                      shadows: const [Shadow(blurRadius: 6)],
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                      const SizedBox(width: Space.m),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              tr('Heard in the video'),
                              style: context.text.labelSmall?.copyWith(
                                color: colors.onSurfaceVariant,
                              ),
                            ),
                            Text(
                              word.videoTitle.isEmpty ? tr('Watch this moment') : word.videoTitle,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600),
                            ),
                            const SizedBox(height: Space.xxs),
                            Text(
                              tr('Heard at {0}', [clockOf(word.at)]),
                              style: context.text.bodySmall?.copyWith(
                                color: colors.onSurfaceVariant,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
        if (onExplain != null || onAnki != null) ...[
          const SizedBox(height: Space.m),
          Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            children: [
              if (onExplain != null)
                LearningFocusFrame(
                  child: FilledButton.icon(
                    style: LearningStyle.soft(context),
                    onPressed: onExplain,
                    icon: Icon(AppIcons.sparkle, size: 16),
                    label: Text(tr('Explain this line with AI')),
                  ),
                ),
              if (onAnki != null)
                LearningFocusFrame(
                  child: FilledButton.icon(
                    style: LearningStyle.soft(context),
                    onPressed: onAnki,
                    icon: Icon(AppIcons.cards, size: 16),
                    label: Text(tr('Send to Anki')),
                  ),
                ),
            ],
          ),
        ],
      ],
    );
  }

  Widget _front(BuildContext context) {
    final colors = context.colors;
    final ask = _ask;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const SizedBox(height: Space.m),
        if (ask == _Ask.meaning)
          _head(context, big: true)
        else if (sound)
          LearningFocusFrame(
            child: IconButton.outlined(
              tooltip: tr('Play the line again (R)'),
              onPressed: onReplay,
              icon: Icon(AppIcons.speakerHigh, size: Device.tv ? 24 : 20),
            ),
          ),
        const SizedBox(height: Space.l),
        if (lineWave != null) ...[lineWave!, const SizedBox(height: Space.m)],
        Text(
          switch (ask) {
            _Ask.meaning => tr('Think of what it means, then turn the card over'),
            _Ask.listen => tr('Listen to the line: catch the word and think of what it means'),
            _Ask.cloze => tr('Which word fills the gap, and what does it mean?'),
          },
          textAlign: TextAlign.center,
          style: (Device.tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
            color: colors.onSurfaceVariant,
          ),
        ),
        const SizedBox(height: Space.l),
      ],
    );
  }

  Widget _showButton(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    return LearningFocusFrame(
      child: SizedBox(
        height: tv ? 60 : 54,
        child: FilledButton(
          focusNode: primaryFocusNode,
          style: LearningStyle.action(context),
          onPressed: onShow,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(AppIcons.eye, size: tv ? 22 : 18),
              const SizedBox(width: Space.s),
              Text(
                tr('Show the answer'),
                style: tv ? context.text.titleMedium?.copyWith(color: colors.onPrimary) : null,
              ),
              if (!touch && !tv) ...[
                const SizedBox(width: Space.s),
                _KeyCap('Space', color: colors.onPrimary),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _card(BuildContext context, {required bool phone}) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          if (!phone) ...[_top(context), const SizedBox(height: Space.m)],
          AnimatedSwitcher(
            duration: learningMotion(context, 220),
            switchInCurve: Curves.easeOutCubic,
            transitionBuilder: (child, animation) => FadeTransition(
              opacity: animation,
              child: SizeTransition(
                sizeFactor: animation,
                alignment: Alignment.topCenter,
                child: child,
              ),
            ),
            child: KeyedSubtree(
              key: ValueKey(shown),
              child: shown ? _back(context) : _front(context),
            ),
          ),
          const SizedBox(height: Space.l),
          AnimatedSwitcher(
            duration: learningMotion(context, 180),
            child: shown
                ? _GradeButtons(
                    key: const ValueKey('grades'),
                    store: store,
                    word: word,
                    quiet: _focus,
                    vertical: phone,
                    primaryFocusNode: primaryFocusNode,
                    onGrade: onGrade,
                  )
                : KeyedSubtree(key: const ValueKey('show'), child: _showButton(context)),
          ),
        ],
      );

  /// How well the word is held, in plain words, how many are left, and the
  /// keyboard hints on desktop.
  Widget _status(BuildContext context, {required bool onPicture}) {
    final memory = store.memoryOf(word.key, DateTime.now());
    final color = onPicture ? Colors.white.withValues(alpha: 0.9) : context.colors.onSurfaceVariant;
    final parts = [
      if (!_focus) ...[
        switch (memory) {
          null => tr('First time you review it'),
          (recall: < 0.8, stability: _) => tr('It was slipping away: good it came back now'),
          (recall: _, stability: < 21) => tr('Still settling in'),
          _ => tr('Well remembered'),
        },
        tr('{0} left', [left]),
      ],
      if (!touch && !Device.tv)
        tr('Space shows the answer · 1 2 3 4 grade · R plays the line again · F focus mode'),
    ];
    return Text(
      parts.join('   ·   '),
      textAlign: TextAlign.center,
      maxLines: 2,
      style: context.text.bodySmall?.copyWith(
        color: color,
        shadows: onPicture ? const [Shadow(blurRadius: 3)] : null,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final colors = context.colors;
    final tv = Device.tv;
    final phoneLayout = !tv && (size.width < 700 || Device.phone(context));

    if (phoneLayout) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!_focus)
            LinearProgressIndicator(
              value: total == 0 ? 0 : done / total,
              minHeight: 3,
              color: colors.primary,
              backgroundColor: colors.onSurface.withValues(alpha: 0.08),
            ),
          AspectRatio(
            aspectRatio: 16 / 9,
            child: Stack(
              fit: StackFit.expand,
              children: [
                _picture(),
                const DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      stops: [0.4, 1],
                      colors: [Color(0x00000000), Color(0xCC000000)],
                    ),
                  ),
                ),
                Positioned(
                  left: Space.m,
                  right: Space.m,
                  bottom: Space.s,
                  child: _line(context, 16),
                ),
              ],
            ),
          ),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(Space.l),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _top(context),
                  const SizedBox(height: Space.m),
                  _card(context, phone: true),
                  const SizedBox(height: Space.m),
                  _status(context, onPicture: false),
                ],
              ),
            ),
          ),
        ],
      );
    }

    final lineSize = tv ? 28.0 : (size.width / 52).clamp(18, 28).toDouble();
    final cardSurface = Theme(
      data: sceneTheme(context),
      child: Builder(
        builder: (context) => Container(
          padding: EdgeInsets.all(tv ? Space.xxl : Space.xl),
          decoration: BoxDecoration(
            color: context.colors.surface.withValues(alpha: tv ? 0.90 : 0.84),
            borderRadius: BorderRadius.circular(Radii.xxl),
            border: Border.all(color: Colors.white.withValues(alpha: 0.16)),
          ),
          child: _card(context, phone: false),
        ),
      ),
    );

    return Stack(
      fit: StackFit.expand,
      children: [
        _picture(),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              stops: [0, 0.55, 1],
              colors: [Color(0x73000000), Color(0x4D000000), Color(0xD9000000)],
            ),
          ),
        ),
        Column(
          children: [
            Expanded(
              child: Center(
                child: SingleChildScrollView(
                  padding: EdgeInsets.fromLTRB(
                    tv ? Space.xxl : Space.xl,
                    Space.xl,
                    tv ? Space.xxl : Space.xl,
                    Space.m,
                  ),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: tv ? 760 : 660),
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(Radii.xxl),
                      child: tv || plain
                          ? cardSurface
                          : BackdropFilter(
                              filter: ImageFilter.blur(sigmaX: 16, sigmaY: 16),
                              child: cardSurface,
                            ),
                    ),
                  ),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.xxl),
              child: _line(context, lineSize),
            ),
            const SizedBox(height: Space.m),
            Padding(
              padding: const EdgeInsets.fromLTRB(Space.l, 0, Space.l, Space.l),
              child: _status(context, onPicture: true),
            ),
          ],
        ),
      ],
    );
  }
}
