part of 'learning_page.dart';

/// Rows of dashboard cards with equal heights across each row, collapsing to
/// one column on phones or when system text size is greatly enlarged.
class _DashRow extends StatelessWidget {
  const _DashRow({required this.columns, required this.children});

  final int columns;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    if (children.isEmpty) return const SizedBox.shrink();
    final effectiveColumns = textGrowth(context) > 1.45 ? 1 : columns;
    if (effectiveColumns <= 1) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (i, child) in children.indexed) ...[
            if (i > 0) const SizedBox(height: AppStyle.cardSpacing),
            child,
          ],
        ],
      );
    }

    final rows = <Widget>[];
    for (var i = 0; i < children.length; i += effectiveColumns) {
      final row = children.sublist(i, math.min(i + effectiveColumns, children.length));
      rows.add(
        IntrinsicHeight(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (j, child) in row.indexed) ...[
                if (j > 0) const SizedBox(width: AppStyle.cardSpacing),
                Expanded(child: child),
              ],
              // A short last row keeps the columns' widths.
              for (var k = row.length; k < effectiveColumns; k++) ...[
                const SizedBox(width: AppStyle.cardSpacing),
                const Expanded(child: SizedBox.shrink()),
              ],
            ],
          ),
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, row) in rows.indexed) ...[
          if (i > 0) const SizedBox(height: AppStyle.cardSpacing),
          row,
        ],
      ],
    );
  }
}

/// The home's surfaces: delegates to [LearningSurface] so every card shares
/// one calm look and honours active skins.
class _Panel extends StatelessWidget {
  const _Panel({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => LearningSurface(child: child);
}

/// One dashboard card: the title row, then [children] in a column that
/// fills the row's height (a [Spacer] among them pushes what follows down).
class _DashCard extends StatelessWidget {
  const _DashCard({
    super.key,
    required this.title,
    required this.children,
    this.subtitle,
    this.trailing,
    this.onTitle,
  });

  final String title;
  final String? subtitle;
  final Widget? trailing;
  final VoidCallback? onTitle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final tv = LearningDevice.tv;
    final head = _CardTitle(
      title: title,
      subtitle: subtitle,
      trailing: trailing ??
          (onTitle == null
              ? null
              : Icon(AppIcons.caretRight,
                  size: tv ? 18 : 16, color: context.colors.onSurfaceVariant)),
    );
    return _Panel(
      child: Padding(
        padding: EdgeInsets.all(tv ? Space.xl : Space.l),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (onTitle == null)
              head
            else
              LearningFocusFrame(
                child: Semantics(
                  button: true,
                  label: title,
                  child: InkWell(
                    borderRadius: context.controlRadius,
                    onTap: onTitle,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.xxs),
                      child: head,
                    ),
                  ),
                ),
              ),
            if (children.isNotEmpty) const SizedBox(height: Space.m),
            ...children,
          ],
        ),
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
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(label, maxLines: 2, overflow: TextOverflow.ellipsis, style: small),
                ),
                const SizedBox(width: Space.s),
                Text(
                  trailing,
                  style: small?.copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
                ),
              ],
            ),
            const SizedBox(height: Space.xs),
            ClipRRect(
              borderRadius: BorderRadius.circular(Radii.xs),
              child: TweenAnimationBuilder<double>(
                tween: Tween(end: value.clamp(0, 1).toDouble()),
                duration: learningMotion(context, 240),
                curve: Ease.curve,
                builder: (context, v, _) => LinearProgressIndicator(
                  value: v,
                  minHeight: 6,
                  color: colors.primary,
                  backgroundColor: colors.onSurface.withValues(alpha: 0.08),
                ),
              ),
            ),
          ],
        ),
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

