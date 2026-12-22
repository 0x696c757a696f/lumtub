import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app/library_controller.dart' show LibraryController;
import '../../device.dart';
import '../../feed_quality.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../search_options.dart';
import '../../video_repository.dart';
import '../app_icons.dart';
import '../common.dart';
import '../haptics.dart';
import '../pull_to_refresh.dart';
import '../reveal.dart';
import '../theme.dart';
import '../tv/tv_hero.dart';
import '../tv/tv_shelf.dart';
import '../video_card.dart';
import 'channel_page.dart';

export 'history_page.dart';

/// Home: a search prompt and the most recently watched videos.
class HomeFeedPage extends StatelessWidget {
  const HomeFeedPage({super.key, required this.controller, required this.onFocusSearch});
  final AppController controller;
  final VoidCallback onFocusSearch;

  @override
  Widget build(BuildContext context) {
    final prefs = controller.preferences;
    if (prefs.focusHideHome) {
      return _FocusHome(controller: controller, onFocusSearch: onFocusSearch);
    }
    final feed = prefs.homeShowRecommended ? controller.homeFeed : null;
    // Once gathered, the feed keeps its place even when it found nothing:
    // that is said there, not taken for an empty watch history.
    final showFeed = feed != null &&
        (feed.items.isNotEmpty ||
            feed.loading ||
            feed.gathering ||
            feed.error != null ||
            feed.loadedAt != null);
    final feedWaits = feed != null && (feed.loading || (feed.gathering && feed.items.isEmpty));
    final youtubeOnly =
        prefs.feedSource == FeedSource.youtube && (controller.accountFeed?.available ?? false);
    // With the feed below, the history only needs a short row.
    final recent = prefs.homeShowRecent
        ? controller.history.take(showFeed ? 6 : 12).toList()
        : const <VideoItem>[];
    final library = controller.library;
    final unfinished = library == null || !prefs.homeShowContinue
        ? const <VideoItem>[]
        : _unfinished(controller.history, library, showFeed ? 4 : 8);
    final watched = watchedLabels(controller.watchedTimes);
    final list = NearEndListener(
      // The feed goes on: the next page loads before the end is reached.
      enabled: showFeed,
      onNearEnd: controller.loadMoreHomeFeed,
      // Built again only when the width changes, for the cards in a row.
      child: LayoutBuilder(
          builder: (context, box) => CustomScrollView(key: const PageStorageKey('list'), slivers: [
                // The search box is at the top already; the prompt greets a first start.
                if (recent.isEmpty && unfinished.isEmpty && !showFeed)
                  SliverToBoxAdapter(child: _Welcome(onFocusSearch: onFocusSearch)),
                if (unfinished.isNotEmpty && Device.tv)
                  SliverToBoxAdapter(
                      child: TvShelf(
                          title: tr('Continue watching'),
                          items: unfinished,
                          thumbnails: controller.thumbnailDirectory,
                          onOpen: (item) => controller.play(item, from: unfinished),
                          onRemove: (item) => library!.forgetProgress(item.id),
                          removeLabel: tr('Remove from Continue watching'),
                          watched: watched))
                else if (unfinished.isNotEmpty) ...[
                  SliverToBoxAdapter(
                      child: PageHeader(tr('Continue watching'),
                          subtitle: tr('Pick up where you left off'))),
                  SliverVideoGrid(
                      items: unfinished,
                      thumbnails: controller.thumbnailDirectory,
                      onOpen: (item) => controller.play(item, from: unfinished),
                      onRemove: (item) => library!.forgetProgress(item.id),
                      removeLabel: tr('Remove from Continue watching'),
                      watched: watched),
                  const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
                ],
                if (recent.isNotEmpty && Device.tv)
                  SliverToBoxAdapter(
                      child: TvShelf(
                          title: tr('Recently watched'),
                          items: recent,
                          thumbnails: controller.thumbnailDirectory,
                          onOpen: (item) => controller.play(item, from: recent),
                          onRemove: (item) => controller.removeFromHistory({item.id}),
                          removeLabel: tr('Remove from watch history'),
                          watched: watched))
                else if (recent.isNotEmpty) ...[
                  SliverToBoxAdapter(
                      child: PageHeader(
                    tr('Recently watched'),
                    subtitle: tr('From your watch history on this device'),
                    trailing: TextButton(
                        onPressed: () => controller.navigate(PageMode.history),
                        child: Text(tr('View all'))),
                  )),
                  SliverVideoGrid(
                      items: recent,
                      thumbnails: controller.thumbnailDirectory,
                      onOpen: (item) => controller.play(item, from: recent),
                      onRemove: (item) => controller.removeFromHistory({item.id}),
                      removeLabel: tr('Remove from watch history'),
                      watched: watched),
                  const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
                ],
                if (showFeed) ...[
                  SliverToBoxAdapter(
                      child: PageHeader(
                    tr('For you'),
                    subtitle: feedWaits && feed.items.isEmpty
                        ? tr('Picking from your watch history…')
                        : touchFirst
                            ? null
                            : youtubeOnly
                                ? tr("What YouTube recommends to your account, in YouTube's order")
                                : tr(
                                    'Picked on this device from what you watch; right-click a video for "Not interested"'),
                    trailing: Row(mainAxisSize: MainAxisSize.min, children: [
                      TextButton.icon(
                          onPressed: feed.items.isEmpty ? null : controller.shuffleHomeFeed,
                          icon: Icon(AppIcons.shuffle, size: 18),
                          label: Text(tr('Shuffle'))),
                      IconButton(
                        tooltip: tr('Pick again'),
                        onPressed:
                            feed.loading ? null : () => controller.refreshHomeFeed(force: true),
                        icon: Icon(AppIcons.arrowsClockwise),
                      ),
                    ]),
                  )),
                  // After 下拉刷新 the new videos come first, then a line where the
                  // ones seen before begin; pressing it loads newer ones again.
                  for (final (i, part, last) in _seenSplit(feed.items, feed.seenFrom)) ...[
                    if (i == 1)
                      const SliverToBoxAdapter(child: _SeenHere(onTap: PullToRefresh.refresh)),
                    if (part.isNotEmpty)
                      SliverReveal(
                          key: ValueKey('feed $i'),
                          sliver: SliverVideoGrid(
                            // While the next page may still come, the last row
                            // waits for it rather than showing half empty.
                            items: last && feed.canGrow
                                ? wholeRows(part, videoGridColumns(context, box.maxWidth))
                                : part,
                            thumbnails: controller.thumbnailDirectory,
                            onOpen: (item) => controller.play(item, from: feed.items),
                            onRemove: controller.dismissRecommendation,
                            removeLabel: tr('Not interested'),
                            reasons: feed.reasons,
                          )),
                  ],
                  if (feedWaits || feed.loadingMore) ...[
                    if (feed.items.isNotEmpty)
                      const SliverToBoxAdapter(child: SizedBox(height: AppStyle.cardSpacing)),
                    SliverSkeletonGrid(rows: feed.items.isEmpty ? 2 : 1),
                  ] else if (feed.error case final error? when feed.items.isEmpty)
                    SliverToBoxAdapter(
                        child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: AppStyle.pagePadding),
                      child: ErrorBanner(tr("Couldn't load recommendations: {0}", [error]),
                          onRetry: () => controller.refreshHomeFeed(force: true)),
                    ))
                  else if (feed.items.isEmpty)
                    SliverToBoxAdapter(
                        child: StatusView(
                      icon: AppIcons.playCircle,
                      title: tr('No new videos yet'),
                      action: TextButton.icon(
                          onPressed: () => controller.refreshHomeFeed(force: true),
                          icon: Icon(AppIcons.arrowsClockwise),
                          label: Text(tr('Pick again'))),
                    )),
                ],
                if (recent.isEmpty && !showFeed && controller.history.isEmpty)
                  SliverFillRemaining(
                      hasScrollBody: false,
                      child: StatusView(
                        icon: AppIcons.playCircle,
                        title: tr('No watch history yet'),
                        message: tr(
                            "Search or paste a YouTube link to start watching. Videos you've watched will appear here."),
                      )),
                const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
              ])),
    );
    if (!Device.tv) return list;
    // A TV's home: what the focused card is about above, the rows under it.
    final first = unfinished.firstOrNull ?? recent.firstOrNull ?? feed?.items.firstOrNull;
    if (first == null) return list;
    return Column(children: [
      TvHero(thumbnails: controller.thumbnailDirectory, reasons: feed?.reasons, first: first),
      Expanded(child: list),
    ]);
  }
}

