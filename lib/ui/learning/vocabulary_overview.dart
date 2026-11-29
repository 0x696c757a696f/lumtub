part of 'learning_page.dart';

/// The vocabulary book's overview above its words. Lumtub's words come
/// from videos, so the page leads with them: today's review with the
/// videos its words were heard in, where each language's words stand,
/// the days reviewed, and the videos most words came from.
class _VocabularyOverview extends StatefulWidget {
  const _VocabularyOverview(
      {required this.controller,
      required this.book,
      required this.onLanguage,
      required this.onVideo});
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
        builder: (context, _) => LayoutBuilder(builder: (context, constraints) {
          final width = constraints.maxWidth;
          final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
          final wide = width >= 900 && scale <= 1.5;
          // Saved lines are reviewed with the words but are not words:
          // the counts and sources below leave them out.
          final all = widget.book.words;
          final words = all.any((w) => w.isSentence)
              ? [
                  for (final w in all)
                    if (!w.isSentence) w
                ]
              : all;
          final now = DateTime.now();
          final dir = widget.controller.thumbnailDirectory;
          // Wide: two rows of two cards, 3 : 2; the cards of a row share
          // its height. Each card is told its inner width, as cards in an
          // IntrinsicHeight cannot ask with a LayoutBuilder.
          final big = wide ? (width - Space.l) * 3 / 5 : width;
          final small = wide ? (width - Space.l) * 2 / 5 : width;
          final today = _TodayCard(
              store: _store,
              words: all,
              now: now,
              thumbnails: dir,
              width: big - Space.xl * 2,
              locked: !widget.controller.learning.unlocked,
              onReview: _review);
          final states = _StatesCard(store: _store, words: words, onLanguage: widget.onLanguage);
          final activity = _ActivityCard(store: _store, now: now, width: big - Space.xl * 2);
          final sources = _SourcesCard(
              words: words, thumbnails: dir, width: small - Space.xl * 2, onVideo: widget.onVideo);
          Widget row(Widget a, Widget b) => wide
              ? IntrinsicHeight(
                  child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                    Expanded(flex: 3, child: a),
                    const SizedBox(width: Space.l),
                    Expanded(flex: 2, child: b),
                  ]),
                )
              : Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  IntrinsicHeight(child: a),
                  const SizedBox(height: Space.l),
                  IntrinsicHeight(child: b),
                ]);
          return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            row(today, states),
            const SizedBox(height: Space.l),
            row(activity, sources),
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

TextStyle? _cardTitle(BuildContext context) =>
    context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700);

const _figures = [FontFeature.tabularFigures()];

/// A video's picture, 16:9, rounded.
Widget _videoPicture(String videoId, Directory? thumbnails, double width) => ClipRRect(
      borderRadius: BorderRadius.circular(Radii.l),
      child: SizedBox(
        width: width,
        height: width * 9 / 16,
        child: Builder(
          builder: (context) => ColoredBox(
            color: context.colors.onSurface.withValues(alpha: 0.08),
            child: Image(
              image: thumbnailFor(
                  VideoItem(
                      id: videoId,
                      title: '',
                      channel: '',
                      url: 'https://www.youtube.com/watch?v=$videoId'),
                  thumbnails,
                  width: 320,
                  size: 'mqdefault'),
              fit: BoxFit.cover,
              errorBuilder: (context, error, stack) => const SizedBox.shrink(),
            ),
          ),
        ),
      ),
    );

