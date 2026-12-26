part of 'app_controller.dart';

/// The explore page's state, mixed into [AppController].
mixin _ExploreState {
  /// The explore page: its part, zone, sub-category (0 for all of the
  /// zone) and the sub-category's own (0 for all of it), how videos are
  /// picked, and the filters.
  ExploreSection exploreSection = ExploreSection.popular;
  int exploreTopic = 0;
  int exploreSub = 0;
  int exploreLeaf = 0;
  ExploreMode exploreMode = ExploreMode.popular;
  SearchUploadDate explorePeriod = SearchUploadDate.any;
  SearchDuration exploreDuration = SearchDuration.any;
  SearchQuality exploreQuality = SearchQuality.any;

  /// Only videos published before generative AI spread
  /// ([beforeGenerativeAi]); not for live streams.
  bool exploreBeforeAi = false;

  /// The 类型 and 视角 filters: 宗教与信仰's own lists there, general ones
  /// elsewhere ([exploreFormats], [exploreViews]).
  WordFilter exploreFormat = ContentFormat.any;
  WordFilter exploreView = ContentView.any;

  /// The chosen zone's videos.
  VideoListLoader? explore;

  (ExploreSection, int) _topicBeforeTabs = (ExploreSection.popular, 0);

  /// Lists of zones shown lately, so going back to one shows it again
  /// instead of searching anew. 全部 is left out, as each visit brings
  /// others, and so is a list that failed.
  final _recentExplore = <Object, (DateTime, VideoListLoader)>{};

  /// How many videos the explore language filter asked about and kept,
  /// once it stopped; null while it is still looking or with no language.
  LanguageCheck? exploreLanguageCheck;

  /// How many times further the next explore load may look for videos in
  /// the language picked.
  int _exploreDepth = 0;
}

/// How long a zone's list shown lately can be shown again.
const _keepExplore = Duration(minutes: 15);

/// The same for live streams, which start and end all the time.
const _keepLiveExplore = Duration(minutes: 2);

/// How long one explore load looks once it found a video, and with none.
Duration exploreBudget = const Duration(seconds: 15);
Duration exploreEmptyBudget = const Duration(seconds: 40);

/// The explore page's actions: its zones, filters and loading.
extension ExploreActions on AppController {
  List<WordFilter> get exploreFormats => AppController.formatsOf(exploreSection);
  List<WordFilter> get exploreViews => AppController.viewsOf(exploreSection);

  /// Every zone of [section], built in and the user's, in no set order.
  List<ExploreTopic> allExploreTopics(ExploreSection section) =>
      exploreTopicsOf(section, preferences.exploreCustomTopics);

  /// The zones of [section] the strip shows, in the user's order.
  List<ExploreTopic> exploreTopicsFor(ExploreSection section) => arrangeTopics(
        allExploreTopics(section),
        preferences.exploreOrder[section.name] ?? const [],
        {...?preferences.exploreHidden[section.name]},
      );

  ExploreTopic get exploreTopicNow {
    final topics = exploreTopicsFor(exploreSection);
    return topics[exploreTopic.clamp(0, topics.length - 1)];
  }

  /// The sub-category shown, if one is.
  ExploreSub? get exploreSubNow {
    final subs = exploreTopicNow.shownSubs;
    return exploreSub > 0 && exploreSub <= subs.length ? subs[exploreSub - 1] : null;
  }

  /// The sub-category's own sub-category shown, if one is.
  ExploreSub? get exploreLeafNow {
    final subs = exploreSubNow?.subs ?? const [];
    return exploreLeaf > 0 && exploreLeaf <= subs.length ? subs[exploreLeaf - 1] : null;
  }

  /// The faith tradition the zone shown keeps to: the narrowest
  /// sub-category's that names one. Only 宗教与信仰's zones name one.
  FaithTradition? get exploreTraditionNow => exploreSection.isFaith
      ? FaithTradition.of(
          [exploreLeafNow?.tradition, exploreSubNow?.tradition, exploreTopicNow.tradition])
      : null;

