part of 'learning_page.dart';

/// The learning home's rows of cards, as GPT's and Gemini's drawings lay
/// them out: equal heights across a row, one column on a phone.
class _DashRow extends StatelessWidget {
  const _DashRow({required this.columns, required this.children});
  final int columns;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    if (children.isEmpty) return const SizedBox.shrink();
    final rows = <Widget>[];
    for (var i = 0; i < children.length; i += columns) {
      final row = children.sublist(i, math.min(i + columns, children.length));
      rows.add(IntrinsicHeight(
        child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          for (final (j, child) in row.indexed) ...[
            if (j > 0) const SizedBox(width: AppStyle.cardSpacing),
            Expanded(child: child),
          ],
          // A short last row keeps the columns' widths.
          for (var k = row.length; k < columns; k++) ...[
            const SizedBox(width: AppStyle.cardSpacing),
            const Expanded(child: SizedBox.shrink()),
          ],
        ]),
      ));
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final (i, row) in rows.indexed) ...[
        if (i > 0) const SizedBox(height: AppStyle.cardSpacing),
        row,
      ],
    ]);
  }
}

/// One dashboard card: the title row, then [children] in a column that
/// fills the row's height (a [Spacer] among them pushes what follows down).
class _DashCard extends StatelessWidget {
  const _DashCard(
      {required this.icon,
      required this.title,
      required this.children,
      this.subtitle,
      this.trailing,
      this.onTitle});
  final IconData icon;
  final String title;
  final String? subtitle;
  final Widget? trailing;
  final VoidCallback? onTitle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final head = _CardTitle(
        icon: icon,
        title: title,
        subtitle: subtitle,
        trailing: trailing ??
            (onTitle == null
                ? null
                : Icon(AppIcons.caretRight, size: 18, color: context.colors.onSurfaceVariant)));
    return Card(
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: const EdgeInsets.all(Space.m),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (onTitle == null)
            head
          else
            InkWell(borderRadius: context.controlRadius, onTap: onTitle, child: head),
          const SizedBox(height: Space.m),
          ...children,
        ]),
      ),
    );
  }
}

/// A number set large over its label.
class _BigNumber extends StatelessWidget {
  const _BigNumber(this.value, this.label, {this.color});
  final String value;
  final String label;
  final Color? color;

  @override
  Widget build(BuildContext context) => Column(children: [
        Text(value,
            style: context.text.headlineSmall?.copyWith(
                fontWeight: FontWeight.w700,
                color: color,
                fontFeatures: const [FontFeature.tabularFigures()])),
        const SizedBox(height: 2),
        Text(label,
            maxLines: 2,
            textAlign: TextAlign.center,
            overflow: TextOverflow.ellipsis,
            style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
      ]);
}

/// A labelled progress bar: what it measures, how far, and the numbers.
class _Meter extends StatelessWidget {
  const _Meter({required this.label, required this.value, required this.trailing, this.color});
  final String label;
  final double value;
  final String trailing;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    return Semantics(
      label: '$label $trailing',
      child: ExcludeSemantics(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            Expanded(child: Text(label, style: small)),
            Text(trailing,
                style: small?.copyWith(fontFeatures: const [FontFeature.tabularFigures()])),
          ]),
          const SizedBox(height: Space.xs),
          ClipRRect(
            borderRadius: BorderRadius.circular(3),
            child: TweenAnimationBuilder<double>(
              tween: Tween(end: value.clamp(0, 1).toDouble()),
              duration: Motion.of(Ease.move),
              curve: Ease.curve,
              builder: (context, v, _) => LinearProgressIndicator(
                value: v,
                minHeight: 6,
                color: color ?? colors.primary,
                backgroundColor: colors.onSurface.withValues(alpha: 0.08),
              ),
            ),
          ),
        ]),
      ),
    );
  }
}

/// "Today 14:26", "Yesterday 09:10" or the day.
String _whenLabel(DateTime at, DateTime now) {
  String two(int n) => n.toString().padLeft(2, '0');
  final clock = '${two(at.hour)}:${two(at.minute)}';
  final days = DateUtils.dateOnly(now).difference(DateUtils.dateOnly(at)).inDays;
  return switch (days) {
    0 => tr('Today {0}', [clock]),
    1 => tr('Yesterday {0}', [clock]),
    _ => '${at.year}-${two(at.month)}-${two(at.day)}',
  };
}

