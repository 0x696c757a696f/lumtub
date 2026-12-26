import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app/video_list_loader.dart';
import '../../device.dart';
import '../../explore_filters.dart';
import '../../explore_topics.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../search_options.dart';
import '../../video_languages.dart';
import '../../widgets/settings_tiles.dart' show confirmDialog;
import '../app_icons.dart';
import '../chip_strip.dart';
import '../common.dart';
import '../dialog_growth.dart';
import '../fitting_segments.dart';
import '../haptics.dart';
import '../learning/learning_page.dart' show openLevelVideos;
import '../linked_text.dart';
import '../motion.dart';
import '../reveal.dart';
import '../theme.dart';
import '../tv/tv_theme.dart';
import '../video_card.dart';
import '../wander/wander_view.dart';

/// Explore, in zones as Bilibili's 分区: videos, live streams or the tabs of
/// 宗教与信仰, a zone and one of its sub-categories, how they are picked, and
/// filters.
/// The Wander segment's value.
const _wanderSegment = 'wander';

class ExplorePage extends StatefulWidget {
  const ExplorePage({super.key, required this.controller});
  final AppController controller;

  /// The width from which zones and followed channels move to a left column.
  static const wideLayout = 960.0;

  @override
  State<ExplorePage> createState() => _ExplorePageState();
}

class _ExplorePageState extends State<ExplorePage> {
  /// Where a drag left the zone column; kept with the preferences when it ends.
  late double _railWidth = widget.controller.preferences.exploreRailWidth;

  AppController get controller => widget.controller;

  /// Whether Wander is open in place of the videos.
  bool _wandering = false;

  /// Videos, live streams or Wander, at the top right of the page.
  Widget _halves() => SegmentedButton<Object>(
        showSelectedIcon: false,
        segments: [
          iconSegment(
              value: ExploreSection.popular,
              label: ExploreSection.popular.label,
              icon: AppIcons.filmReelFill),
          iconSegment(
              value: ExploreSection.live,
              label: ExploreSection.live.label,
              icon: AppIcons.broadcast),
          iconSegment(value: _wanderSegment, label: tr('Wander'), icon: AppIcons.compass),
        ],
        // 宗教与信仰 and 学术 show as part of the half they were opened from.
        selected: {_wandering ? _wanderSegment : controller.exploreHalf},
        onSelectionChanged: (value) {
          Haptics.select();
          final picked = value.first;
          setState(() => _wandering = picked == _wanderSegment);
          if (picked is ExploreSection) controller.setExplore(section: picked);
        },
      );

  @override
  Widget build(BuildContext context) {
    if (_wandering) {
      return WanderView(
        controller: controller,
        header: PageHeader(tr('Explore'),
            subtitle: tr('Wander · one video at a time from collections people made'),
            trailing: _halves()),
      );
    }
    final loader = controller.explore;
    final items = controller.visible(loader?.items ?? const []);
    // The AI filter can hide videos after they were listed: when it hides
    // them all, the next page is read rather than the page left empty.
    if (loader != null &&
        items.isEmpty &&
        loader.items.isNotEmpty &&
        !loader.loading &&
        loader.hasMore &&
        loader.error == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => loader.loadMore());
    }
    final error = loader?.error;
    final loading = loader == null || loader.loading;
    final section = controller.exploreSection;
    final topic = controller.exploreTopicNow;
    final mode = controller.exploreMode;
    final subNow = controller.exploreSubNow;
    final name = [
      topic.label,
      if (subNow != null) subNow.label,
      if (controller.exploreLeafNow case final leafNow?) leafNow.label
    ].join(' · ');
    final when =
        _whenLabel((period: controller.explorePeriod, beforeAi: controller.exploreBeforeAi));
    final subtitle = switch (mode) {
      ExploreMode.curated =>
        tr('{0} · Relevant full-length videos, less clickbait, up to 3 per channel', [name]),
      ExploreMode.popular when topic.mix =>
        tr('All · most watched {0} across the zones, at most 2 per channel', [when]),
      ExploreMode.popular => tr('{0} · most watched {1}', [name, when]),
      ExploreMode.forYou => tr('{0} · Based on your watch history', [name]),
      ExploreMode.gems => tr('{0} · Great videos with under 50K views', [name]),
      ExploreMode.fresh =>
        tr('{0} · New this week, under 5,000 views, from channels you have not watched', [name]),
      ExploreMode.long =>
        '${tr('{0} · most watched {1}', [name, when])} · ${SearchDuration.long.label}',
      ExploreMode.latest => tr('{0} · Latest uploads', [name]),
      ExploreMode.liveViewers => tr('{0} live · By viewers', [name]),
      ExploreMode.liveLatest => tr('{0} live · Just started', [name]),
      // The country's upcoming streams, whatever the zone, but in
      // Religion & faith (`_loadExplore`).
      ExploreMode.liveUpcoming =>
        section.isFaith ? tr('{0} · Upcoming streams', [name]) : tr('Upcoming live'),
      ExploreMode.liveReplay => tr('{0} · Recent stream replays', [name]),
    };
    // 宗教与信仰 keeps the zones in place, with 宗教信仰 chosen among them;
    // its own traditions are a row above the videos.
    final half = controller.exploreHalf;
    Widget strip({bool vertical = false}) {
      final topics = controller.exploreTopicsFor(half);
      return TopicStrip(
        key: ValueKey((half, vertical)),
        vertical: vertical,
        topics: topics,
        selected: section.tabs != null
            ? topics.indexWhere((t) => t.opens?.tabs == section.tabs)
            : controller.exploreTopic,
        onSelected: (i) {
          if (section.tabs != null && topics[i].opens?.tabs == section.tabs) return;
          controller.setExplore(section: half, topic: i);
        },
        onAdd: () => _addTopic(context, half),
        onManage: () => _manageTopics(context, half),
        onRemove: (topic) => _removeTopic(context, half, topic),
      );
    }

