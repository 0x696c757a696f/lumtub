part of 'learning_page.dart';

/// 学习, the rail's page: a calm study desk uniting continued study, today's
/// review, level-matched videos, vocabulary book, and offline dictionaries.
/// Colours come strictly from the theme and [LearningStyle].
class LearningHome extends StatefulWidget {
  const LearningHome({super.key, required this.controller});

  final AppController controller;

  @override
  State<LearningHome> createState() => _LearningHomeState();
}

class _LearningHomeState extends State<LearningHome> {
  AppController get controller => widget.controller;
  Learning get learning => controller.learning;

  @override
  void initState() {
    super.initState();
    unawaited(learning.book?.load());
    final book = learning.book;
    if (book != null) unawaited(learningLogOf(book).load());
    LearningDevice.focusFirstOnTv();
  }

  @override
  Widget build(BuildContext context) {
    final book = learning.book;
    return ListenableBuilder(
      listenable: Listenable.merge([
        learning,
        controller.levelVideos,
        if (book != null) ...[book, learningLogOf(book)],
      ]),
      builder: (context, _) {
        final words = book?.wordCount ?? 0;
        final hasBook = book?.words.isNotEmpty ?? false;
        final language = _defaultLevelLanguage(controller);
        final tv = LearningDevice.tv;
        final phone = LearningDevice.phone(context);
        final growth = textGrowth(context);

        return LayoutBuilder(
          builder: (context, constraints) {
            final edgePadding = tv
                ? Space.xxl
                : phone
                    ? Space.l
                    : AppStyle.pagePadding;
            final side = constraints.maxWidth > _maxWidth + 2 * edgePadding
                ? (constraints.maxWidth - _maxWidth) / 2
                : edgePadding;
            final width = math.max(240.0, constraints.maxWidth - 2 * side);

            // Desktop and landscape tablets pair the video discovery canvas
            // with a calm study bench on the right; phones and TVs stay in a
            // focused single flow.
            final useBench = !tv && !phone && width >= 920 && growth <= 1.35;
            final benchWidth = useBench ? (width * 0.28).clamp(284.0, 320.0) : null;
            final videoWidth = width - (benchWidth == null ? 0.0 : benchWidth + _gap);
            final minTile = (tv ? 300.0 : 256.0) * math.max(1.0, growth);
            final videoColumns =
                ((videoWidth + Space.l) / (minTile + Space.l)).floor().clamp(1, tv ? 3 : 3);

            final reviewCard =
                hasBook ? _ReviewHomeCard(controller: controller, dashboard: true) : null;
            final toolsCard = _ToolsCard(controller: controller);
            final recentLog = book != null && learningLogOf(book).entries.isNotEmpty
                ? _RecentLogCard(entries: learningLogOf(book).entries)
                : null;
            final gettingStarted =
                _GettingStarted.needed(learning) ? _GettingStarted(controller: controller) : null;

            final workbench = <Widget>[
              if (reviewCard != null) reviewCard,
              toolsCard,
              if (recentLog != null) recentLog,
              if (gettingStarted != null) gettingStarted,
            ];

            final videos = Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (learning.licenseStopped) ...[
                  _StoppedCard(learning: learning),
                  const SizedBox(height: _gap),
                ],
                _ContinueStudyCard(controller: controller),
                // On phones and TV, put today's review right above the picks so
                // the primary daily task is reached without scrolling past videos.
                if ((phone || tv) && reviewCard != null) ...[
                  reviewCard,
                  const SizedBox(height: _gap),
                ],
                _LevelPicks(controller: controller, columns: videoColumns, language: language),
              ],
            );

            final lowerWorkbench = <Widget>[
              if (!phone && !tv && reviewCard != null) reviewCard,
              toolsCard,
              if (recentLog != null) recentLog,
              if (gettingStarted != null) gettingStarted,
            ];

            final Widget top = benchWidth != null
                ? Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(child: videos),
                      const SizedBox(width: _gap),
                      SizedBox(
                        width: benchWidth,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            for (final (i, card) in workbench.indexed) ...[
                              if (i > 0) const SizedBox(height: AppStyle.cardSpacing),
                              IntrinsicHeight(child: card),
                            ],
                          ],
                        ),
                      ),
                    ],
                  )
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      videos,
                      if (lowerWorkbench.isNotEmpty) ...[
                        const SizedBox(height: _gap),
                        _DashRow(
                          columns: width >= 640 && !tv ? 2 : 1,
                          children: lowerWorkbench,
                        ),
                      ],
                    ],
                  );

            final sections = <Widget>[
              top,
              if (hasBook) _VocabularyCard(controller: controller),
              if (learning.licensed)
                _StatusCard(controller: controller)
              else
                _Pitch(learning: learning),
              if (learningReferralsOn && learning.licensed) _ReferralCard(learning: learning),
              if (learning.licensed && learning.shareCodes.isNotEmpty)
                _Panel(
                  child: Padding(
                    padding: const EdgeInsets.all(Space.l),
                    child: ShareCodesBox(codes: learning.shareCodes),
                  ),
                ),
              _AboutCard(controller: controller),
            ];

            final headerHorizontalOffset = math.max(0.0, side - AppStyle.pagePadding);

            return FocusTraversalGroup(
              policy: ReadingOrderTraversalPolicy(),
              child: CustomScrollView(
                key: const PageStorageKey('learning-home'),
                slivers: [
                  SliverPadding(
                    padding: EdgeInsets.symmetric(horizontal: headerHorizontalOffset),
                    sliver: SliverToBoxAdapter(
                      child: PageHeader(
                        tr('Learning'),
                        subtitle: learning.licensed
                            ? tr('{0} words in your vocabulary book', [words])
                            : tr('Watch videos, learn languages'),
                        trailing: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            // The language learnt now: picks, level, and test all follow it.
                            _LanguageButton(controller: controller, language: language),
                            const SizedBox(width: Space.xs),
                            LearningFocusFrame(
                              child: IconButton(
                                tooltip: tr('Learning settings'),
                                style: tv
                                    ? IconButton.styleFrom(minimumSize: const Size(48, 48))
                                    : null,
                                onPressed: () => openSettings(
                                  context,
                                  controller,
                                  category: SettingsCategory.learning,
                                ),
                                icon: Icon(AppIcons.gear, size: tv ? 24 : 20),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  SliverPadding(
                    padding: EdgeInsets.fromLTRB(side, 0, side, Space.huge),
                    sliver: SliverList.separated(
                      itemCount: sections.length,
                      separatorBuilder: (context, index) => const SizedBox(height: _gap),
                      itemBuilder: (context, i) => sections[i],
                    ),
                  ),
                ],
              ),
            );
          },
        );
      },
    );
  }

  /// Keeps desktop reading and grid proportions focused without feeling sparse.
  static const _maxWidth = 1200.0;
}

