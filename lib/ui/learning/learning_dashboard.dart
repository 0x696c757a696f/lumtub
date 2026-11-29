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

/// The home's surfaces: a shade lighter than the page and no outline, so
/// the videos, not boxes, catch the eye. A skin that paints its panels
/// keeps its own card.
class _Panel extends StatelessWidget {
  const _Panel({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (context.skin?.panel != null) return Card(clipBehavior: Clip.antiAlias, child: child);
    final colors = context.colors;
    return Card(
      clipBehavior: Clip.antiAlias,
      color: Theme.of(context).brightness == Brightness.dark
          ? colors.surfaceContainer
          : colors.surfaceContainerLow,
      shape: RoundedRectangleBorder(borderRadius: context.cardRadius),
      child: child,
    );
  }
}

/// One dashboard card: the title row, then [children] in a column that
/// fills the row's height (a [Spacer] among them pushes what follows down).
class _DashCard extends StatelessWidget {
  const _DashCard(
      {super.key,
      required this.title,
      required this.children,
      this.subtitle,
      this.trailing,
      this.onTitle});
  final String title;
  final String? subtitle;
  final Widget? trailing;
  final VoidCallback? onTitle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final head = _CardTitle(
        title: title,
        subtitle: subtitle,
        trailing: trailing ??
            (onTitle == null
                ? null
                : Icon(AppIcons.caretRight, size: 16, color: context.colors.onSurfaceVariant)));
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.m),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (onTitle == null)
            head
          else
            InkWell(borderRadius: context.controlRadius, onTap: onTitle, child: head),
          if (children.isNotEmpty) const SizedBox(height: Space.s),
          ...children,
        ]),
      ),
    );
  }
}

/// A labelled progress bar: what it measures, how far, and the numbers.
class _Meter extends StatelessWidget {
  const _Meter({required this.label, required this.value, required this.trailing});
  final String label;
  final double value;
  final String trailing;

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
                color: colors.primary,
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
/// got, and a button back into it. Nothing until a video has been studied.
class _ContinueStudyCard extends StatelessWidget {
  const _ContinueStudyCard({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) => FutureBuilder<StudyStore>(
        future: controller.loadStudyStore(),
        builder: (context, snapshot) {
          final colors = context.colors;
          final latest = snapshot.data?.latest;
          if (latest == null || latest.title.isEmpty) return const SizedBox.shrink();
          final item = VideoItem(
              id: latest.id,
              title: latest.title,
              channel: '',
              url: 'https://www.youtube.com/watch?v=${latest.id}');
          final step = latest.step.index;
          final steps = StudyStep.values.length;
          final button = FilledButton.icon(
            style: LearningStyle.soft(context),
            onPressed: () {
              unawaited(controller.play(item));
              Navigator.of(context).popUntil((route) => route.isFirst);
            },
            icon: Icon(AppIcons.playCircle, size: 18),
            label: Text(tr('Continue studying')),
          );
          final thumb = ClipRRect(
            borderRadius: BorderRadius.circular(Radii.m),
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
          );
          final about = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(tr('Continue where you left off'),
                style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant)),
            const SizedBox(height: 2),
            Text(latest.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600)),
            const SizedBox(height: Space.s),
            _Meter(
              label: tr('Step {0} of 4 · {1}', [step + 1, studyStepName(latest.step)]),
              value: step / steps,
              trailing: '${(step * 100 / steps).round()}%',
            ),
            const SizedBox(height: Space.xs),
            Text(tr('Last studied {0}', [_whenLabel(latest.at, DateTime.now())]),
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
          ]);
          return Padding(
            padding: const EdgeInsets.only(bottom: _gap),
            child: _Panel(
              child: Padding(
                padding: const EdgeInsets.all(Space.m),
                child: LayoutBuilder(
                  builder: (context, constraints) => constraints.maxWidth < 560
                      ? Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                            SizedBox(width: 128, child: thumb),
                            const SizedBox(width: Space.m),
                            Expanded(child: about),
                          ]),
                          const SizedBox(height: Space.m),
                          ConstrainedBox(
                              constraints: const BoxConstraints(minHeight: Space.huge),
                              child: button),
                        ])
                      : Row(children: [
                          SizedBox(width: 200, child: thumb),
                          const SizedBox(width: Space.l),
                          Expanded(child: about),
                          const SizedBox(width: Space.l),
                          ConstrainedBox(
                              constraints: const BoxConstraints(minHeight: Space.huge),
                              child: button),
                        ]),
                ),
              ),
            ),
          );
        },
      );
}