  /// The country 本地新闻 ([SubAudience.local]) is about: the region
  /// picked, else the home country of the language picked, else of the
  /// interface's; null for a language spoken in many (English, Spanish),
  /// which leaves it to YouTube's idea of where the reader is.
  String? get exploreLocalCountry {
    final picked = preferences.exploreRegion.gl;
    if (picked.isNotEmpty) return picked;
    return preferences.exploreLanguage.homeCountry ??
        ExploreLanguage.parse(youtubeHl.split('-').first).homeCountry;
  }

  /// What [sub] searches for.
  String exploreSubQuery(ExploreSub sub) => sub.audience == SubAudience.local
      ? localNewsQuery(exploreLocalCountry, sub.query)
      : sub.query;

  /// The words searched for: the narrowest sub-category's, or the whole
  /// zone's, with 宗教与信仰's filter words.
  String get exploreQuery => [
        if (exploreLeafNow ?? exploreSubNow case final sub?)
          exploreSubQuery(sub)
        else
          exploreTopicNow.query,
        exploreFormat.words,
        exploreView.words,
      ].where((w) => w.isNotEmpty).join(' ');

  /// Wider searches than [exploreQuery], narrowest first, read once it
  /// runs out: the sub-category's, then the zone's, then the zone's
  /// without the format and view words. With a language picked, the
  /// zone's own words put into it may find few videos or none ("知识 科普"
  /// as "conoscenza Scienza popolare" found none in a month, seen on
  /// 2026-11-16): the whole zone then goes on with its sub-categories'.
  List<String> get exploreBroaderQueries {
    final words = [exploreFormat.words, exploreView.words].where((w) => w.isNotEmpty).join(' ');
    String withWords(String query) => words.isEmpty ? query : '$query $words';
    final leaf = exploreLeafNow;
    final queries = <String>{
      if (leaf != null && exploreSubNow != null) withWords(exploreSubQuery(exploreSubNow!)),
      withWords(exploreTopicNow.query),
      exploreTopicNow.query,
      if (exploreSubNow == null && preferences.exploreLanguage != ExploreLanguage.any)
        for (final sub in exploreTopicNow.shownSubs) withWords(exploreSubQuery(sub)),
    }..remove(exploreQuery);
    return [
      for (final query in queries)
        if (query.trim().isNotEmpty) query
    ];
  }

  /// Adds a category of the user's own and shows it.
  Future<void> addExploreTopic(CustomTopic topic) async {
    final kept = preferences.exploreCustomTopics
        .where((t) => !(t.section == topic.section && t.label == topic.label))
        .toList();
    final key = topic.topic.key;
    await savePreferences(preferences.copyWith(
      exploreCustomTopics: [...kept, topic],
      exploreHidden: {
        ...preferences.exploreHidden,
        topic.section.name: [...?preferences.exploreHidden[topic.section.name]]..remove(key)
      },
    ));
    final index = exploreTopicsFor(topic.section).indexWhere((t) => t.key == key);
    _reloadExplore(section: topic.section, topic: index);
  }

  /// Removes one of the user's categories, keeping the one shown if it stays.
  Future<void> removeExploreTopic(ExploreSection section, String label) async {
    final key = 'custom:$label';
    await _arrangeExplore(
        section,
        () => savePreferences(preferences.copyWith(
              exploreCustomTopics: preferences.exploreCustomTopics
                  .where((t) => !(t.section == section && t.label == label))
                  .toList(),
              exploreOrder: {
                ...preferences.exploreOrder,
                section.name: [...?preferences.exploreOrder[section.name]]..remove(key)
              },
              exploreHidden: {
                ...preferences.exploreHidden,
                section.name: [...?preferences.exploreHidden[section.name]]..remove(key)
              },
            )));
  }

  /// Saves the order and hidden zones of [section] from the manage dialog.
  Future<void> arrangeExploreTopics(
          ExploreSection section, List<String> order, Set<String> hidden) =>
      _arrangeExplore(
        section,
        () => savePreferences(preferences.copyWith(
          exploreOrder: {...preferences.exploreOrder, section.name: order},
          exploreHidden: {...preferences.exploreHidden, section.name: hidden.toList()},
        )),
      );

