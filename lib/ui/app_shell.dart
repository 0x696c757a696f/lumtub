import 'dart:async';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../appearance_settings.dart';
import '../community_posts.dart';
import '../device.dart';
import '../downloads/download_models.dart';
import '../l10n/l10n.dart';
import '../models.dart';
import '../native_core.dart';
import '../shortcut_bindings.dart';
import '../skins/skin.dart';
import '../skins/skin_library.dart';
import '../system_env.dart' show moveAppToBack;
import '../timestamp_link.dart';
import '../window_frame.dart';
import 'animated_visibility.dart';
import 'app_icons.dart';
import 'cast_ui.dart';
import 'common.dart';
import 'edge_swipe_back.dart';
import 'fill_icon.dart';
import 'frame_stats.dart';
import 'glass_look.dart';
import 'haptics.dart';
import 'key_scroll.dart';
import 'learning/learning_page.dart' show LearningHome;
import 'lights_off.dart';
import 'mini_player.dart';
import 'motion.dart';
import 'notifications_panel.dart';
import 'page_switcher.dart';
import 'pages/account_settings.dart';
import 'pages/channel_page.dart';
import 'pages/downloads_page.dart';
import 'pages/explore_page.dart';
import 'pages/library_pages.dart';
import 'pages/settings_page.dart';
import 'pages/settings_sections.dart';
import 'pages/settings_subpages.dart' show openLogs;
import 'pages/support_page.dart';
import 'pages/video_pages.dart';
import 'pages/watch_page.dart';
import 'pages/youtube_playlist_page.dart';
import 'pip_view.dart';
import 'player_shortcuts.dart';
import 'pull_to_refresh.dart';
import 'screenshot_action.dart';
import 'select_builder.dart';
import 'selection_glide.dart';
import 'skin_chrome.dart';
import 'skin_paint.dart';
import 'theater_mode.dart';
import 'theme.dart';
import 'tv/tv_layout.dart';
import 'tv/tv_nav.dart';
import 'tv/tv_search.dart';
import 'update_notice.dart';
import 'video_card.dart';
import 'window_chrome.dart';

const appName = 'Lumtub';

/// Top bar, navigation rail (bottom bar on narrow windows), page area and
/// status line.
class AppShell extends StatefulWidget {
  const AppShell({super.key, required this.controller});
  final AppController controller;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  final _searchText = TextEditingController();
  final _searchFocus = FocusNode(debugLabel: 'search');
  StreamSubscription<String>? _notices;
  StreamSubscription<void>? _waylandTop;
  StreamSubscription<void>? _softwareQuality;
  StreamSubscription<void>? _battery;
  StreamSubscription<(CommunityPost, ChannelRef)>? _linkedPosts;
  StreamSubscription<DownloadTask>? _finished;
  Timer? _supportCheck;

  AppController get _controller => widget.controller;
  late final _layoutChanges = Listenable.merge([_controller, theaterMode]);
  late final _frames = FrameStats.start(
      () => _controller.onWatchPage
          ? (_controller.mini ? 'mini player' : 'watch')
          : _controller.mode.name,
      causes: () => _controller.rebuildCauses);

  List<(PageMode, IconData, IconData, String)> get _destinations => [
        (PageMode.home, AppIcons.house, AppIcons.houseFill, tr('Home')),
        (PageMode.explore, AppIcons.compass, AppIcons.compassFill, tr('Explore')),
        (PageMode.subscriptions, AppIcons.stack, AppIcons.stackFill, tr('Subscriptions')),
        (
          PageMode.history,
          AppIcons.clockCounterClockwise,
          AppIcons.clockCounterClockwiseFill,
          tr('History')
        ),
        (PageMode.playlists, AppIcons.filmReel, AppIcons.filmReelFill, tr('Playlist')),
        (
          PageMode.downloads,
          AppIcons.arrowCircleDown,
          AppIcons.arrowCircleDownFill,
          tr('Downloads')
        ),
        if (_controller.learningOn)
          (
            PageMode.learning,
            AppIcons.graduationCap,
            const IconData(0xe62c, fontFamily: 'Phosphor Fill'),
            tr('Learning')
          ),
      ];

  /// The bottom bar has room for four: History, Playlists and Downloads share
  /// one Library tab, with a switch at the top of each of those pages.
  static const _library = {PageMode.history, PageMode.playlists, PageMode.downloads};
  List<(PageMode, IconData, IconData, String)> get _bottomDestinations => [
        ..._destinations.where((d) => !_library.contains(d.$1)),
        (PageMode.history, AppIcons.bookOpen, AppIcons.bookOpenFill, tr('Library')),
      ];
  PageMode _lastLibrary = PageMode.history;

