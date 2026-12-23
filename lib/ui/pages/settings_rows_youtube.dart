part of 'settings_sections.dart';

/// The rows of the groups under YouTube.
extension _YoutubeRows on _Rows {
  List<SettingSection> get account => [
        SettingSection(bare: true, entries: [
          SettingEntry(
              tr('YouTube account'),
              (context) => AccountSettings(
                  account: controller.account,
                  webSignIn: controller.webSignIn,
                  note: _note(context)),
              subtitle: tr('Browser sign-in, Google sign-in, sync, sign out, custom client')),
        ]),
        SettingSection(entries: [
          SettingEntry(
              tr('Subscribe when following'),
              (context) => SwitchItem(
                    title: tr('Also subscribe on YouTube when you follow a channel'),
                    subtitle: tr(
                        'When signed in, following and unfollowing also subscribes or unsubscribes on your YouTube account'),
                    leading: _icon(AppIcons.stack),
                    value: prefs.syncFollowToYoutube,
                    onChanged: (v) => savePrefs(prefs.copyWith(syncFollowToYoutube: v)),
                  )),
          SettingEntry(
              tr('Sync watch history to YouTube'),
              (context) => SwitchItem(
                    title: tr('Sync watch history to YouTube'),
                    subtitle: tr(
                        'With the browser sign-in, videos watched in Lumtub are also added to your YouTube watch history, which YouTube uses for recommendations. Off by default; nothing is synced in incognito mode or when local history is off'),
                    leading: _icon(AppIcons.clockCounterClockwiseFill),
                    value: prefs.syncHistoryToYoutube,
                    onChanged: (v) => savePrefs(prefs.copyWith(syncHistoryToYoutube: v)),
                  )),
          SettingEntry(
              tr('Show the number of new notifications'),
              (context) => SwitchItem(
                    title: tr('Show the number of new notifications'),
                    subtitle: tr(
                        'With the browser sign-in, the bell shows how many YouTube notifications are new, asked every 15 minutes. Off, nothing is asked and no number shows; the bell still opens the list'),
                    leading: _icon(AppIcons.bell),
                    value: prefs.bellCount,
                    onChanged: (v) => savePrefs(prefs.copyWith(bellCount: v)),
                  )),
        ]),
        SettingSection(entries: [
          SettingEntry(tr('Scrobble songs to ListenBrainz'),
              (context) => ScrobbleSettings(scrobbler: controller.scrobbler),
              subtitle: tr('Listening history, scrobbling, music')),
        ]),
      ];