/// Between the home's sections, as GPT measured it: 24 between modules.
const _gap = Space.xl;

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
  const _LevelPicks({required this.controller, required this.columns, required this.language});
  final AppController controller;
  final int columns;

  /// The language learnt now, picked at the top of the page.
  final String language;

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

  String get _language => widget.language;
  VideoLevel _band = VideoLevel.right;
  _Length _length = _Length.any;
  VideoListLoader? _loader;

  /// Which list: null for what suits the learner (measured videos, graded
  /// listening filling in), else one kind as the full page has them.
  static LevelVideoKind? _kind;

  @override
  void initState() {
    super.initState();
    _open();
  }

  @override
  void didUpdateWidget(_LevelPicks old) {
    super.didUpdateWidget(old);
    if (old.language != widget.language) _open();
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
    final key = (_language, _band, _kind, controller.learning.levelKey);
    if (_keptFor != key) {
      _kept?.dispose();
      _backup?.dispose();
      _backup = null;
      _keptFor = key;
      _keptGraded = _kind != null;
      _kept = switch (_kind) {
        LevelVideoKind.lessons => controller.lessonVideoList(
            _language, controller.levelVideos.explainedIn ?? controller.interfaceExploreLanguage),
        final LevelVideoKind kind => controller.spokenVideoList(_language, kind, band: _band),
        null => () {
            // Without a level, nothing measured fits yet: graded listening
            // at the beginner's tier, rather too easy than too hard.
            final native = controller.learning.levelIn(_language) == null
                ? null
                : controller.spokenVideoList(_language, LevelVideoKind.native, band: _band);
            _keptGraded = native == null;
            return native ?? controller.spokenVideoList(_language, LevelVideoKind.graded);
          }(),
      };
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
    final hasLevel = controller.learning.levelIn(_language) != null;
    final askLevel = !hasLevel && !controller.levelVideos.levelAsked(_language);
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
    // Three to fifteen minutes first: a start, not an evening (GPT's
    // review); the order within stays the list's.
    bool easyLength(VideoItem item) =>
        item.duration == null || (item.duration! >= 180 && item.duration! <= 900);
    final all = [
      ...measured,
      for (final item in _backup?.items ?? const <VideoItem>[])
        if (_fits(item) && seen.add(item.id)) item
    ];
    final items =
        [...all.where(easyLength), ...all.where((i) => !easyLength(i))].take(shown).toList();
    final loading = (loader?.loading ?? false) || (_backup?.loading ?? false);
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
              Flexible(
                  child: Text(name(value),
                      overflow: TextOverflow.ellipsis, style: context.text.labelLarge)),
              const SizedBox(width: Space.xs),
              Icon(AppIcons.caretDown, size: 14, color: colors.onSurfaceVariant),
            ]),
          ),
        );
    void more() => unawaited(openLevelVideos(context, controller));
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (askLevel) ...[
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
        ),
        const SizedBox(height: _gap),
      ],
      Row(children: [
        Expanded(
          child: Text(tr('What do you want to hear today?'),
              style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w700)),
        ),
        // Only once there is something more to see.
        if (items.isNotEmpty)
          TextButton(
            onPressed: more,
            child: Text.rich(TextSpan(children: [
              TextSpan(text: tr('See more')),
              WidgetSpan(
                  alignment: PlaceholderAlignment.middle,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(start: Space.xs),
                    child: Icon(AppIcons.caretRight, size: 14),
                  )),
            ])),
          ),
      ]),
      const SizedBox(height: Space.s),
      // What kind of listening, as the full page offers it; the difficulty
      // and length beside, as menus, so one row holds the choices.
      Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            for (final kind in const [
              null,
              LevelVideoKind.graded,
              LevelVideoKind.native,
              LevelVideoKind.lessons
            ])
              ChoiceChip(
                label: Text(switch (kind) {
                  null => tr('Suits me'),
                  LevelVideoKind.graded => tr('Graded listening'),
                  LevelVideoKind.native => tr('Native videos'),
                  LevelVideoKind.lessons => tr('Lessons'),
                }),
                selected: _kind == kind,
                onSelected: (_) => _set(() => _kind = kind),
                visualDensity: VisualDensity.compact,
              ),
            const SizedBox(width: Space.xs),
            // Until the level is known the difficulty has nothing to work on.
            if (hasLevel && (_kind == null || _kind == LevelVideoKind.native))
              menu<VideoLevel>(
                  _band,
                  const [
                    VideoLevel.easy,
                    VideoLevel.right,
                    VideoLevel.challenging,
                    VideoLevel.hard
                  ],
                  _LevelVideosPageState._bandName,
                  (band) => _set(() => _band = band)),
            menu<_Length>(
                _length, _Length.values, (l) => l.label, (l) => setState(() => _length = l)),
          ]),
      const SizedBox(height: Space.m),
      if (loader == null && picks == null)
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
      else ...[
        // The chosen band ran short and neighbours filled in: said, so the
        // filter does not look broken.
        if (hasLevel &&
            _kind != LevelVideoKind.graded &&
            _kind != LevelVideoKind.lessons &&
            items.any((item) {
              final reading = controller.levelVideos.readingOf(item.id);
              return reading != null && reading.language == _language && reading.level != _band;
            })) ...[
          Text(tr('Videos from nearby difficulty levels are also shown.'),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
          const SizedBox(height: Space.s),
        ],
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
      ],
    ]);
  }
}