  @override
  void initState() {
    super.initState();
    _frames;
    KeyScroll.watch();
    HardwareKeyboard.instance.addHandler(_unfocusedKey);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) WindowChrome.menus.value = _menus;
    });
    _notices = _controller.notices.listen((message) {
      if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
    });
    _linkedPosts = _controller.linkedPosts.listen((found) {
      if (mounted) unawaited(showLinkedPost(context, _controller, found.$1, found.$2));
    });
    _softwareQuality = _controller.softwareQualityNotes.listen((_) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(tr(
            "Automatic quality stays at 1080p: this device can't decode VP9 or AV1 in hardware, and YouTube has nothing else above 1080p. You can still pick a higher quality or Quality first; it is then decoded in software, which uses more battery and gets warmer.")),
        duration: const Duration(seconds: 15),
        showCloseIcon: true,
      ));
    });
    _battery = _controller.batteryNotes.listen((_) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(tr(
            'Some phones close apps playing in the background to save battery. Let Lumtub run without battery limits so playback is not cut off.')),
        duration: const Duration(seconds: 15),
        showCloseIcon: true,
        persist: false,
        action: SnackBarAction(
            label: tr('Allow'), onPressed: () => unawaited(_controller.askBatteryUnrestricted())),
      ));
    });
    _waylandTop = _controller.waylandTopNotes.listen((_) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(tr(
            "This Wayland desktop doesn't let apps keep a window on top. X11 compatibility mode allows it and needs a restart of Lumtub.")),
        duration: const Duration(seconds: 12),
        showCloseIcon: true,
        // With an action Flutter keeps a snack bar until it is closed.
        persist: false,
        action: SnackBarAction(
            label: tr('Switch and restart'), onPressed: () => unawaited(_controller.switchToX11())),
      ));
    });
    if (NativeCore.instance == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(
              content: Text(NativeCore.missingMessage),
              duration: const Duration(minutes: 1),
              showCloseIcon: true));
        }
      });
    }
    _supportCheck = Timer.periodic(const Duration(minutes: 3), (_) => _askForSupport());
    _finished = _controller.finishedDownloads.listen((task) {
      final path = task.filePath;
      if (!mounted || path == null) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(tr('Downloaded: {0}', [task.item.title]),
            maxLines: 2, overflow: TextOverflow.ellipsis),
        duration: const Duration(seconds: 8),
        // With an action Flutter keeps a snack bar until it is closed.
        persist: false,
        action: Platform.isAndroid || Platform.isIOS
            ? null
            : SnackBarAction(
                label: tr('Show in folder'),
                onPressed: () => unawaited(openInExplorer(path, select: true))),
      ));
    });
  }

  @override
  void dispose() {
    if (WindowChrome.menus.value == _menus) WindowChrome.menus.value = null;
    unawaited(_notices?.cancel());
    unawaited(_waylandTop?.cancel());
    unawaited(_softwareQuality?.cancel());
    unawaited(_battery?.cancel());
    unawaited(_linkedPosts?.cancel());
    unawaited(_finished?.cancel());
    _supportCheck?.cancel();
    _searchText.dispose();
    _searchFocus.dispose();
    _tvNavFocus.dispose();
    _tvPageFocus.dispose();
    HardwareKeyboard.instance.removeHandler(_unfocusedKey);
    super.dispose();
  }

  /// With no control focused, as when the app has just started or after a
  /// click on a page button, which takes no focus, the focus rests on the
  /// page's route, above the window's keys, which then went unheard until
  /// an arrow key brought a control into focus. They are taken here then.
  bool _unfocusedKey(KeyEvent event) {
    if (event is KeyUpEvent || !mounted) return false;
    final focus = FocusManager.instance.primaryFocus;
    final route = ModalRoute.of(context);
    if (focus is! FocusScopeNode || route == null || !route.isCurrent) return false;
    final page = FocusScope.of(context);
    if (!identical(focus, page) && !page.ancestors.contains(focus)) return false;
    for (final MapEntry(:key, :value) in _windowKeys().entries) {
      if (key.accepts(event, HardwareKeyboard.instance)) {
        value();
        return true;
      }
    }
    return false;
  }

  /// Asks for a star on GitHub or about supporting Lumtub when it is due, and only while nothing
  /// plays and no dialog or other page is open.
  void _askForSupport() {
    final reminder = _controller.supportReminder;
    if (reminder == null ||
        !mounted ||
        WidgetsBinding.instance.lifecycleState != AppLifecycleState.resumed) {
      return;
    }
    final now = DateTime.now();
    reminder.used(now);
    if (_controller.playing != null || ModalRoute.of(context)?.isCurrent == false) return;
    if (reminder.starDue(now)) return unawaited(askForStar(context, reminder));
    if (reminder.due(now)) unawaited(askForSupport(context, reminder));
  }

  void _focusSearch() {
    if (_tvRail) return _tvSearch();
    _searchFocus.requestFocus();
    _searchText.selection = TextSelection(baseOffset: 0, extentOffset: _searchText.text.length);
  }

  void _submitSearch(String value) {
    if (value.trim().isEmpty) return;
    _searchFocus.unfocus();
    unawaited(_controller.search(value));
  }

  /// A TV has no bar across the top, as TV video apps have none: search,
  /// settings and the account are the side menu's first and last items, so
  /// the page gets the whole height. The menu is [TvNav] under every skin:
  /// a skin's rail is drawn for a pointer, not for a remote. Set while the
  /// rail is shown.
  bool _tvRail = false;

  /// The TV's search page, opened from the side menu.
  void _tvSearch() {
    _searchText.selection = TextSelection(baseOffset: 0, extentOffset: _searchText.text.length);
    unawaited(showTvSearch(context, _controller, _searchText, onSubmit: _submitSearch));
  }

  void _select(int index) {
    final target = _destinations[index].$1;
    // Pressed again on its own page: to the top, and from the top, new
    // videos.
    final c = _controller;
    if (target == c.mode &&
        !c.onWatchPage &&
        (target != PageMode.explore || c.query == null) &&
        PullToRefresh.topOrRefresh(refresh: c.canRefreshPage)) {
      return;
    }
    if (target == PageMode.explore) {
      _controller.openExplore();
    } else {
      _controller.navigate(target);
    }
  }

  SettingsCategory? _takeOpenOn() {
    final category = _openOn;
    _openOn = null;
    return category;
  }

  /// The menus of a skin's menu bar: what the window's buttons and
  /// shortcuts already do, gathered under File, View, Play, Tools and Help.
  /// Play is there only while a video is open. The entries are plain
  /// objects built with the bar, which is rebuilt only when the page, the
  /// video or a setting changes, never with the playing position.
  List<SkinMenu> _menus({required bool appMenu}) {
    final c = _controller;
    final primary = Platform.isMacOS
        ? (LogicalKeyboardKey key, {bool shift = false}) =>
            SingleActivator(key, meta: true, shift: shift)
        : (LogicalKeyboardKey key, {bool shift = false}) =>
            SingleActivator(key, control: true, shift: shift);
    final appearance = c.appearance;
    void save(AppearanceSettings next) => unawaited(c.saveAppearance(next));
    final settings = SkinMenuEntry(tr('S&ettings'), () => openSettings(context, c),
        shortcut: primary(LogicalKeyboardKey.comma));
    final exit = SkinMenuEntry(tr('E&xit'), () => unawaited(WindowFrame.close()),
        shortcut: appMenu ? primary(LogicalKeyboardKey.keyQ) : null);
    final about = SkinMenuEntry(
        tr('&About Lumtub'), () => openSettings(context, c, category: SettingsCategory.about));
    final playing = c.playing;
    return [
      if (appMenu)
        SkinMenu(appName,
            [about, const SkinMenuEntry.divider(), settings, const SkinMenuEntry.divider(), exit],
            bold: true),
      SkinMenu(tr('&File'), [
        SkinMenuEntry(tr('&Search or open a link…'), _focusSearch,
            shortcut: _keyOf(PlayerAction.search)),
        const SkinMenuEntry.divider(),
        SkinMenuEntry(tr('&Downloads'), () => c.navigate(PageMode.downloads)),
        SkinMenuEntry(tr('History'), () => c.navigate(PageMode.history)),
        SkinMenuEntry(tr('Playlist'), () => c.navigate(PageMode.playlists)),
        const SkinMenuEntry.divider(),
        SkinMenuEntry(tr('&Incognito mode'), () => c.setIncognito(!c.incognito),
            shortcut: _keyOf(PlayerAction.incognito), checked: c.incognito),
        if (!appMenu) ...[
          const SkinMenuEntry.divider(),
          settings,
          const SkinMenuEntry.divider(),
          exit,
        ],
      ]),
      SkinMenu(tr('&View'), [
        for (final (i, d) in _destinations.indexed)
          SkinMenuEntry(d.$4, () => _select(i), checked: _selectedIndex == i && !c.onWatchPage),
        const SkinMenuEntry.divider(),
        SkinMenuEntry(tr('&Back'), _back, shortcut: _keyOf(PlayerAction.back)),
        const SkinMenuEntry.divider(),
        SkinMenuEntry(
            tr('&Compact mode'), () => save(appearance.copyWith(compact: !appearance.compact)),
            checked: appearance.compact),
        SkinMenuEntry(tr('&Status bar'),
            () => save(appearance.copyWith(showStatusBar: !appearance.showStatusBar)),
            checked: appearance.showStatusBar),
      ]),
      if (playing != null) SkinMenu(tr('&Play'), _playMenu(playing)),
      SkinMenu(tr('Tools'), [
        SkinMenuEntry(tr('Check for component updates'),
            c.checking ? null : () => unawaited(c.checkUpdates())),
        SkinMenuEntry(
            tr('Clear cache'), () => openSettings(context, c, category: SettingsCategory.storage)),
        SkinMenuEntry(tr('Error log'), () => unawaited(openLogs(context, c))),
        const SkinMenuEntry.divider(),
        SkinMenuEntry(tr('&Skins folder'), () {
          final folder = SkinLibrary.instance.folder;
          if (folder != null) unawaited(openInExplorer(folder.path));
        }),
      ]),
      SkinMenu(tr('&Help'), [
        SkinMenuEntry(
            tr('Keyboard shortcuts'), () => unawaited(showShortcutHelp(context, c.preferences)),
            shortcut: _keyOf(PlayerAction.help)),
        SkinMenuEntry(
            tr('How to &make a skin'),
            () => unawaited(openExternal(
                'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md'))),
        SkinMenuEntry(
            tr('Report a bug or suggest an idea'),
            () => unawaited(
                openExternal('https://github.com/0x696c757a696f/lumtub/issues/new/choose'))),
        if (!appMenu) ...[
          const SkinMenuEntry.divider(),
          about,
        ],
      ]),
    ];
  }

  /// What the player and the watch page offer for the video that is open.
  List<SkinMenuEntry> _playMenu(VideoItem item) {
    final c = _controller;
    final player = c.player;
    final library = c.library;
    final danmaku = c.preferences.danmaku;
    return [
      SkinMenuEntry(
          tr('&Play or pause'), player == null ? null : () => unawaited(player.playOrPause())),
      SkinMenuEntry(tr('P&revious video'), () => unawaited(c.playPrevious())),
      SkinMenuEntry(tr('&Next video'), () => unawaited(c.playNext())),
      const SkinMenuEntry.divider(),
      SkinMenuEntry(tr('&Mute'), player == null ? null : () => unawaited(c.toggleMute())),
      SkinMenuEntry(tr('&Audio only'), () => unawaited(c.toggleAudioOnly())),
      SkinMenuEntry(tr('Picture in p&icture'), () => c.setPip(true)),
      if (c.hasDanmaku)
        SkinMenuEntry(tr('Bullet chat'),
            () => unawaited(c.setDanmaku(danmaku.copyWith(enabled: !danmaku.enabled))),
            checked: danmaku.enabled),
      SkinMenuEntry(
          tr('Screenshot'), player == null ? null : () => unawaited(captureScreenshot(context, c))),
      const SkinMenuEntry.divider(),
      SkinMenuEntry(
          tr('Copy link'), () => unawaited(copyText(context, item.url, tr('Link copied')))),
      if (!item.isLive)
        SkinMenuEntry(tr('Copy link at current time'), () {
          final link = timestampLink(item.id, c.player?.state.position ?? Duration.zero);
          unawaited(copyText(context, link ?? item.url, tr('Link copied')));
        }),
      if (library != null)
        SkinMenuEntry(tr('Watch later'), () => library.toggleWatchLater(item),
            checked: library.isWatchLater(item.id)),
      if (c.downloads != null && (!item.isLive || c.downloads!.canRecord))
        SkinMenuEntry(item.isLive ? tr('Record the live stream') : tr('Downloads'),
            () => unawaited(showDownloadChoice(context, c, item))),
      SkinMenuEntry(tr('Cast'), () => unawaited(showCastDialog(context, c))),
      if (c.playingChannel case final channel?)
        SkinMenuEntry(tr('View channel'), () => c.openChannel(channel)),
    ];
  }

  /// The keys of the pages' own actions, as set in the shortcut settings.
  /// Keys without Ctrl, Alt or ⌘ do nothing while typing.
  Map<ShortcutActivator, VoidCallback> _pageShortcuts() {
    bool space() => HardwareKeyboard.instance.logicalKeysPressed.contains(LogicalKeyboardKey.space);
    void scroll(bool Function() move) {
      // Space on a focused button or card presses it, as before.
      final context = primaryFocus?.context;
      if (space() && context != null && Actions.maybeFind<ActivateIntent>(context) != null) {
        Actions.maybeInvoke(context, const ActivateIntent());
        return;
      }
      move();
    }

    // Space on the watch page belongs to the player: it turns only a list
    // the mouse or the focus is in, never the page's own.
    bool main() => !(_controller.onWatchPage && space());
    VoidCallback? run(PlayerAction action) => switch (action) {
          PlayerAction.search => _focusSearch,
          PlayerAction.incognito => () => _controller.setIncognito(!_controller.incognito),
          PlayerAction.back => _back,
          PlayerAction.top => () => scroll(() => KeyScroll.toEnd(false)),
          PlayerAction.bottom => () => scroll(() => KeyScroll.toEnd(true)),
          PlayerAction.pageDown => () => scroll(() => KeyScroll.byPage(1, main: main())),
          PlayerAction.pageUp => () => scroll(() => KeyScroll.byPage(-1, main: main())),
          PlayerAction.help => () => unawaited(showShortcutHelp(context, _controller.preferences)),
          _ => null,
        };
    return {
      for (final MapEntry(:key, :value)
          in shortcutKeys(_controller.preferences.shortcutKeys).entries)
        if (key.page)
          if (run(key) case final callback?)
            for (final combo in value)
              (combo.control || combo.alt || combo.meta
                  ? combo.activator
                  : NotWhileTyping(combo.activator)): callback,
    };
  }

  /// The first key of [action], for a menu to show.
  SingleActivator? _keyOf(PlayerAction action) =>
      shortcutKeys(_controller.preferences.shortcutKeys)[action]!.firstOrNull?.activator;

  /// F5 or Ctrl+R: the page shown loaded again.
  void _refreshPage() {
    if (!_controller.canRefreshPage) return;
    if (!PullToRefresh.refresh()) unawaited(_controller.refreshPage());
  }

  /// Goes back to the previous page or video.
  void _back() {
    if (_controller.canGoBack) _controller.goBack();
  }

  /// The TV menu's focus, and the page's beside it.
  final _tvNavFocus = FocusNode(debugLabel: 'tv menu', skipTraversal: true);
  final _tvPageFocus =
      FocusNode(debugLabel: 'tv page', skipTraversal: true, canRequestFocus: false);

  /// Back on a TV page with nowhere to go back to: to the menu first, as
  /// TV apps do, and only from the menu out of the app.
  bool _tvBackToMenu() {
    if (!_tvRail || _controller.onWatchPage || _tvNavFocus.hasFocus) return false;
    _tvNavFocus.requestFocus();
    return true;
  }

  /// A page picked in the TV menu takes the remote once it is shown.
  void _tvOpen(VoidCallback open) {
    open();
    Future<void>.delayed(Motion.of(Ease.move) + const Duration(milliseconds: 50), () {
      if (!mounted || !_tvNavFocus.hasFocus) return;
      _tvPageFocus.traversalDescendants
          .where((node) => node.context?.mounted ?? false)
          .firstOrNull
          ?.requestFocus();
    });
  }

  Widget _tvNav(BuildContext context) {
    final c = _controller;
    final settings = c.mode == PageMode.settings && !c.onWatchPage;
    return TvNav(
      focusNode: _tvNavFocus,
      top: [
        TvNavEntry(
            icon: AppIcons.magnifyingGlass,
            selectedIcon: AppIcons.magnifyingGlass,
            label: tr('Search'),
            onSelect: _tvSearch),
        if (c.bell case final bell? when bell.available)
          TvNavEntry(
            icon: AppIcons.bell,
            selectedIcon: AppIcons.bell,
            label: tr('Notifications'),
            badge: (icon) => BellBadge(bell: bell, icon: icon),
            onSelect: () => unawaited(showNotifications(context, c)),
          ),
      ],
      pages: [
        for (final (i, d) in _destinations.indexed)
          TvNavEntry(
            icon: d.$2,
            selectedIcon: d.$3,
            label: d.$4,
            selected: i == _selectedIndex && !settings,
            onSelect: () => _tvOpen(() => _select(i)),
          ),
      ],
      bottom: [
        TvNavEntry(
          icon: AppIcons.gear,
          selectedIcon: AppIcons.gearFill,
          label: tr('Settings'),
          selected: settings,
          badge: (icon) => UpdateDot(controller: c, child: icon),
          onSelect: () => _tvOpen(() => openSettings(context, c)),
        ),
      ],
    );
  }

  /// A two-finger swipe on a touchpad towards the reading direction's end
  /// goes back, as in browsers; not on the watch page, where the player
  /// takes sideways swipes, nor once a sideways list moved with it.
  Offset? _swipe;
  bool _swipeScrolled = false;

  void _swipeStart(PointerPanZoomStartEvent event) {
    _swipe = _controller.onWatchPage ? null : Offset.zero;
    _swipeScrolled = false;
  }

  void _swipeUpdate(PointerPanZoomUpdateEvent event) {
    if (_swipe != null) _swipe = event.pan;
  }

  void _swipeEnd(PointerPanZoomEndEvent event) {
    final swipe = _swipe;
    _swipe = null;
    if (swipe == null || _swipeScrolled || !mounted) return;
    final towards = Directionality.of(context) == TextDirection.rtl ? -swipe.dx : swipe.dx;
    if (towards > 160 && swipe.dy.abs() * 2 < towards) _back();
  }

  bool _onScroll(ScrollUpdateNotification notification) {
    if (_swipe != null &&
        notification.metrics.axis == Axis.horizontal &&
        (notification.scrollDelta ?? 0) != 0) {
      _swipeScrolled = true;
    }
    return false;
  }

  int get _bottomIndex {
    if (_library.contains(_controller.mode)) return _bottomDestinations.length - 1;
    final index = _bottomDestinations.indexWhere((d) => d.$1 == _controller.mode);
    return index < 0 ? 0 : index;
  }

  void _selectBottom(int index) {
    if (index != _bottomIndex) Haptics.select();
    if (index == _bottomDestinations.length - 1) {
      _controller.navigate(_library.contains(_controller.mode) ? _controller.mode : _lastLibrary);
    } else {
      _select(_destinations.indexWhere((d) => d.$1 == _bottomDestinations[index].$1));
    }
  }

  /// History, Playlists and Downloads under the bottom bar's Library tab.
  Widget _libraryTabs(Widget page) => Column(children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 0),
          child: SegmentedButton<PageMode>(
            showSelectedIcon: false,
            segments: [
              for (final d in _destinations.where((d) => _library.contains(d.$1)))
                ButtonSegment(value: d.$1, label: Text(d.$4, overflow: TextOverflow.ellipsis)),
            ],
            selected: {_controller.mode},
            onSelectionChanged: (picked) {
              Haptics.select();
              _lastLibrary = picked.first;
              _controller.navigate(picked.first);
            },
          ),
        ),
        Expanded(child: page),
      ]);

  int? get _selectedIndex {
    final index = _destinations.indexWhere((d) => d.$1 == _controller.mode);
    return index < 0 ? null : index;
  }

  bool _tvFocused = false;

  /// The keys the window takes wherever the focus is in it.
  Map<ShortcutActivator, VoidCallback> _windowKeys() => {
        ..._pageShortcuts(),
        const SingleActivator(LogicalKeyboardKey.f5): _refreshPage,
        // Keys that are not set in the shortcut settings: the back key
        // some keyboards have, and a TV remote's channel keys, which turn
        // the page as TV apps take them.
        const SingleActivator(LogicalKeyboardKey.browserBack): _back,
        const SingleActivator(LogicalKeyboardKey.channelDown): () => KeyScroll.byPage(1),
        const SingleActivator(LogicalKeyboardKey.channelUp): () => KeyScroll.byPage(-1),
        SingleActivator(LogicalKeyboardKey.keyR,
            control: !Platform.isMacOS, meta: Platform.isMacOS): _refreshPage,
        // Esc goes back too, except on the watch page, where it leaves
        // full screen and closes panels.
        const SingleActivator(LogicalKeyboardKey.escape): () {
          final typing = NotWhileTyping.typing;
          if (!typing && !_controller.onWatchPage) _back();
        },
      };

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
        bindings: _windowKeys(),
        child: Listener(
          // The mouse "back" button goes back, like Alt+←.
          onPointerDown: (event) {
            if (event.buttons == kBackMouseButton) _back();
          },
          onPointerPanZoomStart: _swipeStart,
          onPointerPanZoomUpdate: _swipeUpdate,
          onPointerPanZoomEnd: _swipeEnd,
          // The window is built again only when its layout changes; each
          // part of it listens for what it shows itself.
          child: EdgeSwipeBack(
              enabled: Platform.isIOS,
              canGoBack: () => _controller.canGoBack,
              onBack: _back,
              // A video (the watch page's or the mini player's) is a native
              // view on iOS: while one shows, the page stays put.
              follows: () => _controller.playing == null,
              child: NotificationListener<ScrollUpdateNotification>(
                  onNotification: _onScroll,
                  child: SelectBuilder(
                    listenable: _layoutChanges,
                    select: () => _layoutOf(_controller),
                    builder: (context, _, __) => LayoutBuilder(builder: (context, constraints) {
                      _frames.rebuilt();
                      if (_controller.ready && !_tvFocused) {
                        _tvFocused = true;
                        Device.focusFirstOnTv();
                      }
                      // Picture in picture shows the video alone.
                      if (_controller.pip &&
                          _controller.playing != null &&
                          _controller.videoController != null) {
                        return ListenableBuilder(
                            listenable: _controller,
                            builder: (context, _) => PipView(controller: _controller));
                      }
                      final wide = constraints.maxWidth >= 720;
                      final skin = context.skin;
                      final rail = switch (_controller.appearance.navigation) {
                        NavigationStyle.auto => wide,
                        NavigationStyle.rail => true,
                        NavigationStyle.bottom => false,
                      };
                      final tabs = rail ? null : skin?.tabs;
                      // The same pages as the plain bottom bar, the library ones
                      // gathered under Library, so the labels fit a phone's width.
                      Widget tabBar(SkinTabs tabs) => _region(
                            () => (_bottomIndex, currentLanguage),
                            (context) => SkinTabBar(
                              tabs: tabs,
                              destinations: [
                                for (final d in _bottomDestinations) (d.$2, d.$3, d.$4)
                              ],
                              selected: _bottomIndex,
                              onSelected: _selectBottom,
                            ),
                          );
                      final watchingOnPhone = _controller.onWatchPage && watchesLikePhone(context);
                      // 剧场模式 gives the video the side rail's room too, as YouTube
                      // hides its guide while watching. The top bar steps aside as
                      // well and slides back in at the window's top edge, or for
                      // the search keys; a touch screen keeps it.
                      final theater =
                          theaterMode.value && _controller.onWatchPage && !_controller.mini;
                      final railAside = theater ||
                          (_controller.onWatchPage &&
                              !_controller.mini &&
                              _controller.appearance.watchHidesRail);
                      final peekTopBar = theater && !touchFirst;
                      // Tab walks the top bar, the rail and the page each to its
                      // end before the next, not across them by position.
                      Widget topBar() => FocusTraversalGroup(
                              child: _region(
                            () => _TopBar.shownOf(_controller),
                            (context) => _TopBar(
                              wide: wide,
                              controller: _controller,
                              searchText: _searchText,
                              searchFocus: _searchFocus,
                              onSubmit: _submitSearch,
                            ),
                          ));
                      final skinRail = skin != null && skin.drawsRail;
                      _tvRail = Device.tv && rail;
                      // The bar to show at the bottom, also while it slides away.
                      final bottomTabs = skin?.tabs;
                      final scaffold = Scaffold(
                        // Under a skin the page is its picture, veiled on its own
                        // (_veiled); without one, the theme's page colour.
                        backgroundColor: skin == null ? null : Colors.transparent,
                        // Below Android's status bar and camera cutout; the
                        // navigation bar keeps clear of the gesture bar itself.
                        body: SafeArea(
                            bottom: rail,
                            left: rail,
                            right: rail,
                            top: !WindowFrame.supported,
                            child: Column(children: [
                              // A phone's watch page starts with the player, as phone
                              // apps do; back is the player's arrow or the system's.
                              if (!watchingOnPhone && !_tvRail)
                                AnimatedVisibility.topBar(visible: !peekTopBar, child: topBar()),
                              if (tabs != null && tabs.top) tabBar(tabs),
                              Expanded(
                                  child: Stack(children: [
                                // A phone's mini player is a bar across the bottom: the
                                // page ends above it, so its last rows can still be reached.
                                Padding(
                                  padding: EdgeInsets.only(
                                      bottom: _controller.mini &&
                                              _controller.playing != null &&
                                              isPhone(context)
                                          ? MiniPlayer.barHeight
                                          : 0),
                                  child: Builder(builder: (context) {
                                    final page = FocusTraversalGroup(
                                        child: KeyedSubtree(
                                            key: KeyScroll.area,
                                            child: _region(
                                              () => (_pageKey, _slideIndex),
                                              (context) => PageSwitcher(
                                                // Keyed per page so each page's list keeps its scroll position
                                                // (PageStorage) when the user comes back to it.
                                                pageKey: _pageKey,
                                                index: _slideIndex,
                                                slides: !rail,
                                                child: _LivePage(
                                                  controller: _controller,
                                                  pageKey: _pageKey,
                                                  shownKey: () => _pageKey,
                                                  onBuilt: _frames.pageRebuilt,
                                                  builder: (context) => VideoActions(
                                                      controller: _controller,
                                                      child: _veiled(
                                                          skin,
                                                          !rail &&
                                                                  !_controller.onWatchPage &&
                                                                  _library
                                                                      .contains(_controller.mode)
                                                              ? _libraryTabs(
                                                                  _refreshable(_content()))
                                                              : _refreshable(_content()))),
                                                ),
                                              ),
                                            )));
                                    // A TV's menu lies over the page's start and opens
                                    // over it; elsewhere the rail sits beside the page.
                                    // The watch page keeps the same tree, so the page
                                    // under it is not built anew when it closes.
                                    if (_tvRail) {
                                      final watching = _controller.onWatchPage;
                                      return Stack(children: [
                                        Padding(
                                            padding: EdgeInsetsDirectional.only(
                                                start: watching ? 0 : TvLayout.navClosed),
                                            child: Focus(focusNode: _tvPageFocus, child: page)),
                                        if (!watching)
                                          _region(
                                              () => (
                                                    _selectedIndex,
                                                    _controller.mode == PageMode.settings &&
                                                        !_controller.onWatchPage,
                                                    currentLanguage,
                                                    _controller.learningOn
                                                  ),
                                              _tvNav),
                                      ]);
                                    }
                                    return Row(children: [
                                      AnimatedVisibility.rail(
                                        visible: rail && !watchingOnPhone && !railAside,
                                        child: FocusTraversalGroup(
                                            child: _region(
                                          () => (
                                            _selectedIndex,
                                            _controller.mode == PageMode.settings &&
                                                !_controller.onWatchPage,
                                            currentLanguage,
                                            _controller.appearance.railIconsOnly
                                          ),
                                          (context) => skinRail
                                              ? SkinRail(
                                                  skin: skin,
                                                  iconsOnly: _controller.appearance.railIconsOnly,
                                                  destinations: [
                                                    for (final d in _destinations)
                                                      (d.$2, d.$3, d.$4)
                                                  ],
                                                  selected: _selectedIndex,
                                                  onSelected: _select,
                                                )
                                              : _navigationRail(context),
                                        )),
                                      ),
                                      Expanded(child: page),
                                    ]);
                                  }),
                                ),
                                // The video keeps playing over the pages; the watch page
                                // is not mounted meanwhile, so the card has the only Video.
                                if (_controller.mini && _controller.playing != null)
                                  Positioned.fill(
                                      child: ListenableBuilder(
                                          listenable: _controller,
                                          builder: (context, _) =>
                                              MiniPlayer(controller: _controller))),
                                if (peekTopBar && !_tvRail)
                                  Positioned(
                                      left: 0,
                                      top: 0,
                                      right: 0,
                                      child: _PeekingBar(focus: _searchFocus, child: topBar())),
                              ])),
                              // No status line on phones, tablets and TVs: the room goes to the page.
                              if (_controller.appearance.showStatusBar && !touchFirst)
                                _region(
                                  () => _StatusBar.shownOf(_controller),
                                  (context) => _StatusBar(controller: _controller),
                                ),
                            ])),
                        bottomNavigationBar: AnimatedVisibility.bottomBar(
                          visible: !rail && !watchingOnPhone && !(tabs != null && tabs.top),
                          child: bottomTabs != null && !bottomTabs.top
                              ? tabBar(bottomTabs)
                              : _region(
                                  () => (_bottomIndex, currentLanguage),
                                  (context) => GlidingNavigation(
                                      selectedIndex: _bottomIndex,
                                      background: NavigationBarTheme.of(context).backgroundColor ??
                                          context.colors.surface,
                                      child: NavigationBar(
                                        backgroundColor: Colors.transparent,
                                        height: 64,
                                        // Every tab keeps its name, unless a language's
                                        // names are too long for a phone's width.
                                        labelBehavior: _bottomLabelsFit(context)
                                            ? NavigationDestinationLabelBehavior.alwaysShow
                                            : NavigationDestinationLabelBehavior.onlyShowSelected,
                                        selectedIndex: _bottomIndex,
                                        onDestinationSelected: _selectBottom,
                                        destinations: [
                                          for (final (i, d) in _bottomDestinations.indexed)
                                            NavigationDestination(
                                                icon: FillIcon(d.$2, d.$3,
                                                    selected: i == _bottomIndex),
                                                selectedIcon: FillIcon(d.$2, d.$3,
                                                    selected: i == _bottomIndex),
                                                label: d.$4),
                                        ],
                                      )),
                                ),
                        ),
                      );
                      // 关灯 darkens the whole window but the player, under dialogs
                      // and menus, which are routes above the shell.
                      final watching = _controller.onWatchPage &&
                          !_controller.mini &&
                          _controller.videoController != null;
                      return ValueListenableBuilder(
                        valueListenable: lightsOff,
                        builder: (context, off, child) => Stack(fit: StackFit.expand, children: [
                          child!,
                          // Kept while watching, so turning the lights on fades too.
                          if (watching)
                            Positioned.fill(
                                child: LightsOffLayer(
                                    visible: off, dim: _controller.preferences.lightsOffDim / 100)),
                        ]),
                        // Android's back button and gesture go back through the
                        // pages first; on the first page they send the app to the
                        // background, as Home does, so playing goes on.
                        child: WindowFrame.supported
                            ? scaffold
                            : SelectBuilder(
                                listenable: _controller,
                                select: () => _controller.canGoBack,
                                child: scaffold,
                                builder: (context, canGoBack, scaffold) => PopScope(
                                  canPop: !canGoBack && !Platform.isAndroid,
                                  onPopInvokedWithResult: (didPop, _) {
                                    if (didPop) return;
                                    if (canGoBack) {
                                      _back();
                                    } else if (_tvBackToMenu()) {
                                      return;
                                    } else {
                                      unawaited(moveAppToBack().then((moved) {
                                        if (!moved) unawaited(SystemNavigator.pop());
                                      }));
                                    }
                                  },
                                  child: scaffold!,
                                ),
                              ),
                      );
                    }),
                  ))),
        ),
      );

  /// Whether every bottom tab's name fits its share of the width on one line.
  bool _bottomLabelsFit(BuildContext context) {
    final tabs = _bottomDestinations;
    final room = MediaQuery.sizeOf(context).width / tabs.length - 8;
    final theme = Theme.of(context);
    final style = theme.navigationBarTheme.labelTextStyle?.resolve({WidgetState.selected}) ??
        theme.textTheme.labelMedium;
    final scaler = MediaQuery.textScalerOf(context);
    final direction = Directionality.of(context);
    for (final tab in tabs) {
      final painter = TextPainter(
          text: TextSpan(text: tab.$4, style: style),
          textDirection: direction,
          textScaler: scaler,
          maxLines: 1)
        ..layout();
      final width = painter.width;
      painter.dispose();
      if (width > room) return false;
    }
    return true;
  }

  /// What the window's layout is built from; the parts inside it listen
  /// for the rest themselves.
  static Object _layoutOf(AppController c) => (
        c.ready,
        c.pip,
        c.playing != null,
        c.videoController != null,
        c.onWatchPage,
        c.mini,
        c.appearance.navigation,
        c.appearance.showStatusBar,
        c.preferences.lightsOffDim,
        theaterMode.value,
        c.appearance.watchHidesRail,
      );

  /// A part of the window built again only when [select] reads something
  /// new from the controller.
  Widget _region(Object? Function() select, WidgetBuilder builder) => SelectBuilder(
      listenable: _controller, select: select, builder: (context, _, __) => builder(context));

  Widget _navigationRail(BuildContext context) {
    // Icons alone: the names show as tooltips and stay for screen readers.
    final iconsOnly = _controller.appearance.railIconsOnly;
    Widget named(String label, Widget icon) =>
        iconsOnly ? Tooltip(message: label, child: icon) : icon;
    return GlidingNavigation(
      selectedIndex: _selectedIndex,
      background: context.tones.chrome,
      child: NavigationRail(
        backgroundColor: Colors.transparent,
        selectedIndex: _selectedIndex,
        labelType: iconsOnly ? NavigationRailLabelType.none : NavigationRailLabelType.all,
        minWidth: iconsOnly ? 56 : 76,
        groupAlignment: -1,
        onDestinationSelected: _select,
        destinations: [
          for (final (i, d) in _destinations.indexed)
            NavigationRailDestination(
              icon: named(
                  d.$4, GlassPlate(child: FillIcon(d.$2, d.$3, selected: i == _selectedIndex))),
              selectedIcon: named(
                  d.$4, GlassPlate(child: FillIcon(d.$2, d.$3, selected: i == _selectedIndex))),
              label: GlassPlate(child: Text(d.$4)),
            ),
        ],
      ),
    );
  }

  /// The shown page's place in the bottom bar, for the way a phone's page
  /// change slides; null for a page that is not one of its tabs.
  int? get _slideIndex {
    final c = _controller;
    if (!c.ready || c.onWatchPage || (c.mode == PageMode.explore && c.query != null)) return null;
    if (!_library.contains(c.mode) && !_bottomDestinations.any((d) => d.$1 == c.mode)) return null;
    return _bottomIndex;
  }

  /// A skin with a busy picture behind lays some of its page colour over
  /// it under the pages, so what is written on them reads.
  Widget _veiled(Skin? skin, Widget page) {
    // Seeing the desktop: the pages solid in the glass's tint, as in a
    // Windows 7 window, or glass themselves.
    if (context.glass case final glass?) {
      return glass.whole ? page : Material(color: glass.tint, child: page);
    }
    // Kept in low resource mode: one flat colour costs nothing.
    if (skin == null || skin.veil == 0) return page;
    // A Material, not a ColoredBox, so list rows still show their ink on it.
    return Material(
        color: skin.colors.page.withValues(alpha: skin.veil * SkinGlass.thinning(skin)),
        child: page);
  }

  String get _pageKey => !_controller.ready
      ? 'setup'
      : _controller.onWatchPage
          ? 'watch'
          : switch (_controller.mode) {
              PageMode.channel => 'channel:${_controller.channel?.id}',
              PageMode.playlist => 'playlist:${_controller.openPlaylistId}',
              PageMode.youtubePlaylist => 'yt-playlist:${_controller.youtubePlaylist?.id}',
              PageMode.explore when _controller.query != null => 'search:${_controller.query}',
              final mode => mode.name,
            };

  /// Every page but the watch page can be pulled down; only those with
  /// videos to load again refresh.
  Widget _refreshable(Widget page) {
    final c = _controller;
    if (!c.ready || c.onWatchPage) return page;
    return PullToRefresh(enabled: c.canRefreshPage, onRefresh: c.refreshPage, child: page);
  }

  Widget _content() {
    final controller = _controller;
    if (!controller.ready) return _SetupView(controller: controller);
    if (controller.onWatchPage && controller.videoController != null) {
      return WatchPage(controller: controller);
    }
    return switch (controller.mode) {
      PageMode.home => UpdateNotice(
          controller: controller,
          child: HomeFeedPage(controller: controller, onFocusSearch: _focusSearch)),
      PageMode.explore => controller.query == null
          ? ExplorePage(controller: controller)
          : SearchResultsPage(controller: controller, onFocusSearch: _focusSearch),
      PageMode.history => HistoryPage(controller: controller),
      PageMode.subscriptions => SubscriptionsPage(controller: controller),
      PageMode.playlists => PlaylistsPage(controller: controller),
      PageMode.downloads => DownloadsPage(controller: controller),
      PageMode.learning => LearningHome(controller: controller),
      PageMode.channel => ChannelPage(controller: controller),
      PageMode.playlist => PlaylistDetailPage(controller: controller),
      PageMode.youtubePlaylist => YoutubePlaylistPage(controller: controller),
      PageMode.settings => SettingsPage(
          controller: controller,
          initial: _takeOpenOn() ??
              (SmokeCheck.requested ? SettingsCategory.style : SettingsCategory.account)),
    };
  }
}

