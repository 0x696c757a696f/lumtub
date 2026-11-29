part of 'learning_page.dart';

/// The vocabulary book's overview above its words: today's progress with
/// the one main action, a card per language, the days reviewed over half
/// a year and the last seven days.
class _VocabularyOverview extends StatefulWidget {
  const _VocabularyOverview({required this.controller, required this.book, required this.onView});
  final AppController controller;
  final VocabularyBook book;

  /// Shows the words of one language in the list below.
  final ValueChanged<String> onView;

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
        builder: (context, _) => LayoutBuilder(builder: (context, constraints) {
          final width = constraints.maxWidth;
          final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
          final wide = width >= 900 && scale <= 1.5;
          final words = widget.book.words;
          final now = DateTime.now();
          final languages = <String, List<VocabularyWord>>{};
          for (final w in words) {
            languages.putIfAbsent(w.language, () => []).add(w);
          }
          final decks = languages.entries.toList()
            ..sort((a, b) => b.value.length.compareTo(a.value.length));
          final deckColumns = width >= 640 && scale <= 1.5 ? 2 : 1;
          final heat = _HeatCard(
              store: _store,
              now: now,
              width: (wide ? (width - Space.l) * 3 / 5 : width) - Space.xl * 2);
          final week = _WeekCard(store: _store, now: now);
          return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            _TodayHero(
                store: _store,
                words: words,
                now: now,
                locked: !widget.controller.learning.unlocked,
                onReview: _review),
            const SizedBox(height: Space.xl),
            Text(tr('Word lists'),
                style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700)),
            const SizedBox(height: Space.m),
            for (var i = 0; i < decks.length; i += deckColumns) ...[
              if (i > 0) const SizedBox(height: Space.l),
              IntrinsicHeight(
                child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  for (var j = i; j < i + deckColumns; j++) ...[
                    if (j > i) const SizedBox(width: Space.l),
                    Expanded(
                      child: j < decks.length
                          ? _DeckCard(
                              language: decks[j].key,
                              words: decks[j].value,
                              store: _store,
                              now: now,
                              onView: () => widget.onView(decks[j].key),
                              onReview: _review)
                          : const SizedBox.shrink(),
                    ),
                  ],
                ]),
              ),
            ],
            const SizedBox(height: Space.xl),
            if (wide)
              IntrinsicHeight(
                child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  Expanded(flex: 3, child: heat),
                  const SizedBox(width: Space.l),
                  Expanded(flex: 2, child: week),
                ]),
              )
            else ...[
              // Their spacers need a bounded height.
              IntrinsicHeight(child: heat),
              const SizedBox(height: Space.l),
              IntrinsicHeight(child: week),
            ],
          ]);
        }),
      );
}

/// A language's name for the book; its code when no dictionary has it.
String _bookLanguageName(String language) {
  for (final pack in DictionaryPack.values) {
    if (pack.language == language) return _packLanguage(pack);
  }
  return language.toUpperCase();
}