/// Asked once per language over the picks: the two-minute test as the
/// page's one main button, the level said by hand, or closed. Beginners'
/// graded listening shows under it meanwhile.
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
    final introduction = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(tr('Find videos that suit you'),
          style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w700)),
      const SizedBox(height: Space.xs),
      Text(tr('Two minutes on your vocabulary make the picks fit better.'),
          style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
    ]);
    final actions = Wrap(
      spacing: Space.s,
      runSpacing: Space.xs,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        FilledButton(
            style: LearningStyle.action(context)
                .copyWith(minimumSize: const WidgetStatePropertyAll(Size(0, Space.huge))),
            onPressed: onTest,
            child: Text(tr('Start the test · 2 min'))),
        PopupMenuButton<int>(
          tooltip: tr('Choose my level'),
          onSelected: onPick,
          itemBuilder: (context) => [
            for (final (i, name) in names.indexed) PopupMenuItem(value: i, child: Text(name)),
          ],
          child: Padding(
            padding: const EdgeInsets.all(Space.s),
            child: Text.rich(
              TextSpan(children: [
                TextSpan(text: tr('Choose my level')),
                WidgetSpan(
                  alignment: PlaceholderAlignment.middle,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(start: Space.xs),
                    child: Icon(AppIcons.caretDown, size: 14, color: colors.onSurfaceVariant),
                  ),
                ),
              ]),
              style: context.text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
            ),
          ),
        ),
        // Says what it does, where an x would only say "close".
        TextButton(onPressed: onSkip, child: Text(tr('Skip for now'))),
      ],
    );
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        // Wide: the words left, the buttons right, so the strip is not a
        // corner of text in an empty box; narrow or large text: stacked.
        child: LayoutBuilder(builder: (context, constraints) {
          final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
          if (constraints.maxWidth < 760 || scale > 1.25) {
            return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              introduction,
              const SizedBox(height: Space.m),
              actions,
            ]);
          }
          return Row(children: [
            Expanded(flex: 3, child: introduction),
            const SizedBox(width: Space.xl),
            Expanded(flex: 4, child: actions),
          ]);
        }),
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
          if (i > 0) const SizedBox(height: Space.xl),
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            for (var j = i; j < i + columns; j++) ...[
              if (j > i) const SizedBox(width: Space.l),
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
        Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          AspectRatio(
            aspectRatio: 16 / 9,
            child: Container(
                decoration:
                    BoxDecoration(color: fill, borderRadius: BorderRadius.circular(Radii.m))),
          ),
          const SizedBox(height: Space.s),
          bar(double.infinity, 12),
          const SizedBox(height: Space.s),
          bar(80, 12),
        ]),
    ]);
  }
}