/// The first [count] videos of [history] that can be resumed, looked for
/// again when the history or the library changes, or after ten seconds
/// (positions are saved without a notify): with few of them unfinished the
/// search runs through all of the history.
List<VideoItem> _unfinished(List<VideoItem> history, LibraryController library, int count) {
  final key = (
    history.length,
    history.firstOrNull?.id,
    history.lastOrNull?.id,
    library,
    library.revision,
    count,
    DateTime.now().millisecondsSinceEpoch ~/ 10000
  );
  if (_unfinishedMemo case (final known, final kept) when known == key) return kept;
  final kept =
      history.where((item) => library.progressOf(item.id)?.resumable ?? false).take(count).toList();
  _unfinishedMemo = (key, kept);
  return kept;
}

(Object, List<VideoItem>)? _unfinishedMemo;

/// [items] before and from [seenFrom], or all of them in one part.
/// Each part with its place and whether it is the last, where new pages
/// are added.
List<(int, List<VideoItem>, bool)> _seenSplit(List<VideoItem> items, String? seenFrom) {
  final at = seenFrom == null ? -1 : items.indexWhere((item) => item.id == seenFrom);
  if (at <= 0) return [(0, items, true)];
  return [(0, items.sublist(0, at), false), (1, items.sublist(at), true)];
}