/// Opens 设置. While a video is open it goes over the watch page, so the
/// video keeps playing and 返回 comes back to it.
/// The section 设置 opens on next, once.
SettingsCategory? _openOn;

void openSettings(BuildContext context, AppController controller, {SettingsCategory? category}) {
  if (!controller.onWatchPage) {
    _openOn = category;
    return controller.navigate(PageMode.settings);
  }
  unawaited(Navigator.of(context).push(MaterialPageRoute<void>(
    builder: (context) {
      void back() => Navigator.of(context).maybePop();
      return CallbackShortcuts(
        bindings: {const SingleActivator(LogicalKeyboardKey.arrowLeft, alt: true): back},
        child: Listener(
          onPointerDown: (event) {
            if (event.buttons == kBackMouseButton) back();
          },
          child: Focus(
              autofocus: true,
              child: Scaffold(
                  appBar: SkinAppBar(AppBar(title: Text(tr('Settings')))),
                  body: SettingsPage(
                      controller: controller, initial: category ?? SettingsCategory.account))),
        ),
      );
    },
  )));
}

/// The top bar in 剧场模式: out of sight until the mouse reaches the top
/// edge or the search field takes focus, gone again once the mouse leaves
/// it and the field is left.
class _PeekingBar extends StatefulWidget {
  const _PeekingBar({required this.focus, required this.child});
  final FocusNode focus;
  final Widget child;