    // A wide window lists the zones down the left, as Bilibili's 分区 does,
    // leaving the full width below the filters to the videos.
    return LayoutBuilder(builder: (context, constraints) {
      final wide = constraints.maxWidth >= ExplorePage.wideLayout;
      final page = _page(context,
          items: items,
          error: error,
          loading: loading,
          subtitle: subtitle,
          strip: wide ? null : strip());
      if (!wide) return page;
      return Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        SizedBox(width: _railWidth, child: strip(vertical: true)),
        MouseRegion(
          cursor: SystemMouseCursors.resizeLeftRight,
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onHorizontalDragUpdate: (details) => setState(() => _railWidth =
                (_railWidth + details.delta.dx).clamp(TopicStrip.railWidth, 360).toDouble()),
            onHorizontalDragEnd: (_) => unawaited(controller
                .savePreferences(controller.preferences.copyWith(exploreRailWidth: _railWidth))),
            child: const SizedBox(width: 8),
          ),
        ),
        Expanded(child: page),
      ]);
    });
  }

  /// How many of the filters differ from their default.
  int _changedFilters(bool live, ExploreMode mode) => [
        controller.exploreFormat != controller.exploreFormats.first,
        controller.exploreView != controller.exploreViews.first,
        !live && mode != ExploreMode.long && controller.exploreDuration != SearchDuration.any,
        controller.preferences.exploreRegion != ExploreRegion.any,
        controller.preferences.exploreLanguage != ExploreLanguage.any,
        controller.exploreQuality != SearchQuality.any,
        mode.hasBeforeAi && controller.exploreBeforeAi,
      ].where((changed) => changed).length;

  /// A phone's filters, in a sheet that follows the page as they change.
  Future<void> _showFilters(BuildContext context) => showModalBottomSheet<void>(
        context: context,
        useSafeArea: true,
        isScrollControlled: true,
        showDragHandle: true,
        builder: (context) => ListenableBuilder(
          listenable: controller,
          builder: (context, _) => SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
            child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(tr('Filters'), style: Theme.of(context).textTheme.titleMedium),
                  const SizedBox(height: 12),
                  Wrap(spacing: 8, runSpacing: 8, children: _filters(context)),
                ]),
          ),
        ),
      );

  /// A choice of the time list by its name.
  static String _whenLabel(ExploreWhen when) =>
      when.beforeAi ? tr('Before generative AI') : when.period.label;

  /// The period, filters and shuffle beside the order.
  List<Widget> _filters(BuildContext context) {
    final section = controller.exploreSection;
    final topic = controller.exploreTopicNow;
    final mode = controller.exploreMode;
    final live = section.isLive;
    final loader = controller.explore;
    final loading = loader == null || loader.loading;
    return [
      // The periods and before generative AI are one list: a period that
      // ends now and a date bound before it would find nothing together.
      if (mode.hasPeriod || mode.hasBeforeAi)
        OptionChip<ExploreWhen>(
          icon: AppIcons.calendar,
          value: (period: controller.explorePeriod, beforeAi: controller.exploreBeforeAi),
          values: exploreWhens(mode),
          label: _whenLabel,
          item: _whenLabel,
          changed: !mode.hasPeriod && controller.exploreBeforeAi,
          onSelected: (v) => controller.setExplore(period: v.period, beforeAi: v.beforeAi),
        ),
      OptionChip(
        icon: AppIcons.shapes,
        value: controller.exploreFormat,
        values: controller.exploreFormats,
        label: (v) => v == controller.exploreFormats.first ? tr('Type') : v.label,
        item: (v) => v.label,
        changed: controller.exploreFormat != controller.exploreFormats.first,
        onSelected: (v) => controller.setExplore(format: v),
      ),
      OptionChip(
        icon: AppIcons.eye,
        value: controller.exploreView,
        values: controller.exploreViews,
        label: (v) => v == controller.exploreViews.first ? tr('Viewpoint') : v.label,
        item: (v) => v.label,
        changed: controller.exploreView != controller.exploreViews.first,
        onSelected: (v) => controller.setExplore(view: v),
      ),
      if (!live && mode != ExploreMode.long)
        OptionChip(
          icon: AppIcons.timer,
          value: controller.exploreDuration,
          values: SearchDuration.values,
          label: (v) => v == SearchDuration.any ? tr('Duration') : v.label,
          item: (v) => v.label,
          changed: controller.exploreDuration != SearchDuration.any,
          onSelected: (v) => controller.setExplore(duration: v),
        ),
      OptionChip(
        icon: AppIcons.globe,
        value: controller.preferences.exploreRegion,
        values: ExploreRegion.values,
        label: (v) => v == ExploreRegion.any ? tr('Region') : v.label,
        item: (v) => v.label,
        changed: controller.preferences.exploreRegion != ExploreRegion.any,
        onSelected: (v) => controller.setExplore(region: v),
      ),
      OptionChip(
        icon: AppIcons.translate,
        value: controller.preferences.exploreLanguage,
        values: ExploreLanguage.values,
        label: (v) => v == ExploreLanguage.any ? tr('Language') : v.label,
        item: (v) => v.label,
        changed: controller.preferences.exploreLanguage != ExploreLanguage.any,
        onSelected: (v) => controller.setExplore(language: v),
      ),
      OptionChip(
        icon: AppIcons.highDefinition,
        value: controller.exploreQuality,
        values: SearchQuality.values,
        label: (v) => v == SearchQuality.any ? tr('Quality') : v.label,
        item: (v) => v.label,
        changed: controller.exploreQuality != SearchQuality.any,
        onSelected: (v) => controller.setExplore(quality: v),
      ),
      if (topic.mix)
        ActionChip(
          avatar: Icon(AppIcons.arrowsClockwise, size: 18),
          label: Text(tr('Shuffle')),
          onPressed: loading ? null : controller.refreshExplore,
        ),
    ];
  }

  Widget _page(BuildContext context,
      {required List<VideoItem> items,
      required String? error,
      required bool loading,
      required String subtitle,
      required Widget? strip}) {
    final loader = controller.explore;
    final section = controller.exploreSection;
    final topic = controller.exploreTopicNow;
    final subs = topic.shownSubs;
    final mode = controller.exploreMode;
    final live = section.isLive;
    final sub = controller.exploreSub;
    final subNow = controller.exploreSubNow;
    final leaf = controller.exploreLeaf;
    final narrow = MediaQuery.sizeOf(context).width < 600;
    return NearEndListener(
      onNearEnd: () => loader?.loadMore(),
      child: CustomScrollView(key: const PageStorageKey('list'), slivers: [
        SliverToBoxAdapter(
            child: PageHeader(
          tr('Explore'),
          subtitle: subtitle,
          trailing: _halves(),
        )),
        if (section.tabs case final tabs?)
          SliverToBoxAdapter(
              child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(
                AppStyle.pagePadding - 8, 0, AppStyle.pagePadding, 4),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              // A half with one tab, as live has, needs no row to pick it.
              if (tabs.length > 1)
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 8),
                  child: FittingSegments<ExploreSection>(
                    values: tabs,
                    label: (s) => s.label,
                    selected: section,
                    onSelected: (s) => controller.setExplore(section: s),
                  ),
                ),
              const SizedBox(height: 10),
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 8),
                child: Builder(builder: (context) {
                  final topics = controller.exploreTopicsFor(section);
                  return ChipStrip(
                    title: section.label,
                    choices: [for (final t in topics) (label: t.label, icon: t.icon)],
                    selected: controller.exploreTopic,
                    onSelected: (i) => controller.setExplore(topic: i),
                    onLongPress: (i) {
                      if (!topics[i].custom) return;
                      Haptics.menu();
                      unawaited(_removeTopic(context, section, topics[i]));
                    },
                    trailing: [
                      IconButton(
                          tooltip: tr('Add'),
                          icon: Icon(AppIcons.plus, size: 18),
                          onPressed: () => _addTopic(context, section)),
                      IconButton(
                          tooltip: tr('Manage'),
                          icon: Icon(AppIcons.slidersHorizontal, size: 18),
                          onPressed: () => _manageTopics(context, section)),
                    ],
                  );
                }),
              ),
            ]),
          )),
        if (strip != null) SliverToBoxAdapter(child: strip),
        if (subs.isNotEmpty)
          SliverToBoxAdapter(
              child: Padding(
            padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, 4, AppStyle.pagePadding, 0),
            child: ChipStrip(
              title: topic.label,
              choices: [
                (label: tr('All'), icon: null),
                for (final s in subs)
                  (label: s.label, icon: s.opensLearning ? AppIcons.graduationCap : null),
              ],
              selected: sub,
              onSelected: (i) {
                // 语言学习 opens videos by language and level, which a
                // search by its words could not find.
                if (i > 0 && subs[i - 1].opensLearning) {
                  unawaited(openLevelVideos(context, controller));
                  return;
                }
                controller.setExplore(sub: i);
              },
            ),
          )),
        if (subNow != null && subNow.subs.isNotEmpty)
          SliverToBoxAdapter(
              child: Padding(
            padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, 8, AppStyle.pagePadding, 0),
            child: ChipStrip(
              compact: true,
              title: subNow.label,
              choices: [
                for (final label in [
                  tr('All {0}', [subNow.label]),
                  for (final s in subNow.subs) s.label
                ])
                  (label: label, icon: null)
              ],
              selected: leaf,
              onSelected: (i) => controller.setExplore(leaf: i),
            ),
          )),
        SliverToBoxAdapter(
            child: Padding(
          padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, 12, AppStyle.pagePadding, 16),
          // A TV takes the phone's line too: chips the remote walks along,
          // and the filters in a sheet of rows instead of drop-downs made
          // for a pointer.
          child: narrow || Device.tv
              // One line on a phone: the orders scroll, the filters wait in a sheet.
              ? ChipStrip(
                  compact: true,
                  choices: [for (final m in ExploreMode.of(section)) (label: m.label, icon: null)],
                  selected: ExploreMode.of(section).indexOf(mode),
                  onSelected: (i) => controller.setExplore(mode: ExploreMode.of(section)[i]),
                  trailing: [
                    _FilterButton(
                        changed: _changedFilters(live, mode),
                        onPressed: () => _showFilters(context))
                  ],
                )
              : FilterFlow(children: [
                  // On a TV the whole line scrolls.
                  _scrollsAlone(SegmentedButton<ExploreMode>(
                    showSelectedIcon: false,
                    style: const ButtonStyle(visualDensity: VisualDensity.compact),
                    segments: [
                      for (final m in ExploreMode.of(section))
                        ButtonSegment(value: m, label: Text(m.label, maxLines: 1, softWrap: false))
                    ],
                    selected: {mode},
                    onSelectionChanged: (value) {
                      Haptics.select();
                      controller.setExplore(mode: value.first);
                    },
                  )),
                  ..._filters(context),
                ]),
        )),
        if (items.isNotEmpty)
          SliverReveal(
              key: const ValueKey('videos'),
              sliver: SliverVideoGrid(
                  items: items,
                  thumbnails: controller.thumbnailDirectory,
                  onOpen: (item) => controller.play(item, from: items))),
        if (loading) ...[
          if (items.isNotEmpty)
            const SliverToBoxAdapter(child: SizedBox(height: AppStyle.cardSpacing)),
          SliverSkeletonGrid(rows: items.isEmpty ? 3 : 1),
        ],
        // Looked for its time and found few: says so, rather than reading on
        // for minutes, and offers to go on or to loosen a filter.
        if (!loading && error == null && items.isNotEmpty && (loader?.stopped ?? false))
          SliverToBoxAdapter(
              child: Padding(
            padding: const EdgeInsets.fromLTRB(
                AppStyle.pagePadding, AppStyle.cardSpacing * 2, AppStyle.pagePadding, 0),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(tr('Only {0} found with these filters so far', [items.length]),
                  style: Theme.of(context).textTheme.titleSmall),
              const SizedBox(height: 4),
              Text(_lookedFor(), style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 12),
              _loosenOrGoOn(loader!),
            ]),
          )),
        if (error != null)
          SliverToBoxAdapter(
              child: Padding(
            padding: const EdgeInsets.fromLTRB(
                AppStyle.pagePadding, AppStyle.cardSpacing, AppStyle.pagePadding, 0),
            child: ErrorBanner(
                items.isEmpty
                    ? tr("Couldn't load: {0}", [error])
                    : tr("Couldn't load more: {0}", [error]),
                onRetry: () => loader?.loadMore(retry: true)),
          )),
        if (items.isEmpty && !loading && error == null)
          if (controller.exploreLanguageCheck case final check? when check.asked > 0)
            SliverFillRemaining(
                hasScrollBody: false,
                child: StatusView(
                  icon: AppIcons.translate,
                  title: tr('Checked {0} videos, none in {1}',
                      [check.asked, controller.preferences.exploreLanguage.label]),
                  message: VideoLanguages.resting
                      ? tr('YouTube stopped answering for now. Try again in a few minutes.')
                      : tr(
                          'Keep looking further, or try another category or a wider duration and region'),
                  action: _loosenOrGoOn(loader,
                      goOn: loader != null && loader.stopped
                          ? loader.keepLooking
                          : controller.searchExploreFurther),
                ))
          else if (loader != null && loader.stopped)
            SliverFillRemaining(
                hasScrollBody: false,
                child: StatusView(
                  icon: AppIcons.compass,
                  title: tr('Nothing found with these filters yet'),
                  message: _lookedFor(),
                  action: _loosenOrGoOn(loader),
                ))
          else
            SliverFillRemaining(
                hasScrollBody: false,
                child: StatusView(
                  icon: AppIcons.compass,
                  title: switch (mode) {
                    ExploreMode.liveUpcoming => tr('No upcoming streams in this category'),
                    ExploreMode.liveReplay => tr('No stream replays in this category'),
                    _ => live
                        ? tr('No live streams in this category right now')
                        : tr('No videos in this category right now'),
                  },
                  // Found but all hidden reads differently from nothing found.
                  message: loader != null && loader.read > 0
                      ? tr('{0} were found, and your filters and settings left all of them out',
                          [loader.read])
                      : null,
                  action: loader != null && loader.hasMore
                      ? _loosenOrGoOn(loader)
                      : _loosenOrGoOn(null),
                )),
        const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
      ]),
    );
  }

  /// What a load that stopped looked over, and what can be done.
  String _lookedFor() {
    final check = controller.exploreLanguageCheck;
    if (check != null && VideoLanguages.resting) {
      return tr('YouTube stopped answering for now. Try again in a few minutes.');
    }
    return check != null && check.asked > 0
        ? tr('Checked {0} videos. Keep looking, or loosen a filter.', [check.asked])
        : tr('Keep looking, or loosen a filter.');
  }

  /// 继续找 (when [loader] can go on) and a chip for each filter set,
  /// the narrowest first, which takes it off.
  Widget _loosenOrGoOn(VideoListLoader? loader, {VoidCallback? goOn}) {
    final go = goOn ??
        (loader == null
            ? null
            : loader.stopped
                ? loader.keepLooking
                : loader.hasMore
                    ? loader.loadMore
                    : null);
    final loosen = _loosen();
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      alignment: WrapAlignment.center,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        if (go != null)
          FilledButton.icon(
            onPressed: go,
            icon: Icon(AppIcons.magnifyingGlass),
            label: Text(tr('Keep looking')),
          ),
        for (final (label, take) in loosen)
          ActionChip(
            avatar: Icon(AppIcons.x, size: 16),
            label: Text(tr('Without {0}', [label])),
            onPressed: take,
          ),
      ],
    );
  }

  /// The filters set, each with what takes it off: the ones that narrow
  /// most first (4K, a viewpoint, a type), the language picked last.
  List<(String, VoidCallback)> _loosen() {
    final c = controller;
    final mode = c.exploreMode;
    final live = c.exploreSection.isLive;
    return [
      if (c.exploreQuality != SearchQuality.any)
        (c.exploreQuality.label, () => c.setExplore(quality: SearchQuality.any)),
      if (mode.hasBeforeAi && c.exploreBeforeAi)
        (tr('Before generative AI'), () => c.setExplore(beforeAi: false)),
      if (c.exploreView != c.exploreViews.first)
        (c.exploreView.label, () => c.setExplore(view: c.exploreViews.first)),
      if (c.exploreFormat != c.exploreFormats.first)
        (c.exploreFormat.label, () => c.setExplore(format: c.exploreFormats.first)),
      if (!live && mode != ExploreMode.long && c.exploreDuration != SearchDuration.any)
        (c.exploreDuration.label, () => c.setExplore(duration: SearchDuration.any)),
      if (mode.hasPeriod && c.explorePeriod != SearchUploadDate.any)
        (c.explorePeriod.label, () => c.setExplore(period: SearchUploadDate.any)),
      if (c.exploreLeafNow case final leaf?) (leaf.label, () => c.setExplore(leaf: 0)),
      if (c.exploreSubNow case final sub?) (sub.label, () => c.setExplore(sub: 0)),
      if (c.preferences.exploreRegion != ExploreRegion.any)
        (c.preferences.exploreRegion.label, () => c.setExplore(region: ExploreRegion.any)),
      if (c.preferences.exploreLanguage != ExploreLanguage.any)
        (c.preferences.exploreLanguage.label, () => c.setExplore(language: ExploreLanguage.any)),
    ];
  }

  Future<void> _addTopic(BuildContext context, ExploreSection section) async {
    final topic = await showAppDialog<CustomTopic>(
        context: context, builder: (context) => _AddTopicDialog(section: section));
    if (topic != null) await controller.addExploreTopic(topic);
  }

  Future<void> _removeTopic(
      BuildContext context, ExploreSection section, ExploreTopic topic) async {
    final ok = await confirmDialog(context,
        title: tr('Delete category'),
        content: tr('Delete custom category "{0}"?', [topic.label]),
        confirm: tr('Delete'));
    if (ok) await controller.removeExploreTopic(section, topic.label);
  }

  Future<void> _manageTopics(BuildContext context, ExploreSection section) async {
    final all = controller.allExploreTopics(section);
    final result = await showAppDialog<(List<String>, Set<String>)>(
      context: context,
      builder: (context) => _ManageTopicsDialog(
        section: section,
        topics: arrangeTopics(
            all, controller.preferences.exploreOrder[section.name] ?? const [], const {}),
        hidden: {...?controller.preferences.exploreHidden[section.name]},
        defaults: all,
      ),
    );
    if (result != null) await controller.arrangeExploreTopics(section, result.$1, result.$2);
  }
}