/// Today's review: how much is left and how long it takes, a bar of done
/// against left, the videos today's words were heard in, and the button.
class _TodayCard extends StatelessWidget {
  const _TodayCard(
      {required this.store,
      required this.words,
      required this.now,
      required this.thumbnails,
      required this.width,
      required this.locked,
      required this.onReview});
  final ReviewStore store;
  final List<VocabularyWord> words;
  final DateTime now;
  final Directory? thumbnails;
  final double width;
  final bool locked;
  final VoidCallback onReview;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final queue = store.due(words, now);
    final done = store.reviewedOn(now);
    final total = done + queue.length;
    final streak = store.streak(now);
    final scenes = todaysScenes(queue).where((s) => s.videoId.isNotEmpty).take(3).toList();
    final muted = context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant);
    final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
    final perRow = width >= 420 && scale <= 1.5 ? 3 : 2;
    final picture = (width - Space.m * (perRow - 1)) / perRow;
    final fire = LearningStyle.hard(colors);
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            Expanded(child: Text(tr("Today's review"), style: _cardTitle(context))),
            if (streak > 0)
              ConstrainedBox(
                constraints: BoxConstraints(maxWidth: width * 0.5),
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
                  decoration: BoxDecoration(
                    color: fire.withValues(alpha: 0.14),
                    borderRadius: BorderRadius.circular(99),
                  ),
                  child: Row(mainAxisSize: MainAxisSize.min, children: [
                    Icon(AppIcons.fire, size: 14, color: fire),
                    const SizedBox(width: Space.xs),
                    Flexible(
                      child: Text(tr('{0} days in a row', [streak]),
                          overflow: TextOverflow.ellipsis,
                          style: context.text.labelMedium
                              ?.copyWith(color: fire, fontWeight: FontWeight.w600)),
                    ),
                  ]),
                ),
              ),
          ]),
          const SizedBox(height: Space.m),
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.end,
            spacing: Space.s,
            children: [
              Text(queue.isEmpty ? tr('All done for today') : tr('{0} left', [queue.length]),
                  style: context.text.headlineMedium
                      ?.copyWith(fontWeight: FontWeight.w700, fontFeatures: _figures)),
              if (queue.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(bottom: 4),
                  child: Text(tr('About {0} min', [store.minutesFor(queue.length)]), style: muted),
                ),
            ],
          ),
          const SizedBox(height: Space.m),
          _Meter(
              label: tr('Reviewed today'),
              value: total == 0 ? 1 : done / total,
              trailing: '$done / $total'),
          if (scenes.isNotEmpty) ...[
            const SizedBox(height: Space.l),
            Text(tr("Today's words come from"),
                style: context.text.labelLarge?.copyWith(color: colors.onSurfaceVariant)),
            const SizedBox(height: Space.s),
            Wrap(spacing: Space.m, runSpacing: Space.m, children: [
              for (final scene in scenes)
                SizedBox(
                  width: picture,
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Stack(children: [
                      _videoPicture(scene.videoId, thumbnails, picture),
                      Positioned(
                        left: Space.xs,
                        bottom: Space.xs,
                        child: Container(
                          padding: const EdgeInsets.symmetric(
                              horizontal: Space.xs + 2, vertical: Space.xxs),
                          decoration: BoxDecoration(
                            color: Colors.black.withValues(alpha: 0.72),
                            borderRadius: BorderRadius.circular(Radii.s),
                          ),
                          child: Text(tr('{0} words', [scene.words.length]),
                              style: context.text.labelSmall
                                  ?.copyWith(color: Colors.white, fontWeight: FontWeight.w600)),
                        ),
                      ),
                    ]),
                    const SizedBox(height: Space.xs),
                    Text(scene.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.bodySmall),
                  ]),
                ),
            ]),
          ],
          const Spacer(),
          const SizedBox(height: Space.l),
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: Space.huge),
            child: FilledButton.icon(
              style: LearningStyle.action(context),
              onPressed: onReview,
              icon: Icon(locked ? AppIcons.lock : AppIcons.playCircle, size: 18),
              label: Text(queue.isEmpty ? tr('Open') : tr('Start review')),
            ),
          ),
        ]),
      ),
    );
  }
}