  @override
  State<_PeekingBar> createState() => _PeekingBarState();
}

class _PeekingBarState extends State<_PeekingBar> {
  bool _hovered = false;

  /// Folded away and done moving: then it is neither painted nor hit, but
  /// kept, so the search keys can still reach its field.
  bool _folded = true;

  /// Set once the bar in the window's column has slid away, as the two
  /// share the search field's focus and text.
  bool _ready = false;
  Timer? _wait;

  @override
  void initState() {
    super.initState();
    widget.focus.addListener(_changed);
    _wait = Timer(Motion.of(AnimatedVisibility.duration + const Duration(milliseconds: 50)), () {
      if (mounted) setState(() => _ready = true);
    });
  }

  @override
  void dispose() {
    _wait?.cancel();
    widget.focus.removeListener(_changed);
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  void _hover(bool on) {
    if (_hovered != on) setState(() => _hovered = on);
  }

  void _settled() {
    final folded = !(_hovered || widget.focus.hasFocus);
    if (folded != _folded) setState(() => _folded = folded);
  }

  @override
  Widget build(BuildContext context) {
    if (!_ready) return const SizedBox.shrink();
    final shown = _hovered || widget.focus.hasFocus;
    if (shown) _folded = false;
    return MouseRegion(
      onEnter: (_) => _hover(true),
      onExit: (_) => _hover(false),
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        ClipRect(
          child: AnimatedAlign(
            alignment: Alignment.bottomCenter,
            heightFactor: shown ? 1 : 0,
            duration: Motion.of(Ease.fade),
            curve: Ease.curve,
            onEnd: _settled,
            child: Offstage(offstage: _folded, child: widget.child),
          ),
        ),
        // A thin strip along the top edge to reach for it.
        if (!shown) const SizedBox(height: 4, width: double.infinity),
      ]),
    );
  }
}