/// A recommended video as a video app shows one: the picture and length
/// on top, then the title, how hard it is and how much of it the learner
/// knows, and the channel.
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
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    return InkWell(
      onTap: onOpen,
      borderRadius: BorderRadius.circular(Radii.m),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        ClipRRect(
          borderRadius: BorderRadius.circular(Radii.m),
          child: AspectRatio(
            aspectRatio: 16 / 9,
            child: Stack(fit: StackFit.expand, children: [
              // Grey while the picture loads, not a hole.
              ColoredBox(color: colors.surfaceContainerHighest),
              Image(
                image: thumbnailFor(item, controller.thumbnailDirectory),
                fit: BoxFit.cover,
                errorBuilder: (context, error, stack) =>
                    ColoredBox(color: colors.surfaceContainerHighest),
              ),
              if (seconds != null && seconds > 0)
                Positioned(
                  right: 6,
                  bottom: 6,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                        color: const Color(0xCC000000), borderRadius: BorderRadius.circular(4)),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                      child: Text(clockOf(Duration(seconds: seconds)),
                          style: const TextStyle(
                              color: Colors.white, fontSize: 12, fontWeight: FontWeight.w600)),
                    ),
                  ),
                ),
            ]),
          ),
        ),
        const SizedBox(height: Space.s),
        // Whether it can be followed first, then what it is (GPT's review).
        // The language is the page's, picked at the top: only what was
        // measured goes here.
        if (level != null || known != null)
          Text.rich(
            TextSpan(children: [
              if (level != null)
                TextSpan(
                    text: _LevelVideosPageState._bandName(level),
                    style: context.text.labelLarge
                        ?.copyWith(color: levelColor, fontWeight: FontWeight.w600)),
              if (known != null)
                TextSpan(
                    text: '${level != null ? ' · ' : ''}${tr('Words known')} '
                        '${(known * 100).floor()}%'),
            ]),
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: small,
          ),
        if (level != null || known != null) const SizedBox(height: 2),
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Expanded(
            child: Text(item.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: context.text.bodyLarge?.copyWith(fontWeight: FontWeight.w600, height: 1.3)),
          ),
          if (onFelt case final felt?)
            SizedBox(
              width: 32,
              height: 32,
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
        if (item.channel.isNotEmpty)
          Text(item.channel, maxLines: 1, overflow: TextOverflow.ellipsis, style: small),
      ]),
    );
  }
}

/// 我的学习: the tools as rows, each a line of what it holds and a tap
/// away: the vocabulary book, importing known words, the dictionaries.
class _ToolsCard extends StatelessWidget {
  const _ToolsCard({required this.controller});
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
    final words = learning.book?.wordCount ?? 0;
    final ready = [
      for (final p in DictionaryPack.values)
        if (_ready(learning, p)) _packLanguage(p)
    ];
    Widget row(IconData icon, String title, String detail, VoidCallback onTap) => InkWell(
          onTap: onTap,
          borderRadius: context.controlRadius,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: Space.s, horizontal: Space.xs),
            child: Row(children: [
              Icon(icon, size: 18, color: colors.onSurfaceVariant),
              const SizedBox(width: Space.m),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(title,
                      style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600)),
                  Text(detail,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                ]),
              ),
              Icon(AppIcons.caretRight, size: 14, color: colors.onSurfaceVariant),
            ]),
          ),
        );
    return _DashCard(
      title: tr('My learning'),
      children: [
        row(
            AppIcons.bookOpenText,
            tr('Vocabulary book'),
            words == 0
                ? tr("Tap a word in a video's subtitles to save it.")
                : tr('{0} words', [words]),
            () => unawaited(openVocabularyBook(context, controller))),
        row(
            AppIcons.fileArrowUp,
            tr('Import known words'),
            tr('Anki, a word list or an exam level'),
            () => unawaited(importKnownWords(context, controller))),
        row(
            AppIcons.translate,
            tr('Offline dictionaries'),
            ready.isEmpty
                ? tr('None downloaded yet.')
                : '${ready.take(3).join(' · ')} · ${tr('Installed')}',
            () => unawaited(_showDictionaries(context, learning))),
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