/// Where each language's words stand: new, being learnt, learnt, as one
/// bar of three parts, each part also written out below.
class _StatesCard extends StatelessWidget {
  const _StatesCard({required this.store, required this.words, required this.onLanguage});
  final ReviewStore store;
  final List<VocabularyWord> words;
  final ValueChanged<String> onLanguage;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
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
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    final totals = [0, 0, 0];
    final rows = <Widget>[];
    for (final MapEntry(key: language, value: list) in languages) {
      final fresh = list.where((w) => !store.hasReviewed(w.key)).length;
      final known = store.knownCount(list);
      final parts = [fresh, list.length - fresh - known, known];
      for (var i = 0; i < 3; i++) {
        totals[i] += parts[i];
      }
      rows.add(Semantics(
        button: true,
        label: '${_bookLanguageName(language)}, '
            '${[for (var i = 0; i < 3; i++) '${names[i]} ${parts[i]}'].join(', ')}',
        child: ExcludeSemantics(
          child: InkWell(
            borderRadius: BorderRadius.circular(Radii.l),
            onTap: () => onLanguage(language),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: Space.s),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                Row(children: [
                  Expanded(
                    child: Text(_bookLanguageName(language),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600)),
                  ),
                  Text(tr('{0} words', [list.length]), style: small),
                  const SizedBox(width: Space.xs),
                  Icon(AppIcons.caretRight, size: 14, color: colors.outline),
                ]),
                const SizedBox(height: Space.s),
                ClipRRect(
                  borderRadius: BorderRadius.circular(4),
                  child: SizedBox(
                    height: 10,
                    child: Row(children: [
                      for (var i = 0; i < 3; i++)
                        if (parts[i] > 0)
                          Expanded(flex: parts[i], child: Container(color: shades[i])),
                    ]),
                  ),
                ),
                const SizedBox(height: Space.xs),
                Text([for (var i = 0; i < 3; i++) '${names[i]} ${parts[i]}'].join('  ·  '),
                    maxLines: 2, overflow: TextOverflow.ellipsis, style: small),
              ]),
            ),
          ),
        ),
      ));
    }
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(tr('Word states'), style: _cardTitle(context)),
          const SizedBox(height: Space.s),
          ...rows,
          const Spacer(),
          const SizedBox(height: Space.l),
          // The legend, with the book's totals: colour never says it alone.
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            for (var i = 0; i < 3; i++)
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text('${totals[i]}',
                      style: context.text.titleLarge
                          ?.copyWith(fontWeight: FontWeight.w700, fontFeatures: _figures)),
                  Row(children: [
                    Container(
                        width: 8,
                        height: 8,
                        decoration: BoxDecoration(color: shades[i], shape: BoxShape.circle)),
                    const SizedBox(width: Space.xs),
                    Flexible(
                        child: Text(names[i],
                            maxLines: 2, overflow: TextOverflow.ellipsis, style: small)),
                  ]),
                ]),
              ),
          ]),
        ]),
      ),
    );
  }
}

/// Reviews by day: the last seven days as bars, or half a year as squares,
/// with this week against the last below.
class _ActivityCard extends StatefulWidget {
  const _ActivityCard({required this.store, required this.now, required this.width});
  final ReviewStore store;
  final DateTime now;
  final double width;

  @override
  State<_ActivityCard> createState() => _ActivityCardState();
}

class _ActivityCardState extends State<_ActivityCard> {
  static bool _months = false;