class _TopBar extends StatelessWidget {
  const _TopBar(
      {required this.wide,
      required this.controller,
      required this.searchText,
      required this.searchFocus,
      required this.onSubmit});
  final bool wide;
  final AppController controller;
  final TextEditingController searchText;
  final FocusNode searchFocus;
  final ValueChanged<String> onSubmit;

  /// Everything of [controller]'s the bar shows, to build it again when
  /// any of it changes.
  static Object shownOf(AppController controller) {
    final account = controller.account;
    return (
      controller.ready,
      controller.incognito,
      controller.checking,
      controller.mode == PageMode.settings && !controller.onWatchPage,
      account,
      account?.state,
      account?.accountName,
      account?.accountAvatar,
      account?.syncing,
      controller.bell?.available,
      currentLanguage,
    );
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final ready = controller.ready;
    final skin = context.skin;
    return Container(
      decoration: skin?.topBar != null
          ? SurfaceDecoration.of(context, skin!.topBar!)
          : BoxDecoration(color: context.tones.chrome),
      height: AppStyle.topBarHeight,
      // A spinner or hover on the bar repaints in a layer of its own, not
      // with the bar's surface.
      child: RepaintBoundary(
          child: _onTopBar(
        context,
        skin?.topBar == null ? null : skin?.topBarText,
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          // Seeing the desktop, each thing on the bar glows to stay readable:
          // one plate for the whole row, as the halos are the same.
          // On a phone, typing a search hands the field the whole bar, so its
          // list of recent and suggested searches is as wide as the screen;
          // the arrow puts the bar back.
          child: ListenableBuilder(
              listenable: searchFocus,
              builder: (context, _) {
                final searching =
                    !wide && searchFocus.hasFocus && MediaQuery.sizeOf(context).width < 600;
                return GlassPlate(
                    surface: skin?.topBar,
                    child: Row(children: [
                      if (searching)
                        IconButton(
                            tooltip: tr('Back'),
                            onPressed: searchFocus.unfocus,
                            icon: Icon(AppIcons.arrowLeft))
                      else
                        Semantics(
                          button: true,
                          label: tr('Home'),
                          onTap: () => controller.navigate(PageMode.home),
                          excludeSemantics: true,
                          child: InkWell(
                            borderRadius: AppStyle.cardRadius,
                            onTap: () => controller.navigate(PageMode.home),
                            child: Padding(
                              padding: const EdgeInsets.all(4),
                              child: skin != null && skin.hasLogo
                                  ? SkinWordmark(skin: skin, name: appName, showName: wide)
                                  : Row(mainAxisSize: MainAxisSize.min, children: [
                                      Container(
                                        width: 30,
                                        height: 30,
                                        decoration: BoxDecoration(
                                            color: colors.primary,
                                            borderRadius: BorderRadius.circular(8)),
                                        child: Icon(AppIcons.playFill,
                                            color: colors.onPrimary, size: 22),
                                      ),
                                      if (wide) ...[
                                        const SizedBox(width: 8),
                                        Text(appName,
                                            style: context.text.titleLarge?.copyWith(
                                                fontWeight: FontWeight.w700, letterSpacing: -0.3)),
                                      ],
                                    ]),
                            ),
                          ),
                        ),
                      SizedBox(width: wide ? 16 : 8),
                      // Keyed: the arrow taking the logo's place and the buttons going
                      // would otherwise build a new field as it takes the focus, whose
                      // list of recent searches stays empty until something is typed.
                      Expanded(
                          key: const ValueKey('search field'),
                          child: Center(
                              child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 640),
                            child: SizedBox(
                                height: 40,
                                child: _SearchField(
                                    app: controller,
                                    controller: searchText,
                                    focusNode: searchFocus,
                                    enabled: ready,
                                    onSubmit: onSubmit)),
                          ))),
                      if (!searching) ...[
                        SizedBox(width: wide ? 16 : 4),
                        IconButton(
                          tooltip: keyNames(controller.incognito
                              ? tr('Incognito mode is on; click to turn it off (Ctrl+Shift+N)')
                              : tr(
                                  "Incognito mode: don't record watching and searching (Ctrl+Shift+N)")),
                          isSelected: controller.incognito,
                          style: controller.incognito
                              ? IconButton.styleFrom(
                                  backgroundColor: colors.tertiaryContainer,
                                  foregroundColor: colors.onTertiaryContainer)
                              : null,
                          onPressed: () => controller.setIncognito(!controller.incognito),
                          icon: Icon(AppIcons.eyeSlash),
                          selectedIcon: const Icon(AppIcons.eyeSlashFill),
                        ),
                        // Phones and TVs have no Deno or libmpv to update.
                        if (!touchFirst)
                          IconButton(
                            tooltip: tr('Check for component updates'),
                            onPressed:
                                ready && !controller.checking ? controller.checkUpdates : null,
                            icon: controller.checking
                                ? const SizedBox(
                                    width: 18,
                                    height: 18,
                                    child: CircularProgressIndicator(strokeWidth: 2))
                                : Icon(AppIcons.arrowLineDown),
                          ),
                        BellButton(controller: controller),
                        IconButton(
                          tooltip: tr('Settings'),
                          isSelected:
                              controller.mode == PageMode.settings && !controller.onWatchPage,
                          onPressed: () => openSettings(context, controller),
                          icon: UpdateDot(controller: controller, child: Icon(AppIcons.gear)),
                          selectedIcon: const Icon(AppIcons.gearFill),
                        ),
                        AccountButton(
                          account: controller.account,
                          // A narrow window goes straight to the account's page; a wide
                          // one shows it beside the other settings.
                          onOpenSettings: () => MediaQuery.sizeOf(context).width <
                                  SettingsPage.wideWidth
                              ? openSettingsCategory(context, controller, SettingsCategory.account)
                              : openSettings(context, controller,
                                  category: SettingsCategory.account),
                        ),
                      ],
                    ]));
              }),
        ),
      )),
    );
  }

  /// [child] with its icon buttons drawn in [color], when a skin gives one.
  static Widget _onTopBar(BuildContext context, Color? color, Widget child) {
    if (color == null) return child;
    final theme = Theme.of(context);
    return IconButtonTheme(
      data: IconButtonThemeData(
          style: IconButton.styleFrom(
                  foregroundColor: color, disabledForegroundColor: color.withValues(alpha: 0.45))
              .merge(theme.iconButtonTheme.style)),
      child: IconTheme.merge(data: IconThemeData(color: color), child: child),
    );
  }
}