  List<SettingSection> get recommend => [
        SettingSection(heading: tr('For you'), entries: [
          SettingEntry(
              tr('Show For you on Home'),
              (context) => SwitchItem(
                    title: tr('Show "For you" on Home'),
                    subtitle: tr(
                        'Calculated on this device from your watch history, favorites and follows. Nothing is uploaded'),
                    leading: _icon(AppIcons.sparkle),
                    value: prefs.homeShowRecommended,
                    onChanged: (v) => savePrefs(prefs.copyWith(homeShowRecommended: v)),
                  )),
          SettingEntry(
              tr('Source of For you'),
              (context) => NormalItem(
                    title: tr('Source of For you'),
                    subtitle: tr(
                        "Now: {0}. YouTube's picks come from your signed-in YouTube account; signed out, For you is always picked on this device",
                        [labelOf(_feedSources, prefs.feedSource)]),
                    leading: _icon(AppIcons.funnelSimple),
                    enabled: prefs.homeShowRecommended,
                    onTap: () => pickFromDialog<FeedSource>(context,
                        title: tr('Source of For you'),
                        value: prefs.feedSource,
                        values: _feedSources,
                        onSelected: (v) => savePrefs(prefs.copyWith(feedSource: v))),
                  ),
              subtitle: tr('youtube recommendations local only mix')),
          SettingEntry(
              tr('Auto-refresh For you'),
              (context) => SwitchItem(
                    title: tr('Auto-refresh "For you"'),
                    subtitle: tr(
                        'Gathers it again at launch and once the list is over 30 minutes old; when off, the last list stays until you press Refresh'),
                    leading: _icon(AppIcons.arrowClockwise),
                    value: prefs.homeAutoRefresh,
                    enabled: prefs.homeShowRecommended,
                    onChanged: (v) => savePrefs(prefs.copyWith(homeAutoRefresh: v)),
                  ),
              subtitle: tr('startup refresh')),
          SettingEntry(
              tr('Shorts in For You'),
              (context) => NormalItem(
                    title: tr('Shorts in For You'),
                    subtitle: prefs.hideShorts
                        ? tr('All Shorts are hidden')
                        : tr(
                            'Now: {0}. Shorts use YouTube Shorts metadata or short duration. They are separate from ordinary vertical videos and affect For You on Home and Explore only',
                            [labelOf(_feedLevels, prefs.feedShorts)]),
                    leading: _icon(AppIcons.deviceMobile),
                    enabled: !prefs.hideShorts,
                    onTap: () => pickFromDialog<FeedLevel>(context,
                        title: tr('Shorts in For You'),
                        value: prefs.feedShorts,
                        values: _feedLevels,
                        onSelected: (v) => savePrefs(prefs.copyWith(feedShorts: v))),
                  ),
              subtitle: tr("shorts fewer don't recommend")),
          SettingEntry(
              tr('Vertical videos in For You'),
              (context) => NormalItem(
                    title: tr('Vertical videos in For You'),
                    subtitle: tr(
                        'Now: {0}. Told by a frame taller than wide, or by the bars at the sides of the thumbnail. Separate from Shorts. Fewer applies to For You; Don\'t recommend also removes them from every Explore list',
                        [labelOf(_feedLevels, prefs.feedVertical)]),
                    leading: _icon(AppIcons.deviceMobileSpeaker),
                    onTap: () => pickFromDialog<FeedLevel>(context,
                        title: tr('Vertical videos in For You'),
                        value: prefs.feedVertical,
                        values: _feedLevels,
                        onSelected: (v) => savePrefs(prefs.copyWith(feedVertical: v))),
                  ),
              subtitle: tr("vertical fewer don't recommend")),
          SettingEntry(
              tr('Clear Not interested'),
              (context) => NormalItem(
                    title: tr('Clear "Not interested" list'),
                    subtitle:
                        tr('{0} videos', [controller.homeFeed?.notInterested.videos.length ?? 0]),
                    leading: _icon(AppIcons.thumbsDown),
                    onTap: () async {
                      if (await confirmDialog(context,
                          title: tr('Clear "Not interested" list?'),
                          content: tr(
                              'Marked videos and channels will show up in recommendations again.'))) {
                        await controller.clearNotInterested();
                      }
                    },
                  )),
        ]),
        SettingSection(heading: tr('Home'), entries: [
          SettingEntry(
              tr('Show Continue watching on Home'),
              (context) => SwitchItem(
                    title: tr('Show "Continue watching" on Home'),
                    subtitle: tr('Unfinished videos'),
                    leading: _icon(AppIcons.playCircle),
                    value: prefs.homeShowContinue,
                    onChanged: (v) => savePrefs(prefs.copyWith(homeShowContinue: v)),
                  )),
          SettingEntry(
              tr('Show Recently watched on Home'),
              (context) => SwitchItem(
                    title: tr('Show "Recently watched" on Home'),
                    leading: _icon(AppIcons.clockCountdown),
                    value: prefs.homeShowRecent,
                    onChanged: (v) => savePrefs(prefs.copyWith(homeShowRecent: v)),
                  )),
        ]),
        SettingSection(heading: tr('Focus mode'), entries: [
          SettingEntry(
              tr('Focus mode: hide the home page'),
              (context) => SwitchItem(
                    title: tr('Focus mode: hide the home page'),
                    subtitle: tr('The home page shows no videos, only search'),
                    leading: _icon(AppIcons.personSimpleTaiChi),
                    value: prefs.focusHideHome,
                    onChanged: (v) => savePrefs(prefs.copyWith(focusHideHome: v)),
                  ),
              subtitle: tr('Focus mode')),
          SettingEntry(
              tr('Focus mode: hide related videos'),
              (context) => SwitchItem(
                    title: tr('Focus mode: hide related videos'),
                    subtitle: tr(
                        'The watch page neither shows nor loads related videos; the queue plays as usual. The same switch as “Show related videos” under Other settings'),
                    leading: _icon(AppIcons.filmReel),
                    value: !prefs.showRelated,
                    onChanged: (v) => savePrefs(prefs.copyWith(showRelated: !v)),
                  ),
              subtitle: tr('Focus mode')),
          SettingEntry(
              tr('Focus mode: hide comments'),
              (context) => SwitchItem(
                    title: tr('Focus mode: hide comments'),
                    subtitle: tr('The watch page neither shows nor loads comments'),
                    leading: _icon(AppIcons.chatCircleSlash),
                    value: prefs.focusHideComments,
                    onChanged: (v) => savePrefs(prefs.copyWith(focusHideComments: v)),
                  ),
              subtitle: tr('Focus mode')),
        ]),
      ];

