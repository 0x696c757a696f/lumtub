part of 'learning_page.dart';

/// The vocabulary book's overview above its words. Lumtub's words come
/// from videos, so the page leads with them: today's review with the
/// videos its words were heard in, where each language's words stand,
/// the days reviewed, and the videos most words came from.
class _VocabularyOverview extends StatefulWidget {
  const _VocabularyOverview({
    required this.controller,
    required this.book,
    required this.onLanguage,
    required this.onVideo,
  });

  final AppController controller;
  final VocabularyBook book;

  /// Shows the words of one language in the list below.
  final ValueChanged<String> onLanguage;

  /// Shows the words saved from one video in the list below.
  final ValueChanged<String> onVideo;

  @override
  State<_VocabularyOverview> createState() => _VocabularyOverviewState();
}

class _VocabularyOverviewState extends State<_VocabularyOverview> {
  late final ReviewStore _store = reviewStoreOf(widget.book);

  @override
  void initState() {
    super.initState();
    unawaited(_store.load());
  }

  void _review() => unawaited(openReview(context, widget.controller));

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([_store, widget.book]),
        builder: (context, _) => LayoutBuilder(
          builder: (context, constraints) {
            final width = constraints.maxWidth;
            final growth = textGrowth(context);
            final tv = LearningDevice.tv;
            final wide = !tv && width >= 900 && growth <= 1.35;
            // Saved lines are reviewed with the words but are not words:
            // the counts and sources below leave them out.
            final all = widget.book.words;
            final words = all.any((w) => w.isSentence)
                ? [
                    for (final w in all)
                      if (!w.isSentence) w,
                  ]
                : all;
            final now = DateTime.now();
            final dir = widget.controller.thumbnailDirectory;
            final cardPad = tv ? Space.xl : Space.xl;
            // Wide: two rows of two cards, 3 : 2; each card is told its inner
            // width because IntrinsicHeight rows cannot query LayoutBuilder.
            final big = wide ? (width - Space.l) * 3 / 5 : width;
            final small = wide ? (width - Space.l) * 2 / 5 : width;

            final today = _TodayCard(
              store: _store,
              words: all,
              now: now,
              thumbnails: dir,
              width: math.max(200.0, big - cardPad * 2),
              locked: !widget.controller.learning.unlocked,
              expandFooter: wide,
              onReview: _review,
            );
            final states = _StatesCard(
              store: _store,
              words: words,
              expandFooter: wide,
              onLanguage: widget.onLanguage,
            );
            final activity = _ActivityCard(
              store: _store,
              now: now,
              width: math.max(200.0, big - cardPad * 2),
              expandFooter: wide,
            );
            final sources = _SourcesCard(
              words: words,
              thumbnails: dir,
              width: math.max(200.0, small - cardPad * 2),
              expandFooter: wide,
              onVideo: widget.onVideo,
            );

            Widget pair(Widget a, Widget b) => wide
                ? IntrinsicHeight(
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Expanded(flex: 3, child: a),
                        const SizedBox(width: Space.l),
                        Expanded(flex: 2, child: b),
                      ],
                    ),
                  )
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      a,
                      const SizedBox(height: Space.l),
                      b,
                    ],
                  );

            return FocusTraversalGroup(
              policy: ReadingOrderTraversalPolicy(),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  pair(today, states),
                  const SizedBox(height: Space.l),
                  pair(activity, sources),
                ],
              ),
            );
          },
        ),
      );
}

/// A language's name for the book; its code when no dictionary has it.
String _bookLanguageName(String language) {
  for (final pack in DictionaryPack.values) {
    if (pack.language == language) return _packLanguage(pack);
  }
  return language.toUpperCase();
}

TextStyle? _cardTitle(BuildContext context) =>
    (LearningDevice.tv ? context.text.titleLarge : context.text.titleMedium)?.copyWith(
      fontWeight: FontWeight.w700,
    );

const _figures = [FontFeature.tabularFigures()];