/// Asks for a category's name and the words to search for.
class _AddTopicDialog extends StatefulWidget {
  const _AddTopicDialog({required this.section});
  final ExploreSection section;

  @override
  State<_AddTopicDialog> createState() => _AddTopicDialogState();
}

class _AddTopicDialogState extends State<_AddTopicDialog> {
  final _label = TextEditingController();
  final _query = TextEditingController();
  late var _section = widget.section;

  @override
  void dispose() {
    _label.dispose();
    _query.dispose();
    super.dispose();
  }

  void _submit() {
    final label = _label.text.trim();
    final query = _query.text.trim().isEmpty ? label : _query.text.trim();
    if (label.isEmpty) return;
    Navigator.pop(context, CustomTopic(label, query, _section));
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Add category')),
        content: SizedBox(
          width: dialogWidth(context, 380),
          child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: _label,
                  autofocus: true,
                  maxLength: 24,
                  decoration:
                      InputDecoration(labelText: tr('Name'), hintText: tr('e.g. Catholic music')),
                  onChanged: (_) => setState(() {}),
                  onSubmitted: (_) => _submit(),
                ),
                TextField(
                  controller: _query,
                  decoration: InputDecoration(
                      labelText: tr('Search terms (optional)'),
                      hintText: tr('Leave empty to search by name, e.g. Gregorian chant')),
                  onSubmitted: (_) => _submit(),
                ),
                const SizedBox(height: 16),
                SegmentedButton<ExploreSection>(
                  showSelectedIcon: false,
                  segments: [
                    for (final s in widget.section.tabs ??
                        const [ExploreSection.popular, ExploreSection.live])
                      ButtonSegment(value: s, label: Text(s.label)),
                  ],
                  selected: {_section},
                  onSelectionChanged: (value) => setState(() => _section = value.first),
                ),
              ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
              onPressed: _label.text.trim().isEmpty ? null : _submit, child: Text(tr('Add'))),
        ],
      );
}