  /// Runs [change] and keeps the zone shown if it is still in the strip.
  Future<void> _arrangeExplore(ExploreSection section, Future<void> Function() change) async {
    final shown = exploreTopicNow.key;
    await change();
    if (section != exploreSection) return;
    final index = exploreTopicsFor(section).indexWhere((t) => t.key == shown);
    if (index == exploreTopic) {
      notifyListeners();
    } else if (index >= 0) {
      // Same zone at another place: nothing to load again.
      _update(() => exploreTopic = index);
    } else {
      _reloadExplore(topic: 0);
    }
  }

  void _reloadExplore({required int topic, ExploreSection? section}) {
    explore?.dispose();
    explore = null;
    setExplore(section: section, topic: topic < 0 ? 0 : topic);
  }

  /// Opens the explore page on its topics.
  void openExplore() {
    _remember();
    if (_query != null) {
      _query = null;
      searchResults?.dispose();
      searchResults = null;
    }
    _go(PageMode.explore);
    _loadExplore();
  }

  /// 视频 or 直播, whichever 宗教信仰 or 学术 was opened from while its tabs show.
  ExploreSection get exploreHalf =>
      exploreSection.tabs != null ? _topicBeforeTabs.$1 : exploreSection;

  /// Shows another part, zone, sub-category, mode, period or filter of the
  /// explore page. A new part starts on its first zone, and on its usual
  /// mode unless the one shown also suits it; a new zone on all of it.
  void setExplore({
    ExploreSection? section,
    int? topic,
    int? sub,
    int? leaf,
    ExploreMode? mode,
    SearchUploadDate? period,
    SearchDuration? duration,
    SearchQuality? quality,
    WordFilter? format,
    WordFilter? view,
    ExploreRegion? region,
    ExploreLanguage? language,
    bool? beforeAi,
  }) {
    if ((region != null && region != preferences.exploreRegion) ||
        (language != null && language != preferences.exploreLanguage)) {
      unawaited(
          savePreferences(preferences.copyWith(exploreRegion: region, exploreLanguage: language)));
      explore?.dispose();
      explore = null;
    }
    final nextSection = section ?? exploreSection;
    final newSection = nextSection != exploreSection;
    final topics = exploreTopicsFor(nextSection);
    final nextTopic = (topic ?? (newSection ? 0 : exploreTopic)).clamp(0, topics.length - 1);
    // 宗教信仰 among the video zones opens 宗教与信仰's tabs; leaving them
    // goes back to the zone shown before.
    final opens = topics[nextTopic].opens;
    if (opens != null) {
      if (exploreSection.tabs == null) _topicBeforeTabs = (exploreSection, exploreTopic);
      setExplore(section: opens);
      return;
    }
    final nextSub = sub ?? (newSection || nextTopic != exploreTopic ? 0 : exploreSub);
    final nextLeaf = leaf ??
        (newSection || nextTopic != exploreTopic || nextSub != exploreSub ? 0 : exploreLeaf);
    final modes = ExploreMode.of(nextSection);
    final sameKind =
        nextSection.tabs == exploreSection.tabs && nextSection.isLive == exploreSection.isLive;
    final nextMode = mode != null && modes.contains(mode)
        ? mode
        : !newSection || (sameKind && modes.contains(exploreMode))
            ? exploreMode
            : ExploreMode.defaultOf(nextSection);
    final nextDuration = duration ?? exploreDuration;
    final nextQuality = quality ?? exploreQuality;
    // Before generative AI and a recent period are one choice in the time
    // list: picking a period that ends now takes it off, and back.
    final nextBeforeAi =
        beforeAi ?? (period != null && period != SearchUploadDate.any ? false : exploreBeforeAi);
    final nextPeriod = nextBeforeAi ? SearchUploadDate.any : period ?? explorePeriod;
    // A filter of the other kind's list starts over at 不限.
    final formats = AppController.formatsOf(nextSection),
        views = AppController.viewsOf(nextSection);
    final nextFormat = format ?? (formats.contains(exploreFormat) ? exploreFormat : formats.first);
    final nextView = view ?? (views.contains(exploreView) ? exploreView : views.first);
    if (!newSection &&
        nextTopic == exploreTopic &&
        nextSub == exploreSub &&
        nextLeaf == exploreLeaf &&
        nextMode == exploreMode &&
        nextPeriod == explorePeriod &&
        nextDuration == exploreDuration &&
        nextQuality == exploreQuality &&
        nextBeforeAi == exploreBeforeAi &&
        nextFormat == exploreFormat &&
        nextView == exploreView &&
        explore != null) {
      return;
    }
    _update(() {
      _putAwayExplore();
      exploreSection = nextSection;
      exploreTopic = nextTopic;
      exploreSub = nextSub;
      exploreLeaf = nextLeaf;
      exploreFormat = nextFormat;
      exploreView = nextView;
      exploreMode = nextMode;
      explorePeriod = nextPeriod;
      exploreDuration = nextDuration;
      exploreQuality = nextQuality;
      exploreBeforeAi = nextBeforeAi;
    });
    _loadExplore();
  }