/// 最近导入 / 导出: the last few things brought in or sent out, newest
/// first; only shown once there is one.
class _RecentLogCard extends StatelessWidget {
  const _RecentLogCard({required this.entries});

  final List<LearningLogEntry> entries;

  static (IconData, String) _what(LearningLogKind kind) => switch (kind) {
        LearningLogKind.knownWords => (AppIcons.fileArrowUp, tr('Import known words')),
        LearningLogKind.levelList => (AppIcons.fileArrowUp, tr('Imported an exam word list')),
        LearningLogKind.ankiFile => (AppIcons.cards, tr('Exported an Anki file')),
        LearningLogKind.csv => (AppIcons.fileText, tr('Exported a CSV file')),
        LearningLogKind.ankiSend => (AppIcons.paperPlaneRight, tr('Sent to Anki')),
      };

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return _DashCard(
      key: const ValueKey('recent-log'),
      title: tr('Recent imports and exports'),
      children: [
        for (final e in entries.take(5))
          Padding(
            padding: const EdgeInsets.symmetric(vertical: Space.xs, horizontal: Space.xs),
            child: Row(
              children: [
                Icon(_what(e.kind).$1, size: 18, color: colors.onSurfaceVariant),
                const SizedBox(width: Space.m),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        _what(e.kind).$2,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600),
                      ),
                      Text(
                        '${tr('{0} words', [e.count])} · ${formatAgo(e.at)}',
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// The language learnt now and its level, in one button: the picks, the
/// level and the test follow it; uses a sheet on phone and dialog on TV.
class _LanguageButton extends StatelessWidget {
  const _LanguageButton({required this.controller, required this.language});

  final AppController controller;
  final String language;

  static const _test = '';

  String _label(String l) {
    final level = controller.learning.levelIn(l);
    return level == null
        ? _languageName(l)
        : '${_languageName(l)} · ${_levelTestName(l, l == 'en' ? level + 1 : level)}';
  }

  void _apply(BuildContext context, String picked) {
    Haptics.select();
    if (picked == _test) {
      unawaited(openLevelTest(context, controller.learning, language: language));
    } else {
      controller.levelVideos.choose(language: picked);
    }
  }

  Future<void> _openModal(BuildContext context) async {
    final learning = controller.learning;
    final testLabel = learning.levelIn(language) == null ? tr('Start the test') : tr('Test again');

    if (LearningDevice.tv) {
      final options = [...levelTestLanguages, _test];
      final picked = await showAppDialog<_ModalChoice<String>>(
        context: context,
        builder: (context) => _LearningTvOptionDialog<String>(
          title: tr('Learning language'),
          current: language,
          values: options,
          label: (v) => v == _test ? testLabel : _label(v),
        ),
      );
      if (picked != null && context.mounted) _apply(context, picked.value);
      return;
    }

    final picked = await pickFromSheet<_ModalChoice<String>>(
      context,
      [
        for (final l in levelTestLanguages)
          (value: _ModalChoice<String>(l), icon: null, label: _label(l), selected: l == language),
        (value: null, icon: null, label: null, selected: false),
        (
          value: const _ModalChoice<String>(_test),
          icon: AppIcons.chartBar,
          label: testLabel,
          selected: false,
        ),
      ],
      title: tr('Learning language'),
    );
    if (picked != null && context.mounted) _apply(context, picked.value);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final learning = controller.learning;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);

    final chipBody = Container(
      constraints: BoxConstraints(minHeight: tv ? 48 : 40),
      padding: EdgeInsets.symmetric(horizontal: tv ? Space.l : Space.m, vertical: Space.xs),
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        border: Border.all(color: colors.outlineVariant),
        borderRadius: context.controlRadius,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(AppIcons.translate, size: tv ? 20 : 18, color: colors.primary),
          const SizedBox(width: Space.s),
          Flexible(
            child: Text(
              _label(language),
              overflow: TextOverflow.ellipsis,
              style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
          const SizedBox(width: Space.xs),
          Icon(AppIcons.caretDown, size: tv ? 16 : 14, color: colors.onSurfaceVariant),
        ],
      ),
    );

    if (tv || phone) {
      return LearningFocusFrame(
        child: Semantics(
          button: true,
          label: '${tr('Learning language')}: ${_label(language)}',
          child: InkWell(
            borderRadius: context.controlRadius,
            onTap: () => unawaited(_openModal(context)),
            child: chipBody,
          ),
        ),
      );
    }

    return PopupMenuButton<String>(
      tooltip: tr('Learning language'),
      initialValue: language,
      onSelected: (l) => _apply(context, l),
      itemBuilder: (context) => [
        for (final l in levelTestLanguages) PopupMenuItem(value: l, child: Text(_label(l))),
        const PopupMenuDivider(),
        PopupMenuItem(
          value: _test,
          child: Text(
            learning.levelIn(language) == null ? tr('Start the test') : tr('Test again'),
          ),
        ),
      ],
      child: chipBody,
    );
  }
}

/// A card's title row: an optional quiet icon, the title, subtitle, and
/// trailing action.
class _CardTitle extends StatelessWidget {
  const _CardTitle({required this.title, this.icon, this.subtitle, this.trailing});

  final IconData? icon;
  final String title;
  final String? subtitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final head = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: Text(
            title,
            style: (tv ? context.text.titleLarge : context.text.titleMedium)?.copyWith(
              fontWeight: FontWeight.w700,
            ),
          ),
        ),
        if (subtitle != null)
          Text(
            subtitle!,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
              color: colors.onSurfaceVariant,
            ),
          ),
      ],
    );
    return Row(
      children: [
        if (icon case final icon?) ...[
          Icon(icon, size: tv ? 22 : 18, color: colors.onSurfaceVariant),
          const SizedBox(width: Space.s),
        ],
        Expanded(child: head),
        if (trailing != null) trailing!,
      ],
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge({required this.icon});

  final IconData icon;
  static const size = 40.0;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: colors.onSurface.withValues(alpha: 0.06),
        shape: BoxShape.circle,
      ),
      child: Icon(icon, size: size * 0.5, color: colors.onSurfaceVariant),
    );
  }
}