/// Puts the zones in order, pins them to the front or hides them.
class _ManageTopicsDialog extends StatefulWidget {
  const _ManageTopicsDialog(
      {required this.section, required this.topics, required this.hidden, required this.defaults});
  final ExploreSection section;
  final List<ExploreTopic> topics;
  final Set<String> hidden;

  /// The zones in their built-in order, for 恢复默认.
  final List<ExploreTopic> defaults;

  @override
  State<_ManageTopicsDialog> createState() => _ManageTopicsDialogState();
}

class _ManageTopicsDialogState extends State<_ManageTopicsDialog> {
  late final _topics = [...widget.topics];
  late final _hidden = {...widget.hidden};

  bool _lastShown(ExploreTopic topic) =>
      !_hidden.contains(topic.key) && _topics.where((t) => !_hidden.contains(t.key)).length == 1;

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Manage {0} categories', [widget.section.label])),
        content: SizedBox(
          width: dialogWidth(context),
          height: 480,
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(tr('Drag to reorder, pin to move to the top, turn off the switch to hide.'),
                style: TextStyle(color: context.colors.onSurfaceVariant, fontSize: 12)),
            const SizedBox(height: 8),
            Expanded(
                child: ReorderableListView.builder(
              buildDefaultDragHandles: false,
              itemCount: _topics.length,
              onReorderItem: (from, to) =>
                  setState(() => _topics.insert(to, _topics.removeAt(from))),
              itemBuilder: (context, i) {
                final topic = _topics[i];
                final shown = !_hidden.contains(topic.key);
                return ListTile(
                  key: ValueKey(topic.key),
                  dense: true,
                  contentPadding: EdgeInsets.zero,
                  leading: ReorderableDragStartListener(
                      index: i,
                      child: Padding(
                          padding: const EdgeInsets.all(4), child: Icon(AppIcons.dotsSixVertical))),
                  title: Row(children: [
                    Icon(topic.icon, size: 20, color: shown ? null : context.colors.outline),
                    const SizedBox(width: 8),
                    Flexible(
                        child: Text(topic.label,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(color: shown ? null : context.colors.outline))),
                  ]),
                  trailing: Row(mainAxisSize: MainAxisSize.min, children: [
                    IconButton(
                      tooltip: tr('Pinned'),
                      icon: Icon(AppIcons.alignTop),
                      onPressed: i == 0
                          ? null
                          : () => setState(() => _topics.insert(0, _topics.removeAt(i))),
                    ),
                    Switch(
                      value: shown,
                      onChanged: _lastShown(topic)
                          ? null
                          : (on) => setState(
                              () => on ? _hidden.remove(topic.key) : _hidden.add(topic.key)),
                    ),
                  ]),
                );
              },
            )),
          ]),
        ),
        actions: [
          TextButton(
            onPressed: () => setState(() {
              _topics
                ..clear()
                ..addAll(widget.defaults);
              _hidden.clear();
            }),
            child: Text(tr('Restore default')),
          ),
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
              onPressed: () => Navigator.pop(context, ([for (final t in _topics) t.key], _hidden)),
              child: Text(tr('Save'))),
        ],
      );
}