  List<SettingSection> get filters => [
        SettingSection(heading: tr('Channels'), entries: [
          SettingEntry(
              tr('Blocked channels'),
              (context) => NormalItem(
                    title: tr('Blocked channels'),
                    subtitle: prefs.blockedChannels.isEmpty &&
                            prefs.blockedChannelNames.isEmpty &&
                            prefs.unrecommendedChannels.isEmpty
                        ? tr(
                            'Add one here, or choose “Block this channel” on a video card, channel page or the watch page')
                        : tr('{0} blocked, {1} not recommended', [
                            prefs.blockedChannels.length + prefs.blockedChannelNames.length,
                            prefs.unrecommendedChannels.length
                          ]),
                    leading: _icon(AppIcons.prohibitFill),
                    page: true,
                    onTap: () => openBlockedChannels(context, controller),
                  ),
              subtitle: tr('blocklist not recommended')),
          SettingEntry(
              tr('Block controversial religious groups'),
              (context) => NormalItem(
                    title: tr('Block controversial religious groups'),
                    subtitle: prefs.blockGroups
                        ? tr(
                            "On, {0} groups blocked; a search for a channel's exact name still finds it",
                            [blockedGroups.where(prefs.groupOn).length])
                        : tr('Off'),
                    leading: _icon(AppIcons.prohibitFill),
                    page: true,
                    onTap: () => openBlockedGroups(context, controller),
                  ),
              subtitle: tr(
                  'Falun Gong Almighty God Shincheonji Unification cult heresy 法轮功 全能神 新天地 统一教')),
          SettingEntry(
              tr('Block state propaganda media'),
              (context) => NormalItem(
                    title: tr('Block state propaganda media'),
                    subtitle: prefs.blockStateMedia
                        ? tr('On, blocking {0} kinds of media',
                            [stateMedia.where((g) => prefs.groupOn(g, media: true)).length])
                        : tr('Off'),
                    leading: _icon(AppIcons.megaphone),
                    page: true,
                    onTap: () => openStateMedia(context, controller),
                  ),
              subtitle: tr('CGTN CCTV RT government propaganda state media')),
          SettingEntry(
              tr('Update block lists automatically'),
              (context) => SwitchItem(
                    title: tr('Update block lists automatically'),
                    subtitle: _blockListsVersion(controller),
                    leading: _icon(AppIcons.arrowsClockwise),
                    value: prefs.updateBlockLists,
                    onChanged: (v) => savePrefs(prefs.copyWith(updateBlockLists: v)),
                  )),
        ]),
        SettingSection(heading: tr('Videos'), entries: [
          SettingEntry(
              tr('Hide Shorts'),
              (context) => SwitchItem(
                    title: tr('Hide all Shorts'),
                    subtitle: tr('No Shorts in search, channels, Home or Explore'),
                    leading: _icon(AppIcons.deviceMobile),
                    value: prefs.hideShorts,
                    onChanged: (v) => savePrefs(prefs.copyWith(hideShorts: v)),
                  ),
              subtitle: tr('shorts hide')),
          SettingEntry(
              tr('Hide AI-generated videos'),
              (context) => NormalItem(
                    title: tr('Hide AI-generated videos'),
                    subtitle: tr(
                        'Now: {0}. Applies to Home, search, Explore, related videos and channels; subscribed channels are not affected. Each video is checked once with YouTube for its AI label. The AI channel lists come from KillSlop (killslop.app, CC BY-SA 4.0) and AiSList (CC BY-NC 4.0) and are downloaded daily',
                        [labelOf(_aiFilterModes, prefs.aiFilter)]),
                    leading: _icon(AppIcons.robot),
                    onTap: () => pickFromDialog<AiFilterMode>(context,
                        title: tr('Hide AI-generated videos'),
                        value: prefs.aiFilter,
                        values: _aiFilterModes,
                        onSelected: (v) => savePrefs(prefs.copyWith(aiFilter: v))),
                  ),
              subtitle: tr('AI artificial intelligence generated synthetic hide')),
          SettingEntry(
              tr('Title keyword filter'),
              (context) => NormalItem(
                    title: tr('Title keyword filter'),
                    subtitle: prefs.blockedKeywords.isEmpty
                        ? tr('Tap to add')
                        : tr('{0} keywords', [prefs.blockedKeywords.length]),
                    leading: _icon(AppIcons.funnelSimple),
                    onTap: () async {
                      final result = await showAppDialog<List<String>>(
                        context: context,
                        builder: (context) => ListEditorDialog(
                            title: tr('Title keyword filter'),
                            initialItems: prefs.blockedKeywords,
                            hintText: tr('Enter keywords (case-insensitive)'),
                            itemLabel: tr('Keywords')),
                      );
                      if (result != null) {
                        savePrefs(controller.preferences.copyWith(blockedKeywords: result));
                      }
                    },
                  ),
              subtitle: tr('Block keywords')),
          SettingEntry(
              tr('Minimum video length'),
              (context) => NormalItem(
                    title: tr('Minimum video length'),
                    subtitle: tr('Current: {0}. Shorter videos are hidden',
                        [labelOf(_durations, prefs.minDurationMinutes)]),
                    leading: _icon(AppIcons.timer),
                    onTap: () => pickFromDialog<int>(context,
                        title: tr('Minimum video length'),
                        value: prefs.minDurationMinutes,
                        values: _durations,
                        onSelected: (v) => savePrefs(prefs.copyWith(minDurationMinutes: v))),
                  ),
              subtitle: tr('Duration filter')),
          SettingEntry(
              tr('Hide watched videos'),
              (context) => SwitchItem(
                    title: tr('Hide watched videos'),
                    subtitle: tr('Based on playback progress on this device'),
                    leading: _icon(AppIcons.eyeSlash),
                    value: prefs.hideWatched,
                    onChanged: (v) => savePrefs(prefs.copyWith(hideWatched: v)),
                  )),
          SettingEntry(
              tr('Hide members-only videos'),
              (context) => SwitchItem(
                    title: tr('Hide members-only videos'),
                    subtitle: tr('Videos only channel members can watch are left out of lists'),
                    leading: _icon(AppIcons.eyeSlash),
                    value: prefs.hideMembersOnly,
                    onChanged: (v) => savePrefs(prefs.copyWith(hideMembersOnly: v)),
                  ),
              subtitle: tr('members only membership')),
        ]),
      ];