/// Today: a ring of what is done against what is left, how much is left,
/// the button that starts it, and the days in a row.
class _TodayHero extends StatelessWidget {
  const _TodayHero(
      {required this.store,
      required this.words,
      required this.now,
      required this.locked,
      required this.onReview});
  final ReviewStore store;
  final bool locked;
  final List<VocabularyWord> words;
  final DateTime now;
  final VoidCallback onReview;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final queue = store.due(words, now);
    final old = store.outlook(words, now).due;
    final fresh = math.max(0, queue.length - old);
    final done = store.reviewedOn(now);
    final total = done + queue.length;
    final streak = store.streak(now);
    final small = context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant);
    final figures = const [FontFeature.tabularFigures()];
    final ring = _ProgressRing(
      value: total == 0 ? 1 : done / total,
      size: 104,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Text('$done',
            style: context.text.headlineMedium
                ?.copyWith(fontWeight: FontWeight.w700, fontFeatures: figures)),
        Text('/ $total', style: context.text.bodySmall?.copyWith(color: colors.outline)),
      ]),
    );
    final about = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(tr("Today's progress"), style: small),
      const SizedBox(height: Space.xs),
      Wrap(
        crossAxisAlignment: WrapCrossAlignment.end,
        spacing: Space.s,
        children: [
          Text(queue.isEmpty ? tr('All done for today') : tr('{0} left', [queue.length]),
              style: context.text.headlineSmall?.copyWith(fontWeight: FontWeight.w700)),
          if (queue.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 3),
              child: Text(tr('About {0} min', [store.minutesFor(queue.length)]), style: small),
            ),
        ],
      ),
      const SizedBox(height: Space.s),
      Wrap(spacing: Space.l, runSpacing: Space.xs, children: [
        _Figure(label: tr('To review'), value: old),
        _Figure(label: tr('New words'), value: fresh),
      ]),
    ]);
    final start = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: Space.huge),
      child: FilledButton.icon(
        style: LearningStyle.action(context),
        onPressed: onReview,
        icon: Icon(locked ? AppIcons.lock : AppIcons.playCircle, size: 18),
        label: Text(queue.isEmpty ? tr('Open') : tr('Start review')),
      ),
    );
    final days = Column(
      crossAxisAlignment: CrossAxisAlignment.end,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(tr('days in a row'), style: small),
        Row(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Icon(AppIcons.fire, size: 22, color: LearningStyle.hard(colors)),
            const SizedBox(width: Space.xs),
            Text('$streak',
                style: context.text.displaySmall?.copyWith(
                    fontWeight: FontWeight.w700,
                    color: streak > 0 ? LearningStyle.hard(colors) : colors.outline,
                    fontFeatures: figures)),
          ],
        ),
      ],
    );
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: LayoutBuilder(builder: (context, constraints) {
          final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
          if (constraints.maxWidth < 640 || scale > 1.5) {
            return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Row(children: [
                ring,
                const SizedBox(width: Space.l),
                Expanded(child: about),
              ]),
              const SizedBox(height: Space.l),
              Row(children: [Expanded(child: start), const SizedBox(width: Space.l), days]),
            ]);
          }
          return Row(children: [
            ring,
            const SizedBox(width: Space.xl),
            Expanded(child: about),
            const SizedBox(width: Space.l),
            start,
            const SizedBox(width: Space.xxl),
            days,
          ]);
        }),
      ),
    );
  }
}

/// A label with its number after it: "To review 12".
class _Figure extends StatelessWidget {
  const _Figure({required this.label, required this.value});
  final String label;
  final int value;

  @override
  Widget build(BuildContext context) => Text.rich(TextSpan(children: [
        TextSpan(text: '$label  ', style: TextStyle(color: context.colors.onSurfaceVariant)),
        TextSpan(
            text: '$value',
            style: const TextStyle(
                fontWeight: FontWeight.w700, fontFeatures: [FontFeature.tabularFigures()])),
      ]));
}

/// A ring filled to [value] (0 to 1) around [child].
class _ProgressRing extends StatelessWidget {
  const _ProgressRing({required this.value, required this.size, required this.child});
  final double value;
  final double size;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return SizedBox.square(
      dimension: size,
      child: TweenAnimationBuilder<double>(
        tween: Tween(end: value.clamp(0, 1).toDouble()),
        duration: Motion.of(Ease.move),
        curve: Ease.curve,
        builder: (context, v, child) => CustomPaint(
          painter: _RingPainter(
              value: v, color: colors.primary, track: colors.onSurface.withValues(alpha: 0.08)),
          child: Center(child: child),
        ),
        child: child,
      ),
    );
  }
}

class _RingPainter extends CustomPainter {
  _RingPainter({required this.value, required this.color, required this.track});
  final double value;
  final Color color;
  final Color track;