/// A row of category icons that scrolls sideways, with the mouse wheel or
/// the arrows at its ends.
class TopicStrip extends StatefulWidget {
  const TopicStrip(
      {super.key,
      required this.topics,
      required this.selected,
      required this.onSelected,
      this.onAdd,
      this.onManage,
      this.onRemove,
      this.vertical = false});

  /// A column down the left of a wide page instead of a row across the top.
  final bool vertical;
  static const railWidth = 128.0;
  final List<ExploreTopic> topics;
  final int selected;
  final ValueChanged<int> onSelected;

  /// Adds a category of the user's own, from a tile after the others.
  final VoidCallback? onAdd;

  /// Opens the order and hidden zones, from the last tile.
  final VoidCallback? onManage;

  /// Removes a category the user added, on right-click or long press.
  final ValueChanged<ExploreTopic>? onRemove;

  @override
  State<TopicStrip> createState() => _TopicStripState();
}

class _TopicStripState extends State<TopicStrip> {
  /// Wider with larger text, so names are not cut to a few letters.
  double get _tileWidth => 84.0 * cardTextScale(context).clamp(1.0, 2.0);
  final _scroll = ScrollController();

  @override
  void initState() {
    super.initState();
    // The arrows need the row's width, known after the first layout.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  List<(ExploreTopic, VoidCallback)> get _extras => [
        if (widget.onAdd case final add?) (ExploreTopic(tr('Add'), AppIcons.plus, ''), add),
        if (widget.onManage case final manage?)
          (ExploreTopic(tr('Manage'), AppIcons.slidersHorizontal, ''), manage),
      ];