  Object get _exploreKey => (
        exploreSection,
        exploreTopic,
        exploreSub,
        exploreLeaf,
        exploreMode,
        explorePeriod,
        exploreDuration,
        exploreQuality,
        exploreBeforeAi,
        exploreFormat,
        exploreView,
        preferences.exploreRegion,
        preferences.exploreLanguage
      );

  void _putAwayExplore() {
    final loader = explore;
    explore = null;
    if (loader == null) return;
    // An empty list is looked for again next time, not shown again.
    if (exploreTopicNow.mix || loader.error != null || loader.items.isEmpty) {
      loader.dispose();
      return;
    }
    loader.removeListener(_passOn('explore'));
    loader.paused = true;
    final key = _exploreKey;
    final older = _recentExplore.remove(key)?.$2;
    if (older != null && !identical(older, loader)) older.dispose();
    _recentExplore[key] = (DateTime.now(), loader);
    while (_recentExplore.length > 4) {
      _recentExplore.remove(_recentExplore.keys.first)!.$2.dispose();
    }
  }

  void _loadExplore() {
    final repository = _repository;
    if (repository == null || explore != null) return;
    if (exploreTopicNow.opens case final opens?) {
      setExplore(section: opens);
      return;
    }
    if (_recentExplore.remove(_exploreKey) case (final at, final loader)) {
      if (DateTime.now().difference(at) <
          (exploreSection.isLive ? _keepLiveExplore : _keepExplore)) {
        logDebug(() =>
            'Explore ${exploreSection.name} · ${exploreTopicNow.label}: shown again from ${DateTime.now().difference(at).inSeconds} s ago');
        _update(() => explore = loader
          ..paused = false
          ..addListener(_passOn('explore')));
        return;
      }
      loader.dispose();
    }
    final query = exploreQuery;
    final broader = exploreBroaderQueries;
    final mode = exploreMode;
    final mix = exploreTopicNow.mix;
    final language = preferences.exploreLanguage;
    // With no region picked, a language is searched for from its home
    // country, where YouTube ranks its videos first.
    final picked = preferences.exploreRegion.gl;
    // 本地新闻 is searched from the country it is about.
    final local = exploreSubNow?.audience == SubAudience.local ? exploreLocalCountry : null;
    final region = picked.isNotEmpty ? picked : local ?? language.homeCountry;
    exploreLanguageCheck = null;
    final depth = _exploreDepth;
    _exploreDepth = 0;
    // Listed titles are machine-translated, so the language is asked of
    // each video instead (VideoLanguages).
    final spoken =
        language != ExploreLanguage.any && VideoLanguages.available && _videoLanguages != null;
    final perChannel = <String, int>{};
    // A live stream is happening now and 新人新作 is this week's: the date
    // bound is for the other lists' videos.
    final beforeAi = exploreBeforeAi && mode.hasBeforeAi;
    String paramsOf(SearchUploadDate period) => exploreParams(mode,
        period: period,
        duration: exploreDuration,
        quality: exploreQuality,
        recent: exploreSection == ExploreSection.frontier,
        beforeAi: beforeAi);
    // 最新, 最新开播 and 直播回放 go through their periods, the shortest
    // first (see [explorePeriodsOf]).
    final periods = explorePeriodsOf(mode, explorePeriod, beforeAi: beforeAi);
    final taste = mode == ExploreMode.forYou ? _exploreTaste() : null;
    // The Home and Explore "For You" lists share these choices.  Explore has
    // its own loader, so it must apply the mix here instead of relying on
    // HomeFeed's ranking pass.
    final feedMix = mode == ExploreMode.forYou ? preferences.feedMix : null;
    // Hiding vertical videos holds for every list of the explore page.
    final dropVertical = preferences.feedVertical == FeedLevel.drop;
    final notInterested = homeFeed?.notInterested;
    final faith = exploreSection.isFaith ? faithFilter() : null;
    // A zone of one tradition keeps to it: a Catholic zone's search also
    // brings Protestant sermons (see [FaithTradition]). Live streams are
    // seldom titled by their church, so there only those naming another
    // are left out.
    final tradition = mix ? null : exploreTraditionNow;
    final strictTradition = tradition != null &&
        tradition.strict &&
        !exploreSection.isLive &&
        faithMarkerLanguages.contains(language);
    // A live stream goes on after it was watched: only videos are left out
    // of 全部 once seen.
    final seen = mix && !exploreSection.isLive
        ? {for (final item in history) item.id, ...?homeFeed?.items.map((item) => item.id)}
        : const <String>{};
    final prefs = preferences;
    final ai = _aiFilter;
    final known = mode == ExploreMode.fresh
        ? {
            for (final item in history) TasteProfile.channelKey(item),
            for (final channel in library?.channels ?? const <ChannelRef>[]) channel.id
          }
        : const <String>{};
    final dropped = <String, int>{};
    bool drop(String why) {
      dropped.update(why, (n) => n + 1, ifAbsent: () => 1);
      return false;
    }

    bool where(VideoItem item) {
      if (notInterested != null && notInterested.videos.contains(item.id)) {
        return drop('not interested');
      }
      // What the page would hide is left out here too, so that hiding it
      // still fills the page (see [AppController.visible]).
      if (prefs.blocksGroup(item) || prefs.isUnrecommended(item.channelId)) return drop('blocked');
      if (!prefs.shows(item, watched: library?.progressOf(item.id)?.finished ?? false)) {
        return drop('settings');
      }
      if (ai != null &&
          ai.hides(item) &&
          !(item.channelId != null && (library?.isFollowing(item.channelId!) ?? false))) {
        return drop('AI filter');
      }
      // "Don't recommend" is a hard exclusion.  "Fewer" remains in the
      // list, but its score is reduced below in the ranking callback.
      if (feedMix != null && feedMix.penaltyOf(item) == null) return drop('Shorts or vertical');
      if (taste != null && taste.channelAffinity(item) < -0.3) return drop('often skipped channel');
      if (mode == ExploreMode.liveUpcoming && !item.isUpcoming) return drop('not upcoming');
      if (mode == ExploreMode.liveReplay && item.liveStatus != 'was_live') {
        return drop('not a replay');
      }
      final seconds = item.duration;
      // The search asks for older videos only; what still says it is newer
      // is left out in case YouTube did not keep to it.
      if (beforeAi && publishedAfterAi(item)) return drop('after generative AI');
      if (mode == ExploreMode.gems) {
        final views = item.viewCount;
        if (views == null || views > gemMaxViews || seconds == null || seconds < 240) {
          return drop('not a hidden gem');
        }
      }
      if (mode == ExploreMode.fresh) {
        final views = item.viewCount;
        if (views == null || views > freshMaxViews || seconds == null || seconds < 60) {
          return drop('not new');
        }
        if (known.contains(TasteProfile.channelKey(item))) return drop('known channel');
      }
      if (mode == ExploreMode.curated && seconds != null && seconds < 240) return drop('too short');
      if (dropVertical && isVertical(item)) return drop('vertical');
      if (!spoken && !language.matches(item.title)) return drop('language');
      // 全部 is for finding more: not what was watched or what 为你推荐
      // already shows. It keeps any one channel from filling it.
      if (mix && seen.contains(item.id)) return drop('already seen');
      if (mix &&
          (perChannel[TasteProfile.channelKey(item)] =
                  (perChannel[TasteProfile.channelKey(item)] ?? 0) + 1) >
              2) {
        return drop('more than 2 per channel');
      }
      if (tradition != null && !tradition.admits(item, strict: strictTradition)) {
        return drop('other tradition');
      }
      // Last, as it counts the videos that show.
      return faith == null || faith(item) || drop('faith filter');
    }

    late final VideoListLoader made;
    _update(() => explore = made = VideoListLoader(
          () {
            // YouTube ranks a search by the language it is asked in.
            final hl = spoken ? language.youtubeHl : null;
            // YouTube bounds the search by date itself, so every page it
            // reads ahead is of those years (see [beforeAiOperator]).
            Listing search(List<String> words, [SearchUploadDate? period]) {
              final sp = paramsOf(period ?? periods.first);
              final queries = beforeAi ? [for (final w in words) '$w $beforeAiOperator'] : words;
              return queries.length > 1
                  ? repository.searchMix(queries, sp: sp, region: region, hl: hl)
                  : repository.search(queries.single, sp: sp, region: region, hl: hl);
            }

            final queries = mix ? exploreMixQueries(exploreSection) : [query];
            // The zones' search words are Chinese, which finds Chinese
            // videos: they are put in the language picked, else the
            // region's, else a non-Chinese interface's.
            final ui = youtubeHl.startsWith('zh')
                ? ExploreLanguage.any
                : ExploreLanguage.parse(youtubeHl.split('-').first);
            final regional = preferences.exploreRegion.searchLanguage;
            final wordsIn = language != ExploreLanguage.any
                ? language
                : regional != ExploreLanguage.any
                    ? regional
                    : ui;
            // Taiwan and Hong Kong write traditional characters.
            final traditional = wordsIn == ExploreLanguage.zh && (region == 'TW' || region == 'HK');
            final translates = !(wordsIn == ExploreLanguage.any ||
                (wordsIn == ExploreLanguage.zh && !traditional));
            // Each search is checked on its own: one that brings only
            // videos in other languages gives up early (VideoLanguages.only)
            // and the next, wider one starts, instead of the whole page
            // reading hundreds of videos it then drops.
            final thumbnails = thumbnailDirectory;
            final languages = _videoLanguages;
            var total = (asked: 0, kept: 0, heard: 0);
            Listing checked(Listing listing) {
              // Search listings give no frame size: a vertical video is told
              // by the bars at the sides of its thumbnail.
              if (dropVertical && thumbnails != null) {
                listing = listing.refined((lines) => PortraitThumbnails.drop(
                    lines, (id) => PortraitThumbnails.check(id, thumbnails)));
              }
              if (!spoken || languages == null) return listing;
              return listing.refined((lines) => languages.only(
                    lines,
                    language,
                    listedInLanguage: hl != null,
                    giveUpAfter: VideoLanguages.giveUpAfterDefault * (depth + 1),
                    done: (check) {
                      total = (
                        asked: total.asked + check.asked,
                        kept: total.kept + check.kept,
                        heard: total.heard + check.heard
                      );
                      // Only the list shown says how its check went.
                      if (identical(explore, made)) _update(() => exploreLanguageCheck = total);
                    },
                  ));
            }

            Listing searchIn(List<String> queries, [SearchUploadDate? period]) => checked(translates
                ? Listing.deferred(() async {
                    final translated =
                        await _searchWordsIn(queries, wordsIn, traditional: traditional);
                    // A language YouTube has no interface in finds its
                    // neighbour's videos unless the search names it.
                    final anchor = spoken ? language.searchAnchor : null;
                    final words = [
                      for (final w in translated)
                        anchor == null || w.contains(anchor) ? w : '$w $anchor'
                    ];
                    if (spoken) {
                      logInfo(
                          'Explore in ${language.name}: searching ${words.map((w) => '"$w"').join(', ')} (hl ${hl ?? '-'}, gl $region)');
                    }
                    return search(words, period);
                  })
                : search(queries, period));
            // No search finds a stream that has not started: the upcoming
            // ones are YouTube's own list for the country, whatever the
            // zone. Religion & faith goes on searching its zones.
            if (mode == ExploreMode.liveUpcoming && !exploreSection.isFaith) {
              return checked(repository.upcomingLive(region: region, hl: hl));
            }
            // A narrow search that runs out goes on with wider ones, so a
            // sub-category with few videos still fills the page.
            var listing = searchIn(queries);
            for (final period in periods.skip(1)) {
              listing = listing.followedBy(() => searchIn(queries, period));
            }
            if (!mix && !exploreTopicNow.custom) {
              for (final wider in broader) {
                listing = listing.followedBy(() => searchIn([wider]),
                    switched: () => logInfo(
                        'Explore ${exploreSection.name} · ${exploreTopicNow.label}: ran out, searching "$wider"'));
              }
            }
            // A zone of the user's own is translated like the others; when
            // that runs out, its words as written are searched as well.
            if (!mix && exploreTopicNow.custom && translates) {
              listing = listing.followedBy(() => checked(search(queries)),
                  switched: () => logInfo(
                      'Explore ${exploreSection.name} · ${exploreTopicNow.label}: ran out, searching "$query" as written'));
            }
            return listing;
          },
          where: where,
          fill: switch (mode) {
            ExploreMode.gems || ExploreMode.fresh || ExploreMode.liveReplay => 8,
            ExploreMode.liveUpcoming => 4,
            _ => faith != null || mix || language != ExploreLanguage.any ? 8 : 1,
          },
          // Most watched first, as YouTube ranks each search but not the
          // searches 全部 mixes, nor what is left after the filters.
          rank: taste != null
              ? (item) => AppController.exploreScore(taste, item) - (feedMix?.penaltyOf(item) ?? 0)
              : mode.byViews
                  ? (item) => (item.audience ?? -1).toDouble()
                  // YouTube orders a period's videos by what fits best.
                  : mode == ExploreMode.latest || mode == ExploreMode.liveReplay
                      ? (item) => (item.published?.millisecondsSinceEpoch ?? -1).toDouble()
                      // The stream that starts first on top.
                      : mode == ExploreMode.liveUpcoming
                          ? (item) => -(item.scheduledStart?.millisecondsSinceEpoch.toDouble() ??
                              double.maxFinite)
                          : null,
          // Each video is looked up for the language filter: shown as
          // found rather than gathered pages ahead.
          readAhead: !spoken,
          // Most watched ranks from a wider choice: more of the listing is
          // read before a page shows, so fewer better videos turn up later.
          gather: taste == null && mode.byViews ? 3 : 1.5,
          // Upcoming streams and replays are few among a date-sorted
          // search's videos: a few pages are read, then the page offers to
          // keep looking rather than reading on unasked.
          pages: mode == ExploreMode.liveUpcoming || mode == ExploreMode.liveReplay ? 8 : 25,
          name: 'Explore ${exploreSection.name} · ${exploreTopicNow.label} · ${mode.name}',
          dropped: dropped,
          // Filters that leave next to nothing (a language and a narrow
          // view and 4K) would otherwise look for minutes, each video a
          // lookup: what was found shows, and the page asks before going on.
          budget: exploreBudget,
          emptyBudget: exploreEmptyBudget,
        )
          ..addListener(_passOn('explore'))
          ..loadMore());
  }