class _SearchField extends StatefulWidget {
  const _SearchField(
      {required this.app,
      required this.controller,
      required this.focusNode,
      required this.enabled,
      required this.onSubmit});
  final AppController app;
  final TextEditingController controller;
  final FocusNode focusNode;
  final bool enabled;
  final ValueChanged<String> onSubmit;

  @override
  State<_SearchField> createState() => _SearchFieldState();
}

/// A row under the search field: a recent search or YouTube's suggestion.
class _SearchOption {
  const _SearchOption(this.text, {this.recent = false});
  final String text;
  final bool recent;
}

/// The search field, with recent searches when empty and YouTube's
/// suggestions while typing. Enter searches for what is typed unless a row
/// was picked with the arrow keys.
class _SearchFieldState extends State<_SearchField> {
  bool _picking = false;
  double _width = 640;

  @override
  void initState() {
    super.initState();
    widget.focusNode
      ..onKeyEvent = _onKey
      ..addListener(_onFocus);
  }

  @override
  void dispose() {
    // The column's bar and the peeking one share the node, and the new
    // field installs its handler before the old one is disposed.
    if (widget.focusNode.onKeyEvent == _onKey) widget.focusNode.onKeyEvent = null;
    widget.focusNode.removeListener(_onFocus);
    super.dispose();
  }