  bool _extent(bool Function(ScrollPosition position) test) =>
      _scroll.hasClients && _scroll.position.hasContentDimensions && test(_scroll.position);

  void _by(double delta) {
    if (!_scroll.hasClients) return;
    final position = _scroll.position;
    final target =
        (position.pixels + delta).clamp(position.minScrollExtent, position.maxScrollExtent);
    unawaited(Motion.scrollTo(_scroll, target));
  }

  /// Selects 全部 at [index] and shows every category in a grid: a sheet
  /// from the bottom on a phone, a dialog elsewhere.
  Future<void> _showAll(int index) async {
    if (index != widget.selected) widget.onSelected(index);
    Widget grid(BuildContext context) =>
        _TopicGrid(topics: widget.topics, selected: index, extras: _extras);
    final picked = isPhone(context)
        ? await showModalBottomSheet<Object>(
            context: context,
            useSafeArea: true,
            isScrollControlled: true,
            showDragHandle: true,
            constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.75),
            builder: grid,
          )
        : await showAppDialog<Object>(
            context: context,
            builder: (context) => Dialog(
                child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 560, maxHeight: 560),
                    child: Padding(padding: const EdgeInsets.only(top: 16), child: grid(context)))),
          );
    if (!mounted) return;
    switch (picked) {
      case final int i when i != index:
        widget.onSelected(i);
      case final VoidCallback extra:
        extra();
    }
  }

  Widget _rail(BuildContext context) {
    final remove = widget.onRemove;
    // Adding and managing stay in reach below the list, however long it is.
    return Column(children: [
      Expanded(
          child: ListView(
        controller: _scroll,
        padding: const EdgeInsetsDirectional.fromSTEB(8, 12, 4, 8),
        children: [
          for (final (i, topic) in widget.topics.indexed)
            _RailTile(
              topic: topic,
              selected: i == widget.selected,
              onTap: () => widget.onSelected(i),
              onRemove: topic.custom && remove != null ? () => remove(topic) : null,
            ),
        ],
      )),
      if (_extras.isNotEmpty) ...[
        const Divider(height: 1, indent: 12, endIndent: 12),
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(8, 4, 4, 8),
          child: Column(children: [
            for (final (topic, onTap) in _extras)
              _RailTile(topic: topic, selected: false, onTap: onTap, quiet: true)
          ]),
        ),
      ],
    ]);
  }

  @override
  Widget build(BuildContext context) => widget.vertical
      ? _rail(context)
      : SizedBox(
          height: 84 + 20 * (cardTextScale(context).clamp(1.0, 2.0) - 1),
          child: Row(children: [
            const SizedBox(width: AppStyle.pagePadding - 12),
            _Arrow(
                icon: AppIcons.caretLeft,
                tooltip: tr('Scroll left'),
                onTap: _extent((p) => p.pixels > p.minScrollExtent)
                    ? () => _by(-_tileWidth * 4)
                    : null),
            Expanded(
                child: Listener(
              // A vertical wheel turn scrolls the row.
              onPointerSignal: (event) {
                if (event is PointerScrollEvent &&
                    _scroll.hasClients &&
                    _scroll.position.maxScrollExtent > 0) {
                  GestureBinding.instance.pointerSignalResolver.register(event, (event) {
                    final scroll = event as PointerScrollEvent;
                    final delta = scroll.scrollDelta.dy.abs() > scroll.scrollDelta.dx.abs()
                        ? scroll.scrollDelta.dy
                        : scroll.scrollDelta.dx;
                    final position = _scroll.position;
                    _scroll.jumpTo((position.pixels + delta)
                        .clamp(position.minScrollExtent, position.maxScrollExtent));
                  });
                }
              },
              child: NotificationListener<Notification>(
                // Show or hide the arrows as the row scrolls or resizes.
                onNotification: (notification) {
                  if (notification is ScrollMetricsNotification ||
                      notification is ScrollEndNotification) {
                    setState(() {});
                  }
                  return false;
                },
                child: ListView.builder(
                  key: const PageStorageKey('topics'),
                  controller: _scroll,
                  scrollDirection: Axis.horizontal,
                  itemCount: widget.topics.length + _extras.length,
                  itemExtent: _tileWidth,
                  itemBuilder: (context, i) {
                    if (i >= widget.topics.length) {
                      final (topic, onTap) = _extras[i - widget.topics.length];
                      return _TopicTile(topic: topic, selected: false, onTap: onTap);
                    }
                    final topic = widget.topics[i];
                    final remove = widget.onRemove;
                    return _TopicTile(
                      topic: topic,
                      selected: i == widget.selected,
                      // 全部 also lays every category out at once, to pick from.
                      onTap: topic.mix ? () => _showAll(i) : () => widget.onSelected(i),
                      onRemove: topic.custom && remove != null ? () => remove(topic) : null,
                      opens: topic.mix,
                    );
                  },
                ),
              ),
            )),
            _Arrow(
                icon: AppIcons.caretRight,
                tooltip: tr('Scroll right'),
                onTap: _extent((p) => p.pixels < p.maxScrollExtent)
                    ? () => _by(_tileWidth * 4)
                    : null),
            const SizedBox(width: AppStyle.pagePadding - 12),
          ]),
        );
}