/// 继续精学: the video studied last, its four steps as chips, how far it
/// got, and a button back into it.
class _ContinueStudyCard extends StatelessWidget {
  const _ContinueStudyCard({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) => FutureBuilder<StudyStore>(
        future: controller.loadStudyStore(),
        builder: (context, snapshot) {
          final colors = context.colors;
          final latest = snapshot.data?.latest;
          if (latest == null || latest.title.isEmpty) {
            return _DashCard(
              icon: AppIcons.graduationCap,
              title: tr('Continue studying'),
              children: [
                Text(
                    tr('No video studied yet. Open the learning drawer on a video and go through its four steps.'),
                    style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
                const Spacer(),
                const SizedBox(height: Space.m),
                SizedBox(
                  height: 44,
                  child: FilledButton.icon(
                    style: LearningStyle.soft(context),
                    onPressed: () => unawaited(openLevelVideos(context, controller)),
                    icon: Icon(AppIcons.filmReel, size: 18),
                    label: Text(tr('Videos at your level')),
                  ),
                ),
              ],
            );
          }
          final item = VideoItem(
              id: latest.id,
              title: latest.title,
              channel: '',
              url: 'https://www.youtube.com/watch?v=${latest.id}');
          final step = latest.step.index;
          final steps = StudyStep.values.length;
          return _DashCard(
            icon: AppIcons.graduationCap,
            title: tr('Continue studying'),
            trailing: Text(tr('Last studied {0}', [_whenLabel(latest.at, DateTime.now())]),
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
            children: [
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                ClipRRect(
                  borderRadius: BorderRadius.circular(Radii.m),
                  child: SizedBox(
                    width: 128,
                    child: AspectRatio(
                      aspectRatio: 16 / 9,
                      child: Image(
                        image: thumbnailFor(item, controller.thumbnailDirectory,
                            width: 320, size: 'mqdefault'),
                        fit: BoxFit.cover,
                        errorBuilder: (context, error, stack) =>
                            ColoredBox(color: colors.surfaceContainerHighest),
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: Space.m),
                Expanded(
                  child: Text(latest.title,
                      maxLines: 3,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600)),
                ),
              ]),
              const SizedBox(height: Space.m),
              Wrap(spacing: Space.xs, runSpacing: Space.xs, children: [
                for (final s in StudyStep.values) _StepChip(step: s, current: latest.step),
              ]),
              const SizedBox(height: Space.m),
              _Meter(
                label: tr('Step {0} of 4 · {1}', [step + 1, studyStepName(latest.step)]),
                value: step / steps,
                trailing: '${(step * 100 / steps).round()}%',
              ),
              const Spacer(),
              const SizedBox(height: Space.m),
              SizedBox(
                height: 44,
                child: FilledButton.icon(
                  style: LearningStyle.soft(context),
                  onPressed: () {
                    unawaited(controller.play(item));
                    Navigator.of(context).popUntil((route) => route.isFirst);
                  },
                  icon: Icon(AppIcons.playCircle, size: 18),
                  label: Text(tr('Continue studying')),
                ),
              ),
            ],
          );
        },
      );
}

/// One of the four steps: ticked when done, outlined in the accent when
/// it is the one to do now.
class _StepChip extends StatelessWidget {
  const _StepChip({required this.step, required this.current});
  final StudyStep step;
  final StudyStep current;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final done = step.index < current.index;
    final now = step == current;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: 3),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(999),
        border: Border.all(color: now ? colors.primary : colors.outlineVariant),
        color: now ? colors.primary.withValues(alpha: 0.08) : null,
      ),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        if (done)
          Icon(AppIcons.check, size: 13, color: LearningStyle.learning(colors))
        else
          Text('${step.index + 1}',
              style: context.text.labelSmall?.copyWith(
                  fontWeight: FontWeight.w700,
                  color: now ? colors.primary : colors.onSurfaceVariant)),
        const SizedBox(width: Space.xs),
        Text(studyStepName(step),
            style: context.text.labelMedium?.copyWith(
                color: done ? colors.onSurfaceVariant : colors.onSurface,
                fontWeight: now ? FontWeight.w600 : null)),
      ]),
    );
  }
}

