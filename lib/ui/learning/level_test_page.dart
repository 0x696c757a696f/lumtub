part of 'learning_page.dart';

/// Opens the level test; asks which language first when [language] is null.
///
/// [onRealAnswer] is told each real word the learner answered, when the test
/// is over; by default the answers go to the learner model of the vocabulary
/// book.
Future<void> openLevelTest(
  BuildContext context,
  Learning learning, {
  String? language,
  void Function(String language, String word, bool yes)? onRealAnswer,
}) =>
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (context) =>
            _LevelTestPage(learning: learning, language: language, onRealAnswer: onRealAnswer),
      ),
    );

/// The languages to offer, those with a dictionary here first.
List<String> _levelTestOrder(Learning learning) {
  bool here(String language) => DictionaryPack.values
      .any((p) => p.language == language && learning.stateOf(p) != PackState.missing);
  return [...levelTestLanguages.where(here), ...levelTestLanguages.where((l) => !here(l))];
}

/// The level's name on its language's scale, without the ≈ the result
/// says in words.
String _levelTestName(String language, int level) {
  final name = language == 'en'
      ? englishLearnerLevel(EnglishLevel.values[(level - 1).clamp(0, EnglishLevel.gre.index)])
      : LevelScale.of(language)!.nameOf(level);
  return name.startsWith('≈ ') ? name.substring(2) : name;
}

/// The level as [Learning.setLevel] takes it: English by its exam list.
int _levelTestSetting(String language, int level) => language == 'en'
    ? (level - 1).clamp(0, EnglishLevel.gre.index)
    : level.clamp(1, LevelScale.of(language)!.top);

enum _TestStage { pick, loading, missing, intro, asking, done }

class _LevelTestPage extends StatefulWidget {
  const _LevelTestPage({required this.learning, this.language, this.onRealAnswer});

  final Learning learning;
  final String? language;
  final void Function(String language, String word, bool yes)? onRealAnswer;

  @override
  State<_LevelTestPage> createState() => _LevelTestPageState();
}

class _LevelTestPageState extends State<_LevelTestPage> {
  Learning get learning => widget.learning;
  final _focus = FocusNode(debugLabel: 'level-test-keys');
  final _knowFocus = FocusNode(debugLabel: 'level-test-know');
  final _random = Random();

  var _stage = _TestStage.pick;
  String? _language;
  LevelTestBank? _bank;
  LevelTestSession? _session;
  LevelTestResult? _result;
  var _applied = false;

  bool get _traditional => const {'zh-Hant', 'zh-HK'}.contains(currentLanguage.tag);

  @override
  void initState() {
    super.initState();
    if (widget.language != null) {
      unawaited(_load(widget.language!));
    } else {
      LearningDevice.focusFirstOnTv();
    }
  }

  @override
  void dispose() {
    _focus.dispose();
    _knowFocus.dispose();
    super.dispose();
  }

  Future<void> _load(String language) async {
    setState(() {
      _language = language;
      _stage = _TestStage.loading;
    });
    final bank = await learning.levelTestBank(language);
    if (!mounted) return;
    setState(() {
      _bank = bank;
      _stage = bank == null ? _TestStage.missing : _TestStage.intro;
    });
    LearningDevice.focusFirstOnTv();
  }