/// One zone in the left column: a bar marks the one shown.
class _RailTile extends StatelessWidget {
  const _RailTile(
      {required this.topic,
      required this.selected,
      required this.onTap,
      this.onRemove,
      this.quiet = false});
  final ExploreTopic topic;
  final bool selected;
  final VoidCallback onTap;
  final VoidCallback? onRemove;

  /// Add and manage, drawn fainter than the zones.
  final bool quiet;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    // The accent where it reads on the page, else the text colour: the bar
    // and the tint mark the chosen one either way.
    final color = selected
        ? linkColor(Theme.of(context))
        : quiet
            ? colors.onSurfaceVariant
            : colors.onSurface;
    return Tooltip(
      message: onRemove == null
          ? topic.label
          : tr('{0} (right-click or long-press to delete)', [topic.label]),
      waitDuration: const Duration(milliseconds: 600),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: onTap,
        onLongPress: _long(onRemove),
        onSecondaryTap: onRemove,
        child: Container(
          height: 42,
          decoration: BoxDecoration(
            color: selected ? colors.primary.withValues(alpha: 0.10) : null,
            borderRadius: BorderRadius.circular(8),
          ),
          child: Row(children: [
            AnimatedContainer(
              duration: Motion.of(Ease.fade),
              curve: Ease.out,
              width: 3,
              height: selected ? 20 : 0,
              decoration:
                  BoxDecoration(color: colors.primary, borderRadius: BorderRadius.circular(2)),
            ),
            const SizedBox(width: 8),
            Icon(topic.icon, size: 18, color: color),
            const SizedBox(width: 8),
            Expanded(
                child: Text(
              topic.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                  fontSize: 14, color: color, fontWeight: selected ? FontWeight.w600 : null),
            )),
          ]),
        ),
      ),
    );
  }
}