  static const _weeks = 26;
  static const _height = 168.0;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final store = widget.store;
    final now = widget.now;
    final today = DateTime(now.year, now.month, now.day);
    int on(int daysAgo) => store.reviewedOn(DateTime(today.year, today.month, today.day - daysAgo));
    var thisWeek = 0, lastWeek = 0;
    for (var i = 0; i < 7; i++) {
      thisWeek += on(i);
      lastWeek += on(i + 7);
    }
    final change = lastWeek == 0 ? null : ((thisWeek - lastWeek) * 100 / lastWeek).round();
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    Widget stat(String value, String label) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(value,
                style: context.text.titleLarge
                    ?.copyWith(fontWeight: FontWeight.w700, fontFeatures: _figures)),
            Text(label, style: small),
          ],
        );
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.xl),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: Space.m,
            runSpacing: Space.s,
            children: [
              Text(tr('Study activity'), style: _cardTitle(context)),
              // Chips, not a SegmentedButton: the card sits in an
              // IntrinsicHeight, which a SegmentedButton cannot measure.
              Row(mainAxisSize: MainAxisSize.min, children: [
                for (final (months, label) in [
                  (false, tr('Last 7 days')),
                  (true, tr('Six months'))
                ])
                  Padding(
                    padding: const EdgeInsets.only(left: Space.xs),
                    child: ChoiceChip(
                      label: Text(label),
                      showCheckmark: false,
                      visualDensity: VisualDensity.compact,
                      selected: _months == months,
                      onSelected: (_) => setState(() => _months = months),
                    ),
                  ),
              ]),
            ],
          ),
          const SizedBox(height: Space.l),
          SizedBox(
            height: _height,
            child: AnimatedSwitcher(
              duration: Motion.of(Ease.move),
              child: _months ? _heat(context, today) : _bars(context, today),
            ),
          ),
          const Spacer(),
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
          const SizedBox(height: Space.s),
          Text(tr('About {0} s per word', [store.secondsPerWord.round()]), style: small),
        ]),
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
                    padding: const EdgeInsets.symmetric(horizontal: Space.s),
                    child: Column(children: [
                      Text(counts[i] > 0 ? '${counts[i]}' : '',
                          style: context.text.labelSmall?.copyWith(
                              color: i == 6 ? colors.primary : colors.outline,
                              fontFeatures: _figures)),
                      const SizedBox(height: Space.xxs),
                      Expanded(
                        child: Align(
                          alignment: Alignment.bottomCenter,
                          child: FractionallySizedBox(
                            heightFactor: most == 0 ? 0.03 : math.max(0.03, counts[i] / most),
                            child: Container(
                              constraints: const BoxConstraints(maxWidth: 40),
                              decoration: BoxDecoration(
                                gradient: LinearGradient(
                                  begin: Alignment.topCenter,
                                  end: Alignment.bottomCenter,
                                  colors: i == 6
                                      ? [colors.primary, colors.primary.withValues(alpha: 0.7)]
                                      : [
                                          colors.primary.withValues(alpha: 0.4),
                                          colors.primary.withValues(alpha: 0.18),
                                        ],
                                ),
                                borderRadius: const BorderRadius.vertical(top: Radius.circular(6)),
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
        ]);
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
        .min((widget.width - gap * (_weeks - 1)) / _weeks, (_height - 44 - gap * 6) / 7)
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
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(label, style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
          const SizedBox(height: Space.s),
          CustomPaint(
            size: Size(step * _weeks - gap, step * 7 - gap),
            painter: _HeatPainter(
                counts: counts,
                cell: cell,
                gap: gap,
                color: colors.primary,
                empty: colors.onSurface.withValues(alpha: 0.07)),
          ),
          const SizedBox(height: Space.xs),
          SizedBox(
            height: 16,
            width: step * _weeks,
            child: Stack(clipBehavior: Clip.none, children: [
              for (final (week, name) in months)
                Positioned(
                  left: week * step,
                  child:
                      Text(name, style: context.text.labelSmall?.copyWith(color: colors.outline)),
                ),
            ]),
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
  const _SourcesCard(
      {required this.words, required this.thumbnails, required this.width, required this.onVideo});
  final List<VocabularyWord> words;
  final Directory? thumbnails;
  final double width;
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
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(tr('Where your words come from'), style: _cardTitle(context)),
          const SizedBox(height: Space.s),
          if (videos.isEmpty)
            Text(tr("Tap a word in a video's subtitles to save it."), style: small),
          for (final MapEntry(key: id, value: n) in videos.take(4))
            InkWell(
              borderRadius: BorderRadius.circular(Radii.l),
              onTap: () => onVideo(id),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: Space.s),
                child: Row(children: [
                  _videoPicture(id, thumbnails, picture),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Text(titles[id] ?? id,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600)),
                      const SizedBox(height: Space.xs),
                      Row(children: [
                        Expanded(
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(2),
                            child: LinearProgressIndicator(
                              value: n / most,
                              minHeight: 4,
                              color: colors.primary,
                              backgroundColor: colors.onSurface.withValues(alpha: 0.08),
                            ),
                          ),
                        ),
                        const SizedBox(width: Space.s),
                        Text(tr('{0} words', [n]), style: small),
                      ]),
                    ]),
                  ),
                ]),
              ),
            ),
          const Spacer(),
        ]),
      ),
    );
  }
}