/// A video's picture, 16:9, rounded, excluded from screen-reader semantics.
Widget _videoPicture(String videoId, Directory? thumbnails, double width) => ClipRRect(
      borderRadius: BorderRadius.circular(Radii.l),
      child: SizedBox(
        width: width,
        height: width * 9 / 16,
        child: Builder(
          builder: (context) => ColoredBox(
            color: context.colors.surfaceContainerHighest,
            child: Image(
              image: thumbnailFor(
                VideoItem(
                  id: videoId,
                  title: '',
                  channel: '',
                  url: 'https://www.youtube.com/watch?v=$videoId',
                ),
                thumbnails,
                width: 320,
                size: 'mqdefault',
              ),
              fit: BoxFit.cover,
              excludeFromSemantics: true,
              errorBuilder: (context, error, stack) => Center(
                child: Icon(
                  AppIcons.filmSlate,
                  size: 20,
                  color: context.colors.onSurfaceVariant,
                ),
              ),
            ),
          ),
        ),
      ),
    );

/// Today's review: how much is left and how long it takes, a bar of done
/// against left, the videos today's words were heard in, and the button.
class _TodayCard extends StatelessWidget {
  const _TodayCard({
    required this.store,
    required this.words,
    required this.now,
    required this.thumbnails,
    required this.width,
    required this.locked,
    required this.expandFooter,
    required this.onReview,
  });