  List<SettingSection> get subscriptions => [
        SettingSection(entries: [
          SettingEntry(
              tr('Refresh automatically when opening Subscriptions'),
              (context) => SwitchItem(
                    title: tr('Refresh automatically when opening Subscriptions'),
                    subtitle: tr('When off, updates only when you tap refresh'),
                    leading: _icon(AppIcons.arrowsCounterClockwise),
                    value: prefs.feedAutoRefresh,
                    onChanged: (v) => savePrefs(prefs.copyWith(feedAutoRefresh: v)),
                  )),
          SettingEntry(
              tr('Auto-refresh interval'),
              (context) => NormalItem(
                    title: tr('Auto-refresh interval'),
                    subtitle: tr("Current: {0}. Revisiting within this interval won't reload",
                        [labelOf(_feedIntervals, prefs.feedRefreshMinutes)]),
                    leading: _icon(AppIcons.clockClockwise),
                    enabled: prefs.feedAutoRefresh,
                    onTap: () => pickFromDialog<int>(context,
                        title: tr('Auto-refresh interval'),
                        value: prefs.feedRefreshMinutes,
                        values: _feedIntervals,
                        onSelected: (v) => savePrefs(prefs.copyWith(feedRefreshMinutes: v))),
                  )),
          SettingEntry(
              tr('Apply filters to subscription feed too'),
              (context) => SwitchItem(
                    title: tr('Apply filters to subscription feed too'),
                    subtitle: tr(
                        'Keywords, Shorts, duration and watched videos; blocked channels are always hidden'),
                    leading: _icon(AppIcons.funnel),
                    value: prefs.filterSubscriptions,
                    onChanged: (v) => savePrefs(prefs.copyWith(filterSubscriptions: v)),
                  )),
          SettingEntry(
              tr('Refresh subscription feed now'),
              (context) => NormalItem(
                    title: tr('Refresh subscription feed now'),
                    subtitle:
                        tr('Following {0} channels', [controller.library?.channels.length ?? 0]),
                    leading: _icon(AppIcons.arrowsClockwise),
                    onTap: () => controller.library?.refreshFeed(force: true),
                  )),
        ]),
        SettingSection(heading: tr('Backup'), entries: [
          SettingEntry(
              tr('Import from file'),
              (context) => NormalItem(
                    title: tr('Import from file'),
                    subtitle: tr(
                        'Import subscriptions from a NewPipe, FreeTube or Google Takeout file; nothing is uploaded'),
                    leading: _icon(AppIcons.downloadSimple),
                    onTap: () {
                      final library = controller.library;
                      if (library != null) unawaited(importSubscriptionsFromFile(context, library));
                    },
                  )),
          SettingEntry(
              tr('Export subscriptions'),
              (context) => NormalItem(
                    title: tr('Export subscriptions'),
                    subtitle: tr(
                        'Saves your followed channels as a NewPipe file, which NewPipe, FreeTube and Lumtub can import. Exporting settings also includes them'),
                    leading: _icon(AppIcons.fileArrowUp),
                    onTap: () {
                      final library = controller.library;
                      if (library != null) unawaited(exportSubscriptionsToFile(context, library));
                    },
                  ),
              subtitle: tr('Backup')),
        ]),
      ];