/// 生词本 in numbers: saved, being learnt, learnt, and two weeks of words
/// saved a day.
class _VocabularyDashCard extends StatelessWidget {
  const _VocabularyDashCard({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book;
    final colors = context.colors;
    final words = book?.words ?? const <VocabularyWord>[];
    Widget body(int learnt) {
      final learning = (words.length - learnt).clamp(0, words.length);
      return _DashCard(
        icon: AppIcons.bookOpenText,
        title: tr('Vocabulary book'),
        onTitle: words.isEmpty ? null : () => unawaited(openVocabularyBook(context, controller)),
        children: [
          Row(children: [
            Expanded(child: _BigNumber('${words.length}', tr('Words saved'))),
            Expanded(
                child: _BigNumber('$learning', tr('Being learnt'),
                    color: learning > 0 ? LearningStyle.learning(colors) : null)),
            Expanded(child: _BigNumber('$learnt', tr('Learnt'))),
          ]),
          const SizedBox(height: Space.m),
          _SavedChart(words: words),
          const Spacer(),
          const SizedBox(height: Space.m),
          SizedBox(
            height: 44,
            child: FilledButton.icon(
              style: LearningStyle.soft(context),
              onPressed:
                  words.isEmpty ? null : () => unawaited(openVocabularyBook(context, controller)),
              icon: Icon(AppIcons.bookOpenText, size: 18),
              label: Text(tr('Open vocabulary book')),
            ),
          ),
        ],
      );
    }

    if (book == null || words.isEmpty) return body(0);
    final store = reviewStoreOf(book);
    return ListenableBuilder(
        listenable: store, builder: (context, _) => body(store.knownCount(words)));
  }
}

/// Words saved each of the last two weeks' days, today brightest.
class _SavedChart extends StatelessWidget {
  const _SavedChart({required this.words});
  final List<VocabularyWord> words;

  static const days = 14;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final today = DateUtils.dateOnly(DateTime.now());
    final perDay = List.filled(days, 0);
    for (final w in words) {
      final ago = today.difference(DateUtils.dateOnly(w.added)).inDays;
      if (ago >= 0 && ago < days) perDay[days - 1 - ago]++;
    }
    final most = perDay.fold<int>(1, math.max);
    final total = perDay.fold<int>(0, (a, b) => a + b);
    return Semantics(
      label: tr('{0} words saved in the last two weeks', [total]),
      child: ExcludeSemantics(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          SizedBox(
            height: 48,
            child: Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
              for (final (i, n) in perDay.indexed) ...[
                if (i > 0) const SizedBox(width: 4),
                Expanded(
                  child: TweenAnimationBuilder<double>(
                    tween: Tween(end: n == 0 ? 2 : 6 + 42 * n / most),
                    duration: Motion.of(Ease.move),
                    curve: Ease.curve,
                    builder: (context, h, _) => Container(
                      height: h,
                      decoration: BoxDecoration(
                        color: n == 0
                            ? colors.onSurface.withValues(alpha: 0.1)
                            : colors.primary.withValues(alpha: i == days - 1 ? 1 : 0.45),
                        borderRadius: BorderRadius.circular(2),
                      ),
                    ),
                  ),
                ),
              ],
            ]),
          ),
          const SizedBox(height: Space.xs),
          Text(tr('{0} words saved in the last two weeks', [total]),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        ]),
      ),
    );
  }
}

/// How long a video runs, as the recommendations filter it.
enum _Length { any, short, medium, long }

extension on _Length {
  String get label => switch (this) {
        _Length.any => tr('Any length'),
        _Length.short => tr('Under 5 min'),
        _Length.medium => tr('5–20 min'),
        _Length.long => tr('Over 20 min'),
      };

  bool fits(int? seconds) => switch (this) {
        _Length.any => true,
        _Length.short => seconds != null && seconds < 300,
        _Length.medium => seconds != null && seconds >= 300 && seconds <= 1200,
        _Length.long => seconds != null && seconds > 1200,
      };
}

/// Videos the recommendations show instead of searching, for tests.
@visibleForTesting
List<VideoItem>? debugLevelPicks;

/// 按你的水平推荐: a few videos measured against what the learner knows,
/// with the difficulty, language and length to pick by, and the whole
/// list one tap away.
class _LevelPicks extends StatefulWidget {
  const _LevelPicks({required this.controller, required this.columns});
  final AppController controller;
  final int columns;

  @override
  State<_LevelPicks> createState() => _LevelPicksState();
}