  @override
  void paint(Canvas canvas, Size size) {
    const stroke = 9.0;
    final rect = Offset.zero & size;
    final arc = rect.deflate(stroke / 2);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = stroke
      ..strokeCap = StrokeCap.round;
    canvas.drawArc(arc, 0, math.pi * 2, false, paint..color = track);
    if (value > 0) {
      canvas.drawArc(arc, -math.pi / 2, math.pi * 2 * value, false, paint..color = color);
    }
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.value != value || old.color != color || old.track != track;
}

/// One language of the book: how many words, the share learnt, what is
/// waiting, and buttons to see its words or review.
class _DeckCard extends StatelessWidget {
  const _DeckCard(
      {required this.language,
      required this.words,
      required this.store,
      required this.now,
      required this.onView,
      required this.onReview});
  final String language;
  final List<VocabularyWord> words;
  final ReviewStore store;
  final DateTime now;
  final VoidCallback onView;
  final VoidCallback onReview;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final known = store.knownCount(words);
    final share = words.isEmpty ? 0.0 : known / words.length;
    final due = store.outlook(words, now).due;
    final fresh = words.where((w) => !store.hasReviewed(w.key)).length;
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    final percent = (share * 100).round();
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Container(
              width: 40,
              height: 40,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: colors.primary.withValues(alpha: 0.12),
                borderRadius: BorderRadius.circular(Radii.l),
              ),
              child: Icon(AppIcons.bookOpen, size: 20, color: colors.primary),
            ),
            const SizedBox(width: Space.m),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(_bookLanguageName(language),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w700)),
                Text(tr('{0} words', [words.length]), style: small),
              ]),
            ),
            const SizedBox(width: Space.s),
            Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
              Text.rich(TextSpan(children: [
                TextSpan(
                    text: '$percent',
                    style: context.text.titleLarge?.copyWith(
                        fontWeight: FontWeight.w700,
                        fontFeatures: const [FontFeature.tabularFigures()])),
                TextSpan(text: '%', style: small),
              ])),
              Text(tr('Learnt'), style: small),
            ]),
          ]),
          const SizedBox(height: Space.m),
          Semantics(
            label: '${tr('Learnt')} $percent%',
            child: ClipRRect(
              borderRadius: BorderRadius.circular(3),
              child: LinearProgressIndicator(
                value: share,
                minHeight: 6,
                color: colors.primary,
                backgroundColor: colors.onSurface.withValues(alpha: 0.08),
              ),
            ),
          ),
          const Spacer(),
          const SizedBox(height: Space.m),
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: Space.l,
            runSpacing: Space.s,
            children: [
              Wrap(spacing: Space.l, runSpacing: Space.xs, children: [
                _Figure(label: tr('To review'), value: due),
                _Figure(label: tr('New words'), value: fresh),
              ]),
              Wrap(spacing: Space.s, runSpacing: Space.s, children: [
                OutlinedButton(onPressed: onView, child: Text(tr('View'))),
                FilledButton(
                    style: LearningStyle.soft(context),
                    onPressed: onReview,
                    child: Text(tr('Review'))),
              ]),
            ],
          ),
        ]),
      ),
    );
  }
}

/// Reviews a day over the last six months, a square each, darker for more,
/// with this week against the last below.
class _HeatCard extends StatelessWidget {
  const _HeatCard({required this.store, required this.now, required this.width});
  final ReviewStore store;
  final DateTime now;

  /// The width inside the card's padding: no [LayoutBuilder], so the card
  /// can sit in an [IntrinsicHeight] beside the week.
  final double width;

  static const _weeks = 26;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final today = DateTime(now.year, now.month, now.day);
    // Columns are weeks, Monday on top; the last column holds today.
    final lastMonday = today.subtract(Duration(days: today.weekday - 1));
    final first = lastMonday.subtract(const Duration(days: 7 * (_weeks - 1)));
    final counts = <int>[];
    for (var d = first; !d.isAfter(today); d = DateTime(d.year, d.month, d.day + 1)) {
      counts.add(store.reviewedOn(d));
    }
    final total = counts.fold(0, (a, b) => a + b);
    int sumDays(int from, int to) {
      var sum = 0;
      for (var i = from; i < to; i++) {
        sum += store.reviewedOn(DateTime(today.year, today.month, today.day - i));
      }
      return sum;
    }