  /// The first arrow key only marks the first row; later ones move.
  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final key = event.logicalKey;
    if (event is KeyUpEvent ||
        (key != LogicalKeyboardKey.arrowDown && key != LogicalKeyboardKey.arrowUp)) {
      return KeyEventResult.ignored;
    }
    if (_picking) return KeyEventResult.ignored;
    setState(() => _picking = true);
    return key == LogicalKeyboardKey.arrowDown ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  void _onFocus() {
    if (widget.focusNode.hasFocus) {
      _refresh();
    } else if (_picking) {
      setState(() => _picking = false);
    }
  }

  /// Builds the rows again for the same text; they otherwise only change
  /// when the text does.
  void _refresh() {
    final value = widget.controller.value;
    widget.controller.value = value.copyWith(text: '${value.text} ');
    widget.controller.value = value;
  }

  Future<List<String>> _recent() async => widget.app.preferences.recordHistory
      ? await widget.app.searchHistory?.items() ?? const []
      : const [];

  Future<Iterable<_SearchOption>> _options(TextEditingValue value) async {
    final text = value.text.trim();
    if (text.isEmpty) {
      return [for (final q in (await _recent()).take(10)) _SearchOption(q, recent: true)];
    }
    final lower = text.toLowerCase();
    final recent = [
      for (final q in await _recent())
        if (q.toLowerCase().startsWith(lower) && q != text) q
    ].take(3).toList();
    // Nothing typed leaves the device unless YouTube's suggestions are on.
    if (!widget.app.preferences.searchSuggestions) {
      return [for (final q in recent) _SearchOption(q, recent: true)];
    }
    // Wait for typing to pause before asking YouTube.
    await Future<void>.delayed(const Duration(milliseconds: 200));
    if (widget.controller.text.trim() != text) return const [];
    final suggested = await widget.app.searchSuggestions.forQuery(text);
    return [
      for (final q in recent) _SearchOption(q, recent: true),
      for (final q in suggested)
        if (!recent.contains(q)) _SearchOption(q),
    ].take(12);
  }