class _LevelPicksState extends State<_LevelPicks> {
  AppController get controller => widget.controller;

  // One list kept for the session, so coming back to the page shows it
  // again instead of searching YouTube anew.
  static VideoListLoader? _kept;
  static Object? _keptFor;

  // Graded listening, asked for once the measured list has ended with
  // too few to fill the card: it is searched by level, not measured
  // first, so it nearly always has something.
  static VideoListLoader? _backup;
  static bool _keptGraded = false;

  late String _language = _defaultLevelLanguage(controller);
  VideoLevel _band = VideoLevel.right;
  _Length _length = _Length.any;
  VideoListLoader? _loader;

  @override
  void initState() {
    super.initState();
    _open();
  }

  @override
  void dispose() {
    _loader?.removeListener(_changed);
    _backup?.removeListener(_changed);
    controller.levelVideos.removeListener(_changed);
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  void _open() {
    _loader?.removeListener(_changed);
    _backup?.removeListener(_changed);
    controller.levelVideos
      ..removeListener(_changed)
      ..addListener(_changed);
    final key = (_language, _band, controller.learning.levelKey);
    if (_keptFor != key) {
      _kept?.dispose();
      _backup?.dispose();
      _backup = null;
      _keptFor = key;
      // Without a level, nothing measured fits yet: graded listening at
      // the beginner's tier, rather too easy than too hard.
      final native = controller.learning.levelIn(_language) == null
          ? null
          : controller.spokenVideoList(_language, LevelVideoKind.native, band: _band);
      _keptGraded = native == null;
      _kept = native ?? controller.spokenVideoList(_language, LevelVideoKind.graded);
    }
    _loader = _kept?..addListener(_changed);
    _backup?.addListener(_changed);
  }

  /// Asks for graded listening when the measured list has stopped with
  /// fewer than [shown]: never an empty card while YouTube answers.
  void _fillUp(int found, int shown) {
    final loader = _loader;
    if (_backup != null || _keptGraded || loader == null || loader.loading) return;
    if (found >= shown) return;
    _backup = controller.spokenVideoList(_language, LevelVideoKind.graded)?..addListener(_changed);
  }

  bool _fits(VideoItem item) =>
      _length.fits(item.duration) && controller.levelVideos.feltOf(_language, item.id) == null;

  void _set(VoidCallback change) => setState(() {
        change();
        _open();
      });

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final picks = debugLevelPicks;
    final loader = _loader;
    final askLevel = picks == null &&
        controller.learning.levelIn(_language) == null &&
        !controller.levelVideos.levelAsked(_language);
    final shown = widget.columns * 2;
    final measured = [
      for (final item in picks ?? loader?.items ?? const <VideoItem>[])
        if (_fits(item)) item
    ];
    if (picks == null) {
      // After this frame: asking may call back at once.
      final found = measured.length;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _fillUp(found, shown);
      });
    }
    final seen = {for (final item in measured) item.id};
    final items = [
      ...measured,
      for (final item in _backup?.items ?? const <VideoItem>[])
        if (_fits(item) && seen.add(item.id)) item
    ].take(shown).toList();
    final loading = (loader?.loading ?? false) || (_backup?.loading ?? false);
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    Widget menu<T>(T value, List<T> values, String Function(T) name, void Function(T) pick) =>
        PopupMenuButton<T>(
          initialValue: value,
          tooltip: '',
          onSelected: pick,
          itemBuilder: (context) => [
            for (final v in values) PopupMenuItem(value: v, child: Text(name(v))),
          ],
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: 6),
            decoration: BoxDecoration(
                border: Border.all(color: colors.outlineVariant),
                borderRadius: context.controlRadius),
            child: Row(mainAxisSize: MainAxisSize.min, children: [
              Text(name(value), style: context.text.labelLarge),
              const SizedBox(width: Space.xs),
              Icon(AppIcons.caretDown, size: 14, color: colors.onSurfaceVariant),
            ]),
          ),
        );
    return Card(
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: const EdgeInsets.all(Space.m),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          // On a phone the way to more is the arrow alone, so the title
          // keeps the row.
          LayoutBuilder(
            builder: (context, constraints) => _CardTitle(
              icon: AppIcons.sparkle,
              title: tr('Picked for your level'),
              subtitle: tr('Real videos measured against the words you know'),
              trailing: constraints.maxWidth < 480
                  ? IconButton(
                      tooltip: tr('See more'),
                      onPressed: () => unawaited(openLevelVideos(context, controller)),
                      icon: Icon(AppIcons.caretRight, size: 16))
                  : TextButton(
                      onPressed: () => unawaited(openLevelVideos(context, controller)),
                      child: Row(mainAxisSize: MainAxisSize.min, children: [
                        Text(tr('See more')),
                        const SizedBox(width: Space.xs),
                        Icon(AppIcons.caretRight, size: 14),
                      ]),
                    ),
            ),
          ),
          // Until the level is known the filters have nothing to work on.
          if (!askLevel) ...[
            const SizedBox(height: Space.m),
            Wrap(
                spacing: Space.s,
                runSpacing: Space.s,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Text(tr('Difficulty'), style: small),
                  for (final band in const [
                    VideoLevel.easy,
                    VideoLevel.right,
                    VideoLevel.challenging,
                    VideoLevel.hard
                  ])
                    ChoiceChip(
                      label: Text(_LevelVideosPageState._bandName(band)),
                      selected: _band == band,
                      onSelected: (_) => _set(() => _band = band),
                      visualDensity: VisualDensity.compact,
                    ),
                  const SizedBox(width: Space.m),
                  Text(tr('Language'), style: small),
                  menu<String>(_language, levelTestLanguages, _languageName,
                      (l) => _set(() => _language = l)),
                  const SizedBox(width: Space.m),
                  Text(tr('Length'), style: small),
                  menu<_Length>(
                      _length, _Length.values, (l) => l.label, (l) => setState(() => _length = l)),
                ]),
          ],
          const SizedBox(height: Space.m),
          if (askLevel)
            _LevelStart(
              onTest: () async {
                await openLevelTest(context, controller.learning, language: _language);
                controller.levelVideos.markLevelAsked(_language);
                if (mounted) _set(() {});
              },
              onPick: (tier) async {
                controller.levelVideos.markLevelAsked(_language);
                await controller.learning.setLevel(_language, levelForTier(_language, tier));
                if (mounted) _set(() {});
              },
              onSkip: () {
                controller.levelVideos.markLevelAsked(_language);
                _set(() {});
              },
            )
          else if (loader == null && picks == null)
            _LevelVideosCard(controller: controller)
          else if (items.isEmpty && loading)
            _PickSkeleton(columns: widget.columns)
          else if (items.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: Space.l),
              child: Text(
                  loader?.error != null
                      ? tr("Couldn't load: {0}", [loader!.error!])
                      : tr('No videos found at this difficulty yet. Try another, or see more.'),
                  textAlign: TextAlign.center,
                  style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
            )
          else
            _PickGrid(
              columns: widget.columns,
              children: [
                for (final item in items)
                  _PickTile(
                    item: item,
                    language: _language,
                    controller: controller,
                    onFelt: (tooHard) {
                      controller.levelVideos.feel(_language, item, tooHard: tooHard);
                      ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(
                          content: Text(tooHard
                              ? tr('Got it. Picks will lean a little easier.')
                              : tr('Got it. Picks will lean a little harder.'))));
                    },
                    onOpen: () {
                      unawaited(controller.play(item, from: items));
                      Navigator.of(context).popUntil((route) => route.isFirst);
                    },
                  ),
              ],
            ),
        ]),
      ),
    );
  }
}