  List<SettingSection> get enhance => [
        SettingSection(entries: [
          SettingEntry(
              tr('SponsorBlock'),
              (context) => SwitchItem(
                    title: tr('SponsorBlock'),
                    subtitle: settings.sponsorBlock
                        ? tr('On · Skipping {0} segment types, click to configure',
                            [settings.sponsorCategories.length])
                        : tr('Tap to configure'),
                    leading: _icon(AppIcons.airplaneTakeoff),
                    value: settings.sponsorBlock,
                    onChanged: (v) => save(settings.copyWith(sponsorBlock: v)),
                    onTap: () => openSponsorBlock(context, controller),
                  ),
              subtitle: tr('SponsorBlock skip sponsor ads')),
          SettingEntry(
              tr('Show dislikes'),
              (context) => SwitchItem(
                    title: tr('Show dislikes'),
                    subtitle: tr(
                        "Return YouTube Dislike's estimated dislikes, shown on the watch page; when on, the id of the video you watch is sent to its server"),
                    leading: _icon(AppIcons.thumbsDown),
                    value: settings.returnDislike,
                    onChanged: (v) => save(settings.copyWith(returnDislike: v)),
                  ),
              subtitle: tr('Return YouTube Dislike dislikes')),
          SettingEntry(
              tr('DeArrow titles'),
              (context) => SwitchItem(
                    title: tr('DeArrow titles'),
                    subtitle: tr(
                        "Replace clickbait titles with ones DeArrow's users submitted. Like SponsorBlock, only the first digits of a hash of the video id are sent, so the server cannot tell what you watch"),
                    leading: _icon(AppIcons.textT),
                    value: settings.deArrowTitles,
                    onChanged: (v) => save(settings.copyWith(deArrowTitles: v)),
                  ),
              subtitle: tr('DeArrow clickbait titles thumbnails')),
          SettingEntry(
              tr('DeArrow thumbnails'),
              (context) => SwitchItem(
                    title: tr('DeArrow thumbnails'),
                    subtitle: tr(
                        "Replace exaggerated thumbnails with a frame DeArrow's users picked. Its server renders the frame, so when on, the ids of videos with a replacement are sent to it"),
                    leading: _icon(AppIcons.image),
                    value: settings.deArrowThumbnails,
                    onChanged: (v) => save(settings.copyWith(deArrowThumbnails: v)),
                  ),
              subtitle: tr('DeArrow cover thumbnail')),
        ]),
      ];
}