/// 上次看到这里: the line between the newest videos and those seen before.
class _SeenHere extends StatelessWidget {
  const _SeenHere({required this.onTap});
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.fromLTRB(
          AppStyle.pagePadding, AppStyle.cardSpacing, AppStyle.pagePadding, AppStyle.cardSpacing),
      child: Material(
        color: colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
            borderRadius: AppStyle.cardRadius, side: BorderSide(color: colors.outlineVariant)),
        child: InkWell(
          borderRadius: AppStyle.cardRadius,
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
            child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
              Icon(AppIcons.arrowsClockwise, size: 16, color: colors.primary),
              const SizedBox(width: 8),
              Flexible(
                  child: Text(tr('You were here last time · Tap to refresh'),
                      style: TextStyle(color: colors.primary, fontSize: 13))),
            ]),
          ),
        ),
      ),
    );
  }
}

/// 专注模式's home page: no videos to be drawn into, only the search and
/// the user's own lists.
class _FocusHome extends StatelessWidget {
  const _FocusHome({required this.controller, required this.onFocusSearch});
  final AppController controller;
  final VoidCallback onFocusSearch;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 440),
        child: Padding(
          padding: const EdgeInsets.all(AppStyle.pagePadding),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Icon(AppIcons.personSimpleTaiChi, size: 48, color: colors.primary),
            const SizedBox(height: 16),
            Text(tr('Focus mode'), style: Theme.of(context).textTheme.titleLarge),
            const SizedBox(height: 8),
            Text(
                tr('No videos on the home page. Search for what you want to watch, or open Subscriptions and Watch later.'),
                textAlign: TextAlign.center,
                style: TextStyle(color: colors.outline, height: 1.5)),
            const SizedBox(height: 16),
            FilledButton.icon(
                onPressed: onFocusSearch,
                icon: Icon(AppIcons.magnifyingGlass),
                label: Text(touchFirst ? tr('Search') : keyNames(tr('Search (Ctrl+K)')))),
            const SizedBox(height: 8),
            Wrap(spacing: 8, alignment: WrapAlignment.center, children: [
              TextButton(
                  onPressed: () => controller.navigate(PageMode.subscriptions),
                  child: Text(tr('Subscriptions'))),
              TextButton(
                  onPressed: () => controller.navigate(PageMode.playlists),
                  child: Text(tr('Watch later and playlists'))),
              TextButton(
                  onPressed: () => controller
                      .savePreferences(controller.preferences.copyWith(focusHideHome: false)),
                  child: Text(tr('Show the home page'))),
            ]),
          ]),
        ),
      ),
    );
  }
}