class _StoppedCard extends StatelessWidget {
  const _StoppedCard({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final devices = learning.licenseStopReason == 'devices';
    return Card(
      color: colors.errorContainer,
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(AppIcons.key, color: colors.onErrorContainer),
            const SizedBox(width: Space.m),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tr('The learning pack is stopped on this device'),
                    style: context.text.titleSmall?.copyWith(
                      color: colors.onErrorContainer,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: Space.xs),
                  Text(
                    switch (learning.licenseStopReason) {
                      'revoked' => tr(
                          'This code has been revoked because it was shared publicly. If you bought it, write to the author with your order number.',
                        ),
                      'refunded' => tr(
                          'This order was refunded, so the learning pack is off. Your vocabulary book stays on this device and can still be exported.',
                        ),
                      'devices' => tr(
                          'This device was removed from the code, which is now on as many devices as it allows. Remove one you no longer use to use it here.',
                        ),
                      _ => tr(
                          'The license server could not be reached since the code was entered. Connect to the internet and open Lumtub again.',
                        ),
                    },
                    style: TextStyle(color: colors.onErrorContainer),
                  ),
                  if (devices) ...[
                    const SizedBox(height: Space.s),
                    FilledButton(
                      onPressed: () => unawaited(manageLicenseDevices(context, learning)),
                      child: Text(tr('Devices')),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The pack is on: who it is licensed to, what is ready, and the devices.
class _StatusCard extends StatelessWidget {
  const _StatusCard({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final ready = [
      for (final p in DictionaryPack.values)
        if (const {PackState.ready, PackState.downloaded, PackState.loading}
            .contains(learning.stateOf(p)))
          p,
    ];
    final words = learning.book?.words ?? const <VocabularyWord>[];
    final thisWeek = _savedThisWeek(words);

    Widget stat(String value, String label) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              value,
              style: context.text.headlineSmall?.copyWith(
                fontWeight: FontWeight.w700,
                color: colors.primary,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
            Text(label, style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
          ],
        );

    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _CardTitle(
              icon: AppIcons.graduationCap,
              title: tr('Learning pack'),
              subtitle: learningSummary(learning),
              trailing: LearningFocusFrame(
                child: TextButton(
                  onPressed: () => unawaited(manageLicenseDevices(context, learning)),
                  child: Text(tr('Devices')),
                ),
              ),
            ),
            const SizedBox(height: Space.l),
            Wrap(
              spacing: Space.xxl,
              runSpacing: Space.m,
              children: [
                stat('${words.length}', tr('Words saved')),
                stat('$thisWeek', tr('Saved this week')),
                stat('${ready.length}', tr('Dictionaries ready')),
              ],
            ),
            if (ready.isEmpty) ...[
              const SizedBox(height: Space.m),
              Text(
                tr(
                  'How to use it: download a dictionary, turn on a Chinese, English or Japanese subtitle, then tap any word on the video or in the subtitle list. The video waits while the word is open. Everything stays on this device.',
                ),
                style: context.text.bodySmall?.copyWith(
                  color: colors.onSurfaceVariant,
                  height: 1.5,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

/// 今天: what today's review holds and how long it will take, its words
/// laid out by the video each was heard in, or as a compact workbench card.
class _ReviewHomeCard extends StatefulWidget {
  const _ReviewHomeCard({required this.controller, this.dashboard = false});

  final AppController controller;

  /// As one of the dashboard's cards: the numbers, progress meter, and button.
  final bool dashboard;

  @override
  State<_ReviewHomeCard> createState() => _ReviewHomeCardState();
}

class _ReviewHomeCardState extends State<_ReviewHomeCard> {
  late final VocabularyBook _book = widget.controller.learning.book!;
  late final ReviewStore _store = reviewStoreOf(_book);

  // Worked out again when the book or the reviews change, or a minute on,
  // not on each of the page's rebuilds.
  Object? _countedFor;
  late ({
    List<VocabularyWord> queue,
    List<ReviewScene> scenes,
    int streak,
    int known,
    DateTime? next,
    ({int due, int soon, int overdue}) outlook,
    int reviewed,
  }) _counts;

  @override
  void initState() {
    super.initState();
    _store.addListener(_recount);
    unawaited(_store.load());
  }

  @override
  void dispose() {
    _store.removeListener(_recount);
    super.dispose();
  }

  void _recount() => _countedFor = null;

  ({
    List<VocabularyWord> queue,
    List<ReviewScene> scenes,
    int streak,
    int known,
    DateTime? next,
    ({int due, int soon, int overdue}) outlook,
    int reviewed,
  }) _countAt(DateTime now) {
    final key = (_book.words, now.millisecondsSinceEpoch ~/ 60000);
    if (key == _countedFor) return _counts;
    final queue = _store.due(_book.words, now);
    _countedFor = key;
    return _counts = (
      queue: queue,
      scenes: todaysScenes(queue),
      streak: _store.streak(now),
      known: _store.knownCount(_book.words),
      next: queue.isNotEmpty ? null : _store.nextDue(_book.words, now),
      outlook: _store.outlook(_book.words, now),
      reviewed: _store.reviewedOn(now),
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([_store, _book]),
        builder: (context, _) {
          final colors = context.colors;
          final now = DateTime.now();
          final (:queue, :scenes, :streak, :known, :next, :outlook, :reviewed) = _countAt(now);
          final due = queue.length;
          final locked = !widget.controller.learning.unlocked;
          final summary = due > 0
              ? tr('{0} words · about {1} min', [due, _store.minutesFor(due)])
              : next == null
                  ? tr('Nothing due right now')
                  : tr(
                      'All done · the next words come back in {0}',
                      [reviewIntervalLabel(next.difference(now))],
                    );

          if (widget.dashboard) {
            return _todayDash(context, due, outlook, reviewed, streak, summary, locked);
          }

          Widget stat(String number, String label) => Padding(
                padding: const EdgeInsets.only(right: Space.xl),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.baseline,
                  textBaseline: TextBaseline.alphabetic,
                  children: [
                    Text(number,
                        style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700)),
                    const SizedBox(width: Space.xs),
                    Text(label, style: context.text.bodySmall?.copyWith(color: colors.outline)),
                  ],
                ),
              );

          final start = LearningFocusFrame(
            child: FilledButton.icon(
              style: LearningStyle.action(context),
              onPressed: () => unawaited(openReview(context, widget.controller)),
              icon: Icon(locked ? AppIcons.lock : AppIcons.playCircle, size: 18),
              label: Text(due > 0 ? tr('Start review') : tr('Open')),
            ),
          );

          final narrow = MediaQuery.sizeOf(context).width < 600;
          return _Panel(
            child: Padding(
              padding: const EdgeInsets.all(Space.l),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _CardTitle(
                    icon: AppIcons.filmStrip,
                    title: tr('Today'),
                    subtitle: summary,
                    trailing: narrow ? null : start,
                  ),
                  if (narrow) ...[
                    const SizedBox(height: Space.m),
                    SizedBox(width: double.infinity, height: Space.huge, child: start),
                  ],
                  if (scenes.isNotEmpty) ...[
                    const SizedBox(height: Space.m),
                    Text(
                      tr('From {0} videos', [scenes.where((s) => s.videoId.isNotEmpty).length]),
                      style: context.text.labelMedium?.copyWith(
                        color: colors.onSurfaceVariant,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: Space.s),
                    SizedBox(
                      height: _SceneTile.heightFor(narrow),
                      child: ListView.separated(
                        scrollDirection: Axis.horizontal,
                        itemCount: scenes.length,
                        separatorBuilder: (context, index) => const SizedBox(width: Space.m),
                        itemBuilder: (context, i) => _SceneTile(
                          scene: scenes[i],
                          width: narrow ? 140 : 176,
                          thumbnails: widget.controller.thumbnailDirectory,
                          onTap: () => unawaited(
                            openReview(context, widget.controller, video: scenes[i].videoId),
                          ),
                        ),
                      ),
                    ),
                  ],
                  const SizedBox(height: Space.m),
                  Wrap(
                    runSpacing: Space.xs,
                    children: [
                      stat('$streak', tr('days in a row')),
                      stat('$known', tr('words learnt')),
                    ],
                  ),
                ],
              ),
            ),
          );
        },
      );
}

extension on _ReviewHomeCardState {
  Widget _todayDash(
    BuildContext context,
    int due,
    ({int due, int soon, int overdue}) outlook,
    int reviewed,
    int streak,
    String summary,
    bool locked,
  ) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final total = reviewed + due;

    final startButton = LearningFocusFrame(
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: tv ? 54 : Space.huge),
        child: FilledButton.icon(
          style: LearningStyle.action(context),
          onPressed: () => unawaited(openReview(context, widget.controller)),
          icon: Icon(locked ? AppIcons.lock : AppIcons.playCircle, size: tv ? 22 : 18),
          label: Text(due > 0 ? tr('Start review') : tr('Open')),
        ),
      ),
    );

    if (tv) {
      return _Panel(
        child: Padding(
          padding: const EdgeInsets.all(Space.xl),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      tr('Today’s review'),
                      style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w700),
                    ),
                    const SizedBox(height: Space.xs),
                    Text(
                      '$due ${tr('To review')} · $summary',
                      style: context.text.bodyLarge?.copyWith(color: colors.onSurfaceVariant),
                    ),
                    const SizedBox(height: Space.m),
                    _Meter(
                      label: tr('Reviewed today'),
                      value: total == 0 ? 0 : reviewed / total,
                      trailing: '$reviewed / $total',
                    ),
                  ],
                ),
              ),
              const SizedBox(width: Space.xl),
              startButton,
            ],
          ),
        ),
      );
    }

    return _DashCard(
      title: tr('Today’s review'),
      subtitle: summary,
      onTitle: () => unawaited(openReview(context, widget.controller)),
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Text(
              '$due',
              style: context.text.headlineLarge?.copyWith(
                fontWeight: FontWeight.w700,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
            const SizedBox(width: Space.s),
            Flexible(
              child: Text(
                tr('To review'),
                style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
            ),
          ],
        ),
        if (outlook.soon > 0 || outlook.overdue > 0) ...[
          const SizedBox(height: Space.xs),
          Wrap(
            spacing: Space.m,
            runSpacing: Space.xs,
            children: [
              if (outlook.soon > 0)
                Text(
                  tr('{0} due soon', [outlook.soon]),
                  style: context.text.bodySmall?.copyWith(color: LearningStyle.hard(colors)),
                ),
              if (outlook.overdue > 0)
                Text(
                  tr('{0} overdue', [outlook.overdue]),
                  style: context.text.bodySmall?.copyWith(color: LearningStyle.forgot(colors)),
                ),
            ],
          ),
        ],
        const SizedBox(height: Space.m),
        _Meter(
          label: tr('Reviewed today'),
          value: total == 0 ? 0 : reviewed / total,
          trailing: '$reviewed / $total',
        ),
        const SizedBox(height: Space.l),
        startButton,
        if (streak > 0) ...[
          const SizedBox(height: Space.s),
          Text(
            tr('{0} days in a row', [streak]),
            textAlign: TextAlign.center,
            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
          ),
        ],
      ],
    );
  }
}