  void _start() {
    Haptics.select();
    setState(() {
      final session = _session = LevelTestSession(_bank!, _random);
      _result = null;
      _applied = false;
      // Without lumtub_core there is nothing to ask.
      _stage = session.done ? _TestStage.missing : _TestStage.asking;
    });
    if (LearningDevice.tv) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _knowFocus.canRequestFocus) _knowFocus.requestFocus();
      });
    } else {
      _focus.requestFocus();
    }
  }

  void _answer(bool yes) {
    final session = _session;
    if (_stage != _TestStage.asking || session == null || session.done) return;
    Haptics.select();
    setState(() {
      session.answer(yes);
      if (session.done) {
        _result = session.result;
        _stage = _TestStage.done;
        final book = widget.learning.book;
        final note = widget.onRealAnswer ??
            (book == null
                ? null
                : (String language, String word, bool yes) => unawaited(
                      learnerModelOf(book).note(
                        KnownWords.keyOf(language, word),
                        yes ? LearnerSign.testYes : LearnerSign.testNo,
                        skill: Skill.read,
                      ),
                    ));
        if (note != null) {
          for (final (item, said) in session.answers) {
            if (item.real) note(_language!, item.text, said);
          }
        }
      }
    });
    if (_stage == _TestStage.done) LearningDevice.focusFirstOnTv();
  }

  void _back() {
    final session = _session;
    if (_stage == _TestStage.asking && session != null && session.answers.isNotEmpty) {
      Haptics.select();
      setState(session.back);
    }
  }

  Future<void> _apply() async {
    final result = _result!;
    Haptics.select();
    await learning.setLevel(
      result.language,
      _levelTestSetting(result.language, max(1, result.level)),
    );
    if (mounted) setState(() => _applied = true);
  }

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent || _stage != _TestStage.asking) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final tv = LearningDevice.tv;
    // On TV, leave arrow keys to D-pad focus navigation so learners never
    // submit an answer by accident while moving between buttons.
    if ((!tv && key == LogicalKeyboardKey.arrowRight) ||
        key == LogicalKeyboardKey.keyY ||
        key == LogicalKeyboardKey.keyJ) {
      _answer(true);
    } else if ((!tv && key == LogicalKeyboardKey.arrowLeft) ||
        key == LogicalKeyboardKey.keyN ||
        key == LogicalKeyboardKey.keyF) {
      _answer(false);
    } else if (key == LogicalKeyboardKey.backspace) {
      _back();
    } else {
      return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final language = _language;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final maxWidth = _stage == _TestStage.done ? 920.0 : 680.0;
    final padding = tv
        ? Space.xxl
        : phone
            ? Space.l
            : Space.xl;

    return Scaffold(
      appBar: SkinAppBar(
        AppBar(
          title: Text(
            language == null ? tr('Level test') : tr('{0} level test', [_languageName(language)]),
          ),
        ),
      ),
      body: Focus(
        focusNode: _focus,
        autofocus: !tv,
        onKeyEvent: _key,
        child: FocusTraversalGroup(
          policy: ReadingOrderTraversalPolicy(),
          child: Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: maxWidth),
              child: Padding(
                padding: EdgeInsets.all(padding),
                child: AnimatedSwitcher(
                  duration: learningMotion(context, 220),
                  child: KeyedSubtree(
                    key: ValueKey(_stage),
                    child: switch (_stage) {
                      _TestStage.pick => _pick(context),
                      _TestStage.loading => const Center(child: CircularProgressIndicator()),
                      _TestStage.missing => Center(
                          child: ReviewPlate(
                            child: _note(
                              context,
                              tr(
                                'The test could not be downloaded. Check the connection and try again.',
                              ),
                              retry: () => unawaited(_load(language!)),
                            ),
                          ),
                        ),
                      _TestStage.intro => Center(
                          child: SingleChildScrollView(
                            child: ReviewPlate(child: _intro(context)),
                          ),
                        ),
                      _TestStage.asking => _asking(context),
                      _TestStage.done => SingleChildScrollView(
                          child: ReviewPlate(
                            padding: EdgeInsets.all(tv ? Space.xxl : Space.xl),
                            child: _done(context),
                          ),
                        ),
                    },
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _note(BuildContext context, String text, {VoidCallback? retry}) {
    final tv = LearningDevice.tv;
    return Padding(
      padding: EdgeInsets.all(tv ? Space.xl : Space.l),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(AppIcons.warningCircle, size: tv ? 44 : 36, color: context.colors.onSurfaceVariant),
          const SizedBox(height: Space.m),
          Text(
            text,
            textAlign: TextAlign.center,
            style: tv ? context.text.bodyLarge : context.text.bodyMedium,
          ),
          if (retry != null) ...[
            const SizedBox(height: Space.l),
            LearningFocusFrame(
              child: FilledButton(
                style: LearningStyle.action(context).copyWith(
                  minimumSize: WidgetStatePropertyAll(Size(0, tv ? 52 : 44)),
                ),
                onPressed: retry,
                child: Text(tr('Try again')),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _pick(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final languages = _levelTestOrder(learning);
    return ListView(
      children: [
        Padding(
          padding: const EdgeInsets.only(bottom: Space.m),
          child: Semantics(
            header: true,
            child: Text(
              tr('Which language?'),
              style: (tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
                fontWeight: FontWeight.w700,
              ),
            ),
          ),
        ),
        for (final (index, language) in languages.indexed) ...[
          if (index > 0) const SizedBox(height: Space.s),
          LearningFocusFrame(
            radius: context.cardRadius,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: colors.surfaceContainerLow,
                borderRadius: context.cardRadius,
                border: Border.all(color: colors.outlineVariant),
              ),
              child: ListTile(
                autofocus: tv && index == 0,
                minTileHeight: tv ? 64 : 54,
                contentPadding: EdgeInsets.symmetric(
                  horizontal: tv ? Space.xl : Space.l,
                  vertical: Space.xs,
                ),
                leading: Icon(AppIcons.translate, size: tv ? 24 : 20, color: colors.primary),
                title: Text(
                  _languageName(language),
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                subtitle: learning.levelIn(language) == null
                    ? null
                    : Text(
                        tr('Now: {0}', [
                          _levelTestName(
                            language,
                            language == 'en'
                                ? learning.levelIn(language)! + 1
                                : learning.levelIn(language)!,
                          ),
                        ]),
                        style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                      ),
                trailing: Icon(AppIcons.caretRight, size: tv ? 20 : 16),
                onTap: () => unawaited(_load(language)),
              ),
            ),
          ),
        ],
      ],
    );
  }

  Widget _intro(BuildContext context) {
    final bank = _bank!;
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    return Padding(
      padding: EdgeInsets.all(tv ? Space.xl : Space.l),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Container(
                width: tv ? 52 : 44,
                height: tv ? 52 : 44,
                decoration: BoxDecoration(
                  color: colors.primary.withValues(alpha: 0.12),
                  shape: BoxShape.circle,
                ),
                alignment: Alignment.center,
                child: Icon(AppIcons.chartBar, size: tv ? 26 : 22, color: colors.primary),
              ),
              const SizedBox(width: Space.m),
              Expanded(
                child: Semantics(
                  header: true,
                  child: Text(
                    tr('About 30 words, 1 to 2 minutes'),
                    style: (tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.l),
          Text(
            tr(
              'Choose Know it only for words whose meaning you know. About a third are made up: saying you know one lowers your result, so don\'t guess.',
            ),
            style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(height: 1.55),
          ),
          const SizedBox(height: Space.m),
          Text(
            tr(
              'Every test draws new words. The result is approximate, from words alone, not an exam grade.',
            ),
            style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
              color: colors.onSurfaceVariant,
              height: 1.5,
            ),
          ),
          if (bank.beta) ...[
            const SizedBox(height: Space.m),
            DecoratedBox(
              decoration: BoxDecoration(
                color: colors.surfaceContainer,
                borderRadius: context.controlRadius,
                border: Border.all(color: colors.outlineVariant),
              ),
              child: Padding(
                padding: const EdgeInsets.all(Space.m),
                child: Text(
                  tr(
                    'Beta: the made-up words in this language have not been checked by native speakers yet.',
                  ),
                  style: context.text.bodySmall?.copyWith(color: LearningStyle.hard(colors)),
                ),
              ),
            ),
          ],
          const SizedBox(height: Space.xl),
          Align(
            alignment: phone ? Alignment.center : AlignmentDirectional.centerEnd,
            child: SizedBox(
              width: phone ? double.infinity : null,
              child: LearningFocusFrame(
                child: FilledButton(
                  autofocus: tv,
                  style: LearningStyle.action(context).copyWith(
                    minimumSize: WidgetStatePropertyAll(Size(0, tv ? 54 : Space.huge)),
                    padding: WidgetStatePropertyAll(
                      EdgeInsets.symmetric(horizontal: tv ? Space.xxl : Space.xl),
                    ),
                  ),
                  onPressed: _start,
                  child: Text(tr('Start the test')),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _asking(BuildContext context) {
    final session = _session!;
    final item = session.current!;
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final touch = Platform.isAndroid || Platform.isIOS;
    final growth = textGrowth(context);
    final wordText = item.shown(traditionalChinese: _traditional);

    final dontKnowButton = LearningFocusFrame(
      child: OutlinedButton(
        style: OutlinedButton.styleFrom(
          minimumSize: Size(0, tv ? 60 : 52),
          padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.m),
        ),
        onPressed: () => _answer(false),
        child: Text(
          tr('Don\'t know'),
          style: tv ? context.text.titleMedium : null,
        ),
      ),
    );

    final knowButton = LearningFocusFrame(
      child: FilledButton(
        focusNode: _knowFocus,
        style: LearningStyle.action(context).copyWith(
          minimumSize: WidgetStatePropertyAll(Size(0, tv ? 60 : 52)),
          padding: const WidgetStatePropertyAll(
            EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.m),
          ),
        ),
        onPressed: () => _answer(true),
        child: Text(
          tr('Know it'),
          style: tv ? context.text.titleMedium?.copyWith(color: colors.onPrimary) : null,
        ),
      ),
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ReviewPlate(
          padding: EdgeInsets.symmetric(horizontal: Space.l, vertical: tv ? Space.m : Space.s),
          child: Row(
            children: [
              Expanded(
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(Radii.xs),
                  child: TweenAnimationBuilder<double>(
                    tween: Tween(end: session.progress.clamp(0.0, 1.0)),
                    duration: learningMotion(context, 220),
                    curve: Curves.easeOutCubic,
                    builder: (context, value, _) => LinearProgressIndicator(
                      value: value,
                      minHeight: 6,
                      color: colors.primary,
                      backgroundColor: colors.onSurface.withValues(alpha: 0.08),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: Space.m),
              Text(
                '${(session.progress * 100).round()}%',
                style: context.text.labelMedium?.copyWith(
                  color: colors.onSurfaceVariant,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
              const SizedBox(width: Space.s),
              LearningFocusFrame(
                child: IconButton(
                  tooltip: tr('Back one word (Backspace)'),
                  onPressed: session.answers.isEmpty ? null : _back,
                  icon: Icon(AppIcons.arrowCounterClockwise, size: tv ? 22 : 18),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: Space.l),
        Expanded(
          child: ReviewPlate(
            padding: EdgeInsets.all(tv ? Space.xxl : Space.xl),
            child: Center(
              child: Semantics(
                liveRegion: true,
                label: wordText,
                child: AnimatedSwitcher(
                  duration: learningMotion(context, 180),
                  child: FittedBox(
                    key: ValueKey(wordText),
                    fit: BoxFit.scaleDown,
                    child: Text(
                      wordText,
                      style: TextStyle(
                        fontSize: tv ? 58 : (phone ? 40 : 48),
                        fontWeight: FontWeight.w700,
                        color: colors.onSurface,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: Space.l),
        ReviewPlate(
          padding: EdgeInsets.all(tv ? Space.l : Space.m),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (phone && growth > 1.5) ...[
                knowButton,
                const SizedBox(height: Space.s),
                dontKnowButton,
              ] else
                Row(
                  children: [
                    Expanded(child: dontKnowButton),
                    SizedBox(width: tv ? Space.l : Space.m),
                    Expanded(child: knowButton),
                  ],
                ),
              if (!touch && !tv) ...[
                const SizedBox(height: Space.s),
                Text(
                  tr('Keys: ← or F don\'t know, → or J know it'),
                  textAlign: TextAlign.center,
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ],
            ],
          ),
        ),
      ],
    );
  }

  Widget _done(BuildContext context) {
    final result = _result!;
    final language = result.language;
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final growth = textGrowth(context);
    final first = _levelTestName(language, 1);
    final headline = result.level == 0
        ? tr('Below {0}', [first])
        : language == 'en' && currentLanguage.isChinese
            // "约等于 B1+（约四级）" would say "about" twice.
            ? _levelTestName(language, result.level)
            : tr('About {0}', [_levelTestName(language, result.level)]);
    final setting = _levelTestSetting(language, max(1, result.level));
    final already = learning.levelIn(language) == setting;

    final summaryColumn = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          tr('Your result'),
          style: context.text.labelLarge?.copyWith(color: colors.primary),
        ),
        const SizedBox(height: Space.xs),
        Semantics(
          header: true,
          liveRegion: true,
          child: Text(
            headline,
            style: (tv ? context.text.displaySmall : context.text.headlineLarge)?.copyWith(
              fontWeight: FontWeight.w700,
            ),
          ),
        ),
        const SizedBox(height: Space.s),
        Text(
          tr(
            'Score {0}%: the words you know, minus the made-up words you said you know',
            [(result.score * 100).round()],
          ),
          style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
            color: colors.onSurfaceVariant,
          ),
        ),
        if (result.unreliable) ...[
          const SizedBox(height: Space.m),
          ErrorBanner(
            tr(
              'You said you know {0}% of the made-up words, so this result is likely too high. Try again and choose Know it only when you know the meaning.',
              [(result.falseAlarms * 100).round()],
            ),
          ),
        ],
        const SizedBox(height: Space.l),
        Text(
          tr(
            'Words above your level stand out in subtitles, and words at or below it count as known. You can change it any time in Learning settings.',
          ),
          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant, height: 1.5),
        ),
        const SizedBox(height: Space.xl),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          children: [
            if (_applied || already)
              LearningFocusFrame(
                child: FilledButton.icon(
                  autofocus: tv,
                  style: LearningStyle.action(context).copyWith(
                    minimumSize: WidgetStatePropertyAll(Size(0, tv ? 52 : Space.huge)),
                  ),
                  onPressed: () => Navigator.pop(context),
                  icon: Icon(AppIcons.check, size: tv ? 22 : 18),
                  label: Text(tr('Done')),
                ),
              )
            else
              LearningFocusFrame(
                child: FilledButton(
                  autofocus: tv,
                  style: LearningStyle.action(context).copyWith(
                    minimumSize: WidgetStatePropertyAll(Size(0, tv ? 52 : Space.huge)),
                  ),
                  onPressed: () => unawaited(_apply()),
                  child: Text(
                    tr('Use {0} as my level', [_levelTestName(language, max(1, result.level))]),
                  ),
                ),
              ),
            LearningFocusFrame(
              child: OutlinedButton(
                style: OutlinedButton.styleFrom(minimumSize: Size(0, tv ? 52 : Space.huge)),
                onPressed: _start,
                child: Text(tr('Test again')),
              ),
            ),
          ],
        ),
      ],
    );

    final breakdown = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(
            tr('Words you know at each level'),
            style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w700),
          ),
        ),
        const SizedBox(height: Space.m),
        for (final MapEntry(key: level, value: known) in result.known.entries)
          _LevelBarRow(
            label: _levelTestName(language, level),
            known: known,
            reached: level <= result.level,
            stack: growth > 1.35,
          ),
      ],
    );

    return LayoutBuilder(
      builder: (context, constraints) {
        final split = constraints.maxWidth >= 680 * math.min(growth, 1.3);
        if (split) {
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(flex: 11, child: summaryColumn),
              const SizedBox(width: Space.xxl),
              Expanded(flex: 9, child: breakdown),
            ],
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            summaryColumn,
            const SizedBox(height: Space.xl),
            Divider(color: colors.outlineVariant),
            const SizedBox(height: Space.l),
            breakdown,
          ],
        );
      },
    );
  }
}

class _LevelBarRow extends StatelessWidget {
  const _LevelBarRow({
    required this.label,
    required this.known,
    required this.reached,
    required this.stack,
  });

  final String label;
  final double known;
  final bool reached;
  final bool stack;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final percent = '${(known * 100).round()}%';
    final bar = ClipRRect(
      borderRadius: BorderRadius.circular(Radii.s),
      child: LinearProgressIndicator(
        value: known.clamp(0.0, 1.0),
        minHeight: 8,
        color: reached ? colors.primary : colors.onSurfaceVariant,
        backgroundColor: colors.surfaceContainerHighest,
      ),
    );

    if (stack) {
      return Semantics(
        label: '$label $percent',
        child: ExcludeSemantics(
          child: Padding(
            padding: const EdgeInsets.only(bottom: Space.m),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(label, maxLines: 1, overflow: TextOverflow.ellipsis),
                    ),
                    const SizedBox(width: Space.s),
                    Text(
                      percent,
                      style: context.text.bodySmall?.copyWith(
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: Space.xs),
                bar,
              ],
            ),
          ),
        ),
      );
    }

    return Semantics(
      label: '$label $percent',
      child: ExcludeSemantics(
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: Space.xs),
          child: Row(
            children: [
              SizedBox(
                width: 128,
                child: Text(label, maxLines: 1, overflow: TextOverflow.ellipsis),
              ),
              const SizedBox(width: Space.s),
              Expanded(child: bar),
              const SizedBox(width: Space.s),
              SizedBox(
                width: 48,
                child: Text(
                  percent,
                  textAlign: TextAlign.end,
                  style: context.text.bodySmall?.copyWith(
                    color: colors.onSurfaceVariant,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