/// Asked once per language before the first picks, as GPT drew it: the
/// two-minute test first, saying one's level second, or skipping, which
/// starts from beginners' graded listening.
class _LevelStart extends StatelessWidget {
  const _LevelStart({required this.onTest, required this.onPick, required this.onSkip});
  final VoidCallback onTest;

  /// 0 just starting, 1 beginner, 2 intermediate, 3 advanced.
  final ValueChanged<int> onPick;
  final VoidCallback onSkip;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final names = [tr('Just starting'), tr('Beginner'), tr('Intermediate'), tr('Advanced')];
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 420),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: Space.l),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(tr('Find videos that suit you'),
                textAlign: TextAlign.center,
                style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700)),
            const SizedBox(height: Space.xs),
            Text(tr('Two minutes on your vocabulary make the picks fit better.'),
                textAlign: TextAlign.center,
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
            const SizedBox(height: Space.m),
            FilledButton(
                onPressed: onTest, child: Text(tr('Take the level test · about 2 minutes'))),
            const SizedBox(height: Space.s),
            PopupMenuButton<int>(
              tooltip: '',
              onSelected: onPick,
              itemBuilder: (context) => [
                for (final (i, name) in names.indexed) PopupMenuItem(value: i, child: Text(name)),
              ],
              child: IgnorePointer(
                child: OutlinedButton(onPressed: () {}, child: Text(tr('I know my level'))),
              ),
            ),
            const SizedBox(height: Space.xs),
            TextButton(onPressed: onSkip, child: Text(tr('Skip for now'))),
          ]),
        ),
      ),
    );
  }
}