/// A video's frame with how many of its words are due and the first of
/// them under it, like a subtitle.
class _SceneTile extends StatelessWidget {
  const _SceneTile({
    required this.scene,
    required this.width,
    required this.thumbnails,
    required this.onTap,
  });

  final ReviewScene scene;
  final double width;
  final Directory? thumbnails;
  final VoidCallback onTap;

  /// The frame and two lines of title under it.
  static double heightFor(bool narrow) => (narrow ? 140 : 176) * 9 / 16 + 44;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final words = scene.words.map((w) => w.word).take(3).join('  ');
    final label = scene.videoId.isEmpty ? tr('Words without a video') : scene.title;
    final frame = ClipRRect(
      borderRadius: context.thumbnailRadius,
      child: AspectRatio(
        aspectRatio: 16 / 9,
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (scene.videoId.isEmpty)
              ColoredBox(
                color: colors.surfaceContainerHighest,
                child: Icon(AppIcons.bookOpenText, color: colors.outline),
              )
            else
              Image(
                image: thumbnailFor(scene.video, thumbnails, width: 320, size: 'mqdefault'),
                fit: BoxFit.cover,
                excludeFromSemantics: true,
                errorBuilder: (context, error, stack) =>
                    ColoredBox(color: colors.surfaceContainerHighest),
              ),
            Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              child: ExcludeSemantics(
                child: DecoratedBox(
                  decoration: const BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [Color(0x00000000), Color(0xB0000000)],
                    ),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.fromLTRB(Space.s, Space.l, Space.s, Space.xs),
                    child: Text(
                      words,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textAlign: TextAlign.center,
                      style: const TextStyle(
                        color: Colors.white,
                        fontWeight: FontWeight.w600,
                        fontSize: 13,
                        shadows: [Shadow(blurRadius: 3)],
                      ),
                    ),
                  ),
                ),
              ),
            ),
            Positioned(
              top: Space.xs,
              right: Space.xs,
              child: ExcludeSemantics(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: colors.primary,
                    borderRadius: context.controlRadius,
                  ),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: Space.xs + 2, vertical: 1),
                    child: Text(
                      '${scene.words.length}',
                      style: TextStyle(
                        color: colors.onPrimary,
                        fontSize: 12,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
    return SizedBox(
      width: width,
      child: Tooltip(
        message: label,
        waitDuration: const Duration(milliseconds: 500),
        child: LearningFocusFrame(
          radius: context.thumbnailRadius,
          child: Semantics(
            button: true,
            label: '$label, ${tr('{0} words', [scene.words.length])}',
            child: InkWell(
              onTap: onTap,
              borderRadius: context.thumbnailRadius,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  frame,
                  const SizedBox(height: Space.xs),
                  Text(
                    label,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.bodySmall?.copyWith(height: 1.25),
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

// The page rebuilds many times a second while a dictionary downloads; a
// book's list of words is a new object on each change, so work on it is
// kept with the list.
final _newestFirstOf = Expando<List<VocabularyWord>>();
final _weekCountOf = Expando<(int, int)>();

@visibleForTesting
List<VocabularyWord> newestFirstWords(List<VocabularyWord> words) => words.isEmpty
    ? words
    : _newestFirstOf[words] ??= ([...words]..sort((a, b) => b.added.compareTo(a.added)));

/// Words saved in the last seven days, counted again each minute.
int _savedThisWeek(List<VocabularyWord> words) {
  if (words.isEmpty) return 0;
  final now = DateTime.now();
  final minute = now.millisecondsSinceEpoch ~/ 60000;
  if (_weekCountOf[words] case (final at, final count) when at == minute) return count;
  final week = now.subtract(const Duration(days: 7));
  final count = words.where((w) => w.added.isAfter(week)).length;
  _weekCountOf[words] = (minute, count);
  return count;
}

/// The newest words, each opening its video at its moment, with the
/// whole book and its exports one tap away.
class _VocabularyCard extends StatelessWidget {
  const _VocabularyCard({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final words = learning.book?.words ?? const <VocabularyWord>[];
    final recent = newestFirstWords(words);

    return _Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(Space.l, Space.l, Space.m, Space.s),
            child: _CardTitle(
              icon: AppIcons.bookOpenText,
              title: tr('Recently saved'),
              subtitle: tr('{0} words', [words.length]),
              // Saved words stay the buyer's: seen and exported even when the
              // pack is off here.
              trailing: words.isEmpty
                  ? null
                  : LearningFocusFrame(
                      child: TextButton(
                        onPressed: () => unawaited(openVocabularyBook(context, controller)),
                        child: Text(tr('See all')),
                      ),
                    ),
            ),
          ),
          if (recent.isEmpty)
            Padding(
              padding: const EdgeInsets.fromLTRB(Space.l, 0, Space.l, Space.l),
              child: Text(
                tr('No words yet. Tap a word in a subtitle and choose Add to vocabulary book.'),
                style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
            )
          else ...[
            for (final (index, w) in recent.take(5).indexed) ...[
              if (index > 0) const Divider(height: 1, indent: Space.l, endIndent: Space.l),
              LearningFocusFrame(
                child: ListTile(
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: Space.l,
                    vertical: Space.xs,
                  ),
                  minTileHeight: tv ? 60 : 52,
                  onTap: () => unawaited(showSavedWord(context, controller, w)),
                  title: Text.rich(
                    TextSpan(
                      children: [
                        TextSpan(
                          text: w.word,
                          style: (tv ? context.text.titleLarge : context.text.titleMedium)
                              ?.copyWith(fontWeight: FontWeight.w600),
                        ),
                        if (w.reading.isNotEmpty)
                          TextSpan(
                            text: '  ${w.reading}',
                            style: TextStyle(color: colors.onSurfaceVariant),
                          ),
                      ],
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  subtitle: Text(
                    [
                      if (w.meaning.isNotEmpty) w.meaning,
                      if (w.videoTitle.isNotEmpty) w.videoTitle,
                    ].join(' · '),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  trailing: w.videoId.isEmpty
                      ? null
                      : TextButton.icon(
                          style: TextButton.styleFrom(
                            foregroundColor: colors.onSurfaceVariant,
                            visualDensity: VisualDensity.compact,
                          ),
                          onPressed: () => watchVocabularyMoment(context, controller, w),
                          icon: Icon(AppIcons.playCircle, size: tv ? 20 : 16),
                          label: Text(clockOf(w.at)),
                        ),
                ),
              ),
            ],
            const SizedBox(height: Space.s),
          ],
        ],
      ),
    );
  }
}

/// One tile per language, laid out in as many columns as fit.
class _DictionariesCard extends StatelessWidget {
  const _DictionariesCard({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final growth = textGrowth(context);
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _CardTitle(
              icon: AppIcons.translate,
              title: tr('Dictionaries'),
              subtitle: tr('Download the languages you watch; then everything works offline'),
            ),
            const SizedBox(height: Space.l),
            LayoutBuilder(
              builder: (context, constraints) {
                final columns = (constraints.maxWidth / (256 * growth)).floor().clamp(1, 3);
                final width = (constraints.maxWidth - Space.m * (columns - 1)) / columns;
                return Wrap(
                  spacing: Space.m,
                  runSpacing: Space.m,
                  children: [
                    for (final pack in DictionaryPack.values)
                      SizedBox(width: width, child: _PackCell(learning: learning, pack: pack)),
                  ],
                );
              },
            ),
          ],
        ),
      ),
    );
  }
}

String _packLanguage(DictionaryPack pack) => switch (pack) {
      DictionaryPack.chinese => tr('Chinese'),
      DictionaryPack.english => tr('English'),
      DictionaryPack.japanese => tr('Japanese'),
      DictionaryPack.korean => tr('Korean'),
      DictionaryPack.spanish => tr('Spanish'),
      DictionaryPack.french => tr('French'),
      DictionaryPack.german => tr('German'),
      DictionaryPack.italian => tr('Italian'),
      DictionaryPack.russian => tr('Russian'),
      DictionaryPack.portuguese => tr('Portuguese'),
    };

/// The language's own sample, so each tile reads at a glance.
String _packSample(DictionaryPack pack) => switch (pack) {
      DictionaryPack.chinese => '中',
      DictionaryPack.english => 'En',
      DictionaryPack.japanese => 'あ',
      DictionaryPack.korean => '한',
      DictionaryPack.spanish => 'Es',
      DictionaryPack.french => 'Fr',
      DictionaryPack.german => 'De',
      DictionaryPack.italian => 'It',
      DictionaryPack.russian => 'Ру',
      DictionaryPack.portuguese => 'Pt',
    };

class _PackCell extends StatelessWidget {
  const _PackCell({required this.learning, required this.pack});

  final Learning learning;
  final DictionaryPack pack;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final state = learning.stateOf(pack);
    final progress = learning.progressOf(pack);
    final on = const {PackState.ready, PackState.downloaded, PackState.loading}.contains(state);
    final status = switch (state) {
      PackState.missing => tr('Not downloaded'),
      PackState.downloading =>
        progress == null ? tr('Downloading…') : tr('Downloading… {0}%', [(progress * 100).round()]),
      PackState.loading => tr('Loading…'),
      PackState.downloaded || PackState.ready => tr('Ready'),
      PackState.failed => tr('Failed: {0}', [learning.errorOf(pack) ?? '']),
    };
    final action = switch (state) {
      PackState.missing || PackState.failed => IconButton.filledTonal(
          tooltip: tr('Download'),
          icon: Icon(learning.unlocked ? AppIcons.downloadSimple : AppIcons.lock, size: 18),
          onPressed: () => unawaited(_getDictionary(context, learning, pack)),
        ),
      PackState.downloading || PackState.loading => SizedBox(
          width: 20,
          height: 20,
          child: CircularProgressIndicator(
            strokeWidth: 2,
            value: state == PackState.downloading ? progress : null,
          ),
        ),
      PackState.ready || PackState.downloaded => IconButton(
          tooltip: tr('Delete'),
          icon: Icon(AppIcons.trash, size: 18, color: colors.onSurfaceVariant),
          onPressed: () => unawaited(learning.delete(pack)),
        ),
    };
    return Container(
      padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.xs, Space.s),
      decoration: BoxDecoration(
        borderRadius: context.controlRadius,
        border: Border.all(
          color: on ? colors.primary.withValues(alpha: 0.5) : colors.outlineVariant,
        ),
        color: on ? colors.primary.withValues(alpha: 0.06) : colors.surface,
      ),
      child: Row(
        children: [
          ExcludeSemantics(
            child: Container(
              width: 36,
              height: 36,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: on ? colors.primary : colors.surfaceContainerHighest,
                borderRadius: context.controlRadius,
              ),
              child: Text(
                _packSample(pack),
                style: TextStyle(
                  fontWeight: FontWeight.w700,
                  color: on ? colors.onPrimary : colors.onSurfaceVariant,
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
                  _packLanguage(pack),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
                ),
                Text(
                  status,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.bodySmall?.copyWith(
                    color: state == PackState.failed ? colors.error : colors.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
          SizedBox(width: 44, child: Center(child: action)),
        ],
      ),
    );
  }
}

/// Where the data comes from and what activation keeps.
class _AboutCard extends StatelessWidget {
  const _AboutCard({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) => _Panel(
        child: Column(
          children: [
            NormalItem(
              title: tr('Orders and refunds'),
              subtitle: tr('Getting your code again, devices, refunds, and whom to write to'),
              leading: Icon(AppIcons.sealCheck),
              onTap: () => unawaited(showLearningOrders(context)),
            ),
            const Divider(height: 1),
            NormalItem(
              title: tr('Data sources and licenses'),
              subtitle: tr('The dictionaries are open data: who made them and under which license'),
              leading: Icon(AppIcons.info),
              onTap: () => unawaited(showLearningSources(context)),
            ),
            const Divider(height: 1),
            NormalItem(
              title: tr('Activation and privacy'),
              subtitle:
                  tr('What the license server keeps, for how long, and how to have it deleted'),
              leading: Icon(AppIcons.shieldWarning),
              onTap: () => unawaited(showLearningPrivacy(context)),
            ),
          ],
        ),
      );
}

/// 快速上手: three steps to a first word, each ticked off as it is done,
/// in the workbench rather than across the page; gone once all three are
/// done or it is closed.
class _GettingStarted extends StatelessWidget {
  const _GettingStarted({required this.controller});

  final AppController controller;

  static bool _hasDictionary(Learning learning) => DictionaryPack.values.any(
        (p) => const {PackState.ready, PackState.downloaded, PackState.loading}
            .contains(learning.stateOf(p)),
      );

  static bool needed(Learning learning) =>
      !learning.guideClosed &&
      (!_hasDictionary(learning) || !learning.lookedUp || (learning.book?.words.isEmpty ?? true));

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final steps = [
      (_hasDictionary(learning), tr('Install a dictionary')),
      (learning.lookedUp, tr('Tap a word in the subtitles')),
      (learning.book?.words.isNotEmpty ?? false, tr('Save a word')),
    ];
    final next = steps.indexWhere((s) => !s.$1);
    final done = steps.where((s) => s.$1).length;
    final green = LearningStyle.learning(colors);
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);

    return _DashCard(
      title: tr('First steps'),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            '$done/3',
            style: small?.copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
          ),
          IconButton(
            tooltip: tr('Close'),
            visualDensity: VisualDensity.compact,
            onPressed: () => unawaited(learning.closeGuide()),
            icon: Icon(AppIcons.x, size: 16, color: colors.onSurfaceVariant),
          ),
        ],
      ),
      children: [
        ClipRRect(
          borderRadius: BorderRadius.circular(Radii.xs),
          child: LinearProgressIndicator(
            value: done / 3,
            minHeight: 4,
            color: green,
            backgroundColor: colors.onSurface.withValues(alpha: 0.08),
          ),
        ),
        if (next >= 0) ...[
          const SizedBox(height: Space.s),
          Text(tr('Next: {0}', [steps[next].$2]), style: small),
          if (next == 0) _QuickDownload(learning: learning),
        ],
      ],
    );
  }
}

/// The first step's languages, each downloading its dictionary at a tap,
/// so a new learner need not look for the Dictionaries card further down.
class _QuickDownload extends StatelessWidget {
  const _QuickDownload({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: Wrap(
        spacing: Space.xs,
        runSpacing: Space.xs,
        children: [
          for (final pack in DictionaryPack.values)
            switch (learning.stateOf(pack)) {
              PackState.downloading || PackState.loading => Chip(
                  avatar: SizedBox(
                    width: 14,
                    height: 14,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      value: learning.progressOf(pack),
                    ),
                  ),
                  label: Text(_packLanguage(pack)),
                  materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  visualDensity: VisualDensity.compact,
                ),
              _ => ActionChip(
                  avatar: Text(
                    _packSample(pack),
                    style: TextStyle(fontWeight: FontWeight.w700, color: colors.primary),
                  ),
                  label: Text(_packLanguage(pack)),
                  tooltip: learning.stateOf(pack) == PackState.failed
                      ? tr('Failed: {0}', [learning.errorOf(pack) ?? ''])
                      : tr('Download'),
                  onPressed: () => unawaited(_getDictionary(context, learning, pack)),
                  materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  visualDensity: VisualDensity.compact,
                ),
            },
        ],
      ),
    );
  }
}