    final thisWeek = sumDays(0, 7);
    final lastWeek = sumDays(7, 14);
    final change = lastWeek == 0 ? null : ((thisWeek - lastWeek) * 100 / lastWeek).round();
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    final months = <(int, String)>[];
    final local = MaterialLocalizations.of(context);
    for (var w = 0; w < _weeks; w++) {
      final monday = DateTime(first.year, first.month, first.day + w * 7);
      final sunday = DateTime(monday.year, monday.month, monday.day + 6);
      if (sunday.day <= 7 && w < _weeks - 1) {
        months.add((w, local.formatShortMonthDay(DateTime(sunday.year, sunday.month))));
      }
    }
    Widget stat(String value, String label) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(value,
                style: context.text.titleLarge?.copyWith(
                    fontWeight: FontWeight.w700,
                    fontFeatures: const [FontFeature.tabularFigures()])),
            Text(label, style: small),
          ],
        );
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(tr('Study activity'),
              style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700)),
          const SizedBox(height: Space.xxs),
          Text(tr('Past six months · {0} reviews', [total]), style: small),
          const SizedBox(height: Space.l),
          Builder(builder: (context) {
            const gap = 4.0;
            final cell = ((width - gap * (_weeks - 1)) / _weeks).clamp(6.0, 24.0);
            final step = cell + gap;
            return Semantics(
              label: tr('Past six months · {0} reviews', [total]),
              child: ExcludeSemantics(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  CustomPaint(
                    size: Size(step * _weeks - gap, step * 7 - gap),
                    painter: _HeatPainter(
                        counts: counts,
                        cell: cell,
                        gap: gap,
                        color: colors.primary,
                        empty: colors.onSurface.withValues(alpha: 0.07)),
                  ),
                  const SizedBox(height: Space.s),
                  SizedBox(
                    height: 18,
                    width: step * _weeks,
                    child: Stack(clipBehavior: Clip.none, children: [
                      for (final (week, name) in months)
                        Positioned(
                          left: week * step,
                          child: Text(name,
                              style: context.text.labelSmall?.copyWith(color: colors.outline)),
                        ),
                    ]),
                  ),
                ]),
              ),
            );
          }),
          const Spacer(),
          const SizedBox(height: Space.l),
          const Divider(height: 1),
          const SizedBox(height: Space.l),
          Wrap(
            spacing: Space.xxl,
            runSpacing: Space.m,
            crossAxisAlignment: WrapCrossAlignment.end,
            children: [
              stat('$thisWeek', tr('Reviewed this week')),
              stat((thisWeek / 7).toStringAsFixed(thisWeek % 7 == 0 ? 0 : 1), tr('Daily average')),
              if (change != null)
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
                  decoration: BoxDecoration(
                    color: colors.primary.withValues(alpha: 0.12),
                    borderRadius: BorderRadius.circular(Radii.m),
                  ),
                  child: Text(tr('vs last week {0}', ['${change > 0 ? '+' : ''}$change%']),
                      style: context.text.labelMedium
                          ?.copyWith(color: colors.primary, fontWeight: FontWeight.w600)),
                ),
            ],
          ),
        ]),
      ),
    );
  }
}

class _HeatPainter extends CustomPainter {
  _HeatPainter(
      {required this.counts,
      required this.cell,
      required this.gap,
      required this.color,
      required this.empty});
  final List<int> counts;
  final double cell;
  final double gap;
  final Color color;
  final Color empty;

  @override
  void paint(Canvas canvas, Size size) {
    final most = counts.fold(0, math.max);
    final paint = Paint();
    final radius = Radius.circular(cell / 4);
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

/// Reviews on each of the last seven days as bars, today's in the accent.
class _WeekCard extends StatelessWidget {
  const _WeekCard({required this.store, required this.now});
  final ReviewStore store;
  final DateTime now;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final local = MaterialLocalizations.of(context);
    final days = [
      for (var i = 6; i >= 0; i--) DateTime(now.year, now.month, now.day - i),
    ];
    final counts = [for (final d in days) store.reviewedOn(d)];
    final most = counts.fold(0, math.max);
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(tr('Reviews this week'),
              style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700)),
          const SizedBox(height: Space.xxs),
          Text(tr('Last 7 days'), style: small),
          const SizedBox(height: Space.l),
          // Takes what the heat card beside it leaves, at least 150.
          Expanded(
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 150),
              child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                for (var i = 0; i < 7; i++)
                  Expanded(
                    child: Semantics(
                      label: '${local.narrowWeekdays[days[i].weekday % 7]} ${counts[i]}',
                      child: ExcludeSemantics(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: Space.xs),
                          child: Column(children: [
                            Expanded(
                              child: Align(
                                alignment: Alignment.bottomCenter,
                                child: FractionallySizedBox(
                                  heightFactor: most == 0 ? 0.04 : math.max(0.04, counts[i] / most),
                                  child: Tooltip(
                                    message: '${counts[i]}',
                                    child: Container(
                                      constraints: const BoxConstraints(maxWidth: 36),
                                      decoration: BoxDecoration(
                                        color: i == 6
                                            ? colors.primary
                                            : colors.primary.withValues(alpha: 0.35),
                                        borderRadius: BorderRadius.circular(Radii.m),
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                            const SizedBox(height: Space.s),
                            Text(local.narrowWeekdays[days[i].weekday % 7],
                                style: context.text.labelSmall?.copyWith(
                                    color: i == 6 ? colors.primary : colors.outline,
                                    fontWeight: i == 6 ? FontWeight.w700 : null)),
                          ]),
                        ),
                      ),
                    ),
                  ),
              ]),
            ),
          ),
          const SizedBox(height: Space.l),
          const Divider(height: 1),
          const SizedBox(height: Space.m),
          Text(tr('About {0} s per word', [store.secondsPerWord.round()]), style: small),
        ]),
      ),
    );
  }
}