class _Welcome extends StatelessWidget {
  const _Welcome({required this.onFocusSearch});
  final VoidCallback onFocusSearch;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, 8, AppStyle.pagePadding, 8),
      child: Material(
        color: colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
            borderRadius: AppStyle.cardRadius, side: BorderSide(color: colors.outlineVariant)),
        child: InkWell(
          borderRadius: const BorderRadius.all(Radius.circular(8)),
          onTap: onFocusSearch,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(24, 24, 24, 24),
            child: Row(children: [
              Expanded(
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(tr('What do you want to watch?'),
                    style: context.text.headlineSmall
                        ?.copyWith(fontWeight: FontWeight.w700, color: colors.onSurface)),
                const SizedBox(height: 4),
                Text(
                    touchFirst
                        ? tr('Search YouTube, or paste a video link')
                        : keyNames(tr(
                            'Search YouTube, or paste a video link to play it. Press Ctrl+K to search anytime.')),
                    style: TextStyle(color: colors.onSurfaceVariant)),
              ])),
              const SizedBox(width: 16),
              Icon(AppIcons.magnifyingGlass, size: 40, color: colors.onSurfaceVariant),
            ]),
          ),
        ),
      ),
    );
  }
}

/// Search results with kind filters, channels, skeletons, error and empty
/// states, and paging.
class SearchResultsPage extends StatelessWidget {
  const SearchResultsPage({super.key, required this.controller, required this.onFocusSearch});
  final AppController controller;
  final VoidCallback onFocusSearch;