/// 继续精学: the video studied last, how far it got across its four steps,
/// and a button back into it. Nothing until a video has been studied.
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
          final tv = LearningDevice.tv;
          final growth = textGrowth(context);
          final item = VideoItem(
            id: latest.id,
            title: latest.title,
            channel: '',
            url: 'https://www.youtube.com/watch?v=${latest.id}',
          );
          final step = latest.step.index;
          final steps = StudyStep.values.length;

          void resume() {
            unawaited(controller.play(item));
            Navigator.of(context).popUntil((route) => route.isFirst);
          }

          final button = LearningFocusFrame(
            child: FilledButton.icon(
              style: LearningStyle.action(context).copyWith(
                minimumSize: WidgetStatePropertyAll(Size(0, tv ? 54 : Space.huge)),
                padding: WidgetStatePropertyAll(
                  EdgeInsets.symmetric(horizontal: tv ? Space.xl : Space.l, vertical: Space.s),
                ),
              ),
              onPressed: resume,
              icon: Icon(AppIcons.playCircle, size: tv ? 22 : 18),
              label: Text(tr('Continue studying')),
            ),
          );

          final thumb = ClipRRect(
            borderRadius: context.thumbnailRadius,
            child: AspectRatio(
              aspectRatio: 16 / 9,
              child: ColoredBox(
                color: colors.surfaceContainerHighest,
                child: Image(
                  image: thumbnailFor(
                    item,
                    controller.thumbnailDirectory,
                    width: 320,
                    size: 'mqdefault',
                  ),
                  fit: BoxFit.cover,
                  excludeFromSemantics: true,
                  errorBuilder: (context, error, stack) => Center(
                    child: Icon(AppIcons.filmSlate, size: 24, color: colors.onSurfaceVariant),
                  ),
                ),
              ),
            ),
          );

          final about = Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(AppIcons.graduationCap, size: tv ? 18 : 15, color: colors.primary),
                  const SizedBox(width: Space.xs),
                  Flexible(
                    child: Text(
                      tr('Continue where you left off'),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: (tv ? context.text.labelLarge : context.text.labelMedium)?.copyWith(
                        color: colors.primary,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: Space.xs),
              Text(
                latest.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: (tv ? context.text.titleLarge : context.text.titleMedium)?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
              const SizedBox(height: Space.m),
              _Meter(
                label: tr('Step {0} of 4 · {1}', [step + 1, studyStepName(latest.step)]),
                value: step / steps,
                trailing: '${(step * 100 / steps).round()}%',
              ),
              const SizedBox(height: Space.xs),
              Text(
                tr('Last studied {0}', [_whenLabel(latest.at, DateTime.now())]),
                style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                  color: colors.onSurfaceVariant,
                ),
              ),
            ],
          );

          return Padding(
            padding: const EdgeInsets.only(bottom: _gap),
            child: _Panel(
              child: Padding(
                padding: EdgeInsets.all(tv ? Space.xl : Space.l),
                child: LayoutBuilder(
                  builder: (context, constraints) {
                    final compact = constraints.maxWidth < 580 * math.min(growth, 1.35);
                    if (compact) {
                      return Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          if (growth > 1.5) ...[
                            thumb,
                            const SizedBox(height: Space.m),
                            about,
                          ] else
                            Row(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                SizedBox(width: 124, child: thumb),
                                const SizedBox(width: Space.m),
                                Expanded(child: about),
                              ],
                            ),
                          const SizedBox(height: Space.m),
                          button,
                        ],
                      );
                    }
                    return Row(
                      children: [
                        SizedBox(width: tv ? 240 : 204, child: thumb),
                        const SizedBox(width: Space.xl),
                        Expanded(child: about),
                        const SizedBox(width: Space.xl),
                        button,
                      ],
                    );
                  },
                ),
              ),
            ),
          );
        },
      );
}

/// Between the home's sections.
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

/// Wraps a nullable filter choice so dismissing a modal returns null without
/// changing the current value.
class _ModalChoice<T> {
  const _ModalChoice(this.value);
  final T value;
}