  final ReviewStore store;
  final List<VocabularyWord> words;
  final DateTime now;
  final Directory? thumbnails;
  final double width;
  final bool locked;
  final bool expandFooter;
  final VoidCallback onReview;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final growth = textGrowth(context);
    final queue = store.due(words, now);
    final done = store.reviewedOn(now);
    final total = done + queue.length;
    final streak = store.streak(now);
    final scenes = todaysScenes(queue).where((s) => s.videoId.isNotEmpty).take(3).toList();
    final muted = (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
      color: colors.onSurfaceVariant,
    );
    final perRow = width >= 440 && growth <= 1.35 ? 3 : (width >= 260 ? 2 : 1);
    final picture = (width - Space.m * (perRow - 1)) / perRow;
    final fire = LearningStyle.hard(colors);

    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Wrap(
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: Space.s,
              runSpacing: Space.xs,
              children: [
                Semantics(
                  header: true,
                  child: Text(tr("Today's review"), style: _cardTitle(context)),
                ),
                if (streak > 0)
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
                    decoration: BoxDecoration(
                      color: fire.withValues(alpha: 0.12),
                      borderRadius: context.controlRadius,
                      border: Border.all(color: fire.withValues(alpha: 0.3)),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(AppIcons.fire, size: 14, color: fire),
                        const SizedBox(width: Space.xs),
                        Text(
                          tr('{0} days in a row', [streak]),
                          style: context.text.labelMedium?.copyWith(
                            color: fire,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
            const SizedBox(height: Space.m),
            Wrap(
              crossAxisAlignment: WrapCrossAlignment.end,
              spacing: Space.s,
              runSpacing: Space.xs,
              children: [
                Text(
                  queue.isEmpty ? tr('All done for today') : tr('{0} left', [queue.length]),
                  style: context.text.headlineMedium?.copyWith(
                    fontWeight: FontWeight.w700,
                    fontFeatures: _figures,
                  ),
                ),
                if (queue.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(bottom: Space.xs),
                    child:
                        Text(tr('About {0} min', [store.minutesFor(queue.length)]), style: muted),
                  ),
              ],
            ),
            const SizedBox(height: Space.m),
            _Meter(
              label: tr('Reviewed today'),
              value: total == 0 ? 1 : done / total,
              trailing: '$done / $total',
            ),
            if (scenes.isNotEmpty) ...[
              const SizedBox(height: Space.l),
              Text(
                tr("Today's words come from"),
                style: context.text.labelLarge?.copyWith(color: colors.onSurfaceVariant),
              ),
              const SizedBox(height: Space.s),
              Wrap(
                spacing: Space.m,
                runSpacing: Space.m,
                children: [
                  for (final scene in scenes)
                    SizedBox(
                      width: picture,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Stack(
                            children: [
                              _videoPicture(scene.videoId, thumbnails, picture),
                              PositionedDirectional(
                                start: Space.xs,
                                bottom: Space.xs,
                                child: ExcludeSemantics(
                                  child: Container(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: Space.xs + 2,
                                      vertical: Space.xxs,
                                    ),
                                    decoration: BoxDecoration(
                                      color: const Color(0xCC000000),
                                      borderRadius: BorderRadius.circular(Radii.s),
                                    ),
                                    child: Text(
                                      tr('{0} words', [scene.words.length]),
                                      style: context.text.labelSmall?.copyWith(
                                        color: Colors.white,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: Space.xs),
                          Text(
                            scene.title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: context.text.bodySmall,
                          ),
                        ],
                      ),
                    ),
                ],
              ),
            ],
            if (expandFooter) const Spacer(),
            const SizedBox(height: Space.l),
            LearningFocusFrame(
              child: ConstrainedBox(
                constraints: BoxConstraints(minHeight: tv ? 54 : Space.huge),
                child: FilledButton.icon(
                  style: LearningStyle.action(context),
                  onPressed: onReview,
                  icon: Icon(locked ? AppIcons.lock : AppIcons.playCircle, size: tv ? 22 : 18),
                  label: Text(queue.isEmpty ? tr('Open') : tr('Start review')),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Where each language's words stand: new, being learnt, learnt, as one
/// bar of three parts, each part also written out below.
class _StatesCard extends StatelessWidget {
  const _StatesCard({
    required this.store,
    required this.words,
    required this.expandFooter,
    required this.onLanguage,
  });

  final ReviewStore store;
  final List<VocabularyWord> words;
  final bool expandFooter;
  final ValueChanged<String> onLanguage;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final by = <String, List<VocabularyWord>>{};
    for (final w in words) {
      by.putIfAbsent(w.language, () => []).add(w);
    }
    final languages = by.entries.toList()..sort((a, b) => b.value.length.compareTo(a.value.length));
    final shades = [
      colors.onSurface.withValues(alpha: 0.16),
      LearningStyle.learning(colors),
      colors.primary,
    ];
    final names = [tr('New words'), tr('Being learnt'), tr('Learnt')];
    final small = (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
      color: colors.onSurfaceVariant,
    );
    final totals = [0, 0, 0];
    final rows = <Widget>[];
    for (final MapEntry(key: language, value: list) in languages) {
      final fresh = list.where((w) => !store.hasReviewed(w.key)).length;
      final known = store.knownCount(list);
      final parts = [fresh, list.length - fresh - known, known];
      for (var i = 0; i < 3; i++) {
        totals[i] += parts[i];
      }
      rows.add(
        LearningFocusFrame(
          radius: context.controlRadius,
          child: Semantics(
            button: true,
            label: '${_bookLanguageName(language)}, '
                '${[for (var i = 0; i < 3; i++) '${names[i]} ${parts[i]}'].join(', ')}',
            child: ExcludeSemantics(
              child: InkWell(
                borderRadius: context.controlRadius,
                onTap: () => onLanguage(language),
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: Space.s, horizontal: Space.xs),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              _bookLanguageName(language),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
                            ),
                          ),
                          Text(tr('{0} words', [list.length]), style: small),
                          const SizedBox(width: Space.xs),
                          Icon(AppIcons.caretRight, size: 14, color: colors.onSurfaceVariant),
                        ],
                      ),
                      const SizedBox(height: Space.s),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(Radii.s),
                        child: SizedBox(
                          height: 10,
                          child: Row(
                            children: [
                              for (var i = 0; i < 3; i++)
                                if (parts[i] > 0)
                                  Expanded(flex: parts[i], child: Container(color: shades[i])),
                            ],
                          ),
                        ),
                      ),
                      const SizedBox(height: Space.xs),
                      Text(
                        [for (var i = 0; i < 3; i++) '${names[i]} ${parts[i]}'].join('  ·  '),
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: small,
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

    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Semantics(
              header: true,
              child: Text(tr('Word states'), style: _cardTitle(context)),
            ),
            const SizedBox(height: Space.s),
            ...rows,
            if (expandFooter) const Spacer(),
            const SizedBox(height: Space.l),
            // The legend, with the book's totals: colour never says it alone.
            Wrap(
              spacing: Space.xl,
              runSpacing: Space.m,
              children: [
                for (var i = 0; i < 3; i++)
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        '${totals[i]}',
                        style: context.text.titleLarge?.copyWith(
                          fontWeight: FontWeight.w700,
                          fontFeatures: _figures,
                        ),
                      ),
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          ExcludeSemantics(
                            child: Container(
                              width: 8,
                              height: 8,
                              decoration: BoxDecoration(color: shades[i], shape: BoxShape.circle),
                            ),
                          ),
                          const SizedBox(width: Space.xs),
                          Text(names[i], style: small),
                        ],
                      ),
                    ],
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Reviews by day: the last seven days as bars, or half a year as squares,
/// with this week against the last below.
class _ActivityCard extends StatefulWidget {
  const _ActivityCard({
    required this.store,
    required this.now,
    required this.width,
    required this.expandFooter,
  });

  final ReviewStore store;
  final DateTime now;
  final double width;
  final bool expandFooter;

  @override
  State<_ActivityCard> createState() => _ActivityCardState();
}

class _ActivityCardState extends State<_ActivityCard> {
  static bool _months = false;

  static const _weeks = 26;
  static const _height = 176.0;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final store = widget.store;
    final now = widget.now;
    final today = DateTime(now.year, now.month, now.day);
    int on(int daysAgo) => store.reviewedOn(DateTime(today.year, today.month, today.day - daysAgo));
    var thisWeek = 0;
    var lastWeek = 0;
    for (var i = 0; i < 7; i++) {
      thisWeek += on(i);
      lastWeek += on(i + 7);
    }
    final change = lastWeek == 0 ? null : ((thisWeek - lastWeek) * 100 / lastWeek).round();
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);

    Widget stat(String value, String label) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              value,
              style: context.text.titleLarge?.copyWith(
                fontWeight: FontWeight.w700,
                fontFeatures: _figures,
              ),
            ),
            Text(label, style: small),
          ],
        );

    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Wrap(
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: Space.m,
              runSpacing: Space.s,
              children: [
                Semantics(
                  header: true,
                  child: Text(tr('Study activity'), style: _cardTitle(context)),
                ),
                // Focus-framed pills rather than SegmentedButton so IntrinsicHeight
                // rows measure cleanly and TV focus stays clear.
                Wrap(
                  spacing: Space.xs,
                  runSpacing: Space.xs,
                  children: [
                    for (final (months, label) in [
                      (false, tr('Last 7 days')),
                      (true, tr('Six months')),
                    ])
                      _LearningFilterPill(
                        label: label,
                        selected: _months == months,
                        onTap: () {
                          Haptics.select();
                          setState(() => _months = months);
                        },
                      ),
                  ],
                ),
              ],
            ),
            const SizedBox(height: Space.l),
            SizedBox(
              height: _height,
              child: AnimatedSwitcher(
                duration: learningMotion(context, 220),
                child: _months ? _heat(context, today) : _bars(context, today),
              ),
            ),
            if (widget.expandFooter) const Spacer(),
            const SizedBox(height: Space.l),
            Wrap(
              spacing: Space.xxl,
              runSpacing: Space.m,
              crossAxisAlignment: WrapCrossAlignment.end,
              children: [
                stat('$thisWeek', tr('Reviewed this week')),
                stat(
                  (thisWeek / 7).toStringAsFixed(thisWeek % 7 == 0 ? 0 : 1),
                  tr('Daily average'),
                ),
                if (change != null)
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
                    decoration: BoxDecoration(
                      color: colors.primary.withValues(alpha: 0.12),
                      borderRadius: BorderRadius.circular(Radii.m),
                    ),
                    child: Text(
                      tr('vs last week {0}', ['${change > 0 ? '+' : ''}$change%']),
                      style: context.text.labelMedium?.copyWith(
                        color: colors.primary,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
              ],
            ),
            const SizedBox(height: Space.s),
            Text(tr('About {0} s per word', [store.secondsPerWord.round()]), style: small),
          ],
        ),
      ),
    );
  }

  Widget _bars(BuildContext context, DateTime today) {
    final colors = context.colors;
    final local = MaterialLocalizations.of(context);
    final days = [for (var i = 6; i >= 0; i--) DateTime(today.year, today.month, today.day - i)];
    final counts = [for (final d in days) widget.store.reviewedOn(d)];
    final most = counts.fold(0, math.max);

    return Row(
      key: const ValueKey('bars'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (var i = 0; i < 7; i++)
          Expanded(
            child: Semantics(
              label: '${local.narrowWeekdays[days[i].weekday % 7]} ${counts[i]}',
              child: ExcludeSemantics(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: Space.xs),
                  child: Column(
                    children: [
                      Text(
                        counts[i] > 0 ? '${counts[i]}' : '',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.labelSmall?.copyWith(
                          color: i == 6 ? colors.primary : colors.onSurfaceVariant,
                          fontFeatures: _figures,
                        ),
                      ),
                      const SizedBox(height: Space.xxs),
                      Expanded(
                        child: Align(
                          alignment: Alignment.bottomCenter,
                          child: FractionallySizedBox(
                            heightFactor: most == 0 ? 0.04 : math.max(0.04, counts[i] / most),
                            child: Container(
                              constraints: const BoxConstraints(maxWidth: 40),
                              decoration: BoxDecoration(
                                gradient: LinearGradient(
                                  begin: Alignment.topCenter,
                                  end: Alignment.bottomCenter,
                                  colors: i == 6
                                      ? [colors.primary, colors.primary.withValues(alpha: 0.72)]
                                      : [
                                          colors.primary.withValues(alpha: 0.42),
                                          colors.primary.withValues(alpha: 0.18),
                                        ],
                                ),
                                borderRadius: const BorderRadius.vertical(
                                  top: Radius.circular(Radii.m),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                      const SizedBox(height: Space.s),
                      Text(
                        local.narrowWeekdays[days[i].weekday % 7],
                        maxLines: 1,
                        style: context.text.labelSmall?.copyWith(
                          color: i == 6 ? colors.primary : colors.onSurfaceVariant,
                          fontWeight: i == 6 ? FontWeight.w700 : null,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }

  Widget _heat(BuildContext context, DateTime today) {
    final colors = context.colors;
    // Columns are weeks, Monday on top; the last column holds today.
    final lastMonday = today.subtract(Duration(days: today.weekday - 1));
    final first = DateTime(lastMonday.year, lastMonday.month, lastMonday.day - 7 * (_weeks - 1));
    final counts = <int>[];
    for (var d = first; !d.isAfter(today); d = DateTime(d.year, d.month, d.day + 1)) {
      counts.add(widget.store.reviewedOn(d));
    }
    final total = counts.fold(0, (a, b) => a + b);
    const gap = 3.0;
    final cell = math
        .min((widget.width - gap * (_weeks - 1)) / _weeks, (_height - 52 - gap * 6) / 7)
        .clamp(4.0, 22.0);
    final step = cell + gap;
    final local = MaterialLocalizations.of(context);
    final months = <(int, String)>[];
    for (var w = 0; w < _weeks - 1; w++) {
      final sunday = DateTime(first.year, first.month, first.day + w * 7 + 6);
      if (sunday.day <= 7) {
        months.add((w, local.formatShortMonthDay(DateTime(sunday.year, sunday.month))));
      }
    }
    final label = tr('Past six months · {0} reviews', [total]);

    return Semantics(
      key: const ValueKey('heat'),
      label: label,
      child: ExcludeSemantics(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            const SizedBox(height: Space.s),
            CustomPaint(
              size: Size(step * _weeks - gap, step * 7 - gap),
              painter: _HeatPainter(
                counts: counts,
                cell: cell,
                gap: gap,
                color: colors.primary,
                empty: colors.onSurface.withValues(alpha: 0.07),
              ),
            ),
            const SizedBox(height: Space.xs),
            SizedBox(
              height: 18,
              width: step * _weeks,
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  for (final (week, name) in months)
                    Positioned(
                      left: week * step,
                      child: Text(
                        name,
                        style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _HeatPainter extends CustomPainter {
  _HeatPainter({
    required this.counts,
    required this.cell,
    required this.gap,
    required this.color,
    required this.empty,
  });

  final List<int> counts;
  final double cell;
  final double gap;
  final Color color;
  final Color empty;

  @override
  void paint(Canvas canvas, Size size) {
    final most = counts.fold(0, math.max);
    final paint = Paint();
    final radius = Radius.circular(cell / 3);
    for (var i = 0; i < counts.length; i++) {
      final n = counts[i];
      final level = n == 0 || most == 0 ? 0 : (n * 4 / most).ceil().clamp(1, 4);
      paint.color =
          level == 0 ? empty : color.withValues(alpha: const <double>[0, 0.3, 0.5, 0.75, 1][level]);
      final x = (i ~/ 7) * (cell + gap);
      final y = (i % 7) * (cell + gap);
      canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(x, y, cell, cell), radius), paint);
    }
  }

  @override
  bool shouldRepaint(_HeatPainter old) =>
      !identical(old.counts, counts) || old.cell != cell || old.color != color;
}

/// The videos most words were saved from; tapping one shows its words.
class _SourcesCard extends StatelessWidget {
  const _SourcesCard({
    required this.words,
    required this.thumbnails,
    required this.width,
    required this.expandFooter,
    required this.onVideo,
  });

  final List<VocabularyWord> words;
  final Directory? thumbnails;
  final double width;
  final bool expandFooter;
  final ValueChanged<String> onVideo;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final count = <String, int>{};
    final titles = <String, String>{};
    for (final w in words) {
      if (w.videoId.isEmpty) continue;
      count.update(w.videoId, (n) => n + 1, ifAbsent: () => 1);
      if (w.videoTitle.isNotEmpty) titles[w.videoId] = w.videoTitle;
    }
    final videos = count.entries.toList()..sort((a, b) => b.value.compareTo(a.value));
    final most = videos.isEmpty ? 1 : videos.first.value;
    final picture = math.min(112.0, width * 0.36);
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);

    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Semantics(
              header: true,
              child: Text(tr('Where your words come from'), style: _cardTitle(context)),
            ),
            const SizedBox(height: Space.s),
            if (videos.isEmpty)
              Text(tr("Tap a word in a video's subtitles to save it."), style: small),
            for (final MapEntry(key: id, value: n) in videos.take(4))
              LearningFocusFrame(
                radius: context.controlRadius,
                child: Semantics(
                  button: true,
                  label: '${titles[id] ?? id}, ${tr('{0} words', [n])}',
                  child: InkWell(
                    borderRadius: context.controlRadius,
                    onTap: () => onVideo(id),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.s, horizontal: Space.xs),
                      child: Row(
                        children: [
                          _videoPicture(id, thumbnails, picture),
                          const SizedBox(width: Space.m),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  titles[id] ?? id,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                  style: context.text.bodyMedium?.copyWith(
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                                const SizedBox(height: Space.xs),
                                Row(
                                  children: [
                                    Expanded(
                                      child: ExcludeSemantics(
                                        child: ClipRRect(
                                          borderRadius: BorderRadius.circular(Radii.xs),
                                          child: LinearProgressIndicator(
                                            value: n / most,
                                            minHeight: 4,
                                            color: colors.primary,
                                            backgroundColor: colors.onSurface.withValues(
                                              alpha: 0.08,
                                            ),
                                          ),
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: Space.s),
                                    Text(tr('{0} words', [n]), style: small),
                                  ],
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
            if (expandFooter) const Spacer(),
          ],
        ),
      ),
    );
  }
}