  @override
  Widget build(BuildContext context) {
    final query = controller.query;
    if (query == null) {
      return StatusView(
        icon: AppIcons.compass,
        title: tr('Search YouTube'),
        message: tr('Enter keywords, or paste a youtube.com / youtu.be link.'),
        action: FilledButton.tonalIcon(
            onPressed: onFocusSearch,
            icon: Icon(AppIcons.magnifyingGlass),
            label: Text(tr('Start searching'))),
      );
    }
    final results = controller.visible(controller.results, search: true);
    final channels = controller.channelResults;
    final playlists = controller.playlistResults;
    final error = controller.searchError;
    final filter = controller.searchFilter;
    final empty = results.isEmpty && channels.isEmpty && playlists.isEmpty;
    Widget? status;
    if (empty && error != null && !controller.searching) {
      status = StatusView(
        icon: AppIcons.cloudSlash,
        error: true,
        title: tr('Search failed'),
        message: error,
        action: FilledButton.tonalIcon(
            onPressed: controller.retrySearch,
            icon: Icon(AppIcons.arrowsClockwise),
            label: Text(tr('Retry'))),
      );
    } else if (empty && !controller.searching) {
      status = StatusView(
          icon: AppIcons.magnifyingGlassMinus,
          title:
              filter == SearchFilter.all ? tr('Nothing found') : tr('No {0} found', [filter.label]),
          message: tr('Try other keywords.'));
    }
    final count = [
      if (results.isNotEmpty) tr('{0} videos', [results.length]),
      if (channels.isNotEmpty) tr('{0} channels', [channels.length]),
      if (playlists.isNotEmpty) tr('{0} playlists', [playlists.length]),
    ].join(tr(', '));
    return NearEndListener(
      // Fetch the next page shortly before the end of the results is reached.
      onNearEnd: controller.loadMoreResults,
      child: CustomScrollView(key: const PageStorageKey('list'), slivers: [
        SliverToBoxAdapter(
            child: PageHeader(
          '“$query”',
          subtitle: controller.searching ? tr('Searching…') : (count.isEmpty ? null : count),
          trailing: IconButton(
              tooltip: keyNames(tr('Back (Alt+←)')),
              onPressed: controller.goBack,
              icon: Icon(AppIcons.arrowLeft)),
        )),
        SliverToBoxAdapter(
            child: Padding(
          padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, 0, AppStyle.pagePadding, 16),
          child: FilterFlow(children: [
            for (final value in SearchFilter.values)
              ChoiceChip(
                  label: Text(value.label),
                  selected: filter == value,
                  onSelected: (_) {
                    if (filter != value) Haptics.select();
                    controller.setSearchFilter(value);
                  }),
            const SizedBox(width: 8),
            OptionChip(
              icon: AppIcons.sortDescending,
              value: controller.searchSort,
              values: SearchSort.values,
              label: (v) => v == SearchSort.relevance ? tr('Sort') : tr('By {0}', [v.label]),
              item: (v) => tr('By {0}', [v.label]),
              changed: controller.searchSort != SearchSort.relevance,
              onSelected: (v) => controller.setSearchOptions(sort: v),
            ),
            OptionChip(
              icon: AppIcons.calendar,
              value: controller.searchDate,
              values: SearchUploadDate.values,
              label: (v) => v == SearchUploadDate.any ? tr('Upload time') : v.label,
              item: (v) => v.label,
              changed: controller.searchDate != SearchUploadDate.any,
              onSelected: (v) => controller.setSearchOptions(date: v),
            ),
            OptionChip(
              icon: AppIcons.timer,
              value: controller.searchDuration,
              values: SearchDuration.values,
              label: (v) => v == SearchDuration.any ? tr('Duration') : v.label,
              item: (v) => v.label,
              changed: controller.searchDuration != SearchDuration.any,
              onSelected: (v) => controller.setSearchOptions(duration: v),
            ),
          ]),
        )),
        if (status != null)
          SliverFillRemaining(hasScrollBody: false, child: status)
        else ...[
          if (channels.isNotEmpty)
            SliverReveal(
                key: const ValueKey('channels'),
                sliver: SliverPadding(
                  padding: const EdgeInsets.fromLTRB(
                      AppStyle.pagePadding, 0, AppStyle.pagePadding, AppStyle.cardSpacing),
                  sliver: SliverList.separated(
                    itemCount: channels.length,
                    separatorBuilder: (context, i) => const SizedBox(height: 8),
                    itemBuilder: (context, i) =>
                        ChannelResultTile(controller: controller, result: channels[i]),
                  ),
                )),
          if (playlists.isNotEmpty) ...[
            SliverReveal(
                key: const ValueKey('playlists'),
                sliver:
                    SliverPlaylistGrid(items: playlists, onOpen: controller.openYoutubePlaylist)),
            const SliverToBoxAdapter(child: SizedBox(height: AppStyle.cardSpacing)),
          ],
          if (results.isNotEmpty)
            SliverReveal(
                key: const ValueKey('videos'),
                sliver: SliverVideoGrid(
                    items: results,
                    thumbnails: controller.thumbnailDirectory,
                    onOpen: (item) => controller.play(item, from: results))),
          if (controller.searching) ...[
            if (!empty) const SliverToBoxAdapter(child: SizedBox(height: AppStyle.cardSpacing)),
            SliverSkeletonGrid(rows: empty ? 3 : 1),
          ],
          if (error != null && !empty)
            SliverToBoxAdapter(
                child: Padding(
              padding: const EdgeInsets.fromLTRB(
                  AppStyle.pagePadding, AppStyle.cardSpacing, AppStyle.pagePadding, 0),
              child: ErrorBanner(tr("Couldn't load more: {0}", [error]),
                  onRetry: () => controller.loadMoreResults(retry: true)),
            )),
        ],
        const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
      ]),
    );
  }
}