class _PickGrid extends StatelessWidget {
  const _PickGrid({required this.columns, required this.children});
  final int columns;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Column(children: [
        for (var i = 0; i < children.length; i += columns) ...[
          if (i > 0) const SizedBox(height: Space.m),
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            for (var j = i; j < i + columns; j++) ...[
              if (j > i) const SizedBox(width: Space.m),
              Expanded(child: j < children.length ? children[j] : const SizedBox.shrink()),
            ],
          ]),
        ],
      ]);
}

class _PickSkeleton extends StatelessWidget {
  const _PickSkeleton({required this.columns});
  final int columns;

  @override
  Widget build(BuildContext context) {
    final fill = context.colors.onSurface.withValues(alpha: 0.06);
    Widget bar(double width, double height) => Container(
        width: width,
        height: height,
        decoration: BoxDecoration(color: fill, borderRadius: BorderRadius.circular(4)));
    return _PickGrid(columns: columns, children: [
      for (var i = 0; i < columns; i++)
        Row(children: [
          bar(128, 72),
          const SizedBox(width: Space.m),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              bar(double.infinity, 12),
              const SizedBox(height: Space.s),
              bar(80, 12),
              const SizedBox(height: Space.s),
              bar(double.infinity, 6),
            ]),
          ),
        ]),
    ]);
  }
}

/// A recommended video: its picture and length, title, language, how hard
/// it is, and how much of it the learner knows as a bar.
class _PickTile extends StatelessWidget {
  const _PickTile(
      {required this.item,
      required this.language,
      required this.controller,
      required this.onOpen,
      this.onFelt});
  final VideoItem item;
  final String language;
  final AppController controller;
  final VoidCallback onOpen;

  /// The learner says it is too hard (true) or too easy.
  final ValueChanged<bool>? onFelt;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final reading = controller.levelVideos.readingOf(item.id);
    final known = reading?.language == language ? reading?.known : null;
    final level = reading?.language == language ? reading?.level : null;
    final levelColor = level == null ? null : LearningStyle.difficulty(colors, level);
    final seconds = item.duration;
    return InkWell(
      onTap: onOpen,
      borderRadius: context.controlRadius,
      child: Padding(
        padding: const EdgeInsets.all(Space.xs),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(Radii.m),
            child: SizedBox(
              width: 128,
              child: AspectRatio(
                aspectRatio: 16 / 9,
                child: Stack(fit: StackFit.expand, children: [
                  Image(
                    image: thumbnailFor(item, controller.thumbnailDirectory,
                        width: 320, size: 'mqdefault'),
                    fit: BoxFit.cover,
                    errorBuilder: (context, error, stack) =>
                        ColoredBox(color: colors.surfaceContainerHighest),
                  ),
                  if (seconds != null && seconds > 0)
                    Positioned(
                      right: 4,
                      bottom: 4,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                            color: const Color(0xCC000000), borderRadius: BorderRadius.circular(4)),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
                          child: Text(clockOf(Duration(seconds: seconds)),
                              style: const TextStyle(
                                  color: Colors.white, fontSize: 11, fontWeight: FontWeight.w600)),
                        ),
                      ),
                    ),
                ]),
              ),
            ),
          ),
          const SizedBox(width: Space.m),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Expanded(
                  child: Text(item.title,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600)),
                ),
                if (onFelt case final felt?)
                  SizedBox(
                    width: 24,
                    height: 24,
                    child: PopupMenuButton<bool>(
                      tooltip: tr('Too hard or too easy?'),
                      padding: EdgeInsets.zero,
                      iconSize: 16,
                      icon: Icon(AppIcons.dotsThreeVertical, color: colors.onSurfaceVariant),
                      onSelected: felt,
                      itemBuilder: (context) => [
                        PopupMenuItem(value: true, child: Text(tr('Too hard for me'))),
                        PopupMenuItem(value: false, child: Text(tr('Too easy for me'))),
                      ],
                    ),
                  ),
              ]),
              const SizedBox(height: Space.xs),
              Wrap(spacing: Space.xs, runSpacing: 2, children: [
                Text(_languageName(language),
                    style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                if (level != null)
                  StateChip(_LevelVideosPageState._bandName(level), color: levelColor!),
              ]),
              if (known != null) ...[
                const SizedBox(height: Space.xs),
                _Meter(
                  label: tr('Words known'),
                  value: known,
                  trailing: '${(known * 100).floor()}%',
                  color: levelColor,
                ),
              ],
            ]),
          ),
        ]),
      ),
    );
  }
}