  Future<void> _remove(String query) async {
    await widget.app.searchHistory?.remove(query);
    if (mounted) _refresh();
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, constraints) {
        _width = constraints.maxWidth;
        return CallbackShortcuts(
          bindings: {const SingleActivator(LogicalKeyboardKey.escape): widget.focusNode.unfocus},
          child: RawAutocomplete<_SearchOption>(
            textEditingController: widget.controller,
            focusNode: widget.focusNode,
            displayStringForOption: (option) => option.text,
            optionsBuilder: _options,
            onSelected: (option) => widget.onSubmit(option.text),
            fieldViewBuilder: (context, controller, focusNode, onFieldSubmitted) => TextField(
              controller: controller,
              focusNode: focusNode,
              enabled: widget.enabled,
              onSubmitted: (text) {
                if (_picking) {
                  _picking = false;
                  onFieldSubmitted();
                } else {
                  widget.onSubmit(text);
                }
              },
              onChanged: (_) => setState(() => _picking = false),
              textInputAction: TextInputAction.search,
              decoration: InputDecoration(
                // A phone's box is too narrow for the whole sentence.
                hintText: touchFirst && MediaQuery.sizeOf(context).width < 600
                    ? tr('Search')
                    : tr('Search YouTube, or paste a video link'),
                contentPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                prefixIcon: Icon(AppIcons.magnifyingGlass),
                suffixIcon: controller.text.isEmpty && touchFirst
                    ? null
                    : controller.text.isEmpty
                        ? Padding(
                            padding: const EdgeInsetsDirectional.only(end: 12),
                            child: Center(
                                widthFactor: 1,
                                child: Text(keyNames('Ctrl+K'),
                                    style: TextStyle(fontSize: 12, color: context.colors.outline))),
                          )
                        : IconButton(
                            tooltip: tr('Clear'),
                            icon: Icon(AppIcons.x, size: 20),
                            onPressed: () {
                              controller.clear();
                              setState(() {});
                              focusNode.requestFocus();
                            },
                          ),
              ),
            ),
            optionsViewBuilder: (context, onSelected, options) => Align(
              alignment: AlignmentDirectional.topStart,
              child: Padding(
                padding: const EdgeInsets.only(top: 4),
                // Drops in under the field, as a menu opens.
                child: Entrance(
                  duration: Ease.fade,
                  scale: 0.97,
                  child: Material(
                    elevation: 4,
                    shadowColor: Colors.black.withValues(alpha: 0.25),
                    shape: RoundedRectangleBorder(
                        borderRadius: AppStyle.cardRadius,
                        side: BorderSide(color: Theme.of(context).colorScheme.outlineVariant)),
                    clipBehavior: Clip.antiAlias,
                    child: ConstrainedBox(
                      constraints:
                          BoxConstraints(maxWidth: _width, minWidth: _width, maxHeight: 420),
                      child: ListView.builder(
                        padding: const EdgeInsets.symmetric(vertical: 4),
                        shrinkWrap: true,
                        itemCount: options.length,
                        itemBuilder: (context, i) {
                          final option = options.elementAt(i);
                          final highlighted =
                              _picking && AutocompleteHighlightedOption.of(context) == i;
                          return ListTile(
                            dense: true,
                            selected: highlighted,
                            selectedTileColor: context.colors.surfaceContainerHighest,
                            leading: Icon(
                                option.recent
                                    ? AppIcons.clockCounterClockwiseFill
                                    : AppIcons.magnifyingGlass,
                                size: 20),
                            title: Text(option.text, maxLines: 1, overflow: TextOverflow.ellipsis),
                            trailing: option.recent
                                ? IconButton(
                                    tooltip: tr('Delete this entry'),
                                    icon: Icon(AppIcons.x, size: 18),
                                    onPressed: () => _remove(option.text))
                                : null,
                            onTap: () => onSelected(option),
                          );
                        },
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      });
}

/// The page area's page, built again whenever the controller notifies
/// while it is the page shown. One on its way out keeps what it showed
/// last, so the next page's state never draws into it.
class _LivePage extends StatefulWidget {
  const _LivePage(
      {required this.controller,
      required this.pageKey,
      required this.shownKey,
      required this.builder,
      this.onBuilt});
  final AppController controller;
  final String pageKey;
  final String Function() shownKey;
  final WidgetBuilder builder;
  final VoidCallback? onBuilt;

  @override
  State<_LivePage> createState() => _LivePageState();
}

class _LivePageState extends State<_LivePage> {
  Widget? _built;

  bool get _shown => widget.shownKey() == widget.pageKey;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_changed);
  }

  @override
  void didUpdateWidget(_LivePage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.controller != oldWidget.controller) {
      oldWidget.controller.removeListener(_changed);
      widget.controller.addListener(_changed);
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_changed);
    super.dispose();
  }

  void _changed() {
    if (_shown) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final built = _built;
    if (built != null && !_shown) return built;
    widget.onBuilt?.call();
    return _built = widget.builder(context);
  }
}

class _SetupView extends StatelessWidget {
  const _SetupView({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final error = controller.error;
    if (error != null) {
      return StatusView(
        icon: AppIcons.warningCircle,
        error: true,
        title: tr('Component installation ran into a problem'),
        message: error,
        action: FilledButton.icon(
            onPressed: controller.retryInitialize,
            icon: Icon(AppIcons.arrowsClockwise),
            label: Text(tr('Retry'))),
      );
    }
    return StatusView(
      icon: AppIcons.arrowCircleDown,
      title: tr('Preparing player components'),
      message: tr(
          '{0}\nThe first run downloads components from GitHub; after that Lumtub can start offline.',
          [controller.status]),
      action: const SizedBox(width: 240, child: LinearProgressIndicator()),
    );
  }
}

class _StatusBar extends StatelessWidget {
  const _StatusBar({required this.controller});
  final AppController controller;

  static Object shownOf(AppController controller) =>
      (controller.status, controller.ready, controller.paths, controller.tools?.libmpvLabel);

  @override
  Widget build(BuildContext context) {
    final status = controller.status;
    final paths = controller.paths;
    final text = controller.ready && paths != null
        ? '${controller.tools?.libmpvLabel ?? 'libmpv'}  ·  $status'
        : status;
    return Container(
      width: double.infinity,
      height: 26,
      padding: const EdgeInsets.symmetric(horizontal: 16),
      decoration: switch (context.skin?.statusBar) {
        final surface? => SurfaceDecoration.of(context, surface),
        null => BoxDecoration(
            color: context.tones.chrome,
            border: Border(
                top: BorderSide(color: context.colors.outlineVariant.withValues(alpha: 0.4)))),
      },
      alignment: AlignmentDirectional.centerStart,
      child: RepaintBoundary(
          child: GlassPlate(
        surface: context.skin?.statusBar,
        child: Text(text,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
                color: context.skin?.statusBarText ?? context.colors.outline,
                fontSize: 12,
                fontFamily: context.skin?.monoFont)),
      )),
    );
  }
}