  /// [queries] in [language], translated where they are in another, or
  /// into [traditional] characters; a query that cannot be translated is
  /// searched as it is. Which words are translated: [translatesInto].
  Future<List<String>> _searchWordsIn(List<String> queries, ExploreLanguage language,
      {bool traditional = false}) async {
    final target = traditional ? 'zh-TW' : language.code;
    final phrases = _searchPhrases ??= SearchPhrases(
      _microsoftFirst,
      file: directories == null
          ? null
          : File('${directories!.cache.path}${Platform.pathSeparator}search_phrases.json'),
      // Not kept by the bundle: SearchPhrases keeps the languages it needs.
      bundled: () => rootBundle.loadString('assets/search_phrases.json', cache: false),
    );
    Object? refused;
    void failed(Object e) => refused ??= e;
    final asIs = [
      for (final q in queries) q.trim().isEmpty || (!traditional && titleLanguage(q) == language)
    ];
    // The zones' Chinese keywords go by their English (searchPivots),
    // which is translated instead and which an English search takes as it
    // is; keywords no pivot covers (a zone of the user's own) are put into
    // English first.
    final sources = [
      for (final (i, q) in queries.indexed) asIs[i] || traditional ? q : englishSearchOf(q)
    ];
    if (!traditional && pivotsThroughEnglish(language)) {
      final unpivoted = [
        for (final (i, s) in sources.indexed)
          if (!asIs[i]) ...unpivotedPhrasesOf(s)
      ];
      if (unpivoted.isNotEmpty) {
        final english = await phrases.translate(unpivoted, 'en', failure: failed);
        for (final (i, s) in sources.indexed) {
          final own = asIs[i] ? const <String>[] : unpivotedPhrasesOf(s);
          if (own.isNotEmpty && own.every(english.containsKey)) {
            sources[i] = withEnglishOf(s, [for (final p in own) english[p]!]);
          }
        }
      }
    }
    // Keyword by keyword, as a search wants keywords: "科技 数码 评测" as one
    // sentence is "Revisione digitale della tecnologia", which finds next
    // to nothing. Every query's phrases go in one request.
    bool asks(String w) => translatesInto(w, language) && searchGlossary[w] == null;
    final words = [for (final s in sources) searchPhrasesOf(s)];
    final asked = {
      for (final (i, w) in words.indexed)
        if (!asIs[i]) ...w.where(asks)
    };
    final translated = asked.isEmpty
        ? const <String, String>{}
        : await phrases.translate(asked, target, failure: failed);
    final out = <String>[];
    for (final (i, query) in queries.indexed) {
      if (asIs[i] || (!words[i].any(asks) && sources[i] == query)) {
        out.add(query);
        continue;
      }
      final result = searchWordsOf(
          [for (final w in words[i]) searchGlossary[w] ?? (asks(w) ? translated[w] ?? w : w)]);
      logDebug(() => 'Explore searches "$query" in $target as "$result"');
      out.add(result.isEmpty ? query : result);
    }
    if (refused != null) {
      final left = asked.where((w) => !translated.containsKey(w)).length;
      logWarn(
          'Could not translate $left of ${asked.length} explore search phrases into $target: $refused');
    }
    return out;
  }