/// 两分钟水平测试: the level in the language learnt most, how many words
/// are marked known, the test again; other languages' levels as chips.
class _LevelDashCard extends StatelessWidget {
  const _LevelDashCard({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final order = _levelTestOrder(learning);
    final main = order.where((l) => learning.levelIn(l) != null).firstOrNull ?? order.first;
    final level = learning.levelIn(main);
    final name = level == null ? null : _levelTestName(main, main == 'en' ? level + 1 : level);
    final marked = learning.book == null ? 0 : knownWordsOf(learning.book!).marked;
    final others = [
      for (final l in order)
        if (l != main && learning.levelIn(l) != null) l
    ];
    return _DashCard(
      icon: AppIcons.gauge,
      title: tr('Find your level in 2 minutes'),
      subtitle: tr('Say which words you know. Some are made up, to catch guessing.'),
      children: [
        Text(_languageName(main),
            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        Text(name ?? tr('Not tested yet'),
            style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w700)),
        if (marked > 0)
          Text(tr('{0} words marked as known', [marked]),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        if (others.isNotEmpty) ...[
          const SizedBox(height: Space.s),
          Wrap(spacing: Space.xs, runSpacing: Space.xs, children: [
            for (final l in others)
              ActionChip(
                visualDensity: VisualDensity.compact,
                label: Text(
                    '${_languageName(l)} · ${_levelTestName(l, l == 'en' ? learning.levelIn(l)! + 1 : learning.levelIn(l)!)}'),
                onPressed: () => unawaited(openLevelTest(context, learning, language: l)),
              ),
          ]),
        ],
        const Spacer(),
        const SizedBox(height: Space.m),
        Row(children: [
          Expanded(
            child: FilledButton.icon(
              style: LearningStyle.soft(context),
              onPressed: () => unawaited(openLevelTest(context, learning, language: main)),
              icon: Icon(AppIcons.arrowClockwise, size: 18),
              label: Text(level == null ? tr('Start the test') : tr('Test again')),
            ),
          ),
          const SizedBox(width: Space.s),
          IconButton(
            tooltip: tr('Other languages'),
            onPressed: () => unawaited(openLevelTest(context, learning)),
            icon: Icon(AppIcons.translate),
          ),
        ]),
      ],
    );
  }
}

/// 离线词典: the languages ready on this device, and the full list a tap
/// away.
class _DictionaryDashCard extends StatelessWidget {
  const _DictionaryDashCard({required this.controller});
  final AppController controller;

  static bool _ready(Learning learning, DictionaryPack p) => const {
        PackState.ready,
        PackState.downloaded,
        PackState.loading
      }.contains(learning.stateOf(p));

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final ready = [
      for (final p in DictionaryPack.values)
        if (_ready(learning, p)) p
    ];
    final busy = [
      for (final p in DictionaryPack.values)
        if (learning.stateOf(p) == PackState.downloading) p
    ];
    final green = LearningStyle.learning(colors);
    return _DashCard(
      icon: AppIcons.translate,
      title: tr('Offline dictionaries'),
      subtitle: tr('Download the languages you watch; then everything works offline'),
      children: [
        if (ready.isEmpty && busy.isEmpty)
          Text(tr('None downloaded yet.'),
              style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
        for (final p in [...ready, ...busy].take(4))
          Container(
            margin: const EdgeInsets.only(bottom: Space.xs),
            padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
            decoration: BoxDecoration(
                color: colors.onSurface.withValues(alpha: 0.04),
                borderRadius: context.controlRadius),
            child: Row(children: [
              Text(_packSample(p),
                  style: context.text.labelLarge
                      ?.copyWith(fontWeight: FontWeight.w700, color: colors.onSurfaceVariant)),
              const SizedBox(width: Space.m),
              Expanded(child: Text(_packLanguage(p), style: context.text.bodyMedium)),
              if (learning.stateOf(p) == PackState.downloading)
                SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2, value: learning.progressOf(p)))
              else ...[
                Icon(AppIcons.check, size: 16, color: green),
                const SizedBox(width: Space.xs),
                Text(tr('Installed'), style: context.text.bodySmall?.copyWith(color: green)),
              ],
            ]),
          ),
        if (ready.length + busy.length > 4)
          Text(tr('and {0} more', [ready.length + busy.length - 4]),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        const Spacer(),
        const SizedBox(height: Space.m),
        OutlinedButton.icon(
          onPressed: () => unawaited(_showDictionaries(context, learning)),
          icon: Icon(AppIcons.plus, size: 18),
          label: Text(tr('Add a dictionary')),
        ),
      ],
    );
  }
}

/// Every language's dictionary, to download or delete.
Future<void> _showDictionaries(BuildContext context, Learning learning) => showDialog<void>(
      context: context,
      builder: (context) => Dialog(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 760),
          child: SingleChildScrollView(
            child: ListenableBuilder(
                listenable: learning,
                builder: (context, _) => _DictionariesCard(learning: learning)),
          ),
        ),
      ),
    );