/// 按你的水平推荐: videos measured against what the learner knows, with
/// difficulty, kind, and length filters, and the full list one tap away.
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
            _language,
            controller.levelVideos.explainedIn ?? controller.interfaceExploreLanguage,
          ),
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

  void _set(VoidCallback change) {
    Haptics.select();
    setState(() {
      change();
      _open();
    });
  }

  Future<void> _pickModal<T>({
    required String title,
    required T value,
    required List<T> values,
    required String Function(T) name,
    required ValueChanged<T> onSelected,
  }) async {
    if (LearningDevice.tv) {
      final picked = await showAppDialog<_ModalChoice<T>>(
        context: context,
        builder: (context) => _LearningTvOptionDialog<T>(
          title: title,
          current: value,
          values: values,
          label: name,
        ),
      );
      if (picked != null && picked.value != value) onSelected(picked.value);
      return;
    }

    final picked = await pickFromSheet<_ModalChoice<T>>(
      context,
      [
        for (final v in values)
          (value: _ModalChoice<T>(v), icon: null, label: name(v), selected: v == value),
      ],
      title: title,
    );
    if (picked != null && picked.value != value) onSelected(picked.value);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final picks = debugLevelPicks;
    final loader = _loader;
    final hasLevel = controller.learning.levelIn(_language) != null;
    final askLevel = !hasLevel && !controller.levelVideos.levelAsked(_language);
    final shown = widget.columns * 2;
    final measured = [
      for (final item in picks ?? loader?.items ?? const <VideoItem>[])
        if (_fits(item)) item,
    ];
    if (picks == null) {
      // After this frame: asking may call back at once.
      final found = measured.length;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _fillUp(found, shown);
      });
    }
    final seen = {for (final item in measured) item.id};
    // Three to fifteen minutes first: an approachable sitting, not an evening.
    bool easyLength(VideoItem item) =>
        item.duration == null || (item.duration! >= 180 && item.duration! <= 900);
    final all = [
      ...measured,
      for (final item in _backup?.items ?? const <VideoItem>[])
        if (_fits(item) && seen.add(item.id)) item,
    ];
    final items = [
      ...all.where(easyLength),
      ...all.where((i) => !easyLength(i)),
    ].take(shown).toList();
    final loading = (loader?.loading ?? false) || (_backup?.loading ?? false);

    Widget filterMenu<T>({
      required String title,
      required IconData icon,
      required T value,
      required List<T> values,
      required String Function(T) name,
      required ValueChanged<T> onPick,
      required bool active,
    }) {
      if (tv || phone) {
        return _LearningFilterPill(
          icon: icon,
          label: name(value),
          selected: active,
          showCaret: true,
          onTap: () => unawaited(
            _pickModal<T>(
              title: title,
              value: value,
              values: values,
              name: name,
              onSelected: onPick,
            ),
          ),
        );
      }
      return PopupMenuButton<T>(
        initialValue: value,
        tooltip: title,
        onSelected: onPick,
        itemBuilder: (context) => [
          for (final v in values) PopupMenuItem(value: v, child: Text(name(v))),
        ],
        child: Container(
          constraints: const BoxConstraints(minHeight: 36),
          padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
          decoration: BoxDecoration(
            color: active ? colors.secondaryContainer : colors.surface,
            border: Border.all(color: active ? colors.outline : colors.outlineVariant),
            borderRadius: context.controlRadius,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 16, color: colors.onSurfaceVariant),
              const SizedBox(width: Space.xs),
              Flexible(
                child: Text(
                  name(value),
                  overflow: TextOverflow.ellipsis,
                  style: context.text.labelLarge?.copyWith(
                    color: active ? colors.onSecondaryContainer : colors.onSurface,
                  ),
                ),
              ),
              const SizedBox(width: Space.xs),
              Icon(AppIcons.caretDown, size: 14, color: colors.onSurfaceVariant),
            ],
          ),
        ),
      );
    }

    final filterControls = <Widget>[
      for (final kind in const [
        null,
        LevelVideoKind.graded,
        LevelVideoKind.native,
        LevelVideoKind.lessons,
      ])
        _LearningFilterPill(
          label: switch (kind) {
            null => tr('Suits me'),
            LevelVideoKind.graded => tr('Graded listening'),
            LevelVideoKind.native => tr('Native videos'),
            LevelVideoKind.lessons => tr('Lessons'),
          },
          selected: _kind == kind,
          onTap: () => _set(() => _kind = kind),
        ),
      if (hasLevel && (_kind == null || _kind == LevelVideoKind.native))
        filterMenu<VideoLevel>(
          title: tr('Difficulty'),
          icon: AppIcons.slidersHorizontal,
          value: _band,
          values: const [
            VideoLevel.easy,
            VideoLevel.right,
            VideoLevel.challenging,
            VideoLevel.hard,
          ],
          name: _LevelVideosPageState._bandName,
          onPick: (band) => _set(() => _band = band),
          active: _band != VideoLevel.right,
        ),
      filterMenu<_Length>(
        title: tr('Length'),
        icon: AppIcons.clock,
        value: _length,
        values: _Length.values,
        name: (l) => l.label,
        onPick: (l) => setState(() => _length = l),
        active: _length != _Length.any,
      ),
    ];

    void more() => unawaited(openLevelVideos(context, controller));

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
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
        Row(
          children: [
            Expanded(
              child: Semantics(
                header: true,
                child: Text(
                  tr('What do you want to hear today?'),
                  style: (tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ),
            // Only once there is something more to see.
            if (items.isNotEmpty)
              LearningFocusFrame(
                child: TextButton(
                  style: tv
                      ? TextButton.styleFrom(
                          minimumSize: const Size(0, 48),
                          padding: const EdgeInsets.symmetric(horizontal: Space.l),
                        )
                      : null,
                  onPressed: more,
                  child: Text.rich(
                    TextSpan(
                      children: [
                        TextSpan(text: tr('See more')),
                        WidgetSpan(
                          alignment: PlaceholderAlignment.middle,
                          child: Padding(
                            padding: const EdgeInsetsDirectional.only(start: Space.xs),
                            child: Icon(AppIcons.caretRight, size: tv ? 16 : 14),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        ),
        const SizedBox(height: Space.m),
        FocusTraversalGroup(
          policy: ReadingOrderTraversalPolicy(),
          child: FilterFlow(
            spacing: tv ? Space.m : Space.s,
            children: filterControls,
          ),
        ),
        const SizedBox(height: Space.l),
        if (loader == null && picks == null)
          _LevelVideosCard(controller: controller)
        else if (items.isEmpty && loading)
          _PickSkeleton(columns: widget.columns)
        else if (items.isEmpty)
          _Panel(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.xxl),
              child: Text(
                loader?.error != null
                    ? tr("Couldn't load: {0}", [loader!.error!])
                    : tr('No videos found at this difficulty yet. Try another, or see more.'),
                textAlign: TextAlign.center,
                style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
            ),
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
            Text(
              tr('Videos from nearby difficulty levels are also shown.'),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            const SizedBox(height: Space.s),
          ],
          FocusTraversalGroup(
            policy: ReadingOrderTraversalPolicy(),
            child: _PickGrid(
              columns: widget.columns,
              children: [
                for (final item in items)
                  _PickTile(
                    item: item,
                    language: _language,
                    controller: controller,
                    onFelt: tv
                        ? null
                        : (tooHard) {
                            controller.levelVideos.feel(_language, item, tooHard: tooHard);
                            ScaffoldMessenger.maybeOf(context)?.showSnackBar(
                              SnackBar(
                                content: Text(
                                  tooHard
                                      ? tr('Got it. Picks will lean a little easier.')
                                      : tr('Got it. Picks will lean a little harder.'),
                                ),
                              ),
                            );
                          },
                    onOpen: () {
                      unawaited(controller.play(item, from: items));
                      Navigator.of(context).popUntil((route) => route.isFirst);
                    },
                  ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

/// Interactive pill for video kinds and modal filters, sized comfortably on
/// phone, desktop, and TV with unmistakable focus frames.
class _LearningFilterPill extends StatelessWidget {
  const _LearningFilterPill({
    required this.label,
    required this.selected,
    required this.onTap,
    this.icon,
    this.showCaret = false,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;
  final IconData? icon;
  final bool showCaret;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final bg = selected ? colors.onSurface : colors.surface;
    final fg = selected ? colors.surface : colors.onSurface;

    return LearningFocusFrame(
      child: Semantics(
        button: true,
        selected: selected,
        label: label,
        child: Material(
          color: bg,
          shape: RoundedRectangleBorder(
            borderRadius: context.controlRadius,
            side: BorderSide(color: selected ? colors.onSurface : colors.outlineVariant),
          ),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: onTap,
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: tv ? 48 : 36),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? Space.l : Space.m,
                  vertical: Space.xs,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (icon case final iconData?) ...[
                      Icon(iconData, size: tv ? 20 : 16, color: fg),
                      const SizedBox(width: Space.xs),
                    ],
                    Flexible(
                      child: Text(
                        label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                          color: fg,
                          fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                        ),
                      ),
                    ),
                    if (showCaret) ...[
                      const SizedBox(width: Space.xs),
                      Icon(AppIcons.caretDown, size: tv ? 18 : 14, color: fg),
                    ],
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

/// D-pad friendly selection dialog used on TV instead of compact popups.
class _LearningTvOptionDialog<T> extends StatelessWidget {
  const _LearningTvOptionDialog({
    required this.title,
    required this.current,
    required this.values,
    required this.label,
  });

  final String title;
  final T current;
  final List<T> values;
  final String Function(T) label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return AlertDialog(
      title: Text(title),
      content: SizedBox(
        width: dialogWidth(context, 460),
        height: math.min(420, MediaQuery.sizeOf(context).height * 0.6),
        child: ListView.separated(
          itemCount: values.length,
          separatorBuilder: (_, __) => const SizedBox(height: Space.xs),
          itemBuilder: (context, index) {
            final value = values[index];
            final selected = value == current;
            return ListTile(
              autofocus: selected,
              minTileHeight: 54,
              selected: selected,
              leading: Icon(selected ? AppIcons.check : null, size: 20),
              title: Text(label(value), style: context.text.titleSmall),
              shape: RoundedRectangleBorder(
                borderRadius: context.controlRadius,
                side: BorderSide(color: selected ? colors.primary : colors.outlineVariant),
              ),
              onTap: () => Navigator.pop(context, _ModalChoice<T>(value)),
            );
          },
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
      ],
    );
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
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final names = [tr('Just starting'), tr('Beginner'), tr('Intermediate'), tr('Advanced')];

    Future<void> chooseTierModal() async {
      if (tv) {
        final picked = await showAppDialog<_ModalChoice<int>>(
          context: context,
          builder: (context) => _LearningTvOptionDialog<int>(
            title: tr('Choose my level'),
            current: 0,
            values: const [0, 1, 2, 3],
            label: (i) => names[i],
          ),
        );
        if (picked != null) onPick(picked.value);
        return;
      }
      final picked = await pickFromSheet<_ModalChoice<int>>(
        context,
        [
          for (final (i, name) in names.indexed)
            (value: _ModalChoice<int>(i), icon: null, label: name, selected: false),
        ],
        title: tr('Choose my level'),
      );
      if (picked != null) onPick(picked.value);
    }

    final introduction = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          tr('Find videos that suit you'),
          style: (tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
            fontWeight: FontWeight.w700,
          ),
        ),
        const SizedBox(height: Space.xs),
        Text(
          tr('Two minutes on your vocabulary make the picks fit better.'),
          style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
            color: colors.onSurfaceVariant,
          ),
        ),
      ],
    );

    final chooseButton = tv || phone
        ? LearningFocusFrame(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(minimumSize: Size(0, tv ? 52 : 44)),
              onPressed: () => unawaited(chooseTierModal()),
              icon: Icon(AppIcons.graduationCap, size: tv ? 20 : 18),
              label: Text(tr('Choose my level')),
            ),
          )
        : PopupMenuButton<int>(
            tooltip: tr('Choose my level'),
            onSelected: onPick,
            itemBuilder: (context) => [
              for (final (i, name) in names.indexed) PopupMenuItem(value: i, child: Text(name)),
            ],
            child: Container(
              constraints: const BoxConstraints(minHeight: 44),
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
              decoration: BoxDecoration(
                border: Border.all(color: colors.outlineVariant),
                borderRadius: context.controlRadius,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    tr('Choose my level'),
                    style: context.text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
                  ),
                  const SizedBox(width: Space.xs),
                  Icon(AppIcons.caretDown, size: 14, color: colors.onSurfaceVariant),
                ],
              ),
            ),
          );

    final actions = Wrap(
      spacing: Space.s,
      runSpacing: Space.s,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        LearningFocusFrame(
          child: FilledButton(
            style: LearningStyle.action(context).copyWith(
              minimumSize: WidgetStatePropertyAll(Size(0, tv ? 54 : Space.huge)),
            ),
            onPressed: onTest,
            child: Text(tr('Start the test · 2 min')),
          ),
        ),
        chooseButton,
        LearningFocusFrame(
          child: TextButton(
            style: tv ? TextButton.styleFrom(minimumSize: const Size(0, 50)) : null,
            onPressed: onSkip,
            child: Text(tr('Skip for now')),
          ),
        ),
      ],
    );

    return _Panel(
      child: Padding(
        padding: EdgeInsets.all(tv ? Space.xl : Space.l),
        // Wide: the words left, the buttons right, so the strip feels balanced;
        // narrow or large text: stacked cleanly.
        child: LayoutBuilder(
          builder: (context, constraints) {
            if (constraints.maxWidth < 740 * math.min(textGrowth(context), 1.35)) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  introduction,
                  const SizedBox(height: Space.l),
                  actions,
                ],
              );
            }
            return Row(
              children: [
                Expanded(flex: 3, child: introduction),
                const SizedBox(width: Space.xl),
                Expanded(flex: 4, child: actions),
              ],
            );
          },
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
  Widget build(BuildContext context) {
    final tv = LearningDevice.tv;
    return Column(
      children: [
        for (var i = 0; i < children.length; i += columns) ...[
          if (i > 0) SizedBox(height: tv ? Space.xxl : Space.xl),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (var j = i; j < i + columns; j++) ...[
                if (j > i) SizedBox(width: tv ? Space.xl : Space.l),
                Expanded(child: j < children.length ? children[j] : const SizedBox.shrink()),
              ],
            ],
          ),
        ],
      ],
    );
  }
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
          decoration: BoxDecoration(color: fill, borderRadius: BorderRadius.circular(Radii.s)),
        );
    return ExcludeSemantics(
      child: _PickGrid(
        columns: columns,
        children: [
          for (var i = 0; i < columns; i++)
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                AspectRatio(
                  aspectRatio: 16 / 9,
                  child: Container(
                    decoration: BoxDecoration(
                      color: fill,
                      borderRadius: context.thumbnailRadius,
                    ),
                  ),
                ),
                const SizedBox(height: Space.s),
                bar(double.infinity, 14),
                const SizedBox(height: Space.s),
                bar(96, 12),
              ],
            ),
        ],
      ),
    );
  }
}

/// A recommended video: 16:9 frame with duration and gentle hover play
/// indicator, followed by difficulty/known percentage, title, and channel.
class _PickTile extends StatefulWidget {
  const _PickTile({
    required this.item,
    required this.language,
    required this.controller,
    required this.onOpen,
    this.onFelt,
  });

  final VideoItem item;
  final String language;
  final AppController controller;
  final VoidCallback onOpen;

  /// The learner says it is too hard (true) or too easy.
  final ValueChanged<bool>? onFelt;

  @override
  State<_PickTile> createState() => _PickTileState();
}

class _PickTileState extends State<_PickTile> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final item = widget.item;
    final reading = widget.controller.levelVideos.readingOf(item.id);
    final known = reading?.language == widget.language ? reading?.known : null;
    final level = reading?.language == widget.language ? reading?.level : null;
    final levelColor = level == null ? null : LearningStyle.difficulty(colors, level);
    final seconds = item.duration;
    final small = (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
      color: colors.onSurfaceVariant,
    );
    final semanticsParts = [
      item.title,
      if (item.channel.isNotEmpty) item.channel,
      if (level != null) _LevelVideosPageState._bandName(level),
      if (known != null) '${tr('Words known')} ${(known * 100).floor()}%',
    ];

    return LearningFocusFrame(
      radius: context.cardRadius,
      child: MouseRegion(
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: Semantics(
          button: true,
          label: semanticsParts.join(', '),
          child: Material(
            color: colors.surfaceContainerLow,
            shape: RoundedRectangleBorder(
              borderRadius: context.cardRadius,
              side: BorderSide(color: colors.outlineVariant),
            ),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: widget.onOpen,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  AspectRatio(
                    aspectRatio: 16 / 9,
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        ColoredBox(color: colors.surfaceContainerHighest),
                        Image(
                          image: thumbnailFor(item, widget.controller.thumbnailDirectory),
                          fit: BoxFit.cover,
                          excludeFromSemantics: true,
                          errorBuilder: (context, error, stack) => Center(
                            child: Icon(
                              AppIcons.filmSlate,
                              size: 32,
                              color: colors.onSurfaceVariant,
                            ),
                          ),
                        ),
                        if (!tv)
                          AnimatedOpacity(
                            opacity: _hovered ? 1.0 : 0.0,
                            duration: learningMotion(context, 180),
                            child: const ColoredBox(
                              color: Color(0x4D000000),
                              child: Center(
                                child: DecoratedBox(
                                  decoration: BoxDecoration(
                                    color: Color(0xA6000000),
                                    shape: BoxShape.circle,
                                  ),
                                  child: Padding(
                                    padding: EdgeInsets.all(Space.s),
                                    child: Icon(AppIcons.playFill, size: 24, color: Colors.white),
                                  ),
                                ),
                              ),
                            ),
                          ),
                        if (seconds != null && seconds > 0)
                          PositionedDirectional(
                            end: Space.s,
                            bottom: Space.s,
                            child: ExcludeSemantics(
                              child: DecoratedBox(
                                decoration: BoxDecoration(
                                  color: const Color(0xCC000000),
                                  borderRadius: BorderRadius.circular(Radii.s),
                                ),
                                child: Padding(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: Space.xs + 2,
                                    vertical: Space.xxs,
                                  ),
                                  child: Text(
                                    clockOf(Duration(seconds: seconds)),
                                    style: const TextStyle(
                                      color: Colors.white,
                                      fontSize: 12,
                                      fontWeight: FontWeight.w600,
                                      fontFeatures: [FontFeature.tabularFigures()],
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                  Padding(
                    padding: EdgeInsets.all(tv ? Space.l : Space.m),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (level != null || known != null) ...[
                          Text.rich(
                            TextSpan(
                              children: [
                                if (level != null)
                                  TextSpan(
                                    text: _LevelVideosPageState._bandName(level),
                                    style: context.text.labelMedium?.copyWith(
                                      color: levelColor,
                                      fontWeight: FontWeight.w700,
                                    ),
                                  ),
                                if (known != null)
                                  TextSpan(
                                    text: '${level != null ? ' · ' : ''}${tr('Words known')} '
                                        '${(known * 100).floor()}%',
                                  ),
                              ],
                            ),
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: small,
                          ),
                          const SizedBox(height: Space.xs),
                        ],
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(
                              child: Text(
                                item.title,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                                style: (tv ? context.text.titleMedium : context.text.bodyLarge)
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                            ),
                            if (widget.onFelt case final felt?)
                              SizedBox(
                                width: 32,
                                height: 32,
                                child: PopupMenuButton<bool>(
                                  tooltip: tr('Too hard or too easy?'),
                                  padding: EdgeInsets.zero,
                                  iconSize: 16,
                                  icon: Icon(
                                    AppIcons.dotsThreeVertical,
                                    color: colors.onSurfaceVariant,
                                  ),
                                  onSelected: felt,
                                  itemBuilder: (context) => [
                                    PopupMenuItem(value: true, child: Text(tr('Too hard for me'))),
                                    PopupMenuItem(value: false, child: Text(tr('Too easy for me'))),
                                  ],
                                ),
                              ),
                          ],
                        ),
                        if (item.channel.isNotEmpty) ...[
                          const SizedBox(height: Space.xs),
                          Text(
                            item.channel,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: small,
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
    );
  }
}

/// 我的学习: the tools as clear rows, each with a concise status line.
class _ToolsCard extends StatelessWidget {
  const _ToolsCard({required this.controller});

  final AppController controller;

  static bool _ready(Learning learning, DictionaryPack p) => const {
        PackState.ready,
        PackState.downloaded,
        PackState.loading,
      }.contains(learning.stateOf(p));

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final words = learning.book?.wordCount ?? 0;
    final ready = [
      for (final p in DictionaryPack.values)
        if (_ready(learning, p)) _packLanguage(p),
    ];

    Widget row(IconData icon, String title, String detail, VoidCallback onTap) =>
        LearningFocusFrame(
          child: Semantics(
            button: true,
            label: '$title, $detail',
            child: InkWell(
              onTap: onTap,
              borderRadius: context.controlRadius,
              child: ConstrainedBox(
                constraints: BoxConstraints(minHeight: tv ? 56 : 48),
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: Space.s, horizontal: Space.xs),
                  child: Row(
                    children: [
                      Icon(icon, size: tv ? 22 : 18, color: colors.onSurfaceVariant),
                      const SizedBox(width: Space.m),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              title,
                              style: (tv ? context.text.titleSmall : context.text.bodyMedium)
                                  ?.copyWith(fontWeight: FontWeight.w600),
                            ),
                            Text(
                              detail,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: (tv ? context.text.bodyMedium : context.text.bodySmall)
                                  ?.copyWith(color: colors.onSurfaceVariant),
                            ),
                          ],
                        ),
                      ),
                      const SizedBox(width: Space.xs),
                      Icon(AppIcons.caretRight, size: tv ? 16 : 14, color: colors.onSurfaceVariant),
                    ],
                  ),
                ),
              ),
            ),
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
          () => unawaited(openVocabularyBook(context, controller)),
        ),
        row(
          AppIcons.fileArrowUp,
          tr('Import known words'),
          tr('Anki, a word list or an exam level'),
          () => unawaited(importKnownWords(context, controller)),
        ),
        row(
          AppIcons.translate,
          tr('Offline dictionaries'),
          ready.isEmpty
              ? tr('None downloaded yet.')
              : '${ready.take(3).join(' · ')} · ${tr('Installed')}',
          () => unawaited(_showDictionaries(context, learning)),
        ),
      ],
    );
  }
}

/// Every language's dictionary, to download or delete.
Future<void> _showDictionaries(BuildContext context, Learning learning) => showAppDialog<void>(
      context: context,
      builder: (context) => Dialog(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 760),
          child: SingleChildScrollView(
            child: ListenableBuilder(
              listenable: learning,
              builder: (context, _) => _DictionariesCard(learning: learning),
            ),
          ),
        ),
      ),
    );