  /// 全部's searches: zones of [section] picked at random each time, so
  /// every visit brings others. Personal picks are left to 为你推荐 on the
  /// home page.
  @visibleForTesting
  List<String> exploreMixQueries(ExploreSection section, {Random? random}) {
    final zones = [
      for (final topic in exploreTopicsFor(section))
        // Live streams are few in any one sub-category: a live mix searches
        // each zone as a whole.
        if (!topic.mix && topic.opens == null)
          if (topic.shownSubs case final subs when subs.isNotEmpty && !section.isLive)
            exploreSubQuery((subs..shuffle(random)).first)
          else
            topic.query,
    ]..shuffle(random);
    final filter = [exploreFormat.words, exploreView.words].where((w) => w.isNotEmpty).join(' ');
    return [for (final query in zones.take(6)) filter.isEmpty ? query : '$query $filter'];
  }

  /// Looks again, further down the search, after the language filter
  /// found none.
  void searchExploreFurther() {
    // Answers kept on disk come back at once, so going over the same
    // videos again costs little.
    _exploreDepth = (exploreLanguageCheck?.asked ?? 0) ~/ VideoLanguages.giveUpAfterDefault;
    refreshExplore();
  }

  /// Shows 全部 or the zone shown with other videos.
  void refreshExplore() {
    explore?.dispose();
    explore = null;
    _loadExplore();
  }

  /// What the history says about taste, for 为你推荐 in a zone.
  TasteProfile _exploreTaste() {
    final library = this.library;
    return TasteProfile.from(
      history: history,
      progressOf: library?.progressOf,
      favorites: [...?library?.favorites, ...?account?.likedVideos.take(50)],
      followed: {for (final c in library?.channels ?? const <ChannelRef>[]) c.id},
      decay: 0.97,
    );
  }
}