class _Arrow extends StatelessWidget {
  const _Arrow({required this.icon, required this.tooltip, this.onTap});
  final IconData icon;
  final String tooltip;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => SizedBox(
        width: 32,
        child: onTap == null
            ? null
            : IconButton(
                tooltip: tooltip,
                padding: EdgeInsets.zero,
                iconSize: 22,
                onPressed: onTap,
                icon: Icon(icon)),
      );
}

/// Every category at once, as a grid of tiles under a title. Pops the
/// picked category's index, or the callback of Add or Manage.
class _TopicGrid extends StatelessWidget {
  const _TopicGrid({required this.topics, required this.selected, required this.extras});
  final List<ExploreTopic> topics;
  final int selected;
  final List<(ExploreTopic, VoidCallback)> extras;

  @override
  Widget build(BuildContext context) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
              child: Text(tr('All categories'), style: Theme.of(context).textTheme.titleMedium),
            ),
            Flexible(
                child: GridView(
              shrinkWrap: true,
              gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
                  maxCrossAxisExtent: 88 * cardTextScale(context).clamp(1.0, 2.0),
                  mainAxisExtent: 84 + 20 * (cardTextScale(context).clamp(1.0, 2.0) - 1)),
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 16),
              children: [
                for (final (i, topic) in topics.indexed)
                  _TopicTile(
                      topic: topic,
                      selected: i == selected,
                      onTap: () => Navigator.pop(context, i)),
                for (final (topic, onTap) in extras)
                  _TopicTile(
                      topic: topic,
                      selected: false,
                      onTap: () => Navigator.pop<Object>(context, onTap)),
              ],
            )),
          ]);
}

class _TopicTile extends StatelessWidget {
  const _TopicTile(
      {required this.topic,
      required this.selected,
      required this.onTap,
      this.onRemove,
      this.opens = false});
  final ExploreTopic topic;
  final bool selected;
  final VoidCallback onTap;
  final VoidCallback? onRemove;

  /// Tapping shows every category: a small caret beside the label says so.
  final bool opens;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Tooltip(
      message: onRemove == null
          ? topic.label
          : tr('{0} (right-click or long-press to delete)', [topic.label]),
      waitDuration: const Duration(milliseconds: 600),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: onTap,
        onLongPress: _long(onRemove),
        onSecondaryTap: onRemove,
        child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
          AnimatedContainer(
            duration: Motion.of(Ease.fade),
            curve: Ease.out,
            width: 44,
            height: 44,
            decoration: BoxDecoration(
              color: selected ? colors.primary : colors.surfaceContainerHighest,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Icon(topic.icon,
                size: 22, color: selected ? colors.onPrimary : colors.onSurfaceVariant),
          ),
          const SizedBox(height: 4),
          Row(mainAxisSize: MainAxisSize.min, children: [
            Flexible(
                child: Text(
              topic.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              // The filled box and bold type mark the chosen one; the accent can be
              // too light for small text on the page.
              style: TextStyle(fontSize: 12, fontWeight: selected ? FontWeight.w600 : null),
            )),
            if (opens) Icon(AppIcons.caretDown, size: 12, color: colors.onSurfaceVariant),
          ]),
        ]),
      ),
    );
  }
}

/// [child] scrolling sideways on its own where a [FilterFlow] wraps, and
/// as it is where the flow is one line that scrolls already.
Widget _scrollsAlone(Widget child) => Device.tv
    ? child
    : SingleChildScrollView(
        key: const PageStorageKey('modes'), scrollDirection: Axis.horizontal, child: child);

/// Opens a phone's filters, counting the ones that are set.
class _FilterButton extends StatelessWidget {
  const _FilterButton({required this.changed, required this.onPressed});
  final int changed;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsetsDirectional.only(start: 4),
        child: IconButton(
          tooltip: tr('Filters'),
          onPressed: onPressed,
          isSelected: changed > 0,
          icon: Badge(
              isLabelVisible: changed > 0,
              label: Text('$changed'),
              child: Icon(AppIcons.funnel, size: 20)),
        ),
      );
}

/// [remove] after the knock a long press gives on a phone.
VoidCallback? _long(VoidCallback? remove) => remove == null
    ? null
    : () {
        Haptics.menu();
        remove();
      };