/// 最近导入 / 导出: what came in and went out lately, and the two ways to
/// do either.
class _ActivityCard extends StatefulWidget {
  const _ActivityCard({required this.controller, required this.book});
  final AppController controller;
  final VocabularyBook book;

  @override
  State<_ActivityCard> createState() => _ActivityCardState();
}

class _ActivityCardState extends State<_ActivityCard> {
  late final LearningLog _log = learningLogOf(widget.book);

  @override
  void initState() {
    super.initState();
    unawaited(_log.load());
  }

  static String _what(LearningLogEntry e) => switch (e.kind) {
        LearningLogKind.knownWords => tr('Imported known words'),
        LearningLogKind.levelList => tr('Imported an exam word list'),
        LearningLogKind.ankiFile => tr('Exported an Anki file'),
        LearningLogKind.csv => tr('Exported a CSV file'),
        LearningLogKind.ankiSend => tr('Sent to Anki'),
      };

  static bool _isImport(LearningLogKind kind) =>
      kind == LearningLogKind.knownWords || kind == LearningLogKind.levelList;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: _log,
        builder: (context, _) {
          final colors = context.colors;
          final now = DateTime.now();
          final entries = _log.entries.take(3).toList();
          return _DashCard(
            icon: AppIcons.arrowsDownUp,
            title: tr('Recent imports and exports'),
            children: [
              if (entries.isEmpty)
                Text(tr('Nothing imported or exported yet.'),
                    style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
              for (final e in entries)
                Padding(
                  padding: const EdgeInsets.only(bottom: Space.s),
                  child: Row(children: [
                    Icon(_isImport(e.kind) ? AppIcons.fileArrowUp : AppIcons.arrowSquareOut,
                        size: 18, color: colors.onSurfaceVariant),
                    const SizedBox(width: Space.s),
                    Expanded(
                      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                        Text(_what(e),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: context.text.bodyMedium),
                        Text(
                            [
                              tr('{0} words', [e.count]),
                              if (e.detail.isNotEmpty) e.detail,
                            ].join(' · '),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style:
                                context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                      ]),
                    ),
                    const SizedBox(width: Space.s),
                    Text(_whenLabel(e.at, now),
                        style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                    const SizedBox(width: Space.xs),
                    Icon(AppIcons.checkCircle, size: 16, color: LearningStyle.learning(colors)),
                  ]),
                ),
              const Spacer(),
              const SizedBox(height: Space.m),
              Row(children: [
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: () => unawaited(importKnownWords(context, widget.controller)),
                    icon: Icon(AppIcons.fileArrowUp, size: 18),
                    label: Text(tr('Import')),
                  ),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: widget.book.words.isEmpty
                        ? null
                        : () => unawaited(openVocabularyBook(context, widget.controller)),
                    icon: Icon(AppIcons.arrowSquareOut, size: 18),
                    label: Text(tr('Export')),
                  ),
                ),
              ]),
            ],
          );
        },
      );
}
